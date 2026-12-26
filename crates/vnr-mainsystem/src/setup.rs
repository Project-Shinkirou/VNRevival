//! The original's option screen (state 0x118, `FUN_10015130`), which
//! おぷしょん on the title and the window's OPTION button open. It goes
//! back to where it was opened from (`+0x48`), through a second's fade
//! each way (states 1 and 0x14).
//!
//! The screen is `op_back.BGD` with the pieces of `OPTMENU.TEXB` over it
//! (`0x10043808`, one row of `(w, h, source x, source y, x, y)` each, in
//! pairs: the plain piece, then the lit one). The rows of the screen
//! (`0x10043ec8`) are 音量, its BGM, 効果音 and 声, 文字表示速度,
//! 画面切替速度, 自動送りの待ち時間, 画面サイズ, 詳細設定画面へ and EXIT;
//! the one under the mouse lights its caption (`0x10043f68`), and 音量 with
//! any of the volumes. Each row's value stays lit (`FUN_10014c20`).
//!
//! The mouse picks a row and a click on one of its values sets it; the
//! keys move between the rows (up and down) and change the value (left
//! and right), as state 10 does. 詳細設定画面へ opened the setup program's
//! dialog; here it opens VNRevival's settings.
//!
//! The volumes, the text speed, the auto mode's wait and the screen size
//! are VNRevival's settings, shown and set in the original's steps (see
//! [`notch`] and [`cell`]); the speed of the transitions is `CGWIPESPD`,
//! as in the original.

use std::sync::Arc;

use vnr_core::settings::MAX_LEVEL;
use vnr_core::{Canvas, Color, Settings, Sprite};

use crate::assets::Assets;
use crate::message::cut;
use crate::omake::{Dir, Input};

/// A row of the table: width, height, source x, source y, x, y.
type Piece = (u32, u32, u32, u32, i32, i32);

/// The pieces (`0x10043808`): the captions of 音量 and the four rows under
/// it (pairs 0–4), the BGM, 効果音 and 声 plates (5–7), the three choices
/// of each speed (8–16), ウインドウサイズ and フルスクリーン (17, 18),
/// 詳細設定画面へ (19), EXIT (20), then the five steps of each volume
/// (21–35).
const PIECES: [Piece; 72] = [
    (280, 40, 0, 0, 82, 128),
    (280, 40, 0, 40, 82, 128),
    (280, 40, 0, 80, 82, 290),
    (280, 40, 0, 120, 82, 290),
    (280, 40, 0, 160, 82, 344),
    (280, 40, 0, 200, 82, 344),
    (280, 40, 0, 240, 82, 398),
    (280, 40, 0, 280, 82, 398),
    (280, 40, 0, 320, 82, 452),
    (280, 40, 0, 360, 82, 452),
    (88, 36, 0, 400, 414, 131),
    (88, 36, 0, 436, 414, 131),
    (88, 36, 0, 472, 414, 183),
    (88, 36, 0, 508, 414, 183),
    (88, 36, 0, 544, 414, 235),
    (88, 36, 0, 580, 414, 235),
    (100, 40, 280, 0, 410, 290),
    (100, 40, 280, 40, 410, 290),
    (104, 40, 280, 80, 512, 290),
    (104, 40, 280, 120, 512, 290),
    (100, 40, 280, 160, 618, 290),
    (100, 40, 280, 200, 618, 290),
    (100, 40, 280, 0, 410, 344),
    (100, 40, 280, 40, 410, 344),
    (104, 40, 280, 80, 512, 344),
    (104, 40, 280, 120, 512, 344),
    (100, 40, 280, 160, 618, 344),
    (100, 40, 280, 200, 618, 344),
    (100, 40, 280, 0, 410, 398),
    (100, 40, 280, 40, 410, 398),
    (104, 40, 280, 80, 512, 398),
    (104, 40, 280, 120, 512, 398),
    (100, 40, 280, 160, 618, 398),
    (100, 40, 280, 200, 618, 398),
    (155, 40, 280, 240, 410, 452),
    (155, 40, 280, 280, 410, 452),
    (155, 40, 280, 320, 563, 452),
    (155, 40, 280, 360, 563, 452),
    (180, 64, 280, 400, 310, 536),
    (180, 64, 280, 464, 310, 536),
    (100, 80, 280, 528, 700, 520),
    (100, 80, 280, 608, 700, 520),
    (30, 36, 540, 0, 517, 131),
    (30, 36, 540, 36, 517, 131),
    (30, 36, 540, 72, 558, 131),
    (30, 36, 540, 108, 558, 131),
    (30, 36, 540, 144, 599, 131),
    (30, 36, 540, 180, 599, 131),
    (30, 36, 540, 216, 640, 131),
    (30, 36, 540, 252, 640, 131),
    (30, 36, 540, 288, 681, 131),
    (30, 36, 540, 324, 681, 131),
    (30, 36, 540, 0, 517, 183),
    (30, 36, 540, 36, 517, 183),
    (30, 36, 540, 72, 558, 183),
    (30, 36, 540, 108, 558, 183),
    (30, 36, 540, 144, 599, 183),
    (30, 36, 540, 180, 599, 183),
    (30, 36, 540, 216, 640, 183),
    (30, 36, 540, 252, 640, 183),
    (30, 36, 540, 288, 681, 183),
    (30, 36, 540, 324, 681, 183),
    (30, 36, 540, 0, 517, 235),
    (30, 36, 540, 36, 517, 235),
    (30, 36, 540, 72, 558, 235),
    (30, 36, 540, 108, 558, 235),
    (30, 36, 540, 144, 599, 235),
    (30, 36, 540, 180, 599, 235),
    (30, 36, 540, 216, 640, 235),
    (30, 36, 540, 252, 640, 235),
    (30, 36, 540, 288, 681, 235),
    (30, 36, 540, 324, 681, 235),
];

/// A row's place: x, y, width, height (`0x10043ec8`).
type Rect = (i32, i32, i32, i32);

const ROWS: [Rect; 10] = [
    (82, 128, 629, 143),
    (414, 131, 297, 36),
    (414, 183, 297, 36),
    (414, 235, 297, 36),
    (82, 290, 636, 40),
    (82, 344, 636, 40),
    (82, 398, 636, 40),
    (82, 452, 636, 40),
    (310, 536, 180, 64),
    (700, 520, 100, 80),
];

/// The pair each row lights (`0x10043f68`).
const ROW_PAIR: [usize; 10] = [0, 5, 6, 7, 1, 2, 3, 4, 19, 20];

pub const SOUND: usize = 0;
pub const BGM: usize = 1;
pub const SE: usize = 2;
pub const VOICE: usize = 3;
pub const SPEED: usize = 4;
pub const WIPE: usize = 5;
pub const AUTO: usize = 6;
pub const WINDOW: usize = 7;
pub const DETAIL: usize = 8;
pub const EXIT: usize = 9;

/// The first pair of each row's values (rows 1 to 7).
const VALUES: [usize; 8] = [0, 21, 26, 31, 8, 11, 14, 17];

/// How many values each row has.
fn choices(row: usize) -> usize {
    match row {
        BGM..=VOICE => 5,
        SPEED..=AUTO => 3,
        WINDOW => 2,
        _ => 0,
    }
}

/// `CGWIPESPD` of each choice of 画面切替速度: おそい, ふつう, はやい.
const WIPE_MS: [i32; 3] = [1000, 500, 0];
/// What a key adds to or takes from `CGWIPESPD`.
const WIPE_STEP: i32 = 500;

/// The level of VNRevival's text speed and auto speed each choice sets:
/// おそい, ふつう, はやい. はやい is the original's 0 ms: instant text, and
/// no wait in auto mode.
const SPEED_LEVELS: [u8; 3] = [1, 5, MAX_LEVEL];

/// The step a volume level shows (the original's 0–100 divided by 20, its
/// 100 on the last step).
pub fn notch(level: u8) -> usize {
    (usize::from(level.min(MAX_LEVEL)) * 10 / 20).min(4)
}

/// The choice a speed level shows: おそい, ふつう or はやい.
pub fn cell(level: u8) -> usize {
    match level {
        0..=2 => 0,
        3..=7 => 1,
        _ => 2,
    }
}

/// The choice `CGWIPESPD` shows (the original divides it by 500).
fn wipe_cell(ms: i32) -> usize {
    match ms / WIPE_STEP {
        i32::MIN..=0 => 2,
        1 => 1,
        _ => 0,
    }
}

/// A volume level moved a key's 25 (of the original's 100) up or down.
fn step_volume(level: u8, up: bool) -> u8 {
    let v = i32::from(level.min(MAX_LEVEL)) * 10 + if up { 25 } else { -25 };
    ((v.clamp(0, 100) + 5) / 10) as u8
}

fn inside((x, y, w, h): Rect, (px, py): (i32, i32)) -> bool {
    x < px && px < x + w && y < py && py < y + h
}

fn piece_rect(i: usize) -> Rect {
    let (w, h, _, _, x, y) = PIECES[i];
    (x, y, w as i32, h as i32)
}

/// What the game has to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// VNRevival's settings changed.
    Changed,
    /// `CGWIPESPD` changed to this.
    Wipe(i32),
    /// 詳細設定画面へ.
    Detail,
    Leave,
}

/// The screen.
#[derive(Debug, Clone, Default)]
pub struct Setup {
    /// The row under the mouse or moved to by the keys.
    pub hover: Option<usize>,
}

impl Setup {
    /// The row under `p`: the last that holds it (音量's holds the
    /// volumes').
    fn at(p: (i32, i32)) -> Option<usize> {
        (0..ROWS.len()).rev().find(|&r| inside(ROWS[r], p))
    }

    /// Takes the player's input; `player` and `wipe` are the values shown,
    /// changed in place.
    pub fn input(&mut self, input: Input, player: &mut Settings, wipe: i32) -> Option<Cue> {
        if input.back {
            return Some(Cue::Leave);
        }
        if let Some(p) = input.pointer {
            self.hover = Self::at(p);
        } else if let Some(dir) = input.dir {
            return self.key(dir, player, wipe);
        }
        let row = self.hover?;
        if input.confirm {
            return match row {
                DETAIL => Some(Cue::Detail),
                EXIT => Some(Cue::Leave),
                _ => None,
            };
        }
        if !input.click {
            return None;
        }
        let p = input.pointer?;
        match row {
            BGM..=WINDOW => {
                let c =
                    (0..choices(row)).find(|&c| inside(piece_rect(2 * (VALUES[row] + c)), p))?;
                Self::set(row, c, player)
            }
            DETAIL => inside(ROWS[DETAIL], p).then_some(Cue::Detail),
            EXIT => Some(Cue::Leave),
            _ => None,
        }
    }

    /// Sets choice `c` of `row`. A volume's step `k` is the original's
    /// `k × 20`: its MAX is 80.
    fn set(row: usize, c: usize, player: &mut Settings) -> Option<Cue> {
        let level = 2 * c as u8;
        match row {
            BGM => player.music = level,
            SE => player.sound = level,
            VOICE => player.voice = level,
            SPEED => player.text_speed = SPEED_LEVELS[c],
            AUTO => player.auto_speed = SPEED_LEVELS[c],
            WINDOW => player.fullscreen = c == 1,
            WIPE => return Some(Cue::Wipe(WIPE_MS[c])),
            _ => return None,
        }
        Some(Cue::Changed)
    }

    /// The keys: up and down go round the rows (the last two count as
    /// one), left and right change the row's value or go between the last
    /// two.
    fn key(&mut self, dir: Dir, player: &mut Settings, wipe: i32) -> Option<Cue> {
        let row = self.hover.map_or(-1, |r| r as i32);
        match dir {
            Dir::Up => {
                self.hover = Some(match row {
                    8 | 9 => 7,
                    1 => 8,
                    r if r - 1 < 1 => 9,
                    r => (r - 1) as usize,
                });
                None
            }
            Dir::Down => {
                self.hover = Some(match row {
                    8 | 9 => 1,
                    r => (r + 1) as usize,
                });
                None
            }
            Dir::Left | Dir::Right => {
                let right = dir == Dir::Right;
                let row = self.hover?;
                match row {
                    BGM..=VOICE => {
                        let level = match row {
                            BGM => &mut player.music,
                            SE => &mut player.sound,
                            _ => &mut player.voice,
                        };
                        *level = step_volume(*level, right);
                        Some(Cue::Changed)
                    }
                    SPEED | AUTO => {
                        let level = if row == SPEED {
                            &mut player.text_speed
                        } else {
                            &mut player.auto_speed
                        };
                        let c = cell(*level);
                        let c = if right {
                            (c + 1).min(2)
                        } else {
                            c.saturating_sub(1)
                        };
                        *level = SPEED_LEVELS[c];
                        Some(Cue::Changed)
                    }
                    WIPE => {
                        let ms = if right {
                            (wipe - WIPE_STEP).max(0)
                        } else {
                            (wipe + WIPE_STEP).min(WIPE_MS[0])
                        };
                        Some(Cue::Wipe(ms))
                    }
                    WINDOW => {
                        player.fullscreen = right;
                        Some(Cue::Changed)
                    }
                    DETAIL | EXIT => {
                        self.hover = Some(if row == DETAIL { EXIT } else { DETAIL });
                        None
                    }
                    _ => None,
                }
            }
        }
    }

    /// The pairs lit: the row's caption, and each row's value.
    fn lit(&self, player: &Settings, wipe: i32) -> [bool; PIECES.len() / 2] {
        let mut lit = [false; PIECES.len() / 2];
        if let Some(r) = self.hover {
            lit[ROW_PAIR[r]] = true;
            if (BGM..=VOICE).contains(&r) {
                lit[ROW_PAIR[SOUND]] = true;
            }
        }
        let shown = [
            (BGM, notch(player.music)),
            (SE, notch(player.sound)),
            (VOICE, notch(player.voice)),
            (SPEED, cell(player.text_speed)),
            (WIPE, wipe_cell(wipe)),
            (AUTO, cell(player.auto_speed)),
            (WINDOW, usize::from(player.fullscreen)),
        ];
        for (row, c) in shown {
            lit[VALUES[row] + c] = true;
        }
        lit
    }

    pub fn draw(&self, canvas: &mut Canvas, art: &Art, player: &Settings, wipe: i32) {
        canvas.clear(Color::BLACK);
        if let Some(bg) = &art.background {
            canvas.draw(bg, 0, 0, 255);
        }
        for (pair, on) in self.lit(player, wipe).into_iter().enumerate() {
            let i = 2 * pair + usize::from(on);
            if let Some(s) = art.pieces.get(i) {
                canvas.draw(s, PIECES[i].4, PIECES[i].5, 255);
            }
        }
    }
}

/// The screen's pictures.
pub struct Art {
    background: Option<Arc<Sprite>>,
    pieces: Vec<Sprite>,
}

impl Art {
    pub fn load(assets: &mut Assets) -> Self {
        let background = assets.picture("BGDATA/op_back.BGD").map(|p| p.sprite);
        let pieces = assets
            .picture("SYSDAT/OPTMENU.TEXB")
            .map(|p| {
                (PIECES.iter())
                    .map(|&(w, h, sx, sy, _, _)| cut(&p.sprite, sx, sy, w, h))
                    .collect()
            })
            .unwrap_or_default();
        Self { background, pieces }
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

    /// The middle of piece `i`.
    fn on(i: usize) -> (i32, i32) {
        let (x, y, w, h) = piece_rect(i);
        (x + w / 2, y + h / 2)
    }

    #[test]
    fn a_click_sets_the_value_of_its_row() {
        let mut s = Setup::default();
        let mut p = Settings::default();
        // BGM's fifth step: the original's 80.
        assert_eq!(s.input(click(on(50)), &mut p, 500), Some(Cue::Changed));
        assert_eq!((s.hover, p.music, notch(p.music)), (Some(BGM), 8, 4));
        assert_eq!(s.input(click(on(52)), &mut p, 500), Some(Cue::Changed));
        assert_eq!(p.sound, 0);
        assert_eq!(s.input(click(on(16)), &mut p, 500), Some(Cue::Changed));
        assert_eq!(cell(p.text_speed), 0, "おそい");
        assert_eq!(s.input(click(on(32)), &mut p, 500), Some(Cue::Changed));
        assert_eq!(p.auto_speed, MAX_LEVEL, "はやい");
        assert_eq!(s.input(click(on(22)), &mut p, 500), Some(Cue::Wipe(1000)));
        assert_eq!(s.input(click(on(36)), &mut p, 500), Some(Cue::Changed));
        assert!(p.fullscreen);
        // A caption is no value.
        assert_eq!(s.input(click(on(4)), &mut p, 500), None);
        assert_eq!(s.hover, Some(WIPE));
        assert_eq!(s.input(click(on(38)), &mut p, 500), Some(Cue::Detail));
        assert_eq!(s.input(click(on(40)), &mut p, 500), Some(Cue::Leave));
    }

    #[test]
    fn the_keys_go_round_the_rows_and_change_values() {
        let mut s = Setup::default();
        let mut p = Settings::default();
        s.input(key(Dir::Down), &mut p, 500);
        assert_eq!(s.hover, Some(SOUND), "as the original, from nothing");
        s.input(key(Dir::Down), &mut p, 500);
        assert_eq!(s.hover, Some(BGM));
        s.input(key(Dir::Up), &mut p, 500);
        assert_eq!(s.hover, Some(DETAIL));
        s.input(key(Dir::Right), &mut p, 500);
        assert_eq!(s.hover, Some(EXIT));
        s.input(key(Dir::Down), &mut p, 500);
        assert_eq!(s.hover, Some(BGM));
        p.music = 8;
        assert_eq!(s.input(key(Dir::Right), &mut p, 500), Some(Cue::Changed));
        assert_eq!(p.music, MAX_LEVEL);
        s.input(key(Dir::Left), &mut p, 500);
        s.input(key(Dir::Left), &mut p, 500);
        assert_eq!(p.music, 6);
        s.hover = Some(WIPE);
        assert_eq!(s.input(key(Dir::Left), &mut p, 500), Some(Cue::Wipe(1000)));
        assert_eq!(s.input(key(Dir::Right), &mut p, 0), Some(Cue::Wipe(0)));
        s.hover = Some(SPEED);
        p.text_speed = 5;
        s.input(key(Dir::Right), &mut p, 500);
        assert_eq!(p.text_speed, MAX_LEVEL);
        s.input(key(Dir::Right), &mut p, 500);
        assert_eq!(p.text_speed, MAX_LEVEL);
        s.hover = Some(WINDOW);
        s.input(key(Dir::Right), &mut p, 500);
        assert!(p.fullscreen);
        s.input(key(Dir::Up), &mut p, 500);
        s.hover = Some(EXIT);
        let enter = Input {
            confirm: true,
            ..Input::default()
        };
        assert_eq!(s.input(enter, &mut p, 500), Some(Cue::Leave));
    }

    #[test]
    fn each_row_lights_its_value() {
        let p = Settings::default();
        let s = Setup { hover: Some(SE) };
        let lit = s.lit(&p, 500);
        let on: Vec<usize> = (0..lit.len()).filter(|&i| lit[i]).collect();
        // 音量 and 効果音; ふつう ×2 (text, auto) and the wipe's ふつう,
        // ウインドウサイズ, the volumes.
        assert_eq!(on, vec![0, 6, 9, 12, 15, 17, 25, 30, 35]);
        assert_eq!(wipe_cell(900), 1);
        assert_eq!(wipe_cell(0), 2);
        assert_eq!(wipe_cell(1000), 0);
    }
}
