//! The few functions of Media Foundation, looked up when they are first needed.
//!
//! Linked the normal way, Windows refuses to start the whole app where these DLLs
//! are missing: the "N" and "KN" editions of Windows without the Media Feature
//! Pack, and Windows Server. Like this only video recording is unavailable there.

use std::{ffi::c_void, sync::OnceLock};
use windows::{
    core::{s, w, Error, Interface, Result, HRESULT, HSTRING, PCSTR, PCWSTR},
    Win32::{
        Foundation::E_NOTIMPL,
        Media::MediaFoundation::*,
        System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    },
};

type Out = *mut *mut c_void;

struct Api {
    startup: unsafe extern "system" fn(u32, u32) -> HRESULT,
    attributes: unsafe extern "system" fn(Out, u32) -> HRESULT,
    media_type: unsafe extern "system" fn(Out) -> HRESULT,
    buffer: unsafe extern "system" fn(u32, Out) -> HRESULT,
    sample: unsafe extern "system" fn(Out) -> HRESULT,
    sink_writer: unsafe extern "system" fn(PCWSTR, *mut c_void, *mut c_void, Out) -> HRESULT,
}

fn load() -> Option<Api> {
    // SAFETY: both DLLs belong to Windows and stay loaded; the types above are the
    // documented signatures of these functions.
    unsafe {
        let dll = |name: PCWSTR| LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok();
        let (plat, io) = (dll(w!("mfplat.dll"))?, dll(w!("mfreadwrite.dll"))?);
        let find = |lib, name: PCSTR| GetProcAddress(lib, name);
        Some(Api {
            startup: std::mem::transmute(find(plat, s!("MFStartup"))?),
            attributes: std::mem::transmute(find(plat, s!("MFCreateAttributes"))?),
            media_type: std::mem::transmute(find(plat, s!("MFCreateMediaType"))?),
            buffer: std::mem::transmute(find(plat, s!("MFCreateMemoryBuffer"))?),
            sample: std::mem::transmute(find(plat, s!("MFCreateSample"))?),
            sink_writer: std::mem::transmute(find(io, s!("MFCreateSinkWriterFromURL"))?),
        })
    }
}

fn api() -> Result<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(load).as_ref().ok_or_else(|| Error::new(E_NOTIMPL, "the Media Feature Pack is not installed"))
}

/// Whether this Windows can encode video at all.
pub fn available() -> bool {
    api().is_ok()
}

/// Turns the returned pointer into the object it is.
unsafe fn made<T: Interface>(call: impl FnOnce(Out) -> HRESULT) -> Result<T> {
    let mut raw = std::ptr::null_mut();
    call(&mut raw).ok()?;
    if raw.is_null() {
        return Err(Error::empty());
    }
    Ok(unsafe { T::from_raw(raw) })
}

pub fn startup() -> Result<()> {
    let api = api()?;
    unsafe { (api.startup)(MF_VERSION, MFSTARTUP_FULL) }.ok()
}

pub fn attributes(n: u32) -> Result<IMFAttributes> {
    let api = api()?;
    unsafe { made(|out| (api.attributes)(out, n)) }
}

pub fn media_type() -> Result<IMFMediaType> {
    let api = api()?;
    unsafe { made(|out| (api.media_type)(out)) }
}

pub fn memory_buffer(len: u32) -> Result<IMFMediaBuffer> {
    let api = api()?;
    unsafe { made(|out| (api.buffer)(len, out)) }
}

pub fn sample() -> Result<IMFSample> {
    let api = api()?;
    unsafe { made(|out| (api.sample)(out)) }
}

pub fn sink_writer(path: &HSTRING, options: &IMFAttributes) -> Result<IMFSinkWriter> {
    let api = api()?;
    unsafe { made(|out| (api.sink_writer)(PCWSTR(path.as_ptr()), std::ptr::null_mut(), options.as_raw(), out)) }
}
