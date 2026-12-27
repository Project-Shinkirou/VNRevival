//! The original's extras screens, which `extra.obj` opens: the extras
//! menu (`sys d4`, `0x41e9f0`), the CG mode (`sys d1`, `0x405390`),
//! the recollection mode (`sys d2`, `0x42a4c0`), and the music mode
//! (`sys d0`, `0x41d810`). They find what is under the pointer in an
//! 8-bit click map (`.MAP`, `0x42b8f0`) and take the arrow keys, Enter
//! and Escape (which a right click sends on these screens, `0x4194fa`).
//! The CG and recollection modes are the same screen, an [`Album`], over
//! different pictures; the music mode is a [`MusicMode`].
//!
//! This module keeps their state and follows their input; the game
//! draws them (see [`crate::game`]).

use std::fmt;
use std::sync::Arc;

use crate::system::{GALLERY, SCENE_INFO, SCENES, gallery_group};

/// Screen size of the click maps.
const MAP_WIDTH: usize = 800;
const MAP_HEIGHT: usize = 600;

/// An 8-bit click map: each pixel holds the number of the button under
/// it, 255 for none.
#[derive(Clone, PartialEq, Eq)]
pub struct ClickMap {
    values: Vec<u8>,
}

impl fmt::Debug for ClickMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ClickMap({} bytes)", self.values.len())
    }
}

impl ClickMap {
    /// A map from a grey picture; `None` unless it is 800 × 600.
    pub fn new(width: u32, height: u32, values: Vec<u8>) -> Option<Self> {
        let fits = (width as usize, height as usize) == (MAP_WIDTH, MAP_HEIGHT)
            && values.len() == MAP_WIDTH * MAP_HEIGHT;
        fits.then_some(Self { values })
    }

    /// The button at a point, 0 for none (`0x42b8f0` turns 255 into 0).
    pub fn at(&self, x: i32, y: i32) -> u8 {
        if !(0..MAP_WIDTH as i32).contains(&x) || !(0..MAP_HEIGHT as i32).contains(&y) {
            return 0;
        }
        match self.values[y as usize * MAP_WIDTH + x as usize] {
            255 => 0,
            v => v,
        }
    }
}

/// The keys these screens take (`0x417640` queue codes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    /// Page Up (0x21).
    PageUp,
    /// Page Down (0x22).
    PageDown,
    /// Enter (0x0d).
    Enter,
    /// Escape, or a right click (0x1b).
    Cancel,
}

/// Buttons of the extras menu, in its map: CG mode, recollection,
/// music mode, back.
pub const MENU_BUTTONS: u8 = 4;
/// The answer of the menu's back button (and of Escape).
pub const MENU_BACK: i32 = 4;
/// Where the keys put the pointer, per button (`0x41e9f0` locals).
const MENU_TARGETS: [(i32, i32); 4] = [(223, 163), (575, 163), (402, 394), (738, 537)];

/// The extras menu (`0x41e9f0`): `OMAMENU00.CRGB` with
/// `OMAMENU01a`–`d.CHAR` over it for the button under the pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    map: Arc<ClickMap>,
    /// The button under the pointer (1–4), 0 for none.
    pub hover: u8,
    /// The button the keys move from: the last one hovered.
    keyed: u8,
}

impl Menu {
    pub fn new(map: Arc<ClickMap>) -> Self {
        Self {
            map,
            hover: 0,
            keyed: 0,
        }
    }

    /// The pointer moved.
    pub fn point(&mut self, x: i32, y: i32) {
        let v = self.map.at(x, y);
        self.hover = if v <= MENU_BUTTONS { v } else { 0 };
        if self.hover != 0 {
            self.keyed = self.hover;
        }
    }

    /// A click: the button picked, if any.
    pub fn click(&mut self, x: i32, y: i32) -> Option<i32> {
        self.point(x, y);
        (self.hover != 0).then_some(i32::from(self.hover))
    }

    /// A key: up and down move the pointer to the previous or next
    /// button, round; Enter picks the one under it; Escape goes back.
    pub fn key(&mut self, key: Key) -> Option<i32> {
        let next = match key {
            Key::Up if self.keyed <= 1 => 4,
            Key::Up => self.keyed - 1,
            Key::Down if self.keyed == 0 || self.keyed == 4 => 1,
            Key::Down => self.keyed + 1,
            Key::Enter => return (self.hover != 0).then_some(i32::from(self.hover)),
            Key::Cancel => return Some(MENU_BACK),
            _ => return None,
        };
        self.keyed = next;
        let (x, y) = MENU_TARGETS[usize::from(next) - 1];
        self.point(x, y);
        None
    }
}

/// Thumbnails on a page of an album, 4 × 3.
pub const CELLS: usize = 12;
/// Tabs, one per group of pictures or scenes.
pub const TABS: usize = 8;
/// The tab of each group (`0x457d80` for the scenes of [`SCENE_INFO`],
/// the same at `0x43ef88` for the pictures of [`GALLERY`]): Hiro, Mika,
/// Saku, Yuzu, Tohk, Nana, the opening, Rinn.
const GROUP_TAB: [usize; 10] = [usize::MAX, 6, 6, 0, 1, 2, 3, 4, 5, 7];
/// The tab of Rinn's scenes, shown once system flag [`RINN_FLAG`] is set.
pub const RINN_TAB: usize = 7;
/// System flag that adds Rinn's tab (both modes read `0x10e`).
pub const RINN_FLAG: usize = 0x10E;

/// Map values of both modes' screen (`cgmode00.MAP`).
const MAP_PREV: u8 = 0x0D;
const MAP_NEXT: u8 = 0x0E;
const MAP_TABS: u8 = 0x0F;
const MAP_BACK: u8 = 0x17;

/// The top left corner of thumbnail `cell` (0-based), 160 × 120.
pub fn cell_origin(cell: usize) -> (i32, i32) {
    ((cell % 4) as i32 * 175 + 59, (cell / 4) as i32 * 150 + 114)
}

/// Where the keys put the pointer for thumbnail `cell` (0-based).
fn cell_target(cell: usize) -> (i32, i32) {
    ((cell % 4) as i32 * 175 + 139, (cell / 4) as i32 * 150 + 174)
}

/// The tab of a group.
fn group_tab(group: u8) -> Option<usize> {
    GROUP_TAB
        .get(usize::from(group))
        .copied()
        .filter(|&t| t < TABS)
}

/// The tab of scene `index` of [`SCENES`].
pub fn scene_tab(index: usize) -> Option<usize> {
    group_tab(SCENE_INFO.get(index)?.0)
}

/// The tab of picture `index` of [`GALLERY`].
pub fn picture_tab(index: usize) -> Option<usize> {
    group_tab(gallery_group(index)?)
}

/// The pictures of [`GALLERY`] the CG mode lists. The program leaves out
/// the last two (Hiro's `hiro29`, `hiro30`) below patch level 2, the
/// digit of `SCRIPT.DAT`'s first byte (`0x413aca`); the DVD's is 0.
pub const CG_MODE_PICTURES: usize = 127;

/// One picture the CG mode shows when a thumbnail is picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    /// The picture, a `.CRGB`.
    pub name: String,
    /// Cross-fades in (`0x40c3a0(1, 0, 1)`); otherwise cuts.
    pub fade: bool,
    /// Waits for any input before the next one (`0x42c1d0`).
    pub wait: bool,
}

/// What the CG mode shows for the variants of a picture (`0x405966`):
/// each variant seen, in order, faded in, until any input. `hiro17` is
/// two pictures, `hiro17d` faded in and `hiro17u` cut in over it (the
/// program pans between them with transition 7, which draws nothing on
/// the DVD).
pub fn cg_shots(variants: &[&str], seen: impl Fn(usize) -> bool) -> Vec<Shot> {
    let shot = |name: String, fade, wait| Shot { name, fade, wait };
    let mut shots = Vec::new();
    for (k, &name) in variants.iter().enumerate() {
        if !seen(k) {
            continue;
        }
        if name == "hiro17" {
            shots.push(shot(format!("{name}d"), true, false));
            shots.push(shot(format!("{name}u"), false, true));
        } else {
            shots.push(shot(name.to_string(), true, true));
        }
    }
    shots
}

/// A thumbnail of an album.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub tab: usize,
    /// It can be picked; a locked one shows its tab's `cgdNN.IMG`.
    pub unlocked: bool,
}

/// Where an album stands. The recollection mode keeps it while a scene
/// plays, and starts over when `sys d2` is given 0; the CG mode always
/// starts over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The row of tabs in front (0 or 1) and the tab in it (0–3).
    pub row: usize,
    pub col: usize,
    /// 1-based.
    pub page: usize,
    /// Rinn's tab is there.
    pub rinn: bool,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            row: 0,
            col: 0,
            page: 1,
            rinn: false,
        }
    }
}

/// What an input did to an album.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The page or tab changed: draw it again.
    Redraw,
    /// A thumbnail was picked: the index of its item.
    Pick(usize),
    /// Back (or Escape).
    Back,
}

/// The CG mode (`0x405390`) and the recollection mode (`0x42a4c0`):
/// eight tabs of thumbnails, twelve a page, locked ones shown as their
/// tab's `cgdNN.IMG`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Album {
    map: Arc<ClickMap>,
    pub place: Place,
    items: Vec<Item>,
    /// The thumbnail under the pointer (1-based), 0 for none.
    pub hover: usize,
    pointer: Option<(i32, i32)>,
}

impl Album {
    /// Opens the recollection mode. `previous` is the value `sys d2` is
    /// given (the scene last picked, + 1): with 0 it starts on the first
    /// tab and looks again at whether Rinn's tab is there.
    pub fn recollection(
        map: Arc<ClickMap>,
        previous: i32,
        kept: Place,
        rinn: bool,
        unlocked: [bool; SCENES.len()],
    ) -> Self {
        let place = if previous == 0 {
            Place {
                rinn,
                ..Place::default()
            }
        } else {
            kept
        };
        let items = (0..SCENES.len())
            .map(|i| Item {
                tab: scene_tab(i).unwrap_or(usize::MAX),
                unlocked: unlocked[i],
            })
            .collect();
        Self {
            map,
            place,
            items,
            hover: 0,
            pointer: None,
        }
    }

    /// Opens the CG mode on the first tab, over the first
    /// [`CG_MODE_PICTURES`] of [`GALLERY`]; `seen` tells which pictures
    /// have been seen.
    pub fn cg_mode(map: Arc<ClickMap>, rinn: bool, seen: impl Fn(usize) -> bool) -> Self {
        let items = (0..CG_MODE_PICTURES.min(GALLERY.len()))
            .map(|i| Item {
                tab: picture_tab(i).unwrap_or(usize::MAX),
                unlocked: seen(i),
            })
            .collect();
        Self {
            map,
            place: Place {
                rinn,
                ..Place::default()
            },
            items,
            hover: 0,
            pointer: None,
        }
    }

    /// The tab shown. Without Rinn's tab its place shows Yuzu's.
    pub fn tab(&self) -> usize {
        let tab = self.place.col + self.place.row * 4;
        if !self.place.rinn && tab == RINN_TAB {
            3
        } else {
            tab
        }
    }

    /// The items of the tab shown, in the table's order.
    fn entries(&self) -> Vec<usize> {
        let tab = self.tab();
        (0..self.items.len())
            .filter(|&i| self.items[i].tab == tab)
            .collect()
    }

    pub fn pages(&self) -> usize {
        self.entries().len().div_ceil(CELLS)
    }

    /// The thumbnails of the page shown: the item and whether it is
    /// unlocked.
    pub fn cells(&self) -> Vec<(usize, bool)> {
        let start = (self.place.page.max(1) - 1) * CELLS;
        self.entries()
            .into_iter()
            .skip(start)
            .take(CELLS)
            .map(|i| (i, self.items[i].unlocked))
            .collect()
    }

    pub fn has_prev(&self) -> bool {
        self.place.page != 1
    }

    pub fn has_next(&self) -> bool {
        self.place.page != self.pages()
    }

    fn count(&self) -> usize {
        self.cells().len()
    }

    /// The thumbnail under the pointer, as the program finds it: only
    /// the page's thumbnails count.
    fn rehover(&mut self) {
        self.hover = match self.pointer {
            Some((x, y)) => {
                let v = usize::from(self.map.at(x, y));
                if (1..=self.count()).contains(&v) {
                    v
                } else {
                    0
                }
            }
            None => 0,
        };
    }

    /// The pointer moved.
    pub fn point(&mut self, x: i32, y: i32) {
        self.pointer = Some((x, y));
        self.rehover();
    }

    /// The keys put the pointer on thumbnail `cell` (1-based).
    fn warp(&mut self, cell: usize) {
        self.pointer = Some(cell_target(cell - 1));
        self.rehover();
    }

    /// A click.
    pub fn click(&mut self, x: i32, y: i32) -> Option<Outcome> {
        self.point(x, y);
        self.pick(self.map.at(x, y))
    }

    /// A click (or Enter) on map value `v`.
    fn pick(&mut self, v: u8) -> Option<Outcome> {
        match v {
            0 => None,
            MAP_BACK => Some(Outcome::Back),
            MAP_PREV => self.turn(-1),
            MAP_NEXT => self.turn(1),
            MAP_TABS..MAP_BACK => {
                let k = usize::from(v - MAP_TABS);
                if !self.place.rinn && k == RINN_TAB {
                    return None;
                }
                // The tab clicked is in the row in front (first four) or
                // in the one behind.
                self.place.row = if self.place.row == 0 {
                    k / 4
                } else {
                    usize::from(k / 4 == 0)
                };
                self.place.col = k % 4;
                self.place.page = 1;
                self.rehover();
                Some(Outcome::Redraw)
            }
            v if usize::from(v) <= CELLS => {
                let &(item, unlocked) = self.cells().get(usize::from(v) - 1)?;
                unlocked.then_some(Outcome::Pick(item))
            }
            _ => None,
        }
    }

    /// The previous or next page, if there is one.
    fn turn(&mut self, delta: i32) -> Option<Outcome> {
        let can = if delta < 0 {
            self.has_prev()
        } else {
            self.has_next()
        };
        if !can {
            return None;
        }
        self.place.page = self.place.page.saturating_add_signed(delta as isize);
        self.rehover();
        Some(Outcome::Redraw)
    }

    /// The tab before or after the one shown (Page Up, Page Down),
    /// round, skipping Rinn's when it is not there.
    fn cycle(&mut self, forward: bool) -> Outcome {
        let p = &mut self.place;
        let last = if p.rinn { 7 } else { 6 };
        let tab = p.col + p.row * 4;
        let tab = if forward {
            if tab >= last { 0 } else { tab + 1 }
        } else if tab == 0 {
            last
        } else {
            tab - 1
        };
        p.row = tab / 4;
        p.col = tab % 4;
        p.page = 1;
        self.rehover();
        Outcome::Redraw
    }

    /// A key.
    pub fn key(&mut self, key: Key) -> Option<Outcome> {
        let sel = self.hover;
        let exists = |this: &Self, cell: usize| (1..=this.count()).contains(&cell);
        match key {
            Key::Cancel => return Some(Outcome::Back),
            Key::Enter => {
                let v = self.pointer.map_or(0, |(x, y)| self.map.at(x, y));
                return if (1..=CELLS as u8).contains(&v) {
                    self.pick(v)
                } else {
                    None
                };
            }
            Key::PageUp => return Some(self.cycle(false)),
            Key::PageDown => return Some(self.cycle(true)),
            // With no thumbnail under the pointer, any arrow puts it on
            // the first one.
            _ if sel < 1 => self.warp(1),
            Key::Up => {
                let mut u = sel;
                loop {
                    u = if u <= 4 { u + 8 } else { u - 4 };
                    if exists(self, u) {
                        break;
                    }
                }
                self.warp(u);
            }
            Key::Down => {
                let mut u = sel;
                loop {
                    u = if u + 4 > CELLS { u - 8 } else { u + 4 };
                    if exists(self, u) {
                        break;
                    }
                }
                self.warp(u);
            }
            // From the first column to the last of the previous page.
            Key::Left if (sel - 1).is_multiple_of(4) => {
                if self.has_prev() {
                    self.place.page -= 1;
                    self.warp(sel + 3);
                    return Some(Outcome::Redraw);
                }
            }
            Key::Left => self.warp(sel - 1),
            // To the next thumbnail on the row, or from the last column
            // to the first of the next page.
            Key::Right => {
                let mut u = sel;
                loop {
                    if (u - 1) % 4 == 3 {
                        if self.has_next() {
                            self.place.page += 1;
                            self.warp(u - 3);
                            return Some(Outcome::Redraw);
                        }
                        break;
                    }
                    if exists(self, u + 1) {
                        self.warp(u + 1);
                        break;
                    }
                    u += 1;
                }
            }
        }
        None
    }
}

/// Rows of the music mode's list (`0x41d9d3` makes them buttons 1–24).
pub const MUSIC_ROWS: usize = 24;
/// Rows shown without flag `0x102` (with it, all 24).
pub const MUSIC_ROWS_FIRST: usize = 23;
/// The flag that adds the last row and turns the background to
/// `musmode00d`.
pub const MUSIC_MORE_FLAG: usize = 0x102;
/// The flag the music mode flips each time it opens; it picks the dial
/// picture, `musmode28a` or `musmode28b`.
pub const MUSIC_DIAL_FLAG: usize = 0x103;
/// Music track (`MM%03d`) of each row, from the first (`0x41d810` locals).
pub const MUSIC_TRACKS: [i32; MUSIC_ROWS] = [
    25, 21, 17, 20, 14, 16, 18, 3, 19, 1, 2, 12, 13, 4, 24, 15, 8, 11, 10, 26, 31, 32, 33, 23,
];
/// The title picture of each row (`.CHAR`, from the table at `0x41e030`).
pub const MUSIC_TITLES: [&str; MUSIC_ROWS] = [
    "musmode01",
    "musmode02",
    "musmode03",
    "musmode04",
    "musmode05",
    "musmode06",
    "musmode07",
    "musmode08",
    "musmode09",
    "musmode10",
    "musmode11",
    "musmode12",
    "musmode13",
    "musmode14",
    "musmode15",
    "musmode16",
    "musmode17",
    "musmode18",
    "musmode19",
    "musmode20",
    "musmode29",
    "musmode30",
    "musmode31",
    "musmode21",
];
/// Where the rows are: `x`, the first `y`, width and height (each row
/// is one height below the last).
const MUSIC_ROW_RECT: (i32, i32, i32, i32) = (37, 91, 372, 20);
/// Milliseconds the screen waits after it opens before it takes input.
pub const MUSIC_OPEN_MS: u64 = 500;
/// Milliseconds a pressed button stays on screen.
pub const MUSIC_PRESS_MS: u64 = 100;
/// Milliseconds per turn of the screen's loop (`0x42c220(2)`).
pub const MUSIC_TURN_MS: u64 = 2;
/// Turns of the loop between two looks at the play lamp.
const MUSIC_LAMP_TURNS: u32 = 220;

/// A command of the music mode: its buttons in `MUSMODE00.MAP` (25–30)
/// or the keys, and the rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Button 25, Escape.
    Exit,
    /// Button 26, Down: the next row, round; the music stops.
    Next,
    /// Button 27, Enter: plays the row picked, or pauses and goes on.
    Play,
    /// Button 28, Space: the music stops.
    Stop,
    /// Button 29, Up: the previous row, round; the music stops.
    Prev,
    /// Button 30, Tab: repeat on or off; the music stops.
    Repeat,
    /// A row (1–24): a click picks it, a click on the one picked plays it.
    Row(usize),
}

impl Order {
    /// The order of a key (a virtual-key code), if any.
    pub fn of_key(code: u8) -> Option<Self> {
        Some(match code {
            0x26 => Self::Prev,
            0x28 => Self::Next,
            0x0D => Self::Play,
            0x1B => Self::Exit,
            0x20 => Self::Stop,
            0x09 => Self::Repeat,
            _ => return None,
        })
    }

    /// The pressed picture a button shows for a moment (`.CHAR`), if any.
    pub fn pressed(self) -> Option<&'static str> {
        Some(match self {
            Self::Exit => "musmode22",
            Self::Next => "musmode23",
            Self::Play => "musmode24",
            Self::Stop => "musmode25",
            Self::Prev => "musmode26",
            Self::Repeat => "musmode27",
            Self::Row(_) => return None,
        })
    }
}

/// What the music should do after an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Keep,
    Stop,
    /// Plays a track, looping when the repeat is on.
    Play {
        track: i32,
        looping: bool,
    },
    /// Pauses (or goes on) as [`MusicMode::paused`] now says.
    Pause,
}

/// The music mode's scope (`0x41de80`): 184 × 72 pixels drawn straight
/// on the window, each turn of the loop. A turn darkens every pixel by
/// half and lights, in each column, the step between two samples of
/// the music taken one turn apart.
#[derive(Clone, PartialEq, Eq)]
pub struct Scope {
    samples: Vec<i32>,
    /// RGBA, top to bottom.
    pub rgba: Vec<u8>,
}

impl fmt::Debug for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Scope({:?})", self.samples.last())
    }
}

impl Scope {
    pub const WIDTH: usize = 184;
    pub const HEIGHT: usize = 72;
    /// Where the window shows it.
    pub const X: i32 = 433;
    pub const Y: i32 = 179;

    fn new() -> Self {
        let mut rgba = vec![0; Self::WIDTH * Self::HEIGHT * 4];
        rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        Self {
            samples: vec![0; Self::WIDTH],
            rgba,
        }
    }

    /// The row lit for a step from sample `a` to `b`: the middle, 2 rows
    /// lower per 1820 up.
    pub fn row(a: i32, b: i32) -> usize {
        let step = (b - a).abs() / 1820 * 2;
        let row = if b >= a { 36 + step } else { 36 - step };
        row.clamp(0, Self::HEIGHT as i32 - 1) as usize
    }

    /// One turn with the music at `sample`.
    pub fn push(&mut self, sample: i32) {
        self.samples.rotate_left(1);
        self.samples[Self::WIDTH - 1] = sample;
        for p in self.rgba.chunks_exact_mut(4) {
            p[0] >>= 1;
            p[1] >>= 1;
            p[2] >>= 1;
        }
        for x in 0..Self::WIDTH - 1 {
            let y = Self::row(self.samples[x], self.samples[x + 1]);
            let at = (y * Self::WIDTH + x) * 4;
            self.rgba[at..at + 3].fill(255);
        }
    }
}

/// The original's music mode (`sys d0`, `0x41d810`): a list of tracks on
/// `musmode00b` (`musmode00d` with flag `0x102`, which adds a row) and a
/// player, with no unlocking. It waits half a second, then loops: keys,
/// clicks, a sample of the music for the scope, and every 220 turns a
/// look at the play lamp. A button shows pressed for 0.1 s, then the
/// screen is drawn again: background, dial, `musmode27a` while repeating,
/// `musmode24a` while playing, and the title of the row picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicMode {
    map: Arc<ClickMap>,
    /// Rows in the list.
    pub rows: usize,
    /// The row picked (1–rows), 0 for none.
    pub picked: usize,
    /// Repeat (on when it opens).
    pub repeat: bool,
    /// Dial `musmode28b` instead of `28a`.
    pub dial_b: bool,
    /// Background `musmode00d` instead of `00b` (flag `0x102`).
    pub more: bool,
    /// The music is paused (`0x404f10`).
    pub paused: bool,
    /// The lamp drawn over the screen since it was last drawn whole:
    /// `musmode24a` or `24b`.
    pub lamp: Option<&'static str>,
    /// While paused, the lamp blinks: the next one is `24b`.
    blink_b: bool,
    /// The scope shows silence until the next look at the lamp (it
    /// was paused at the last one).
    quiet: bool,
    /// The music played at the last input; when it ends, the next look
    /// turns the lamp off.
    played: bool,
    /// Turns since the last input or look.
    turns: u32,
    pub scope: Scope,
    /// Whether the scope was drawn yet.
    pub scope_shown: bool,
}

impl MusicMode {
    pub fn new(map: Arc<ClickMap>, more: bool, dial_b: bool) -> Self {
        Self {
            map,
            rows: if more { MUSIC_ROWS } else { MUSIC_ROWS_FIRST },
            picked: 0,
            repeat: true,
            dial_b,
            more,
            paused: false,
            lamp: None,
            blink_b: false,
            quiet: false,
            played: false,
            turns: 0,
            scope: Scope::new(),
            scope_shown: false,
        }
    }

    /// The order of a click, if any: the rows come before the map's
    /// buttons.
    pub fn click(&self, x: i32, y: i32) -> Option<Order> {
        let (left, top, w, h) = MUSIC_ROW_RECT;
        if (left..left + w).contains(&x) && y >= top {
            let row = ((y - top) / h) as usize + 1;
            if row <= MUSIC_ROWS {
                return Some(Order::Row(row));
            }
        }
        match self.map.at(x, y) {
            25 => Some(Order::Exit),
            26 => Some(Order::Next),
            27 => Some(Order::Play),
            28 => Some(Order::Stop),
            29 => Some(Order::Prev),
            30 => Some(Order::Repeat),
            _ => None,
        }
    }

    /// Carries out an order; `playing` is whether the music plays (not
    /// paused). The screen is then drawn whole (`lamp` cleared).
    pub fn order(&mut self, order: Order, playing: bool) -> Sound {
        let track = |picked: usize| MUSIC_TRACKS.get(picked.wrapping_sub(1)).copied();
        let sound = match order {
            Order::Exit => Sound::Keep,
            Order::Prev => {
                self.picked = if self.picked <= 1 {
                    self.rows
                } else {
                    self.picked - 1
                };
                Sound::Stop
            }
            Order::Next => {
                self.picked = if self.picked == 0 || self.picked == self.rows {
                    1
                } else {
                    self.picked + 1
                };
                Sound::Stop
            }
            Order::Stop => Sound::Stop,
            Order::Repeat => {
                self.repeat = !self.repeat;
                Sound::Stop
            }
            Order::Play if !playing && !self.paused => match track(self.picked) {
                Some(track) => Sound::Play {
                    track,
                    looping: self.repeat,
                },
                None => Sound::Keep,
            },
            Order::Play => {
                self.paused = !self.paused;
                Sound::Pause
            }
            Order::Row(row) if !(1..=self.rows).contains(&row) => Sound::Keep,
            Order::Row(row) if row == self.picked => Sound::Play {
                track: MUSIC_TRACKS[row - 1],
                looping: self.repeat,
            },
            Order::Row(row) => {
                self.picked = row;
                Sound::Stop
            }
        };
        if matches!(sound, Sound::Stop | Sound::Play { .. }) {
            self.paused = false;
        }
        if order != Order::Exit {
            self.lamp = None;
        }
        sound
    }

    /// After any key or click (`0x41da0c`): the turns start again.
    pub fn heard(&mut self, playing: bool) {
        if playing {
            self.played = true;
        }
        self.turns = 0;
    }

    /// One turn of the loop with the music at `sample` (`None` when it
    /// does not play): whether the lamp changed.
    pub fn turn(&mut self, playing: bool, sample: Option<i16>) -> bool {
        let mut changed = false;
        self.turns += 1;
        if self.turns == MUSIC_LAMP_TURNS {
            self.turns = 0;
            if self.paused {
                self.lamp = Some(if self.blink_b {
                    "musmode24b"
                } else {
                    "musmode24a"
                });
                self.blink_b = !self.blink_b;
                self.quiet = true;
                changed = true;
            } else {
                self.quiet = false;
                if self.played && !playing {
                    self.lamp = Some("musmode24b");
                    self.played = false;
                    changed = true;
                }
            }
        }
        let sample = if self.quiet { 0 } else { sample.unwrap_or(0) };
        self.scope.push(i32::from(sample));
        self.scope_shown = true;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map with the menu's four buttons around their key targets.
    fn menu_map() -> Arc<ClickMap> {
        let mut values = vec![255u8; MAP_WIDTH * MAP_HEIGHT];
        for (i, &(cx, cy)) in MENU_TARGETS.iter().enumerate() {
            for y in cy - 20..cy + 20 {
                for x in cx - 20..cx + 20 {
                    values[y as usize * MAP_WIDTH + x as usize] = i as u8 + 1;
                }
            }
        }
        Arc::new(ClickMap::new(800, 600, values).unwrap())
    }

    /// A map with the recollection's thumbnails, tabs and buttons.
    fn recollection_map() -> Arc<ClickMap> {
        let mut values = vec![255u8; MAP_WIDTH * MAP_HEIGHT];
        let mut fill = |x0: i32, y0: i32, w: i32, h: i32, v: u8| {
            for y in y0..y0 + h {
                for x in x0..x0 + w {
                    values[y as usize * MAP_WIDTH + x as usize] = v;
                }
            }
        };
        for cell in 0..CELLS {
            let (x, y) = cell_origin(cell);
            fill(x, y, 160, 120, cell as u8 + 1);
        }
        for k in 0..TABS as i32 {
            fill(10 + k * 60, 60, 50, 20, MAP_TABS + k as u8);
        }
        fill(0, 560, 40, 40, MAP_PREV);
        fill(760, 560, 40, 40, MAP_NEXT);
        fill(760, 0, 40, 40, MAP_BACK);
        Arc::new(ClickMap::new(800, 600, values).unwrap())
    }

    #[test]
    fn menu_keys_and_clicks() {
        let mut menu = Menu::new(menu_map());
        assert_eq!(menu.click(10, 10), None);
        assert_eq!(menu.key(Key::Enter), None);
        // Up from nothing goes to the last button, down wraps to the first.
        assert_eq!(menu.key(Key::Up), None);
        assert_eq!(menu.hover, 4);
        assert_eq!(menu.key(Key::Down), None);
        assert_eq!(menu.hover, 1);
        assert_eq!(menu.key(Key::Down), None);
        assert_eq!(menu.key(Key::Enter), Some(2));
        menu.point(402, 394);
        assert_eq!(menu.key(Key::Up), None);
        assert_eq!(menu.hover, 2);
        assert_eq!(menu.click(575, 163), Some(2));
        assert_eq!(menu.key(Key::Cancel), Some(MENU_BACK));
    }

    #[test]
    fn scenes_sit_in_their_tabs() {
        let count = |tab| {
            (0..SCENES.len())
                .filter(|&i| scene_tab(i) == Some(tab))
                .count()
        };
        assert_eq!(scene_tab(0), Some(6));
        assert_eq!(count(0), 9);
        assert_eq!(count(1), 7);
        assert_eq!(count(3), 3);
        assert_eq!(count(RINN_TAB), 5);
        assert_eq!((0..TABS).map(count).sum::<usize>(), SCENES.len());
    }

    #[test]
    fn cg_mode_lists_the_pictures_by_tab() {
        let count = |tab| {
            (0..CG_MODE_PICTURES)
                .filter(|&i| picture_tab(i) == Some(tab))
                .count()
        };
        // Hiro's 36 (without hiro29 and hiro30) fill three pages.
        assert_eq!(count(0), 36);
        assert_eq!(count(6), 7);
        assert_eq!(count(RINN_TAB), 14);
        assert_eq!((0..TABS).map(count).sum::<usize>(), CG_MODE_PICTURES);
        let mut cg = Album::cg_mode(recollection_map(), false, |i| i == 8);
        assert_eq!((cg.tab(), cg.pages()), (0, 3));
        // hiro01 (locked) is the first; hiro11_11 (seen) the second.
        assert_eq!(cg.cells()[..2], [(7, false), (8, true)]);
        let (x, y) = cell_target(0);
        assert_eq!(cg.click(x, y), None);
        let (x, y) = cell_target(1);
        assert_eq!(cg.click(x, y), Some(Outcome::Pick(8)));
        assert_eq!(cg.key(Key::Cancel), Some(Outcome::Back));
    }

    #[test]
    fn cg_shots_follow_the_variants_seen() {
        let shots = cg_shots(GALLERY[9], |k| k != 1);
        let names: Vec<&str> = shots.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "hiro09_11",
                "hiro09_13",
                "hiro09_21",
                "hiro09_22",
                "hiro09_23"
            ]
        );
        assert!(shots.iter().all(|s| s.fade && s.wait));
        let hiro17 = cg_shots(GALLERY[17], |_| true);
        assert_eq!(
            hiro17,
            [
                Shot {
                    name: "hiro17d".into(),
                    fade: true,
                    wait: false
                },
                Shot {
                    name: "hiro17u".into(),
                    fade: false,
                    wait: true
                },
            ]
        );
    }

    #[test]
    fn recollection_picks_turns_and_keeps_its_place() {
        let mut unlocked = [false; SCENES.len()];
        unlocked[1] = true;
        unlocked[3] = true;
        let map = recollection_map();
        let mut r = Album::recollection(map.clone(), 0, Place::default(), false, unlocked);
        // Hiro's nine scenes on one page; a locked one cannot be picked.
        assert_eq!(r.tab(), 0);
        assert_eq!(r.pages(), 1);
        assert_eq!(r.cells().len(), 9);
        assert!(!r.has_prev() && !r.has_next());
        let (x, y) = cell_target(1);
        assert_eq!(r.click(x, y), None);
        assert_eq!(r.hover, 2);
        let (x, y) = cell_target(2);
        assert_eq!(r.click(x, y), Some(Outcome::Pick(3)));
        // The keys: right along the row, down and round, Enter picks.
        let mut r = Album::recollection(map.clone(), 0, Place::default(), false, unlocked);
        assert_eq!(r.key(Key::Right), None);
        assert_eq!(r.hover, 1);
        assert_eq!(r.key(Key::Enter), Some(Outcome::Pick(1)));
        assert_eq!(r.key(Key::Up), None);
        assert_eq!(r.hover, 9);
        assert_eq!(r.key(Key::Down), None);
        assert_eq!(r.hover, 1);
        assert_eq!(r.key(Key::Left), None);
        assert_eq!(r.hover, 1);
        r.point(cell_target(8).0, cell_target(8).1);
        assert_eq!(r.key(Key::Right), None);
        assert_eq!(r.hover, 9);
        // Without Rinn's tab its button does nothing and Page Down skips it.
        assert_eq!(r.click(10 + 7 * 60, 65), None);
        assert_eq!(r.click(10 + 6 * 60, 65), Some(Outcome::Redraw));
        assert_eq!((r.place.row, r.place.col, r.tab()), (1, 2, 6));
        assert_eq!(r.key(Key::PageDown), Some(Outcome::Redraw));
        assert_eq!(r.tab(), 0);
        assert_eq!(r.key(Key::PageUp), Some(Outcome::Redraw));
        assert_eq!(r.tab(), 6);
        // With row 1 in front, the first four tab buttons are its tabs.
        assert_eq!(r.click(10 + 60, 65), Some(Outcome::Redraw));
        assert_eq!(r.tab(), 5);
        assert_eq!(r.click(10 + 4 * 60, 65), Some(Outcome::Redraw));
        assert_eq!(r.tab(), 0);
        assert_eq!(r.click(770, 10), Some(Outcome::Back));
        // Coming back from a scene keeps the place.
        r.place.col = 1;
        let kept = r.place;
        let again = Album::recollection(map.clone(), 4, kept, true, unlocked);
        assert_eq!(again.place, kept);
        assert!(!again.place.rinn);
        let fresh = Album::recollection(map, 0, kept, true, unlocked);
        assert_eq!(
            fresh.place,
            Place {
                rinn: true,
                ..Place::default()
            }
        );
    }

    /// A map with the music mode's exit and player buttons.
    fn music_map() -> Arc<ClickMap> {
        let mut values = vec![255u8; MAP_WIDTH * MAP_HEIGHT];
        for (i, v) in (25u8..=30).enumerate() {
            let x0 = 450 + i * 40;
            for y in 140..160 {
                values[y * MAP_WIDTH + x0..y * MAP_WIDTH + x0 + 30].fill(v);
            }
        }
        // The map has buttons under the list too; the rows come first.
        values[100 * MAP_WIDTH + 50] = 27;
        Arc::new(ClickMap::new(800, 600, values).unwrap())
    }

    #[test]
    fn the_music_mode_picks_plays_and_pauses() {
        let mut m = MusicMode::new(music_map(), false, false);
        assert_eq!((m.rows, m.picked, m.repeat), (23, 0, true));
        assert_eq!(m.click(50, 100), Some(Order::Row(1)));
        assert_eq!(m.click(408, 91 + 23 * 20 + 19), Some(Order::Row(24)));
        assert_eq!(m.click(460, 150), Some(Order::Exit));
        assert_eq!(m.click(460 + 5 * 40, 150), Some(Order::Repeat));
        assert_eq!(m.click(10, 10), None);
        assert_eq!(Order::of_key(0x09), Some(Order::Repeat));
        assert_eq!(Order::Stop.pressed(), Some("musmode25"));
        // Nothing picked: Enter plays nothing.
        assert_eq!(m.order(Order::Play, false), Sound::Keep);
        // Up from nothing goes to the last row; down from it, the first.
        assert_eq!(m.order(Order::Prev, false), Sound::Stop);
        assert_eq!(m.picked, 23);
        m.order(Order::Next, false);
        assert_eq!(m.picked, 1);
        let first = Sound::Play {
            track: 25,
            looping: true,
        };
        assert_eq!(m.order(Order::Play, false), first);
        // Enter again pauses, then goes on.
        assert_eq!(m.order(Order::Play, true), Sound::Pause);
        assert!(m.paused);
        assert_eq!(m.order(Order::Play, false), Sound::Pause);
        assert!(!m.paused);
        // A row is picked by one click and played by a second.
        assert_eq!(m.order(Order::Row(8), true), Sound::Stop);
        assert_eq!(m.picked, 8);
        assert_eq!(m.order(Order::Row(24), false), Sound::Keep);
        m.order(Order::Repeat, false);
        let eighth = Sound::Play {
            track: 3,
            looping: false,
        };
        assert_eq!(m.order(Order::Row(8), false), eighth);
        // Flag 0x102 adds the 24th row.
        let mut more = MusicMode::new(music_map(), true, true);
        more.order(Order::Prev, false);
        assert_eq!(more.picked, 24);
    }

    #[test]
    fn the_music_modes_lamp_blinks_while_paused_and_goes_off_at_the_end() {
        let mut m = MusicMode::new(music_map(), false, false);
        m.order(Order::Next, false);
        m.order(Order::Play, false);
        m.heard(true);
        m.order(Order::Play, true);
        m.heard(false);
        let look = |m: &mut MusicMode, playing| {
            let changed = (0..MUSIC_LAMP_TURNS)
                .map(|_| m.turn(playing, Some(0)))
                .collect::<Vec<_>>();
            assert!(changed[..changed.len() - 1].iter().all(|&c| !c));
            changed[changed.len() - 1]
        };
        assert!(look(&mut m, false));
        assert_eq!(m.lamp, Some("musmode24a"));
        assert!(look(&mut m, false));
        assert_eq!(m.lamp, Some("musmode24b"));
        // Going on; the track then ends by itself.
        m.order(Order::Play, false);
        m.heard(true);
        assert_eq!(m.lamp, None);
        assert!(!look(&mut m, true));
        assert!(look(&mut m, false));
        assert_eq!(m.lamp, Some("musmode24b"));
        assert!(!look(&mut m, false));
    }

    #[test]
    fn the_scope_lights_the_step_between_samples() {
        assert_eq!(Scope::row(0, 0), 36);
        assert_eq!(Scope::row(0, 1819), 36);
        assert_eq!(Scope::row(0, 1820), 38);
        assert_eq!(Scope::row(1820 * 3, 0), 30);
        assert_eq!(Scope::row(-30000, 30000), 71);
        assert_eq!(Scope::row(30000, -30000), 0);
        let mut scope = Scope::new();
        let lit = |s: &Scope, x: usize, y: usize| s.rgba[(y * Scope::WIDTH + x) * 4];
        scope.push(0);
        assert_eq!(lit(&scope, 0, 36), 255);
        assert_eq!(lit(&scope, Scope::WIDTH - 1, 36), 0);
        scope.push(1820 * 5);
        // The last step went up: ten rows lower; the old light fades.
        assert_eq!(lit(&scope, Scope::WIDTH - 2, 46), 255);
        assert_eq!(lit(&scope, Scope::WIDTH - 2, 36), 127);
        assert_eq!(scope.rgba[3], 255);
    }
}
