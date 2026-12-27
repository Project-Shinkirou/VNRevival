//! The original's extras, which the title's buttons open (`Vm_Frame`
//! state `0x16`, `0x405ce0`): the CG gallery (`ETURAN`), the memories
//! (`KAISOU`) and the music room (`KANSYOU`). VNRevival's own extras
//! list the same pictures, memories and tracks.
//!
//! * The gallery has ten pages of up to sixteen CGs, one per part of the
//!   year (`Gallery_ShowPage`, `0x4058c0`); a CG seen shows its `TH_`
//!   thumbnail and opens full screen. A picture wider than the screen
//!   (`GRP42`) scrolls to its end, waits a second and comes back.
//! * The memories have a page per heroine (`0x405b40`); a memory whose
//!   `Z` flag is set shows its thumbnail and replays. The title comes
//!   back to this page when it ends (title state 1000).
//! * The music room lists the 37 tracks; play, pause, stop, previous and
//!   next drive channel 8, and a track that ends goes on to the next.

use vnr_core::{Canvas, Color};

use crate::assets::Assets;
use crate::extras::{CG_PAGES, MEMORY_PAGES};

/// A hit box: x, y, width, height.
type Rect = (i32, i32, u32, u32);

/// The back button of every screen (`0x458710`).
const BACK: Rect = (636, 16, 152, 32);

/// The page tabs (`0x458720`): ten for the gallery, the first six for the
/// memories.
const TABS: [Rect; 10] = [
    (45, 60, 56, 19),
    (102, 60, 56, 19),
    (159, 60, 56, 19),
    (216, 60, 56, 19),
    (273, 60, 56, 19),
    (330, 60, 56, 19),
    (387, 60, 56, 19),
    (444, 60, 56, 19),
    (501, 60, 56, 19),
    (558, 60, 56, 19),
];

/// Pictures of the gallery's pages (`0x4587c0`).
const GALLERY_PAGES: [&str; 10] = [
    "GD\\SYS\\ETURAN_SHIGYOU",
    "GD\\SYS\\ETURAN_HARU",
    "GD\\SYS\\ETURAN_NATU1",
    "GD\\SYS\\ETURAN_NATU2",
    "GD\\SYS\\ETURAN_NATU3",
    "GD\\SYS\\ETURAN_AKI1",
    "GD\\SYS\\ETURAN_AKI2",
    "GD\\SYS\\ETURAN_FUYU1",
    "GD\\SYS\\ETURAN_FUYU2",
    "GD\\SYS\\ETURAN_FUYU3",
];

/// Pictures of the memories' pages (`0x458860`).
const MEMORY_PAGE_PICTURES: [&str; 6] = [
    "GD\\SYS\\KAISOU_YUUKA",
    "GD\\SYS\\KAISOU_AMANE",
    "GD\\SYS\\KAISOU_AI",
    "GD\\SYS\\KAISOU_ASUNA",
    "GD\\SYS\\KAISOU_FUMINO",
    "GD\\SYS\\KAISOU_ERIKO",
];

/// Slots of a page: four across, four down.
const SLOTS: usize = 16;

/// The hit box of slot `i`, where its thumbnail goes too.
fn slot(i: usize) -> Rect {
    (
        82 + 164 * (i % 4) as i32,
        91 + 123 * (i / 4) as i32,
        144,
        108,
    )
}

/// Where the gallery writes the number of slot `i` (`GD\SYS\SUJI_nn`).
fn number_at(i: usize) -> (i32, i32) {
    (88 + 164 * (i % 4) as i32, 179 + 123 * (i / 4) as i32)
}

/// The music room's tracks: twenty a column (`0x405ce0` state 200).
fn track(i: usize) -> Rect {
    (
        43 + 367 * (i / 20) as i32,
        92 + 24 * (i % 20) as i32,
        300,
        24,
    )
}

/// The music room's buttons (`0x4588c8`): picture, where it shows, hit box.
const CONTROLS: [(&str, (i32, i32), Rect); 5] = [
    ("GD\\SYS\\KANSYOU_PREV_MO", (440, 510), (447, 509, 54, 48)),
    ("GD\\SYS\\KANSYOU_PLAY_MO", (505, 510), (501, 509, 54, 48)),
    ("GD\\SYS\\KANSYOU_WAIT_MO", (546, 510), (555, 509, 54, 48)),
    ("GD\\SYS\\KANSYOU_STOP_MO", (614, 510), (609, 509, 54, 48)),
    ("GD\\SYS\\KANSYOU_NEXT_MO", (655, 510), (663, 509, 54, 48)),
];

const PREV: usize = 0;
const PLAY: usize = 1;
const PAUSE: usize = 2;
const STOP: usize = 3;
const NEXT: usize = 4;

/// Frames previous and next stay lit before the track starts (state
/// `0xFA`).
const FLASH_FRAMES: u64 = 5;

/// What the music room does (`0x52ffec`): its button stays lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Playback {
    Playing,
    Paused,
    Stopped,
}

impl Playback {
    fn button(self) -> usize {
        match self {
            Self::Playing => PLAY,
            Self::Paused => PAUSE,
            Self::Stopped => STOP,
        }
    }
}

/// Which screen is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Gallery,
    Memories,
    Music,
}

/// A CG shown full screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub cg: usize,
    /// How far it scrolls (its width past the screen's).
    span: i32,
    from: u64,
}

/// Milliseconds a frame (60 a second).
fn ms(frames: u64) -> i64 {
    (frames * 1000 / 60) as i64
}

impl View {
    /// How far left the picture is drawn at frame `now`: two pixels every
    /// 10 ms to its end, a second there, then back (states `0x5F`–`0x61`).
    pub fn offset(&self, now: u64) -> i32 {
        let span = i64::from(self.span);
        if span <= 0 {
            return 0;
        }
        let t = ms(now.saturating_sub(self.from));
        let travel = span * 5;
        let x = if t < travel {
            t / 5
        } else if t < travel + 1000 {
            span
        } else {
            (span - (t - travel - 1000) / 5).max(0)
        };
        x.min(span) as i32
    }
}

/// What the game has to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// Back to the title.
    Leave,
    /// Show CG `n` full screen ([`Omake::view`]).
    Show(usize),
    /// Replay memory `n`.
    Replay(usize),
    /// Play track `n` from its start.
    Play(usize),
    /// Hold the track, or let it go on.
    Pause(bool),
    Stop,
}

/// What the player did this frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Input {
    pub pointer: Option<(i32, i32)>,
    pub click: bool,
    pub back: bool,
    pub confirm: bool,
    /// −1 back, 1 on.
    pub dir: i32,
}

fn contains((x, y, w, h): Rect, (px, py): (i32, i32)) -> bool {
    px >= x && py >= y && px < x + w as i32 && py < y + h as i32
}

/// The screens.
#[derive(Debug, Clone)]
pub struct Omake {
    pub screen: Screen,
    pub page: usize,
    pub hover: Option<usize>,
    /// Whether each CG (gallery) or memory is open.
    open: Vec<bool>,
    /// Thumbnails, in the same order.
    thumbnails: Vec<String>,
    pub view: Option<View>,
    tracks: usize,
    /// The track the music room is on (from 0).
    pub track: usize,
    pub playback: Playback,
    /// Previous or next, lit until a frame.
    flash: Option<(usize, u64)>,
}

impl Omake {
    fn new(screen: Screen, open: Vec<bool>, thumbnails: Vec<String>) -> Self {
        Self {
            screen,
            page: 0,
            hover: None,
            open,
            thumbnails,
            view: None,
            tracks: 0,
            track: 0,
            playback: Playback::Stopped,
            flash: None,
        }
    }

    /// The gallery: each CG's name and whether it was seen.
    pub fn gallery(cgs: &[String], seen: impl Fn(usize) -> bool) -> Self {
        let open = (0..cgs.len()).map(seen).collect();
        let thumbnails = cgs.iter().map(|c| format!("TH_{c}")).collect();
        Self::new(Screen::Gallery, open, thumbnails)
    }

    /// The memories, on `page`: each one's thumbnail and whether it is
    /// open.
    pub fn memories(page: usize, memories: Vec<(String, bool)>) -> Self {
        let (thumbnails, open) = memories.into_iter().unzip();
        let mut out = Self::new(Screen::Memories, open, thumbnails);
        out.page = page.min(MEMORY_PAGES.len() - 1);
        out
    }

    /// The music room, stopped on the first of `tracks`.
    pub fn music(tracks: usize) -> Self {
        let mut out = Self::new(Screen::Music, Vec::new(), Vec::new());
        out.tracks = tracks;
        out
    }

    /// First item and count of the page.
    fn range(&self) -> (usize, usize) {
        let (_, first, count) = match self.screen {
            Screen::Gallery => CG_PAGES[self.page.min(CG_PAGES.len() - 1)],
            _ => MEMORY_PAGES[self.page.min(MEMORY_PAGES.len() - 1)],
        };
        (first, count.min(SLOTS))
    }

    fn pages(&self) -> usize {
        match self.screen {
            Screen::Gallery => CG_PAGES.len(),
            Screen::Memories => MEMORY_PAGES.len(),
            Screen::Music => 0,
        }
    }

    /// The buttons: hit box and whether it takes a click. Gallery and
    /// memories: the sixteen slots, back, then the tabs; the music room:
    /// the tracks, its five buttons, then back.
    fn buttons(&self) -> Vec<(Rect, bool)> {
        match self.screen {
            Screen::Music => (0..self.tracks)
                .map(|i| (track(i), true))
                .chain(CONTROLS.iter().map(|c| (c.2, true)))
                .chain(std::iter::once((BACK, true)))
                .collect(),
            _ => {
                let (first, count) = self.range();
                (0..SLOTS)
                    .map(|i| {
                        let on = i < count && self.open.get(first + i).copied().unwrap_or(false);
                        (slot(i), on)
                    })
                    .chain(std::iter::once((BACK, true)))
                    .chain(TABS[..self.pages()].iter().map(|&t| (t, true)))
                    .collect()
            }
        }
    }

    /// Takes the player's input at frame `now`.
    pub fn input(&mut self, input: Input, now: u64) -> Option<Cue> {
        if let Some(view) = self.view {
            // Any click or key closes the picture (states `0x5A`–`0x62`).
            if input.click || input.back || input.confirm {
                self.view = None;
                self.hover = Some(view.cg - self.range().0);
            }
            return None;
        }
        if self.flash.is_some() {
            return None;
        }
        let buttons = self.buttons();
        if let Some(p) = input.pointer {
            self.hover = buttons.iter().position(|b| b.1 && contains(b.0, p));
        }
        if input.dir != 0 {
            let n = buttons.len() as i32;
            let mut at = self
                .hover
                .map_or(if input.dir > 0 { -1 } else { n }, |h| h as i32);
            for _ in 0..n {
                at = (at + input.dir).rem_euclid(n);
                if buttons[at as usize].1 {
                    break;
                }
            }
            self.hover = Some(at as usize);
        }
        if input.back {
            return Some(Cue::Leave);
        }
        let chosen = if input.click {
            input
                .pointer
                .and_then(|p| buttons.iter().position(|b| b.1 && contains(b.0, p)))
        } else if input.confirm {
            self.hover
        } else {
            None
        }?;
        match self.screen {
            Screen::Music => self.music_button(chosen, now),
            _ if chosen < SLOTS => {
                let n = self.range().0 + chosen;
                Some(match self.screen {
                    Screen::Gallery => Cue::Show(n),
                    _ => Cue::Replay(n),
                })
            }
            _ if chosen == SLOTS => Some(Cue::Leave),
            _ => {
                self.page = chosen - SLOTS - 1;
                None
            }
        }
    }

    fn music_button(&mut self, chosen: usize, now: u64) -> Option<Cue> {
        let Some(button) = chosen.checked_sub(self.tracks) else {
            // A track: it plays from its start.
            self.track = chosen;
            self.playback = Playback::Playing;
            return Some(Cue::Play(chosen));
        };
        match button {
            PREV | NEXT => {
                let to = if button == PREV {
                    self.track.checked_sub(1)?
                } else if self.track + 1 < self.tracks {
                    self.track + 1
                } else {
                    return None;
                };
                self.track = to;
                self.flash = Some((button, now + FLASH_FRAMES));
                Some(Cue::Stop)
            }
            PLAY => {
                let was = self.playback;
                self.playback = Playback::Playing;
                Some(if was == Playback::Paused {
                    Cue::Pause(false)
                } else {
                    Cue::Play(self.track)
                })
            }
            PAUSE => match self.playback {
                Playback::Stopped => None,
                Playback::Paused => {
                    self.playback = Playback::Playing;
                    Some(Cue::Pause(false))
                }
                Playback::Playing => {
                    self.playback = Playback::Paused;
                    Some(Cue::Pause(true))
                }
            },
            STOP => {
                if self.playback == Playback::Stopped {
                    return None;
                }
                self.playback = Playback::Stopped;
                Some(Cue::Stop)
            }
            _ => Some(Cue::Leave),
        }
    }

    /// The music room's frame: after previous or next, the track starts
    /// if it was playing; a track that ended (`busy` false) goes on to the
    /// next, and the last one back to the first, stopped.
    pub fn tick(&mut self, now: u64, busy: bool) -> Option<Cue> {
        if self.screen != Screen::Music {
            return None;
        }
        if let Some((_, until)) = self.flash {
            if now < until {
                return None;
            }
            self.flash = None;
            return match self.playback {
                Playback::Playing => Some(Cue::Play(self.track)),
                Playback::Paused => {
                    self.playback = Playback::Stopped;
                    None
                }
                Playback::Stopped => None,
            };
        }
        if self.playback != Playback::Playing || busy {
            return None;
        }
        if self.track + 1 < self.tracks {
            self.track += 1;
            Some(Cue::Play(self.track))
        } else {
            self.track = 0;
            self.playback = Playback::Stopped;
            None
        }
    }

    /// Shows CG `cg`, `width` pixels wide, from frame `now`.
    pub fn view(&mut self, cg: usize, width: u32, now: u64) {
        self.view = Some(View {
            cg,
            span: width as i32 - crate::scene::WIDTH as i32,
            from: now,
        });
    }

    /// Draws the screen; `cgs` names the gallery's pictures.
    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets, cgs: &[String], now: u64) {
        let mut put = |canvas: &mut Canvas, name: &str, (x, y): (i32, i32)| {
            if let Some(sprite) = assets.picture(name) {
                canvas.draw(&sprite, x, y, 255);
            }
        };
        canvas.clear(Color::BLACK);
        if let Some(view) = &self.view {
            if let Some(name) = cgs.get(view.cg) {
                put(canvas, name, (-view.offset(now), 0));
            }
            return;
        }
        let hover = self
            .hover
            .and_then(|h| self.buttons().get(h).map(|b| (h, b.0)));
        match self.screen {
            Screen::Music => {
                put(canvas, "GD\\SYS\\KANSYOU_BASE", (0, 0));
                let lit = self.flash.map_or(self.playback.button(), |f| f.0);
                for (i, (picture, at, _)) in CONTROLS.iter().enumerate() {
                    let over = hover.is_some_and(|(h, _)| h == self.tracks + i);
                    if over || i == lit {
                        put(canvas, picture, *at);
                    }
                }
                if let Some((h, (x, y, _, _))) = hover {
                    if h < self.tracks {
                        put(
                            canvas,
                            &format!("GD\\SYS\\KANSYOU_TRACK{:02}_MO", h + 1),
                            (x, y),
                        );
                    } else if h == self.tracks + CONTROLS.len() {
                        put(canvas, "GD\\SYS\\KAISOU_MODORU", (BACK.0, BACK.1));
                    }
                }
                let (x, y, _, _) = track(self.track);
                put(canvas, "GD\\SYS\\KANSYOU_SELECT", (x, y));
            }
            screen => {
                let gallery = screen == Screen::Gallery;
                let page = if gallery {
                    GALLERY_PAGES[self.page]
                } else {
                    MEMORY_PAGE_PICTURES[self.page]
                };
                put(canvas, page, (0, 0));
                let (first, count) = self.range();
                for i in 0..count {
                    if self.open.get(first + i).copied().unwrap_or(false) {
                        let (x, y, _, _) = slot(i);
                        put(canvas, &self.thumbnails[first + i], (x, y));
                    }
                }
                if hover.is_some_and(|(h, _)| h == SLOTS) {
                    let back = if gallery {
                        "GD\\SYS\\ETURAN_MODORU"
                    } else {
                        "GD\\SYS\\KAISOU_MODORU"
                    };
                    put(canvas, back, (BACK.0, BACK.1));
                }
                if gallery {
                    for i in 0..count {
                        put(canvas, &format!("GD\\SYS\\SUJI_{:02}", i + 1), number_at(i));
                    }
                }
            }
        }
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

    #[test]
    fn the_gallery_opens_the_cgs_seen() {
        let cgs: Vec<String> = (0..127).map(|i| format!("CG{i}")).collect();
        let mut omake = Omake::gallery(&cgs, |i| i == 1 || i == 20);
        // The first page: CG 0 was not seen, CG 1 was.
        assert_eq!(omake.input(click((100, 100)), 0), None);
        assert_eq!(
            omake.input(click((82 + 164 + 10, 100)), 0),
            Some(Cue::Show(1))
        );
        omake.view(1, 800, 0);
        assert_eq!(omake.input(click((10, 10)), 1), None);
        assert_eq!(omake.view, None);
        // The third tab: 夏 1 starts at CG 18, so CG 20 is its third slot.
        assert_eq!(omake.input(click((170, 65)), 2), None);
        assert_eq!(omake.page, 2);
        assert_eq!(
            omake.input(click((82 + 328 + 10, 100)), 2),
            Some(Cue::Show(20))
        );
        assert_eq!(omake.input(click((700, 30)), 3), Some(Cue::Leave));
    }

    #[test]
    fn a_wide_picture_scrolls_and_comes_back() {
        let view = View {
            cg: 0,
            span: 936,
            from: 0,
        };
        assert_eq!(view.offset(0), 0);
        assert_eq!(view.offset(60), 200);
        assert_eq!(view.offset(60 * 5), 936);
        assert_eq!(view.offset(371), 836);
        assert_eq!(view.offset(60 * 20), 0);
    }

    #[test]
    fn the_memories_replay_the_open_ones() {
        let memories = (0..27).map(|i| (format!("TH_{i}"), i == 8)).collect();
        let mut omake = Omake::memories(0, memories);
        assert_eq!(omake.input(click((100, 100)), 0), None);
        // 雨音's page starts at memory 7.
        omake.input(click((110, 65)), 0);
        assert_eq!(omake.page, 1);
        assert_eq!(
            omake.input(click((82 + 164 + 10, 100)), 0),
            Some(Cue::Replay(8))
        );
        // The tabs past the sixth are not there.
        assert_eq!(omake.input(click((400, 65)), 0), None);
        assert_eq!(omake.page, 1);
    }

    #[test]
    fn the_music_room_plays_pauses_and_goes_on() {
        let mut omake = Omake::music(37);
        assert_eq!(omake.input(click((450, 520)), 0), None); // previous of the first
        assert_eq!(omake.input(click((520, 520)), 0), Some(Cue::Play(0)));
        assert_eq!(omake.input(click((570, 520)), 0), Some(Cue::Pause(true)));
        assert_eq!(omake.input(click((520, 520)), 0), Some(Cue::Pause(false)));
        // Next: stopped, lit five frames, then the next track plays.
        assert_eq!(omake.input(click((680, 520)), 10), Some(Cue::Stop));
        assert_eq!(omake.tick(12, false), None);
        assert_eq!(omake.tick(15, false), Some(Cue::Play(1)));
        // The track ends: the next one.
        assert_eq!(omake.tick(16, true), None);
        assert_eq!(omake.tick(17, false), Some(Cue::Play(2)));
        // A track of the second column.
        assert_eq!(
            omake.input(click((420, 92 + 24 * 3)), 20),
            Some(Cue::Play(23))
        );
        assert_eq!(omake.input(click((620, 520)), 21), Some(Cue::Stop));
        assert_eq!(omake.tick(22, false), None);
        assert_eq!(omake.input(click((700, 30)), 23), Some(Cue::Leave));
    }
}
