//! The original's extras screens, which `extra.obj` opens: the extras
//! menu (`sys d4`, `0x41e9f0`) and the recollection mode (`sys d2`,
//! `0x42a4c0`). Both find what is under the pointer in an 8-bit click
//! map (`.MAP`, `0x42b8f0`) and take the arrow keys, Enter and Escape
//! (which a right click sends on these screens, `0x4194fa`).
//!
//! This module keeps their state and follows their input; the game
//! draws them (see [`crate::game`]).

use std::fmt;
use std::sync::Arc;

use crate::system::{SCENE_INFO, SCENES};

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

/// Thumbnails on a page of the recollection mode, 4 × 3.
pub const CELLS: usize = 12;
/// Tabs, one per group of scenes.
pub const TABS: usize = 8;
/// The tab of each scene group (`0x457d80`, by the group number of
/// [`SCENE_INFO`]): Hiro, Mika, Saku, Yuzu, Tohk, Nana, the opening,
/// Rinn.
const GROUP_TAB: [usize; 10] = [usize::MAX, 6, 6, 0, 1, 2, 3, 4, 5, 7];
/// The tab of Rinn's scenes, shown once system flag [`RINN_FLAG`] is set.
pub const RINN_TAB: usize = 7;
/// System flag that adds Rinn's tab (`0x42a4c0` reads `0x10e`).
pub const RINN_FLAG: usize = 0x10E;

/// Map values of the recollection screen (`cgmode00.MAP`).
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

/// The tab of scene `index` of [`SCENES`].
pub fn scene_tab(index: usize) -> Option<usize> {
    let group = usize::from(SCENE_INFO.get(index)?.0);
    GROUP_TAB.get(group).copied().filter(|&t| t < TABS)
}

/// Where the recollection mode stands; the program keeps it while a
/// scene plays, and starts over when `sys d2` is given 0.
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

/// What an input did to the recollection mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The page or tab changed: draw it again.
    Redraw,
    /// The screen closes with this answer: a scene's number + 1, or 0
    /// for back.
    Close(i32),
}

/// The recollection mode (`0x42a4c0`): eight tabs of scenes, twelve
/// thumbnails a page, locked ones shown as their tab's `cgdNN.IMG`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recollection {
    map: Arc<ClickMap>,
    pub place: Place,
    unlocked: [bool; SCENES.len()],
    /// The thumbnail under the pointer (1-based), 0 for none.
    pub hover: usize,
    pointer: Option<(i32, i32)>,
}

impl Recollection {
    /// Opens the screen. `previous` is the value `sys d2` is given (the
    /// scene last picked, + 1): with 0 it starts on the first tab and
    /// looks again at whether Rinn's tab is there.
    pub fn open(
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
        Self {
            map,
            place,
            unlocked,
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

    /// The scenes of the tab shown, in the table's order.
    fn scenes(&self) -> Vec<usize> {
        let tab = self.tab();
        (0..SCENES.len())
            .filter(|&i| scene_tab(i) == Some(tab))
            .collect()
    }

    pub fn pages(&self) -> usize {
        self.scenes().len().div_ceil(CELLS)
    }

    /// The thumbnails of the page shown: the scene and whether it is
    /// unlocked.
    pub fn cells(&self) -> Vec<(usize, bool)> {
        let start = (self.place.page.max(1) - 1) * CELLS;
        self.scenes()
            .into_iter()
            .skip(start)
            .take(CELLS)
            .map(|i| (i, self.unlocked[i]))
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
            MAP_BACK => Some(Outcome::Close(0)),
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
                let &(scene, unlocked) = self.cells().get(usize::from(v) - 1)?;
                unlocked.then_some(Outcome::Close(scene as i32 + 1))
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
            Key::Cancel => return Some(Outcome::Close(0)),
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
    fn recollection_picks_turns_and_keeps_its_place() {
        let mut unlocked = [false; SCENES.len()];
        unlocked[1] = true;
        unlocked[3] = true;
        let map = recollection_map();
        let mut r = Recollection::open(map.clone(), 0, Place::default(), false, unlocked);
        // Hiro's nine scenes on one page; a locked one cannot be picked.
        assert_eq!(r.tab(), 0);
        assert_eq!(r.pages(), 1);
        assert_eq!(r.cells().len(), 9);
        assert!(!r.has_prev() && !r.has_next());
        let (x, y) = cell_target(1);
        assert_eq!(r.click(x, y), None);
        assert_eq!(r.hover, 2);
        let (x, y) = cell_target(2);
        assert_eq!(r.click(x, y), Some(Outcome::Close(4)));
        // The keys: right along the row, down and round, Enter picks.
        let mut r = Recollection::open(map.clone(), 0, Place::default(), false, unlocked);
        assert_eq!(r.key(Key::Right), None);
        assert_eq!(r.hover, 1);
        assert_eq!(r.key(Key::Enter), Some(Outcome::Close(2)));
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
        assert_eq!(r.click(770, 10), Some(Outcome::Close(0)));
        // Coming back from a scene keeps the place.
        r.place.col = 1;
        let kept = r.place;
        let again = Recollection::open(map.clone(), 4, kept, true, unlocked);
        assert_eq!(again.place, kept);
        assert!(!again.place.rinn);
        let fresh = Recollection::open(map, 0, kept, true, unlocked);
        assert_eq!(
            fresh.place,
            Place {
                rinn: true,
                ..Place::default()
            }
        );
    }
}
