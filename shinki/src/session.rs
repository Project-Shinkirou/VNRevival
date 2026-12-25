// SPDX-License-Identifier: MIT OR Apache-2.0

use crate::engine::*;
use shinki_emu_abi as abi;
use shinki_emu_sdk::native::{NativeFailure as Failure, ServiceContext, lease_cpu};
use shinki_emu_sdk::{host_audio::HostAudioSink, runtime::AudioSink};
#[cfg(not(any(target_arch = "wasm32", feature = "cooperative")))]
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use std::{
    ptr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
};

pub(super) const INITIAL_CONTEXT: u64 = 1;
pub(super) const OUTPUT_EPOCH: u64 = 1; // The raster size is fixed for each session.
#[cfg(not(any(target_arch = "wasm32", feature = "cooperative")))]
const QUEUE_CAPACITY: usize = 32;

pub(super) enum Command {
    Events(Vec<vnr_core::InputEvent>),
    SetPaused(bool),
    #[cfg(not(any(target_arch = "wasm32", feature = "cooperative")))]
    Wake,
}

struct Published {
    generation: u64,
    timestamp_ns: u64,
    pixels: Arc<Vec<u8>>,
}

struct Shared {
    audio: Arc<HostAudioSink>,
    services: ServiceContext,
    surface: abi::SurfaceInfo,
    published: Mutex<Option<Published>>,
    leases: Arc<AtomicUsize>,
    state: AtomicU32,
}

impl Shared {
    fn new(audio: Arc<HostAudioSink>, services: ServiceContext, surface: abi::SurfaceInfo) -> Self {
        Self {
            audio,
            services,
            surface,
            published: Mutex::new(None),
            leases: Arc::new(AtomicUsize::new(0)),
            state: AtomicU32::new(abi::SESSION_RUNNING),
        }
    }

    fn frame(&self, previous: abi::FrameIdentity) -> Result<abi::FrameSurface, Failure> {
        if self.state.load(Ordering::Acquire) == abi::SESSION_FAILED {
            return Err(worker_failure());
        }
        if self.services.cancelled.load(Ordering::Acquire) {
            return Err(cancelled());
        }
        let mut output = abi::FrameSurface {
            state: abi::FRAME_PENDING,
            reserved: 0,
            identity: abi::FrameIdentity {
                session_epoch: self.services.session,
                output_epoch: OUTPUT_EPOCH,
                generation: 0,
            },
            timestamp_ns: 0,
            info: self.surface,
            cpu: abi::CpuLease {
                pixels: abi::Bytes::EMPTY,
                owner: ptr::null_mut(),
                release: None,
            },
        };
        if let Some(published) = self.published.lock().unwrap().as_ref() {
            output.identity.generation = published.generation;
            output.timestamp_ns = published.timestamp_ns;
            if output.identity == previous {
                output.state = abi::FRAME_UNCHANGED;
            } else {
                output.cpu = lease_cpu(&published.pixels, &self.leases, |pixels| pixels.as_slice())
                    .ok_or_else(|| {
                        Failure::new(abi::CAPACITY, "VNR_LEASES", "return a CPU frame lease")
                    })?;
                output.state = abi::FRAME_READY;
            }
        }
        Ok(output)
    }
}

pub(super) struct Session {
    shared: Arc<Shared>,
    #[cfg(any(target_arch = "wasm32", feature = "cooperative"))]
    local: std::cell::RefCell<Local>,
    #[cfg(not(any(target_arch = "wasm32", feature = "cooperative")))]
    commands: SyncSender<Command>,
    #[cfg(not(any(target_arch = "wasm32", feature = "cooperative")))]
    worker: JoinHandle<bool>,
}

impl Session {
    pub(super) fn services(session: u64, cancellation: abi::CancellationService) -> ServiceContext {
        ServiceContext {
            session,
            epoch: AtomicU64::new(INITIAL_CONTEXT),
            cancelled: AtomicBool::new(false),
            waiting: AtomicBool::new(false),
            text: None,
            window: None,
            host_cancel: Some(cancellation),
        }
    }

    #[cfg(not(any(target_arch = "wasm32", feature = "cooperative")))]
    pub(super) fn start(
        services: ServiceContext,
        game: Game,
        surface: abi::SurfaceInfo,
        audio: HostAudioSink,
    ) -> Result<Self, Failure> {
        let shared = Arc::new(Shared::new(Arc::new(audio), services, surface));
        let (commands, receiver) = sync_channel(QUEUE_CAPACITY);
        let (tx, rx) = sync_channel(1);
        let worker_shared = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .name("vnr".into())
            .spawn(move || {
                let completed =
                    catch_unwind(AssertUnwindSafe(|| run(&worker_shared, receiver, game, tx)))
                        .unwrap_or(false);
                worker_shared.services.invalidate();
                worker_shared.state.store(
                    if completed {
                        abi::SESSION_FINISHED
                    } else {
                        abi::SESSION_FAILED
                    },
                    Ordering::Release,
                );
                completed
            })
            .map_err(|_| {
                Failure::new(
                    abi::CORE_ERROR,
                    "VNR_WORKER_START",
                    "could not start the VNRevival worker",
                )
            })?;
        if !matches!(rx.recv(), Ok(true)) {
            let _ = worker.join();
            return Err(Failure::new(
                abi::CORE_ERROR,
                "VNR_OPEN",
                "backend or font initialization failed",
            ));
        }
        Ok(Self {
            shared,
            commands,
            worker,
        })
    }

    pub(super) fn check_cancelled(&self) -> Result<(), Failure> {
        check_cancelled(&self.shared.services)
    }

    #[cfg(not(any(target_arch = "wasm32", feature = "cooperative")))]
    pub(super) fn enqueue(&self, command: Command) -> Result<(), Failure> {
        self.check_cancelled()?;
        self.commands
            .try_send(command)
            .map_err(|error| match error {
                TrySendError::Full(_) => Failure::new(
                    abi::CAPACITY,
                    "VNR_QUEUE_FULL",
                    "VNRevival input queue is full",
                ),
                TrySendError::Disconnected(_) => worker_failure(),
            })
    }

    pub(super) fn state(&self) -> abi::SessionState {
        let shared = &self.shared;
        let mut state = shared.state.load(Ordering::Acquire);
        let error = if state == abi::SESSION_FAILED {
            worker_failure().diagnostic()
        } else {
            if shared.services.cancelled.load(Ordering::Acquire) {
                state = abi::SESSION_FINISHED;
            }
            abi::Error::default()
        };
        abi::SessionState {
            state,
            flags: 0,
            context_epoch: shared.services.epoch.load(Ordering::Acquire),
            output_epoch: OUTPUT_EPOCH,
            error,
        }
    }

    pub(super) fn frame(&self, previous: abi::FrameIdentity) -> Result<abi::FrameSurface, Failure> {
        self.shared.frame(previous)
    }

    pub(super) fn cancel(&self) {
        self.shared.services.cancel();
        let _ = self.shared.audio.cancel();
        // A full queue already wakes the worker; a disconnected queue needs no wakeup.
        #[cfg(not(any(target_arch = "wasm32", feature = "cooperative")))]
        let _ = self.commands.try_send(Command::Wake);
    }

    #[cfg(not(any(target_arch = "wasm32", feature = "cooperative")))]
    pub(super) fn stop(self) -> Result<(), Failure> {
        self.cancel();
        match self.worker.join() {
            Ok(true) => Ok(()),
            Ok(false) | Err(_) => Err(worker_failure()),
        }
    }
}

#[cfg(not(any(target_arch = "wasm32", feature = "cooperative")))]
fn run(shared: &Shared, commands: Receiver<Command>, game: Game, tx: SyncSender<bool>) -> bool {
    let Ok(mut player) = Player::open(game) else {
        return false;
    };
    if tx.send(true).is_err() {
        return false;
    }
    drop(tx);
    let start = Instant::now();
    let mut due = start;
    let mut paused = false;
    let mut events = Vec::new();
    while !shared.services.is_cancelled() {
        let now = Instant::now();
        if !paused && now >= due {
            let Some((pixels, pcm)) = player.tick(&events) else {
                break;
            };
            events.clear();
            *shared.published.lock().unwrap() = Some(Published {
                generation: player.number,
                timestamp_ns: start.elapsed().as_nanos() as u64,
                pixels: Arc::new(pixels),
            });
            match shared.audio.write(pcm) {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => return shared.services.is_cancelled(),
            }
            due = (due + Duration::from_nanos(1_000_000_000 / 60)).max(Instant::now());
            continue;
        }
        let wait = if paused {
            Duration::from_millis(40)
        } else {
            due.saturating_duration_since(now)
        };
        match commands.recv_timeout(wait) {
            Ok(Command::Events(batch)) if events.len() + batch.len() <= 4096 => {
                events.extend(batch)
            }
            Ok(Command::SetPaused(value)) => {
                paused = value;
                due = Instant::now();
                shared.state.store(
                    if paused {
                        abi::SESSION_PAUSED
                    } else {
                        abi::SESSION_RUNNING
                    },
                    Ordering::Release,
                );
            }
            Err(RecvTimeoutError::Disconnected) => break,
            _ => {}
        }
    }
    true
}
pub(super) fn check_cancelled(services: &ServiceContext) -> Result<(), Failure> {
    if services.is_cancelled() {
        return Err(cancelled());
    }
    Ok(())
}

fn cancelled() -> Failure {
    Failure::new(
        abi::CANCELLED,
        "VNR_CANCELLED",
        "VNRevival session cancelled",
    )
}

fn worker_failure() -> Failure {
    Failure::new(abi::PANICKED, "VNR_WORKER", "VNRevival worker failed")
}

#[cfg(any(target_arch = "wasm32", feature = "cooperative"))]
struct Local {
    player: Player,
    events: Vec<vnr_core::InputEvent>,
    due: Option<u64>,
    last: Option<u64>,
}

#[cfg(any(target_arch = "wasm32", feature = "cooperative"))]
impl Session {
    pub(super) fn start(
        services: ServiceContext,
        game: Game,
        surface: abi::SurfaceInfo,
        audio: HostAudioSink,
    ) -> Result<Self, Failure> {
        let player = Player::open(game).map_err(|_| {
            Failure::new(
                abi::CORE_ERROR,
                "VNR_OPEN",
                "backend or font initialization failed",
            )
        })?;
        Ok(Self {
            shared: Arc::new(Shared::new(Arc::new(audio), services, surface)),
            local: std::cell::RefCell::new(Local {
                player,
                events: vec![],
                due: None,
                last: None,
            }),
        })
    }
    pub(super) fn enqueue(&self, command: Command) -> Result<(), Failure> {
        self.check_cancelled()?;
        let mut local = self.local.borrow_mut();
        match command {
            Command::Events(events) => {
                if local.events.len() + events.len() > 4096 {
                    return Err(super::invalid(abi::CAPACITY));
                }
                local.events.extend(events)
            }
            Command::SetPaused(value) => {
                local.due = None;
                self.shared.state.store(
                    if value {
                        abi::SESSION_PAUSED
                    } else {
                        abi::SESSION_RUNNING
                    },
                    Ordering::Release,
                );
            }
        }
        Ok(())
    }
    pub(super) fn stop(self) -> Result<(), Failure> {
        self.cancel();
        Ok(())
    }
    fn step(&self, now: u64) -> Result<abi::FrameIdentity, Failure> {
        self.check_cancelled()?;
        let mut local = self.local.borrow_mut();
        let Local {
            player,
            events,
            due,
            last,
        } = &mut *local;
        if last.is_some_and(|v| v > now) {
            return Err(super::invalid(abi::INVALID_ARGUMENT));
        }
        *last = Some(now);
        if self.shared.state.load(Ordering::Acquire) == abi::SESSION_RUNNING
            && due.is_none_or(|v| v <= now)
        {
            // Bound lead using actual worklet consumption. Do not advance
            // the VM or consume queued input while the sink is behind.
            let progress = self
                .shared
                .audio
                .progress()
                .map_err(|_| super::invalid(abi::CORE_ERROR))?;
            if progress
                .accepted_frames
                .saturating_sub(progress.played_frames)
                >= 4800
            {
                *due = Some(now.saturating_add(1_000_000));
            } else if let Some((pixels, pcm)) = player.tick(events) {
                events.clear();
                self.shared
                    .audio
                    .write(pcm)
                    .map_err(|_| super::invalid(abi::CORE_ERROR))?
                    .ok_or_else(cancelled)?;
                *due = Some(due.unwrap_or(now).saturating_add(16_666_667).max(now));
                *self.shared.published.lock().unwrap() = Some(Published {
                    generation: player.number,
                    timestamp_ns: now,
                    pixels: Arc::new(pixels),
                });
            } else {
                self.shared
                    .state
                    .store(abi::SESSION_FINISHED, Ordering::Release);
            }
        }
        Ok(abi::FrameIdentity {
            session_epoch: self.shared.services.session,
            output_epoch: OUTPUT_EPOCH,
            generation: player.number,
        })
    }
}
#[cfg(any(target_arch = "wasm32", feature = "cooperative"))]
unsafe extern "C" fn advance(
    handle: abi::Session,
    now: u64,
    out: *mut abi::FrameIdentity,
    error: *mut abi::Error,
) -> abi::Status {
    super::boundary(error, || {
        if out.is_null() || !out.is_aligned() {
            return Err(super::invalid(abi::INVALID_ARGUMENT));
        }
        let id = unsafe { super::session_ref(handle) }?.step(now)?;
        unsafe { out.write(id) };
        Ok(())
    })
}
#[cfg(any(target_arch = "wasm32", feature = "cooperative"))]
pub(super) static PUMP: abi::CooperativePumpV1 = abi::CooperativePumpV1 {
    header: abi::CooperativePumpV1::HEADER,
    advance: Some(advance),
};
