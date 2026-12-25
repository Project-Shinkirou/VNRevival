// SPDX-License-Identifier: MIT OR Apache-2.0

#![deny(unsafe_op_in_unsafe_fn)]

mod engine;
mod session;
use engine::*;
use session::{Command, Session};
use shinki_emu_abi as abi;
use shinki_emu_sdk::native::NativeFailure as Failure;
use std::{
    cell::RefCell,
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    ptr,
};
const PATH_LIMIT: usize = 32_768;
const INPUT_LIMIT: usize = 256;

const fn api<const I: usize>() -> abi::CoreApi {
    abi::CoreApi {
        header: abi::Header::of::<abi::CoreApi>(),
        layout: abi::CORE_LAYOUT,
        describe: Some(describe::<I>),
        open: Some(open::<I>),
        input: Some(input),
        state: Some(state),
        cancel: Some(cancel),
        close: Some(close),
        extension: Some(extension::<I>),
    }
}
static API: abi::CoreApi = api::<ROUTER>();
static APIS: [abi::CoreApi; ROUTER] = [api::<0>(), api::<1>(), api::<2>(), api::<3>(), api::<4>()];
struct Entries([abi::ImplementationV1; ROUTER]);
struct Directory(abi::MultiCoreV1);
// SAFETY: Every span and pointer refers to immutable module-lifetime data.
unsafe impl Sync for Entries {}
unsafe impl Sync for Directory {}
const fn entry(i: usize) -> abi::ImplementationV1 {
    abi::ImplementationV1 {
        plugin_id: PLUGINS[i],
        family_id: abi::Bytes::from_static(FAMILIES[i].as_bytes()),
        api: &APIS[i],
    }
}
static ENTRIES: Entries = Entries([entry(0), entry(1), entry(2), entry(3), entry(4)]);
static DIRECTORY: Directory = Directory(abi::MultiCoreV1 {
    header: abi::MultiCoreV1::HEADER,
    package_id: PACKAGE,
    entries: ENTRIES.0.as_ptr(),
    count: ROUTER,
    select_game: Some(select_game),
});
unsafe extern "C" fn select_game(
    path: abi::Bytes,
    out: *mut *const abi::CoreApi,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        if out.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        unsafe { out.write(ptr::null()) };
        let game = detect(
            Path::new(unsafe { path.text(PATH_LIMIT) }.map_err(invalid)?),
            ROUTER,
        )?;
        unsafe { out.write(&APIS[game.index]) };
        Ok(())
    })
}

/// Query entry for a statically linked host.
///
/// # Safety
/// A non-null `output` must be writable for one table pointer.
pub unsafe extern "C" fn vnr_query(version: u32, output: *mut *const abi::CoreApi) -> abi::Status {
    if output.is_null() {
        return abi::INVALID_ARGUMENT;
    }
    unsafe { output.write(ptr::null()) };
    if version != abi::ABI_VERSION {
        return abi::UNSUPPORTED;
    }
    unsafe { output.write(&API) };
    abi::OK
}

/// Query entry for a dynamically loaded core package.
///
/// # Safety
/// A non-null `output` must be writable for one table pointer.

#[unsafe(no_mangle)]
pub unsafe extern "C" fn shinki_emu_query(
    version: u32,
    output: *mut *const abi::CoreApi,
) -> abi::Status {
    unsafe { vnr_query(version, output) }
}

fn invalid(status: abi::Status) -> Failure {
    Failure::new(status, "VNR_REQUEST", "invalid Vnr ABI request")
}

fn boundary(error: *mut abi::Error, run: impl FnOnce() -> Result<(), Failure>) -> abi::Status {
    let result = catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| {
        Err(Failure::new(
            abi::PANICKED,
            "VNR_PANICKED",
            "Vnr callback panicked",
        ))
    });
    let (status, diagnostic) = match result {
        Ok(()) => (abi::OK, abi::Error::default()),
        Err(cause) if cause.status == abi::NO_MATCH => (abi::NO_MATCH, abi::Error::default()),
        Err(cause) => (cause.status, cause.diagnostic()),
    };
    if !error.is_null() {
        unsafe { error.write(diagnostic) };
    }
    status
}

unsafe extern "C" fn initialize(
    diagnostics: *const abi::Diagnostics,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        let sink = unsafe { diagnostics.as_ref() }.ok_or_else(|| invalid(abi::INVALID_ARGUMENT))?;
        if !sink.header.accepts::<abi::Diagnostics>() || sink.emit.is_none() || sink.flush.is_none()
        {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        // Vnr emits no logs; errors are returned directly to the caller.
        Ok(())
    })
}

unsafe extern "C" fn describe<const I: usize>(
    output: *mut abi::Descriptor,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        if output.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        unsafe {
            output.write(abi::Descriptor {
                header: abi::Header::of::<abi::Descriptor>(),
                family_id: if I == ROUTER {
                    abi::Bytes::from_static(b"vnrevival")
                } else {
                    ENTRIES.0[I].family_id
                },
                plugin_id: if I == ROUTER { PACKAGE } else { PLUGINS[I] },
                version: abi::Bytes::from_static(
                    option_env!("VNREVIVAL_CORE_VERSION")
                        .unwrap_or(env!("CARGO_PKG_VERSION"))
                        .as_bytes(),
                ),
                behavior: Some(abi::behaviors!(abi::CAP_CPU_SURFACE=>1)),
                formats: if I == ROUTER {
                    FORMATS.as_ptr()
                } else {
                    &FORMATS[I]
                },
                format_count: if I == ROUTER { ROUTER } else { 1 },
                configuration: ptr::null(),
                configuration_count: 0,
                display_name: if I == ROUTER {
                    abi::Bytes::from_static(b"VNRevival")
                } else {
                    NAMES[I]
                },
                family_name: if I == ROUTER {
                    abi::Bytes::from_static(b"VNRevival")
                } else {
                    NAMES[I]
                },
                render: abi::RenderExtentSupport::default(),
            });
        }
        Ok(())
    })
}

thread_local! {
    static GAME_ID: RefCell<String> = const { RefCell::new(String::new()) };
}

unsafe extern "C" fn probe<const I: usize>(
    path: abi::Bytes,
    output: *mut abi::ProbeResult,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        if output.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        let path = Path::new(unsafe { path.text(PATH_LIMIT) }.map_err(invalid)?);
        let game = detect(path, I)?;
        // The host copies this borrowed ID before calling the module again.
        let game_id = GAME_ID.with(|storage| {
            let mut id = storage.borrow_mut();
            *id = game.id.clone();
            abi::Bytes::new(id.as_bytes())
        });
        unsafe {
            output.write(abi::ProbeResult {
                game_id,
                format: FORMATS[game.index],
                confidence_permyriad: 10_000,
                reserved: 0,
            });
        }
        Ok(())
    })
}

unsafe extern "C" fn open<const I: usize>(
    request: *const abi::OpenRequest,
    output: *mut abi::OpenResult,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        if output.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        // Leave no owned handle on any failed open, even without a successful result.
        unsafe { (&raw mut (*output).session).write(ptr::null_mut()) };
        let request = unsafe { request.as_ref() }.ok_or_else(|| invalid(abi::INVALID_ARGUMENT))?;
        if !request.header.accepts::<abi::OpenRequest>()
            || !request.host.header.accepts::<abi::HostServices>()
            || request.host.cancellation.is_cancelled.is_none()
            || request.session_epoch == 0
            || request.configuration_count != 0
            || request.render_extent != abi::Extent::default()
        {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        let path = Path::new(unsafe { request.game_path.text(PATH_LIMIT) }.map_err(invalid)?);
        let services = Session::services(request.session_epoch, request.host.cancellation);
        session::check_cancelled(&services)?;
        let game = detect(path, I)?;
        session::check_cancelled(&services)?;
        let surface = surface();
        let sink = unsafe { shinki_emu_sdk::host_audio::HostAudioSink::from_request(request) }
            .map_err(invalid)?
            .ok_or_else(|| {
                Failure::new(abi::UNSUPPORTED, "HOST_PCM", "requires audio_output v1")
            })?;
        let session = Session::start(services, game, surface, sink)?;
        if let Err(cause) = session.check_cancelled() {
            session.stop()?;
            return Err(cause);
        }
        unsafe {
            output.write(abi::OpenResult {
                session: Box::into_raw(Box::new(session)).cast(),
                context_epoch: session::INITIAL_CONTEXT,
                output_epoch: session::OUTPUT_EPOCH,
                surface,
            });
        }
        Ok(())
    })
}

/// The host serializes ordinary callbacks, and close waits for cancel to finish.
unsafe fn session_ref<'a>(handle: abi::Session) -> Result<&'a Session, Failure> {
    unsafe { handle.cast::<Session>().as_ref() }.ok_or_else(|| invalid(abi::INVALID_ARGUMENT))
}

unsafe extern "C" fn input(
    handle: abi::Session,
    events: *const abi::InputEvent,
    count: usize,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        let session = unsafe { session_ref(handle) }?;
        let events = unsafe { abi::borrowed_array(events, count, INPUT_LIMIT) }.map_err(invalid)?;
        let mut batch = Vec::new();
        for e in events {
            if let Some(event) = unsafe { translate(e) }? {
                batch.push(event);
            }
        }
        if !batch.is_empty() {
            session.enqueue(Command::Events(batch))?;
        }
        Ok(())
    })
}

unsafe extern "C" fn control(_: abi::Session, _: u32, _: *mut abi::Error) -> abi::Status {
    abi::UNSUPPORTED
}

unsafe extern "C" fn set_paused(
    handle: abi::Session,
    paused: u32,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        if paused > 1 {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        unsafe { session_ref(handle) }?.enqueue(Command::SetPaused(paused != 0))
    })
}

static PAUSE: abi::SessionPauseV1 = abi::SessionPauseV1 {
    header: abi::SessionPauseV1::HEADER,
    set_paused: Some(set_paused),
};

unsafe extern "C" fn state(
    handle: abi::Session,
    output: *mut abi::SessionState,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        let session = unsafe { session_ref(handle) }?;
        if output.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        unsafe { output.write(session.state()) };
        Ok(())
    })
}

unsafe extern "C" fn frame(
    handle: abi::Session,
    previous: abi::FrameIdentity,
    output: *mut abi::FrameSurface,
    error: *mut abi::Error,
) -> abi::Status {
    boundary(error, || {
        let session = unsafe { session_ref(handle) }?;
        if output.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        unsafe { output.write(session.frame(previous)?) };
        Ok(())
    })
}

unsafe extern "C" fn cancel(handle: abi::Session) {
    if let Some(session) = unsafe { handle.cast::<Session>().as_ref() } {
        session.cancel();
    }
}

unsafe extern "C" fn close(handle: abi::Session, error: *mut abi::Error) -> abi::Status {
    boundary(error, || {
        if handle.is_null() {
            return Err(invalid(abi::INVALID_ARGUMENT));
        }
        unsafe { Box::from_raw(handle.cast::<Session>()) }.stop()
    })
}

unsafe extern "C" fn extension<const I: usize>(
    key: abi::Bytes,
    v: u32,
    out: *mut *const c_void,
) -> abi::Status {
    unsafe { abi::extensions_v1(resolve::<I>, key, v, out) }
}
unsafe extern "C" fn resolve<const I: usize>(
    name: abi::Bytes,
    version: u32,
    output: *mut *const c_void,
) -> abi::Status {
    if output.is_null() {
        return abi::INVALID_ARGUMENT;
    }
    unsafe { output.write(ptr::null()) };
    if unsafe { name.as_slice(128) } == Ok(abi::AUDIO_OUTPUT_EXTENSION) {
        unsafe { output.write(ptr::from_ref(&abi::AUDIO_OUTPUT_MARKER).cast()) };
        return abi::OK;
    }
    #[cfg(any(target_arch = "wasm32", feature = "cooperative"))]
    if unsafe { name.as_slice(128) } == Ok(abi::COOPERATIVE_PUMP_EXTENSION) {
        unsafe { output.write(ptr::from_ref(&session::PUMP).cast()) };
        return abi::OK;
    }
    if I == ROUTER && version == 1 && unsafe { name.as_slice(128) } == Ok(abi::MULTI_CORE_EXTENSION)
    {
        unsafe { output.write(ptr::from_ref(&DIRECTORY.0).cast()) };
        return abi::OK;
    }
    let standard: &'static abi::StandardExtensions = const {
        &abi::standard_extensions!(
            Some(initialize),
            Some(probe::<I>),
            Some(control),
            Some(frame)
        )
    };
    if let Some(table) =
        standard.resolve(unsafe { name.as_slice(128) }.unwrap_or_default(), version)
    {
        unsafe { output.write(table) };
        return abi::OK;
    }
    if version == abi::SESSION_PAUSE_VERSION
        && unsafe { name.as_slice(128) } == Ok(abi::SESSION_PAUSE_EXTENSION)
    {
        unsafe { output.write(ptr::from_ref(&PAUSE).cast()) };
        return abi::OK;
    }
    abi::UNSUPPORTED
}

#[test]
fn pause_extension_is_versioned_and_rejects_invalid_flags() {
    let mut table = ptr::null();
    let name = abi::Bytes::new(abi::SESSION_PAUSE_EXTENSION);
    unsafe {
        assert_eq!(extension::<ROUTER>(name, 1, &mut table), abi::OK);
        let pause = &*table.cast::<abi::SessionPauseV1>();
        assert_eq!(pause.header.version, 1);
        let mut error = abi::Error::default();
        assert_eq!(
            pause.set_paused.unwrap()(ptr::null_mut(), 2, &mut error),
            abi::INVALID_ARGUMENT
        );
        assert_eq!(extension::<ROUTER>(name, 2, &mut table), abi::INCOMPATIBLE);
        assert!(table.is_null());
    }
}
#[test]
fn abi_contract() {
    let mut api = std::ptr::null();
    unsafe {
        assert_eq!(shinki_emu_query(3, &mut api), abi::UNSUPPORTED);
        assert!(api.is_null());
        assert_eq!(shinki_emu_query(4, &mut api), abi::OK);
        assert_eq!((*api).layout, 0x53484b4900040002);
        (*api).validate().unwrap();
        let mut out = std::mem::MaybeUninit::<abi::Descriptor>::uninit();
        assert_eq!(
            describe::<ROUTER>(out.as_mut_ptr(), std::ptr::null_mut()),
            abi::OK
        );
        out.assume_init().validate().unwrap();
        let mut probe_out = std::mem::MaybeUninit::<abi::ProbeResult>::uninit();
        assert_eq!(
            probe::<ROUTER>(
                abi::Bytes::from_static(b"src"),
                probe_out.as_mut_ptr(),
                ptr::null_mut()
            ),
            abi::NO_MATCH
        );
        let mut table = ptr::null();
        for key in [abi::AUDIO_OUTPUT_EXTENSION, abi::SESSION_PAUSE_EXTENSION] {
            assert_eq!(
                extension::<ROUTER>(abi::Bytes::new(key), 1, &mut table),
                abi::OK
            );
            assert!(!table.is_null());
            assert_eq!(
                extension::<ROUTER>(abi::Bytes::new(key), 2, &mut table),
                abi::INCOMPATIBLE
            );
            assert!(table.is_null());
        }
        assert_eq!(
            (*api).cooperative_pump().unwrap().is_some(),
            cfg!(any(target_arch = "wasm32", feature = "cooperative"))
        );
    }
}

#[test]
fn five_logical_implementations() {
    unsafe {
        let mut raw = ptr::null();
        assert_eq!(
            extension::<ROUTER>(
                abi::Bytes::from_static(abi::MULTI_CORE_EXTENSION),
                1,
                &mut raw
            ),
            abi::OK
        );
        let dir = &*raw.cast::<abi::MultiCoreV1>();
        let rows = dir.implementations().unwrap();
        assert_eq!(rows.len(), 5);
        for (i, e) in rows.iter().enumerate() {
            let mut d = std::mem::MaybeUninit::uninit();
            assert_eq!(
                ((*e.api).describe.unwrap())(d.as_mut_ptr(), ptr::null_mut()),
                abi::OK
            );
            let d = d.assume_init();
            d.validate().unwrap();
            assert_eq!(d.family_id.text(128).unwrap(), FAMILIES[i]);
            assert_eq!(dir.find(d.plugin_id.text(128).unwrap()).unwrap(), e.api);
            assert_eq!(d.format_count, 1);
            let mut table = ptr::null();
            let ext = (*e.api).extension.unwrap();
            assert_eq!(
                ext(abi::Bytes::from_static(abi::PROBE_EXTENSION), 1, &mut table),
                abi::OK
            );
            let probe = (*table.cast::<abi::ProbeV1>()).probe.unwrap();
            let mut result = std::mem::MaybeUninit::uninit();
            assert_eq!(
                probe(
                    abi::Bytes::from_static(b"src"),
                    result.as_mut_ptr(),
                    ptr::null_mut()
                ),
                abi::NO_MATCH
            );
            assert_eq!(
                ext(
                    abi::Bytes::from_static(abi::MULTI_CORE_EXTENSION),
                    1,
                    &mut table
                ),
                abi::UNSUPPORTED
            );
            assert!(table.is_null());
        }
        let mut selected = &API as *const _;
        assert_eq!(
            dir.select_game.unwrap()(
                abi::Bytes::from_static(b"src"),
                &mut selected,
                ptr::null_mut()
            ),
            abi::NO_MATCH
        );
        assert!(selected.is_null());
    }
}
