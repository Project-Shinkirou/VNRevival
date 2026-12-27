//! The original's extras, which おたのしみ opens from the title: the CG
//! mode (`FUN_10001410`, title state 0x1fe), the sound mode
//! (`FUN_10004ce0`, 0x1f4) and the recollection mode (`FUN_10003850`,
//! 0x208). VNRevival's own extras list the same pictures, tracks and
//! scenes ([`crate::gallery`]).
//!
//! Each screen is a background with the pieces of a `.TEXB` sheet over
//! it, from a table of `(w, h, source x, source y, x, y)`, one row per
//! piece and in the order the screen numbers its buttons; the mouse lights
//! the piece it is over (`x < px < x + w`, the first row that holds it).
//! The keys move between the buttons as the original's do; Enter picks,
//! as a click would (the original's own Enter only opens a CG).
//!
//! * The CG mode (`cgmode.BGD`, `CGMMENU.TEXB`) lays the 215 pictures out
//!   twelve a page across the heroines (`FUN_100010f0`): a picture seen
//!   (flag 0x400 + its number) shows its 160 × 120 slot of the heroine's
//!   `CGSAMnn.TEXB`, one not seen the locked plate. The page and the
//!   number of pages are written top right (`FUN_10001000`). A picture
//!   opens full screen through a 1 s cross-fade, and any click or key
//!   brings the page back the same way.
//! * The sound mode (`Sound1.BGD`, `SMMENU.TEXB`) lists the 22 tracks
//!   (`0x10041718`): a click picks one (its title lights), previous and
//!   next pick its neighbours, play plays it as the music, stop stops it.
//!   While the picked track plays, the girl beside it turns through four
//!   frames, one every 500 ms (`FUN_10004c10`).
//! * The recollection mode (`kaisou.BGD`, `LBMMENU.TEXB`) has a button
//!   for each heroine whose ending was seen (system bit 100 + her place),
//!   the first of them picked; her scenes take the eight slots below
//!   (`FUN_10003410`), with their thumbnails from `LBSAMnn.TEXB` or the
//!   locked plate, and the counts of scenes open and in all are written
//!   top right (`FUN_100036e0`). A scene that opens is replayed, and the
//!   game comes back to this screen when it ends (`0x10010036`).
//!
//! With the setting for the pictures with the hair down (`+0x12dc`), an
//! entry with such a version shows the thumbnail after its own, and the
//! CG mode opens that version.

use std::collections::HashMap;
use std::sync::Arc;

use vnr_core::{Canvas, Color, Sprite};

use crate::assets::Assets;
use crate::gallery::{self, SCENES, TRACKS};
use crate::message::cut;

/// A row of a screen's table: width, height, source x, source y, x, y.
type Piece = (u32, u32, u32, u32, i32, i32);

/// The CG mode's pieces (`0x1003c040`): the frame of the slot under the
/// mouse, the locked plate, back, next and exit, the digits 0 to 9, then
/// the twelve slots.
const CG_PIECES: [Piece; 27] = [
    (188, 145, 0, 0, -188, -145),
    (160, 120, 0, 145, -160, -120),
    (194, 90, 0, 265, 225, 510),
    (194, 90, 0, 355, 443, 510),
    (100, 80, 0, 445, 700, 520),
    (17, 20, 188, 0, 663, 15),
    (17, 20, 205, 0, 663, 15),
    (17, 20, 222, 0, 663, 15),
    (17, 20, 239, 0, 663, 15),
    (17, 20, 256, 0, 663, 15),
    (17, 20, 273, 0, 663, 15),
    (17, 20, 290, 0, 663, 15),
    (17, 20, 307, 0, 663, 15),
    (17, 20, 324, 0, 663, 15),
    (17, 20, 341, 0, 663, 15),
    (160, 120, 0, 145, 65, 116),
    (160, 120, 0, 145, 235, 116),
    (160, 120, 0, 145, 405, 116),
    (160, 120, 0, 145, 575, 116),
    (160, 120, 0, 145, 65, 246),
    (160, 120, 0, 145, 235, 246),
    (160, 120, 0, 145, 405, 246),
    (160, 120, 0, 145, 575, 246),
    (160, 120, 0, 145, 65, 376),
    (160, 120, 0, 145, 235, 376),
    (160, 120, 0, 145, 405, 376),
    (160, 120, 0, 145, 575, 376),
];
/// Where the CG mode's frame goes for each slot (`0x1003c2c8`).
const CG_FRAMES: [(i32, i32); 12] = [
    (50, 103),
    (220, 103),
    (390, 103),
    (560, 103),
    (50, 233),
    (220, 233),
    (390, 233),
    (560, 233),
    (50, 363),
    (220, 363),
    (390, 363),
    (560, 363),
];
const CG_FRAME: usize = 0;
const CG_LOCKED: usize = 1;
const CG_BACK: usize = 2;
const CG_NEXT: usize = 3;
const CG_EXIT: usize = 4;
const CG_DIGITS: usize = 5;
const CG_SLOTS: usize = 15;
const CG_PER_PAGE: usize = 12;

/// The sound mode's pieces (`0x10041430`): the 22 lit titles, previous,
/// stop, play, next, exit, then the girl's four frames.
const SOUND_PIECES: [Piece; 31] = [
    (307, 29, 100, 0, 74, 131),
    (307, 29, 100, 29, 74, 163),
    (307, 29, 100, 58, 74, 195),
    (307, 29, 100, 87, 74, 227),
    (307, 29, 100, 116, 74, 259),
    (307, 29, 100, 145, 74, 291),
    (307, 29, 100, 174, 74, 323),
    (307, 29, 100, 203, 74, 355),
    (307, 29, 100, 232, 74, 387),
    (307, 29, 100, 261, 74, 419),
    (307, 29, 100, 290, 74, 451),
    (307, 29, 100, 319, 420, 131),
    (307, 29, 100, 348, 420, 163),
    (307, 29, 100, 377, 420, 195),
    (307, 29, 100, 406, 420, 227),
    (307, 29, 100, 435, 420, 259),
    (307, 29, 100, 464, 420, 291),
    (307, 29, 100, 493, 420, 323),
    (307, 29, 100, 522, 420, 355),
    (307, 29, 100, 551, 420, 387),
    (307, 29, 100, 580, 420, 419),
    (307, 29, 100, 609, 420, 451),
    (42, 51, 0, 294, 323, 544),
    (41, 51, 0, 243, 363, 544),
    (37, 51, 0, 192, 401, 544),
    (42, 51, 0, 345, 435, 544),
    (100, 80, 0, 112, 700, 520),
    (60, 28, 0, 0, 319, 134),
    (60, 28, 0, 28, 319, 134),
    (60, 28, 0, 56, 319, 134),
    (60, 28, 0, 84, 319, 134),
];
const SOUND_PREV: usize = 22;
const SOUND_STOP: usize = 23;
const SOUND_PLAY: usize = 24;
const SOUND_NEXT: usize = 25;
const SOUND_EXIT: usize = 26;
const SOUND_GIRL: usize = 27;
/// The girl turns one frame every this many ms.
const GIRL_MS: u64 = 500;

/// The recollection mode's pieces (`0x1003f748`): each heroine's button
/// and its lit picture, back, next, the frame, the locked plate, exit,
/// the digits 0 to 9, then the eight slots.
const SCENE_PIECES: [Piece; 45] = [
    (68, 68, 0, 0, 126, 116),
    (68, 68, 0, 68, 126, 116),
    (68, 68, 68, 0, 246, 116),
    (68, 68, 68, 68, 246, 116),
    (68, 68, 136, 0, 366, 116),
    (68, 68, 136, 68, 366, 116),
    (68, 68, 204, 0, 486, 116),
    (68, 68, 204, 68, 486, 116),
    (68, 68, 272, 0, 606, 116),
    (68, 68, 272, 68, 606, 116),
    (68, 68, 340, 0, 66, 162),
    (68, 68, 340, 68, 66, 162),
    (68, 68, 408, 0, 186, 162),
    (68, 68, 408, 68, 186, 162),
    (68, 68, 476, 0, 306, 162),
    (68, 68, 476, 68, 306, 162),
    (68, 68, 544, 0, 426, 162),
    (68, 68, 544, 68, 426, 162),
    (68, 68, 612, 0, 546, 162),
    (68, 68, 612, 68, 546, 162),
    (68, 68, 680, 0, 666, 162),
    (68, 68, 680, 68, 666, 162),
    (194, 90, 0, 136, 225, 510),
    (194, 90, 194, 136, 443, 510),
    (188, 145, 388, 136, -50, -227),
    (160, 120, 0, 281, -65, -240),
    (100, 80, 160, 281, 700, 520),
    (17, 20, 0, 401, 663, 15),
    (17, 20, 17, 401, 680, 15),
    (17, 20, 34, 401, 716, 15),
    (17, 20, 51, 401, 733, 15),
    (17, 20, 68, 401, -663, -15),
    (17, 20, 85, 401, -663, -15),
    (17, 20, 102, 401, -663, -15),
    (17, 20, 119, 401, -663, -15),
    (17, 20, 136, 401, -663, -15),
    (17, 20, 153, 401, -663, -15),
    (160, 120, 0, 281, 65, 240),
    (160, 120, 0, 281, 235, 240),
    (160, 120, 0, 281, 405, 240),
    (160, 120, 0, 281, 575, 240),
    (160, 120, 0, 281, 65, 370),
    (160, 120, 0, 281, 235, 370),
    (160, 120, 0, 281, 405, 370),
    (160, 120, 0, 281, 575, 370),
];
/// Where the recollection mode's frame goes for each slot (`0x1003fb80`).
const SCENE_FRAMES: [(i32, i32); 8] = [
    (50, 227),
    (220, 227),
    (390, 227),
    (560, 227),
    (50, 357),
    (220, 357),
    (390, 357),
    (560, 357),
];
const SCENE_BACK: usize = 22;
const SCENE_NEXT: usize = 23;
const SCENE_FRAME: usize = 24;
const SCENE_LOCKED: usize = 25;
const SCENE_EXIT: usize = 26;
const SCENE_DIGITS: usize = 27;
const SCENE_SLOTS: usize = 37;
const SCENE_PER_PAGE: usize = 8;

/// Where the four digits of both counters go (`0x1003ebf4`,
/// `0x10041410`): two for the first number, two for the second.
const DIGITS_AT: [(i32, i32); 4] = [(663, 15), (680, 15), (716, 15), (733, 15)];

/// The size of a thumbnail in the `CGSAMnn` and `LBSAMnn` sheets.
const THUMB_W: u32 = 160;
const THUMB_H: u32 = 120;

/// Which screen is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Gallery,
    Music,
    Scenes,
}

impl Screen {
    fn pieces(self) -> &'static [Piece] {
        match self {
            Self::Gallery => &CG_PIECES,
            Self::Music => &SOUND_PIECES,
            Self::Scenes => &SCENE_PIECES,
        }
    }

    /// How many rows the mouse is tested against.
    fn buttons(self) -> usize {
        match self {
            Self::Gallery => CG_PIECES.len(),
            Self::Music => SOUND_GIRL,
            Self::Scenes => SCENE_PIECES.len(),
        }
    }

    fn background(self) -> &'static str {
        match self {
            Self::Gallery => "BGDATA/cgmode.BGD",
            Self::Music => "BGDATA/Sound1.BGD",
            Self::Scenes => "BGDATA/kaisou.BGD",
        }
    }

    fn sheet(self) -> &'static str {
        match self {
            Self::Gallery => "SYSDAT/CGMMENU.TEXB",
            Self::Music => "SYSDAT/SMMENU.TEXB",
            Self::Scenes => "SYSDAT/LBMMENU.TEXB",
        }
    }

    /// The sheet of heroine `n`'s thumbnails.
    fn thumbnails(self, n: usize) -> String {
        match self {
            Self::Scenes => format!("SYSDAT/LBSAM{n:02}.TEXB"),
            _ => format!("SYSDAT/CGSAM{n:02}.TEXB"),
        }
    }
}

/// What the game has to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// Back to the title.
    Leave,
    /// The screen changes through a 1 s cross-fade (a CG opens or
    /// closes).
    Cross,
    /// Replay scene `n` of [`SCENES`].
    Replay(usize),
    /// Play track `n` of [`TRACKS`] as the music.
    Play(usize),
    Stop,
}

/// A key that moves between the buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// What the player did this frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Input {
    /// Where the mouse moved to.
    pub pointer: Option<(i32, i32)>,
    pub click: bool,
    /// Right click or Escape.
    pub back: bool,
    pub confirm: bool,
    pub dir: Option<Dir>,
}

/// A CG of the CG mode: its heroine and place in her sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Thumb {
    heroine: usize,
    slot: u32,
    /// It has a version with the hair down, which the next slot shows.
    second: bool,
}

/// The CG mode's entries in order (`0x1004ed80`): each heroine's slots
/// count on by two past an entry with a second version.
fn cg_thumbs() -> Vec<Thumb> {
    gallery::TABLE
        .iter()
        .enumerate()
        .flat_map(|(heroine, cgs)| {
            let mut slot = 0;
            cgs.iter().map(move |cg| {
                let second = cg.2.is_some();
                let t = Thumb {
                    heroine,
                    slot,
                    second,
                };
                slot += 1 + u32::from(second);
                t
            })
        })
        .collect()
}

/// Whether scene `i` has a second thumbnail: the next scene of its
/// heroine leaves a place for it in the sheet, as 春瑠's first does
/// (its record names the version with the hair down).
fn scene_second(i: usize) -> bool {
    let s = &SCENES[i];
    SCENES
        .get(i + 1)
        .is_some_and(|n| n.heroine == s.heroine && n.thumbnail == s.thumbnail + 2)
}

fn contains(p: &Piece, (px, py): (i32, i32)) -> bool {
    let (w, h, _, _, x, y) = *p;
    x < px && px < x + w as i32 && y < py && py < y + h as i32
}

/// The screens.
#[derive(Debug, Clone)]
pub struct Omake {
    pub screen: Screen,
    /// The row under the mouse or moved to by the keys.
    pub hover: Option<usize>,
    /// The CG mode's page.
    pub page: usize,
    /// The CG shown full screen.
    pub view: Option<usize>,
    /// Whether each CG (CG mode) or scene (recollection mode) is open.
    open: Vec<bool>,
    /// The heroines of the recollection mode whose ending was seen.
    heroines: Vec<bool>,
    /// The recollection mode's heroine.
    pub heroine: Option<usize>,
    /// The sound mode's track, and the one playing.
    pub track: Option<usize>,
    pub playing: Option<usize>,
    /// The girl's frame and when it last turned (ms).
    girl: (usize, u64),
    hair: bool,
    thumbs: Vec<Thumb>,
}

impl Omake {
    fn new(screen: Screen, hair: bool) -> Self {
        Self {
            screen,
            hover: None,
            page: 0,
            view: None,
            open: Vec::new(),
            heroines: Vec::new(),
            heroine: None,
            track: None,
            playing: None,
            girl: (0, 0),
            hair,
            thumbs: Vec::new(),
        }
    }

    /// The CG mode: `seen` tells whether the picture of that number was
    /// seen.
    pub fn gallery(seen: impl Fn(u32) -> bool, hair: bool) -> Self {
        let mut out = Self::new(Screen::Gallery, hair);
        out.open = gallery::entries().map(|cg| seen(cg.0)).collect();
        out.thumbs = cg_thumbs();
        out
    }

    /// The sound mode, nothing picked.
    pub fn music() -> Self {
        Self::new(Screen::Music, false)
    }

    /// The recollection mode: whether each heroine's ending was seen and
    /// each scene of [`SCENES`] is open; the first heroine there is
    /// picked.
    pub fn scenes(heroines: Vec<bool>, open: Vec<bool>, hair: bool) -> Self {
        let mut out = Self::new(Screen::Scenes, hair);
        out.heroine = heroines.iter().position(|&h| h);
        out.heroines = heroines;
        out.open = open;
        out
    }

    fn pages(&self) -> usize {
        self.thumbs.len().div_ceil(CG_PER_PAGE)
    }

    /// The scenes of the recollection mode's heroine, by index in
    /// [`SCENES`].
    fn heroine_scenes(&self) -> Vec<usize> {
        let Some(h) = self.heroine else {
            return Vec::new();
        };
        (0..SCENES.len())
            .filter(|&i| SCENES[i].heroine == h)
            .take(SCENE_PER_PAGE)
            .collect()
    }

    /// The row under `p`.
    fn at(&self, p: (i32, i32)) -> Option<usize> {
        let pieces = self.screen.pieces();
        (0..self.screen.buttons()).find(|&i| contains(&pieces[i], p))
    }

    /// The next heroine whose ending was seen, `d` (±1) away.
    fn step_heroine(&mut self, d: i32) {
        let Some(h) = self.heroine else {
            return;
        };
        let n = self.heroines.len() as i32;
        let mut i = h as i32;
        for _ in 0..n {
            i = (i + d).rem_euclid(n);
            if self.heroines[i as usize] {
                self.heroine = Some(i as usize);
                return;
            }
        }
    }

    /// Takes the player's input at `now` (ms).
    pub fn input(&mut self, input: Input, now: u64) -> Option<Cue> {
        if self.view.is_some() {
            // Any click or key closes the picture (state 0xc).
            if input.click || input.back || input.confirm {
                self.view = None;
                return Some(Cue::Cross);
            }
            return None;
        }
        if input.back {
            return Some(Cue::Leave);
        }
        if let Some(p) = input.pointer {
            self.hover = self.at(p);
        } else if let Some(dir) = input.dir {
            self.key(dir);
        }
        let chosen = if input.click {
            input.pointer.and_then(|p| self.at(p)).or(self.hover)
        } else if input.confirm {
            self.hover
        } else {
            None
        }?;
        match self.screen {
            Screen::Gallery => self.gallery_button(chosen),
            Screen::Music => self.music_button(chosen, now),
            Screen::Scenes => self.scene_button(chosen),
        }
    }

    /// The keys, as each screen moves (state 10).
    fn key(&mut self, dir: Dir) {
        match self.screen {
            Screen::Gallery => {
                let slot = self.hover.filter(|&h| h >= CG_SLOTS).map(|h| h - CG_SLOTS);
                let pages = self.pages();
                let to = match (dir, slot) {
                    (Dir::Up, None) => 8,
                    (Dir::Up, Some(s)) if s < 4 => s + 8,
                    (Dir::Up, Some(s)) => s - 4,
                    (Dir::Down, None) => 0,
                    (Dir::Down, Some(s)) if s < 8 => s + 4,
                    (Dir::Down, Some(s)) => s - 8,
                    (Dir::Left, None) => 3,
                    (Dir::Left, Some(s)) if s % 4 == 0 => {
                        self.page = (self.page + pages - 1) % pages;
                        s + 3
                    }
                    (Dir::Left, Some(s)) => s - 1,
                    (Dir::Right, None) => 0,
                    (Dir::Right, Some(s)) if s % 4 == 3 => {
                        self.page = (self.page + 1) % pages;
                        s - 3
                    }
                    (Dir::Right, Some(s)) => s + 1,
                };
                self.hover = Some(CG_SLOTS + to);
            }
            Screen::Music => {
                let h = self.hover.map_or(-1, |h| h as i32);
                self.hover = Some(match dir {
                    Dir::Left if h - 1 < SOUND_PREV as i32 => SOUND_EXIT,
                    Dir::Left => h as usize - 1,
                    Dir::Right if h + 1 < SOUND_PREV as i32 || h + 1 > SOUND_EXIT as i32 => {
                        SOUND_PREV
                    }
                    Dir::Right => h as usize + 1,
                    _ => return,
                });
            }
            Screen::Scenes => {
                let slot = self
                    .hover
                    .filter(|&h| h >= SCENE_SLOTS)
                    .map(|h| h - SCENE_SLOTS);
                let to = match (dir, slot) {
                    (Dir::Up, None) => 4,
                    (Dir::Down, None) => 0,
                    (Dir::Up | Dir::Down, Some(s)) => (s + 4) % 8,
                    (Dir::Left, None) => 3,
                    (Dir::Left, Some(s)) if s % 4 == 0 => {
                        self.step_heroine(-1);
                        s
                    }
                    (Dir::Left, Some(s)) => s - 1,
                    (Dir::Right, None) => 0,
                    (Dir::Right, Some(s)) if s % 4 == 3 => {
                        self.step_heroine(1);
                        s
                    }
                    (Dir::Right, Some(s)) => s + 1,
                };
                self.hover = Some(SCENE_SLOTS + to);
            }
        }
    }

    fn gallery_button(&mut self, chosen: usize) -> Option<Cue> {
        let pages = self.pages();
        match chosen {
            CG_BACK => self.page = (self.page + pages - 1) % pages,
            CG_NEXT => self.page = (self.page + 1) % pages,
            CG_EXIT => return Some(Cue::Leave),
            s if s >= CG_SLOTS => {
                let n = self.page * CG_PER_PAGE + s - CG_SLOTS;
                if self.open.get(n).copied().unwrap_or(false) {
                    self.view = Some(n);
                    return Some(Cue::Cross);
                }
            }
            _ => {}
        }
        None
    }

    fn music_button(&mut self, chosen: usize, now: u64) -> Option<Cue> {
        let n = TRACKS.len();
        match chosen {
            t if t < n => self.track = Some(t),
            SOUND_PREV | SOUND_NEXT => {
                let t = match (chosen, self.track) {
                    (SOUND_PREV, Some(t)) => (t + n - 1) % n,
                    (SOUND_PREV, None) => n - 1,
                    (_, Some(t)) => (t + 1) % n,
                    (_, None) => 0,
                };
                self.track = Some(t);
                if self.playing.is_some() {
                    self.playing = Some(t);
                    self.girl = (0, now);
                    return Some(Cue::Play(t));
                }
            }
            SOUND_STOP => {
                self.playing = None;
                return Some(Cue::Stop);
            }
            SOUND_PLAY => {
                let t = self.track?;
                self.playing = Some(t);
                self.girl = (0, now);
                return Some(Cue::Play(t));
            }
            SOUND_EXIT => return Some(Cue::Leave),
            _ => {}
        }
        None
    }

    fn scene_button(&mut self, chosen: usize) -> Option<Cue> {
        match chosen {
            b if b < SCENE_BACK => {
                let h = b / 2;
                if self.heroines.get(h).copied().unwrap_or(false) {
                    self.heroine = Some(h);
                }
            }
            SCENE_BACK => self.step_heroine(-1),
            SCENE_NEXT => self.step_heroine(1),
            SCENE_EXIT => return Some(Cue::Leave),
            s if s >= SCENE_SLOTS => {
                let i = *self.heroine_scenes().get(s - SCENE_SLOTS)?;
                if self.open.get(i).copied().unwrap_or(false) {
                    return Some(Cue::Replay(i));
                }
            }
            _ => {}
        }
        None
    }

    /// The sound mode's girl turns while the picked track plays.
    pub fn tick(&mut self, now: u64) {
        if self.playing.is_none() || self.playing != self.track {
            self.girl = (0, now);
        } else if now.saturating_sub(self.girl.1) > GIRL_MS {
            self.girl = ((self.girl.0 + 1) & 3, now);
        }
    }

    /// The CG shown full screen: its picture's name.
    pub fn view_name(&self) -> Option<&'static str> {
        let cg = gallery::entries().nth(self.view?)?;
        Some(match cg.2 {
            Some((_, hair)) if self.hair => hair,
            _ => cg.1,
        })
    }

    /// The two numbers top right.
    fn counters(&self) -> Option<(usize, usize)> {
        match self.screen {
            Screen::Gallery => Some((self.page + 1, self.pages())),
            Screen::Scenes => {
                let scenes = self.heroine_scenes();
                let open = scenes.iter().filter(|&&i| self.open[i]).count();
                Some((open, scenes.len()))
            }
            Screen::Music => None,
        }
    }

    /// Draws the screen; a CG shown is drawn by the game.
    pub fn draw(&self, canvas: &mut Canvas, art: &mut Art) {
        canvas.clear(Color::BLACK);
        if let Some(bg) = &art.background {
            canvas.draw(bg, 0, 0, 255);
        }
        let pieces = self.screen.pieces();
        let lit = |i: usize| self.hover == Some(i);
        let put = |canvas: &mut Canvas, art: &Art, i: usize, (x, y): (i32, i32)| {
            if let Some(s) = art.pieces.get(i) {
                canvas.draw(s, x, y, 255);
            }
        };
        let at = |i: usize| (pieces[i].4, pieces[i].5);
        match self.screen {
            Screen::Gallery => {
                for s in 0..CG_PER_PAGE {
                    let n = self.page * CG_PER_PAGE + s;
                    let Some(t) = self.thumbs.get(n) else {
                        continue;
                    };
                    if self.open[n] {
                        let slot = t.slot + u32::from(self.hair && t.second);
                        if let Some(sprite) = art.thumbnail(t.heroine, slot) {
                            canvas.draw(&sprite, at(CG_SLOTS + s).0, at(CG_SLOTS + s).1, 255);
                        }
                    } else {
                        put(canvas, art, CG_LOCKED, at(CG_SLOTS + s));
                    }
                }
                for b in [CG_BACK, CG_NEXT, CG_EXIT] {
                    if lit(b) {
                        put(canvas, art, b, at(b));
                    }
                }
                if let Some(s) = self.hover.and_then(|h| h.checked_sub(CG_SLOTS)) {
                    put(canvas, art, CG_FRAME, CG_FRAMES[s]);
                }
            }
            Screen::Music => {
                if let Some(t) = self.track {
                    put(canvas, art, t, at(t));
                    let (x, y) = at(t);
                    put(canvas, art, SOUND_GIRL + self.girl.0, (x + 245, y + 3));
                }
                for b in SOUND_PREV..=SOUND_EXIT {
                    if lit(b) {
                        put(canvas, art, b, at(b));
                    }
                }
            }
            Screen::Scenes => {
                for (h, &open) in self.heroines.iter().enumerate() {
                    if open {
                        let b = 2 * h + usize::from(self.heroine == Some(h));
                        put(canvas, art, b, at(b));
                    }
                }
                for (s, &i) in self.heroine_scenes().iter().enumerate() {
                    if self.open[i] {
                        let slot = SCENES[i].thumbnail + u32::from(self.hair && scene_second(i));
                        if let Some(sprite) = art.thumbnail(SCENES[i].heroine, slot) {
                            let (x, y) = at(SCENE_SLOTS + s);
                            canvas.draw(&sprite, x, y, 255);
                        }
                    } else {
                        put(canvas, art, SCENE_LOCKED, at(SCENE_SLOTS + s));
                    }
                }
                for b in [SCENE_BACK, SCENE_NEXT, SCENE_EXIT] {
                    if lit(b) {
                        put(canvas, art, b, at(b));
                    }
                }
                if let Some(s) = self.hover.and_then(|h| h.checked_sub(SCENE_SLOTS)) {
                    put(canvas, art, SCENE_FRAME, SCENE_FRAMES[s]);
                }
            }
        }
        if let Some((a, b)) = self.counters() {
            let digits = if self.screen == Screen::Gallery {
                CG_DIGITS
            } else {
                SCENE_DIGITS
            };
            let text = format!("{:02}{:02}", a % 100, b % 100);
            for (k, c) in text.bytes().enumerate() {
                put(canvas, art, digits + usize::from(c - b'0'), DIGITS_AT[k]);
            }
        }
    }
}

/// A screen's pictures: its background, the pieces of its sheet and the
/// thumbnails, cut as they are needed.
pub struct Art {
    screen: Screen,
    background: Option<Arc<Sprite>>,
    pieces: Vec<Sprite>,
    sheets: Vec<Option<Arc<Sprite>>>,
    thumbs: HashMap<(usize, u32), Option<Arc<Sprite>>>,
}

impl Art {
    pub fn load(assets: &mut Assets, screen: Screen) -> Self {
        let background = assets.picture(screen.background()).map(|p| p.sprite);
        let pieces = assets
            .picture(screen.sheet())
            .map(|p| {
                (screen.pieces().iter())
                    .map(|&(w, h, sx, sy, _, _)| cut(&p.sprite, sx, sy, w, h))
                    .collect()
            })
            .unwrap_or_default();
        let sheets = match screen {
            Screen::Music => Vec::new(),
            _ => (0..gallery::HEROINES.len())
                .map(|n| assets.picture(&screen.thumbnails(n)).map(|p| p.sprite))
                .collect(),
        };
        Self {
            screen,
            background,
            pieces,
            sheets,
            thumbs: HashMap::new(),
        }
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// Slot `slot` of heroine `heroine`'s sheet; none past its end.
    fn thumbnail(&mut self, heroine: usize, slot: u32) -> Option<Arc<Sprite>> {
        let sheets = &self.sheets;
        self.thumbs
            .entry((heroine, slot))
            .or_insert_with(|| {
                let sheet = sheets.get(heroine)?.as_ref()?;
                let x = slot * THUMB_W;
                (x + THUMB_W <= sheet.width).then(|| Arc::new(cut(sheet, x, 0, THUMB_W, THUMB_H)))
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(p: (i32, i32)) -> Input {
        Input {
            pointer: Some(p),
            click: true,
            ..Input::default()
        }
    }

    fn key(dir: Dir) -> Input {
        Input {
            dir: Some(dir),
            ..Input::default()
        }
    }

    #[test]
    fn the_cg_mode_opens_the_pictures_seen() {
        // 秋帆's first (200) and her second-to-last (231, the 27th entry:
        // the third slot of the third page).
        let mut o = Omake::gallery(|n| n == 200 || n == 231, false);
        assert_eq!(o.pages(), 18);
        assert_eq!(
            o.thumbs[6],
            Thumb {
                heroine: 0,
                slot: 6,
                second: true
            }
        );
        assert_eq!(o.thumbs[7].slot, 8, "after a picture with a second version");
        assert_eq!(o.input(click((70, 120)), 0), Some(Cue::Cross));
        assert_eq!((o.view, o.view_name()), (Some(0), Some("akiho01")));
        assert_eq!(o.input(click((10, 10)), 0), Some(Cue::Cross));
        assert_eq!(o.view, None);
        // Not seen.
        assert_eq!(o.input(click((240, 120)), 0), None);
        // Back from the first page goes round to the last.
        assert_eq!(o.input(click((300, 550)), 0), None);
        assert_eq!(o.page, 17);
        o.input(click((500, 550)), 0);
        o.input(click((500, 550)), 0);
        o.input(click((500, 550)), 0);
        assert_eq!(o.page, 2);
        assert_eq!(o.input(click((410, 120)), 0), Some(Cue::Cross));
        assert_eq!(o.view, Some(26));
        assert_eq!(o.input(click((750, 560)), 0), Some(Cue::Cross), "closes it");
        assert_eq!(o.input(click((750, 560)), 0), Some(Cue::Leave));
    }

    #[test]
    fn the_keys_turn_the_cg_pages_at_the_edges() {
        let mut o = Omake::gallery(|_| true, true);
        o.input(key(Dir::Right), 0);
        assert_eq!(o.hover, Some(CG_SLOTS));
        o.input(key(Dir::Left), 0);
        assert_eq!((o.page, o.hover), (17, Some(CG_SLOTS + 3)));
        o.input(key(Dir::Up), 0);
        assert_eq!(o.hover, Some(CG_SLOTS + 11));
        // 秋帆's akiho11 (her 22nd) has its hair down.
        o.page = 1;
        o.hover = Some(CG_SLOTS + 9);
        assert_eq!(
            o.input(
                Input {
                    confirm: true,
                    ..Input::default()
                },
                0
            ),
            Some(Cue::Cross)
        );
        assert_eq!(o.view_name(), Some("akiho11_h"));
    }

    #[test]
    fn the_sound_mode_plays_the_picked_track() {
        let mut o = Omake::music();
        assert_eq!(
            o.input(click((410, 560)), 0),
            None,
            "play with nothing picked"
        );
        assert_eq!(o.input(click((100, 170)), 0), None);
        assert_eq!(o.track, Some(1));
        assert_eq!(o.input(click((410, 560)), 0), Some(Cue::Play(1)));
        o.tick(400);
        assert_eq!(o.girl.0, 0);
        o.tick(600);
        assert_eq!(o.girl.0, 1);
        // Next plays the next one.
        assert_eq!(o.input(click((450, 560)), 700), Some(Cue::Play(2)));
        // Picking another stops the girl, not the music.
        assert_eq!(o.input(click((450, 140)), 800), None);
        assert_eq!((o.track, o.playing), (Some(11), Some(2)));
        o.tick(2000);
        assert_eq!(o.girl.0, 0);
        assert_eq!(o.input(click((380, 560)), 900), Some(Cue::Stop));
        // Previous of the first is the last.
        o.track = Some(0);
        o.input(click((340, 560)), 1000);
        assert_eq!(o.track, Some(21));
        // The keys go round the five buttons.
        o.hover = None;
        o.input(key(Dir::Left), 0);
        assert_eq!(o.hover, Some(SOUND_EXIT));
        o.input(key(Dir::Right), 0);
        assert_eq!(o.hover, Some(SOUND_PREV));
        assert_eq!(o.input(click((750, 560)), 0), Some(Cue::Leave));
    }

    #[test]
    fn the_recollection_mode_lists_each_heroines_scenes() {
        // 春瑠 and 冬乃 finished; 春瑠's second scene open.
        let mut heroines = vec![false; 11];
        heroines[1] = true;
        heroines[3] = true;
        let open: Vec<bool> = (0..SCENES.len()).map(|i| i == 4).collect();
        let mut o = Omake::scenes(heroines, open, true);
        assert_eq!(o.heroine, Some(1));
        assert_eq!(o.heroine_scenes(), vec![3, 4, 5]);
        assert_eq!(o.counters(), Some((1, 3)));
        assert!(scene_second(3) && !scene_second(4));
        assert_eq!(o.input(click((70, 250)), 0), None, "not open");
        assert_eq!(o.input(click((240, 250)), 0), Some(Cue::Replay(4)));
        // A heroine not finished cannot be picked; next skips her.
        o.input(click((130, 120)), 0);
        assert_eq!(o.heroine, Some(1));
        o.input(click((500, 550)), 0);
        assert_eq!(o.heroine, Some(3));
        assert_eq!(o.counters(), Some((0, 4)));
        o.input(click((500, 550)), 0);
        assert_eq!(o.heroine, Some(1));
        // Nobody finished: nothing to pick.
        let o = Omake::scenes(vec![false; 11], vec![false; SCENES.len()], false);
        assert_eq!((o.heroine, o.counters()), (None, Some((0, 0))));
    }
}
