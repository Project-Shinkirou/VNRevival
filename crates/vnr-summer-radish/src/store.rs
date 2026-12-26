//! What VNRevival keeps of the game on disk, in the game's save folder.
//!
//! `GLOBAL.DAT` has the original's format (`Global_Save` `0x1000e220`):
//! the global variables and the flags of the messages read and the choices
//! taken. The first time it comes from the original's own `SAVE` folder,
//! which is only read. `options.json` holds the player's options.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use overflow_mainsystem::xml_save::{FlagTable, GlobalData, LocalData, Record};
use serde::{Deserialize, Serialize};

use crate::vm::{Globals, Library};

const GLOBAL: &str = "GLOBAL.DAT";
const OPTIONS: &str = "options.json";
/// Version of [`SaveFile`].
const SAVE_VERSION: u32 = 1;

/// The globals as the original writes them. A file's flags go under its
/// name and version.
fn to_data(globals: &Globals, library: &Library) -> GlobalData {
    GlobalData {
        globals: (globals.variables.iter())
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect(),
        tables: (globals.flags.iter())
            .filter_map(|(file, flags)| {
                Some(FlagTable {
                    key: format!("{file}.v{:08X}", library.get(file)?.version()),
                    flags: flags.iter().map(|(n, v)| (*n, v.clone())).collect(),
                })
            })
            .collect(),
    }
}

/// The reverse. Flags of another version of a script are for other texts
/// and are left out, as the original does not find them.
fn from_data(data: GlobalData, library: &Library) -> Globals {
    let mut globals = Globals {
        variables: data.globals.into_iter().collect(),
        ..Globals::default()
    };
    for table in data.tables {
        let Some((file, version)) = table.file_and_version() else {
            continue;
        };
        if let Some(program) = library.get(file).filter(|p| p.version() == version) {
            (globals.flags).insert(
                program.name().to_string(),
                table.flags.into_iter().collect(),
            );
        }
    }
    globals
}

/// Writes a file through a temporary one, so that a failed write leaves
/// the old one.
fn write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, data)?;
    std::fs::rename(&temp, path)
}

/// The global data on disk.
#[derive(Debug, Default)]
pub struct Store {
    dir: Option<PathBuf>,
    written: Vec<u8>,
}

impl Store {
    /// Reads `dir`, or the first time the original's `SAVE` folder in
    /// `root`; without either there are no globals yet.
    pub fn open(dir: PathBuf, root: &Path, library: &Library) -> (Self, Option<Globals>) {
        let own = dir.join(GLOBAL);
        let path = if own.is_file() {
            Some(own)
        } else {
            vnr_core::resolve_ci(root, &format!("SAVE/{GLOBAL}"))
        };
        let globals = path.and_then(|path| {
            let data = std::fs::read(&path).map_err(|e| e.to_string());
            match data.and_then(|d| GlobalData::parse(&d).map_err(|e| e.to_string())) {
                Ok(data) => Some(from_data(data, library)),
                Err(e) => {
                    eprintln!("{}: {e}", path.display());
                    None
                }
            }
        });
        let store = Self {
            dir: Some(dir),
            written: Vec::new(),
        };
        (store, globals)
    }

    /// Whether a list of saves has any, the quick one too.
    pub fn has_saves(&self) -> bool {
        (self.dir.as_ref()).is_some_and(|dir| {
            let slots = vnr_core::saves::Slots::new(dir.clone());
            (0..=vnr_core::saves::QUICK).any(|n| slots.summary(n).is_some())
        })
    }

    /// Writes the globals if they changed since the last time.
    pub fn store(&mut self, globals: &Globals, library: &Library) -> std::io::Result<()> {
        let Some(dir) = &self.dir else { return Ok(()) };
        let data = to_data(globals, library).to_bytes();
        if data != self.written {
            write(&dir.join(GLOBAL), &data)?;
            self.written = data;
        }
        Ok(())
    }

    pub fn options(&self) -> Options {
        (self.dir.as_ref())
            .and_then(|dir| std::fs::read(dir.join(OPTIONS)).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub fn store_options(&self, options: &Options) -> std::io::Result<()> {
        let Some(dir) = &self.dir else { return Ok(()) };
        let json = serde_json::to_vec_pretty(options).map_err(std::io::Error::other)?;
        write(&dir.join(OPTIONS), &json)
    }
}

/// VNRevival's options for the game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// The mod whose texts are used.
    pub translation: Option<String>,
    /// The original's settings changed in VNRevival, by their key in its
    /// profile (`CHR003VoiceFlag`).
    pub settings: BTreeMap<String, bool>,
}

/// A saved game: the recorded steps, as the original's `LOCALnnnn.DAT` in
/// hexadecimal.
#[derive(Debug, Serialize, Deserialize)]
struct SaveFile {
    version: u32,
    steps: String,
}

pub fn save(steps: &[Record]) -> Result<serde_json::Value, String> {
    let data = LocalData {
        records: steps.to_vec(),
    };
    let steps = (data.to_bytes().iter())
        .map(|b| format!("{b:02x}"))
        .collect();
    serde_json::to_value(SaveFile {
        version: SAVE_VERSION,
        steps,
    })
    .map_err(|e| e.to_string())
}

pub fn load(payload: &serde_json::Value) -> Result<Vec<Record>, String> {
    let fail = |e: &dyn std::fmt::Display| format!("this save cannot be read: {e}");
    let save = SaveFile::deserialize(payload).map_err(|e| fail(&e))?;
    if save.version != SAVE_VERSION {
        return Err(format!(
            "save format {} is not supported (expected {SAVE_VERSION})",
            save.version
        ));
    }
    let data: Vec<u8> = (save.steps.as_bytes().chunks(2))
        .map(|pair| {
            let digit = |i: usize| char::from(*pair.get(i)?).to_digit(16);
            Some((digit(0)? << 4 | digit(1)?) as u8)
        })
        .collect::<Option<_>>()
        .ok_or_else(|| fail(&"it is not hexadecimal"))?;
    let data = LocalData::parse(&data).map_err(|e| fail(&e))?;
    Ok(data.records)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_is_the_recorded_steps() {
        let steps = vec![
            Record::Restart,
            Record::Resource(12),
            Record::Choice {
                enabled: 3,
                choice: 1,
            },
        ];
        let saved = save(&steps).unwrap();
        assert_eq!(load(&saved).unwrap(), steps);
        for bad in [
            serde_json::json!({}),
            serde_json::json!({ "version": 2, "steps": "" }),
            serde_json::json!({ "version": 1, "steps": "0" }),
            serde_json::json!({ "version": 1, "steps": "あ" }),
            serde_json::json!({ "version": 1, "steps": "ffff" }),
        ] {
            assert!(load(&bad).is_err(), "{bad}");
        }
    }
}
