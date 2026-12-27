//! The original's CG gallery (`cg_mode`, `FB`, `0x4023a0`, updated by
//! `0x4010f0` states 0–1000 and `0x5dc`–`0x5e6`): four pages of 5 × 4
//! thumbnails from `CGMODE01`–`04.P256` with the `PACKCGMD.PRGB`
//! buttons below them. `CGMODE.OBJ` opens it, shows the CG picked and
//! comes back to it.

use std::sync::Arc;

use vnr_core::{Canvas, Sprite};

use crate::screens::{Dir, MenuInput};

pub const PACK: &str = "PACKCGMD";
pub const PAGES: usize = 4;
pub const SLOTS: usize = 20;
/// The slideshow ends after this many CGs (`0x50`).
pub const SHOW_END: i32 = 80;
/// The slideshow shows a CG this long, in ms (`0x5dd`: past 4000).
pub const SHOW_MS: u64 = 4000;

/// The thumbnails of a page: colour and grey per `.P256` record.
pub type Thumbs = Vec<(Arc<Sprite>, Arc<Sprite>)>;

/// The buttons, by selection (`0x401f30`); 22 is the page number.
pub const PREV: usize = 20;
pub const SHOW: usize = 21;
pub const BACK: usize = 23;
pub const NEXT: usize = 24;

/// The `.P256` record shown for a locked CG ("now printing").
const LOCKED_RECORD: usize = 80;
/// Each CG unlocks with any of this many flags from its first.
const FLAGS_PER_CG: usize = 10;

/// Per page and slot, the heroine (−1: empty slot) and the first flag
/// (`0x421090`).
const TABLE: [(i16, u16); PAGES * SLOTS] = [
    (2, 1530),
    (2, 1540),
    (2, 1550),
    (2, 1560),
    (2, 1570),
    (2, 1580),
    (2, 2010),
    (2, 2020),
    (2, 2030),
    (2, 1100),
    (2, 1110),
    (2, 1120),
    (2, 1130),
    (2, 1140),
    (2, 1150),
    (2, 1900),
    (2, 1910),
    (3, 1160),
    (3, 1170),
    (3, 1610),
    (3, 1190),
    (3, 1200),
    (3, 1210),
    (3, 1220),
    (3, 1230),
    (3, 1240),
    (3, 1680),
    (3, 1920),
    (4, 1400),
    (4, 1410),
    (4, 1420),
    (4, 1430),
    (4, 1440),
    (4, 1450),
    (4, 1460),
    (4, 1710),
    (4, 1950),
    (5, 1250),
    (5, 1260),
    (5, 1270),
    (5, 1280),
    (5, 1290),
    (5, 1300),
    (5, 1310),
    (5, 1320),
    (5, 1330),
    (5, 1600),
    (5, 1700),
    (5, 1690),
    (5, 1930),
    (6, 1340),
    (6, 1350),
    (6, 1360),
    (6, 1370),
    (6, 1380),
    (6, 1390),
    (6, 1670),
    (6, 1940),
    (7, 1470),
    (7, 1480),
    (7, 1490),
    (7, 1500),
    (7, 1510),
    (7, 1960),
    (8, 1620),
    (8, 1630),
    (8, 1640),
    (8, 1660),
    (8, 1890),
    (9, 1880),
    (9, 1720),
    (9, 1970),
    (9, 1980),
    (-1, 0),
    (-1, 0),
    (-1, 0),
    (-1, 0),
    (-1, 0),
    (-1, 0),
    (-1, 0),
];

/// A thumbnail as `0x402210` marks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Empty,
    Locked,
    /// Unlocked; whether the heroine's hair option is on.
    Open(bool),
}

/// What confirming the selection does (`0x4010f0` state 800).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// Close with this in `w1`: a CG (page × 20 + slot), 0 for the
    /// slideshow, −1 to go back.
    Close(i32),
    /// Another page is shown, with a fade.
    Page,
}

/// The gallery's state, kept from one `cg_mode` to the next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gallery {
    pub page: usize,
    pub selected: usize,
    /// The CG the slideshow is at, while it runs.
    pub slideshow: Option<i32>,
    pub cells: [Cell; SLOTS],
    /// `Config32`: the ＰｏｎＰｏｎモード pictures.
    pub ponpon: bool,
}

fn within(x: i32, y: i32, (left, top, right, bottom): (i32, i32, i32, i32)) -> bool {
    x >= left && y >= top && x <= right && y <= bottom
}

/// The item under the pointer (`0x401f30`).
pub fn hit((x, y): (i32, i32)) -> Option<usize> {
    if within(x, y, (24, 26, 773, 473)) {
        return Some(((x - 24) / 150 + (y - 26) / 112 * 5) as usize);
    }
    [
        (PREV, (32, 487, 154, 587)),
        (SHOW, (186, 487, 270, 587)),
        (BACK, (513, 486, 629, 587)),
        (NEXT, (653, 486, 777, 587)),
    ]
    .into_iter()
    .find(|&(_, rect)| within(x, y, rect))
    .map(|(item, _)| item)
}

/// The selection an arrow key moves to (`0x4010f0` state 100): a 5 × 5
/// grid whose last row is the buttons, wrapping; column 2 of the
/// buttons is the page number, which up and down skip.
pub fn step(at: usize, dir: Dir) -> usize {
    match dir {
        Dir::Up => match at {
            2 => 17,
            0..5 => at + 20,
            _ => at - 5,
        },
        Dir::Down => match at {
            17 => 2,
            0..20 => at + 5,
            _ => at - 20,
        },
        Dir::Left => match at {
            0 | 5 | 10 | 15 | 20 => at + 4,
            BACK => SHOW,
            _ => at - 1,
        },
        Dir::Right => match at {
            4 | 9 | 14 | 19 | 24 => at - 4,
            SHOW => BACK,
            _ => at + 1,
        },
    }
}

/// The selection a wheel notch moves to: up the one before, down the
/// one after, over all 25 and past the page number.
pub fn wheel(at: usize, up: bool) -> usize {
    if up {
        match at {
            BACK => SHOW,
            0 => NEXT,
            _ => at - 1,
        }
    } else {
        match at {
            SHOW => BACK,
            NEXT => 0,
            _ => at + 1,
        }
    }
}

impl Gallery {
    /// `cg_mode 0`: page 0, the item under the pointer selected.
    pub fn new(pointer: Option<(i32, i32)>) -> Self {
        Self {
            page: 0,
            selected: pointer.and_then(hit).unwrap_or(0),
            slideshow: None,
            cells: [Cell::Empty; SLOTS],
            ponpon: false,
        }
    }

    /// Marks the page's thumbnails (`0x402210`): `flag` tests a flag,
    /// `config` reads a `ConfigNN` setting.
    pub fn refresh(&mut self, flag: impl Fn(usize) -> bool, config: impl Fn(usize) -> bool) {
        self.ponpon = config(32);
        for (slot, cell) in self.cells.iter_mut().enumerate() {
            let (heroine, first) = TABLE[self.page * SLOTS + slot];
            *cell = if heroine < 0 {
                Cell::Empty
            } else if (0..FLAGS_PER_CG).any(|k| flag(usize::from(first) + k)) {
                Cell::Open(config(46 + heroine as usize))
            } else {
                Cell::Locked
            };
        }
    }

    /// The `.P256` record of a slot (`0x402050`).
    pub fn record(&self, slot: usize) -> usize {
        match self.cells[slot] {
            Cell::Empty => slot * 4,
            Cell::Locked => LOCKED_RECORD,
            Cell::Open(hair) => slot * 4 + usize::from(hair) + 2 * usize::from(self.ponpon),
        }
    }

    /// The thumbnails file of the page.
    pub fn thumbnails(&self) -> String {
        format!("CGMODE{:02}", self.page + 1)
    }

    /// Draws the page: the page number, the thumbnails (in colour when
    /// selected, grey otherwise) and the buttons (`0x4023a0`).
    pub fn draw(&self, canvas: &mut Canvas, frames: &[Arc<Sprite>], thumbs: &Thumbs) {
        let mut put = |frame: usize, x: i32, y: i32| {
            if let Some(sprite) = frames.get(frame) {
                canvas.draw(sprite, x, y, 255);
            }
        };
        put(8 + self.page, 316, 487);
        let on = |item: usize| usize::from(self.selected == item);
        put(on(PREV), 32, 487);
        put(2 + on(SHOW), 186, 487);
        put(4 + on(BACK), 513, 486);
        put(6 + on(NEXT), 653, 486);
        for slot in 0..SLOTS {
            let Some((colour, grey)) = thumbs.get(self.record(slot)) else {
                continue;
            };
            let sprite = if self.selected == slot { colour } else { grey };
            let x = 24 + 150 * (slot % 5) as i32;
            let y = 26 + 112 * (slot / 5) as i32;
            canvas.draw(sprite, x, y, 255);
        }
    }

    /// Handles a frame of input; returns whether the selection changed
    /// and what was picked.
    pub fn input(&mut self, input: &MenuInput) -> (bool, Option<Pick>) {
        let before = self.selected;
        if let Some(item) = input.pointer.and_then(hit) {
            self.selected = item;
        }
        if let Some(dir) = input.dir {
            self.selected = step(self.selected, dir);
        }
        for _ in 0..input.wheel.unsigned_abs() {
            self.selected = wheel(self.selected, input.wheel > 0);
        }
        let moved = self.selected != before;
        // A click picks only what is under it; confirm the selection.
        let confirm = match input.click {
            Some(p) => hit(p) == Some(self.selected),
            None => input.confirm,
        };
        (moved, confirm.then(|| self.confirm()).flatten())
    }

    /// Confirms the selection (state 800).
    fn confirm(&mut self) -> Option<Pick> {
        match self.selected {
            slot @ 0..SLOTS => matches!(self.cells[slot], Cell::Open(_))
                .then(|| Pick::Close((self.page * SLOTS + slot) as i32)),
            PREV => {
                self.page = (self.page + PAGES - 1) % PAGES;
                Some(Pick::Page)
            }
            NEXT => {
                self.page = (self.page + 1) % PAGES;
                Some(Pick::Page)
            }
            SHOW => {
                self.slideshow = Some(0);
                Some(Pick::Close(0))
            }
            BACK => Some(Pick::Close(-1)),
            _ => None,
        }
    }

    /// `cg_mode 128` in the slideshow: the next CG, or `None` once it
    /// has gone past the last (it ends, and the gallery shows again).
    pub fn next_in_show(&mut self) -> Option<i32> {
        let next = self.slideshow? + 1;
        if next < SHOW_END {
            self.slideshow = Some(next);
            Some(next)
        } else {
            self.slideshow = None;
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_the_programs() {
        // 73 CGs, as `CGMODE.OBJ` handles `w1` 0–72.
        assert_eq!(TABLE.iter().filter(|e| e.0 >= 0).count(), 73);
        assert_eq!(TABLE[0], (2, 1530));
        assert_eq!(TABLE[72], (9, 1980));
    }

    #[test]
    fn pointer_and_keys_move_as_in_the_program() {
        assert_eq!(hit((24, 26)), Some(0));
        assert_eq!(hit((773, 473)), Some(19));
        assert_eq!(hit((174, 138)), Some(6));
        assert_eq!(hit((200, 500)), Some(SHOW));
        assert_eq!(hit((300, 500)), None);
        assert_eq!(step(2, Dir::Up), 17);
        assert_eq!(step(17, Dir::Down), 2);
        assert_eq!(step(0, Dir::Up), PREV);
        assert_eq!(step(PREV, Dir::Down), 0);
        assert_eq!(step(BACK, Dir::Left), SHOW);
        assert_eq!(step(SHOW, Dir::Right), BACK);
        assert_eq!(step(NEXT, Dir::Right), PREV);
        assert_eq!(wheel(0, true), NEXT);
        assert_eq!(wheel(SHOW, false), BACK);
    }

    #[test]
    fn locked_cgs_cannot_be_picked() {
        let mut gallery = Gallery::new(None);
        gallery.refresh(|f| f == 1545, |c| c == 32);
        assert_eq!(gallery.cells[0], Cell::Locked);
        assert_eq!(gallery.cells[1], Cell::Open(false));
        assert_eq!(gallery.record(0), LOCKED_RECORD);
        assert_eq!(gallery.record(1), 4 + 2);
        let confirm = MenuInput {
            confirm: true,
            ..Default::default()
        };
        assert_eq!(gallery.input(&confirm), (false, None));
        let right = MenuInput {
            dir: Some(Dir::Right),
            ..Default::default()
        };
        assert_eq!(gallery.input(&right), (true, None));
        assert_eq!(gallery.input(&confirm), (false, Some(Pick::Close(1))));
        // The last page's empty slots.
        gallery.page = 3;
        gallery.refresh(|_| true, |_| false);
        assert_eq!(gallery.cells[13], Cell::Empty);
        assert_eq!(gallery.record(13), 13 * 4);
    }

    #[test]
    fn the_slideshow_runs_to_the_last_cg() {
        let mut gallery = Gallery::new(Some((200, 500)));
        let confirm = MenuInput {
            confirm: true,
            ..Default::default()
        };
        assert_eq!(gallery.input(&confirm), (false, Some(Pick::Close(0))));
        for n in 1..SHOW_END {
            assert_eq!(gallery.next_in_show(), Some(n));
        }
        assert_eq!(gallery.next_in_show(), None);
        assert_eq!(gallery.slideshow, None);
    }
}
