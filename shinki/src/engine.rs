use super::{Failure, abi, invalid};
use std::path::{Path, PathBuf};
use vnr_core::{
    App, Backend, Canvas, Flow, Frame, GameInfo, InputEvent as E, Key, LaunchOptions, Mixer,
    MouseButton, resolve_ci,
    shell::{Shell, ShellOptions, load_font},
};
pub const ROUTER: usize = 5;
pub const PACKAGE: abi::Bytes = abi::Bytes::from_static(b"VNRevival");
macro_rules! engines {
    ($(($backend:expr,$id:literal,$label:literal)),+ $(,)?) => {
        pub const FAMILIES:[&str;ROUTER] = [$($id),+];
        pub const PLUGINS:[abi::Bytes;ROUTER] = [$(abi::Bytes::from_static(concat!("shinki.", $id, ".vnr").as_bytes())),+];
        pub const FORMATS:&'static [abi::Bytes;ROUTER] = &[$(abi::Bytes::from_static(concat!($id, ".script").as_bytes())),+];
        pub const NAMES:[abi::Bytes;ROUTER] = [$(abi::Bytes::from_static($label.as_bytes())),+];
        fn backend(index:usize) -> &'static dyn Backend {
            let engines:[&'static dyn Backend;ROUTER] = [$(&$backend),+];
            engines[index]
        }
    }
}
engines!(
    (vnr_adv2::Adv2, "overflow-adv2", "Overflow ADV2"),
    (vnr_adv3::Adv3, "overflow-adv3", "Overflow ADV3"),
    (
        vnr_lpp::Lpp,
        "overflow-mainsys",
        "Overflow MAINSYS (GCPackFile)"
    ),
    (
        vnr_mainsystem::MainSystem,
        "overflow-mainsystem",
        "Overflow MainSystem"
    ),
    (vnr_tcd3::Tcd3, "topcat-tcd3", "TOPCAT TCD3"),
);

pub struct Game {
    info: GameInfo,
    pub index: usize,
    pub id: String,
}
// Require a decodable script from the correct VM, not just a shared pack.
macro_rules! script_member {
    ($p:expr,$pack:ident,$parser:ty,$suffix:literal) => {{
        let mut pack = $pack::Pack::open(&$p).ok()?;
        let members = pack
            .entries()
            .iter()
            .filter(|e| {
                e.name.to_ascii_lowercase().ends_with($suffix)
                    && e.size > 0
                    && e.size <= 16 * 1024 * 1024
            })
            .take(4)
            .cloned()
            .collect::<Vec<_>>();
        members
            .iter()
            .any(|e| {
                pack.read(e)
                    .ok()
                    .is_some_and(|b| <$parser>::parse(&b).is_ok())
            })
            .then_some($p)
    }};
}
fn script(root: &Path, family: &str) -> Option<PathBuf> {
    let has = |s| resolve_ci(root, s).is_some();
    let adv21 = has("OF_ADV21.INI");
    let adv3 = has("OF_ADV3.EXE") || has("OF_ADV3.INI");
    let lpp = has("MAINSYS.INI");
    match family {
        "overflow-adv2" if !adv3 && !lpp => {
            let p = resolve_ci(root, "PACK/SCRIPT.DAT")?;
            script_member!(p, overflow_adv2, overflow_adv2::script::Script, ".obj")
        }
        "overflow-adv3" if adv3 && !adv21 && !lpp && !has("OF_ADV2.INI") => {
            let p = resolve_ci(root, "PACK/SCRIPT.DAT")?;
            script_member!(p, overflow_adv2, overflow_adv3::script::Script, ".obj")
        }
        "overflow-mainsys" if lpp && !adv21 && !adv3 && !has("OF_ADV2.INI") => {
            let p = resolve_ci(root, "PACK/SCRIPT.DAT")?;
            script_member!(p, overflow_lpp, overflow_lpp::script::Script, ".obj")
        }
        "overflow-mainsystem"
            if has("MainSystem.exe")
                || (has("PROPERTY.CNF") && has("module/SCRIPT.mod"))
                || (has("PROPERTY.CNF") && has("module/scrth.dll")) =>
        {
            let dir = vnr_mainsystem::assets::pack_dir(root)?
                .canonicalize()
                .ok()?;
            if !dir.starts_with(root.canonicalize().ok()?) {
                return None;
            }
            let p = resolve_ci(&dir, "SCRIPT.CMP")?;
            if has("module/SCRIPT.mod") {
                if !has("PROPERTY.CNF") || has("module/ScriptSystem.mod") {
                    return None;
                }
                return script_member!(
                    p,
                    overflow_mainsystem,
                    overflow_mainsystem::xml_script::XmlScript,
                    ".xml"
                );
            }
            script_member!(
                p,
                overflow_mainsystem,
                overflow_mainsystem::script::Script,
                ".scr"
            )
        }
        "topcat-tcd3" => {
            let path = vnr_tcd3::assets::find_startup(root)?;

            Some(path)
        }
        _ => None,
    }
}
pub fn detect(root: &Path, index: usize) -> Result<Game, Failure> {
    if index == ROUTER {
        let mut matched = None;
        for candidate in 0..ROUTER {
            match detect(root, candidate) {
                Ok(game) if matched.is_none() => matched = Some(game),
                Ok(_) => return Err(Failure::new(abi::NO_MATCH, "", "")),
                Err(e) if e.status == abi::NO_MATCH => continue,
                Err(e) => return Err(e),
            }
        }
        return matched.ok_or_else(|| Failure::new(abi::NO_MATCH, "", ""));
    }
    let family = FAMILIES[index];
    let miss = || Failure::new(abi::NO_MATCH, "", "");
    let path = script(root, family).ok_or_else(miss)?;
    // Keep existing public families. These subtypes have distinct session owners.
    let selected: &dyn Backend = match family {
        "overflow-adv2" => {
            let layout = overflow_adv2::Pack::open(&path)
                .map_err(|_| miss())?
                .layout();
            let older = layout == overflow_adv2::pack::Layout::Adv201;
            if resolve_ci(root, if older { "OF_ADV2.INI" } else { "OF_ADV21.INI" }).is_some() {
                return Err(miss());
            }
            if older {
                &vnr_pbox::Pbox
            } else {
                backend(index)
            }
        }
        "overflow-mainsystem" if resolve_ci(root, "module/SCRIPT.mod").is_some() => {
            &vnr_summer_radish::SummerRadish
        }
        _ => backend(index),
    };
    let info = selected
        .detect(root)
        .map_err(|_| miss())?
        .ok_or_else(miss)?;
    let mut hash = blake3::Hasher::new();
    hash.update_reader(std::fs::File::open(path).map_err(|_| miss())?)
        .map_err(|_| miss())?;
    if family == "topcat-tcd3" {
        let program = vnr_tcd3::assets::Assets::open(root)
            .map_err(|_| miss())?
            .program()
            .map_err(|_| miss())?;
        if program.codes.is_empty() {
            return Err(miss());
        }
        for code in program.codes {
            hash.update(code.name.as_bytes());
            hash.update(&[0]);
            for rec in code.script.records {
                hash.update(&rec.opcode.to_le_bytes());
                hash.update(&rec.sub.to_le_bytes());
                hash.update(&rec.line.to_le_bytes());
                hash.update(&(rec.offset as u64).to_le_bytes());
            }
        }
    }
    Ok(Game {
        info,
        index,
        id: format!("{}-{}", family, &hash.finalize().to_hex()[..32]),
    })
}
pub fn surface() -> abi::SurfaceInfo {
    let size = abi::Extent {
        width: vnr_core::ui::WIDTH,
        height: vnr_core::ui::HEIGHT,
    };
    abi::SurfaceInfo {
        kind: abi::SURFACE_CPU,
        pixel_format: abi::PIXEL_RGBA8,
        color: abi::COLOR_SRGB,
        alpha: abi::ALPHA_OPAQUE,
        rows: abi::ROWS_TOP_DOWN,
        logical: size,
        raster: size,
        stride: u64::from(size.width) * 4,
    }
}
pub struct Player {
    shell: Shell,
    canvas: Canvas,
    mixer: Mixer,
    pub number: u64,
    last: [i16; 2],
}
impl Player {
    pub fn open(game: Game) -> Result<Self, String> {
        #[cfg(target_arch = "wasm32")]
        let dir = PathBuf::from("/user").join(game.id);
        #[cfg(not(target_arch = "wasm32"))]
        let dir = vnr_core::user_data_dir()
            .ok_or("no save directory")?
            .join("shinki")
            .join(game.id);
        let saves = Some(dir.join("saves"));
        let options = LaunchOptions {
            saves: saves.clone(),
            mods: Some(dir.join("mods")),
            ..Default::default()
        };
        let font = load_font(None).or_else(|_| {
            vnr_core::Font::from_bytes(
                include_bytes!("../corekit/Assets/Fonts/NotoSansJP-Variable.ttf"),
                0,
            )
        })?;
        let selected: &dyn Backend = match game.info.engine {
            "pbox" => &vnr_pbox::Pbox,
            "summer-radish" => &vnr_summer_radish::SummerRadish,
            _ => backend(game.index),
        };
        let session = selected
            .open(&game.info, &options)
            .map_err(|e| e.to_string())?;
        let shell = Shell::new(
            session,
            font,
            ShellOptions {
                data_dir: Some(dir),
                saves,
                font_file: None,
            },
        );
        let (w, h) = shell.resolution();
        Ok(Self {
            shell,
            canvas: Canvas::new(w, h),
            mixer: Mixer::new(16),
            number: 0,
            last: [0; 2],
        })
    }
    pub fn tick(&mut self, input: &[E]) -> Option<(Vec<u8>, Vec<f32>)> {
        let mut frame = Frame {
            number: self.number,
            input,
            canvas: &mut self.canvas,
            mixer: &self.mixer,
        };
        if self.shell.update(&mut frame) == Flow::Quit {
            return None;
        }
        self.number += 1;
        let mut samples = [0i16; 1472];
        samples[..2].copy_from_slice(&self.last);
        self.mixer.mix(&mut samples[2..]);
        self.last.copy_from_slice(&samples[1470..]);
        Some((self.canvas.rgba().to_vec(), resample(&samples)))
    }
}
// One stereo history frame makes interpolation continuous across 60 Hz blocks.
fn resample(s: &[i16; 1472]) -> Vec<f32> {
    let mut pcm = Vec::with_capacity(1600);
    for i in 0..800 {
        let pos = i * 147;
        let t = (pos % 160) as f32 / 160.;
        for c in 0..2 {
            let j = 2 * (pos / 160) + c;
            pcm.push(((1. - t) * s[j] as f32 + t * s[j + 2] as f32) / 32768.);
        }
    }
    pcm
}
pub unsafe fn translate(e: &abi::InputEvent) -> Result<Option<E>, Failure> {
    let (x, y) = (e.x as i32, e.y as i32);
    let down = e.pressed != 0;
    Ok(Some(match e.kind {
        abi::INPUT_POINTER_MOVE => E::MouseMove { x, y },
        abi::INPUT_POINTER_BUTTON | abi::INPUT_POINTER_CANCEL => {
            let button = match e.button {
                abi::BUTTON_PRIMARY => MouseButton::Left,
                abi::BUTTON_SECONDARY => MouseButton::Right,
                abi::BUTTON_MIDDLE => MouseButton::Middle,
                _ => return Ok(None),
            };
            if down && e.kind != abi::INPUT_POINTER_CANCEL {
                E::MouseDown { button, x, y }
            } else {
                E::MouseUp { button, x, y }
            }
        }
        abi::INPUT_WHEEL if e.y != 0. => E::Wheel(e.y.signum() as i32),
        abi::INPUT_KEY => {
            let key = unsafe { e.physical_key.text(64) }.map_err(invalid)?;
            let k = match key {
                "Enter" | "NumpadEnter" => Key::Enter,
                "Space" => Key::Space,
                "Escape" => Key::Escape,
                "ControlLeft" | "ControlRight" => Key::Control,
                "ArrowUp" => Key::Up,
                "ArrowDown" => Key::Down,
                "ArrowLeft" => Key::Left,
                "ArrowRight" => Key::Right,
                "PageUp" => Key::PageUp,
                "PageDown" => Key::PageDown,
                "Backspace" => Key::Backspace,
                "" if down => {
                    return Ok(Some(E::Text(
                        unsafe { e.logical_key.text(32768) }
                            .map_err(invalid)?
                            .to_string(),
                    )));
                }
                v if v.starts_with("Key") && v.len() == 4 => {
                    Key::Char((v.as_bytes()[3] as char).to_ascii_lowercase())
                }
                v if v.starts_with('F') => match v[1..].parse() {
                    Ok(n @ 1..=12) => Key::F(n),
                    _ => return Ok(None),
                },
                _ => return Ok(None),
            };
            if down { E::KeyDown(k) } else { E::KeyUp(k) }
        }
        _ => return Ok(None),
    }))
}
#[test]
fn stereo_clock() {
    let p = resample(&[16384; 1472]);
    assert_eq!(p.len(), 1600);
    assert!(p.iter().all(|v| *v == 0.5));
}
