// SPDX-License-Identifier: GPL-3.0-or-later
//! Isolated Glycin preview helper.
//!
//! This executable is intentionally separate from the GTK process. It reads
//! one bounded input, asks the system Glycin 2 loader to use Bubblewrap, and
//! emits only premultiplied RGBA pixels through a small private protocol.

use std::ffi::CStr;
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use glib::translate::ToGlibPtr;
const MAGIC: &[u8; 4] = b"RKP1";
const PROTOCOL_VERSION: u32 = 1;
const GLY_SANDBOX_SELECTOR_BWRAP: i32 = 1;
const GLY_MEMORY_SELECTION_R8G8B8A8_PREMULTIPLIED: u32 = 1 << 2;
const GLY_MEMORY_R8G8B8A8_PREMULTIPLIED: i32 = 2;
const MAX_INPUT_BYTES: u64 = ricekit::content::MAX_PREVIEW_BYTES;

#[repr(C)]
struct GlyLoader {
    _private: [u8; 0],
}

#[repr(C)]
struct GlyImage {
    _private: [u8; 0],
}

#[repr(C)]
struct GlyFrame {
    _private: [u8; 0],
}

#[repr(C)]
struct GlyFrameRequest {
    _private: [u8; 0],
}

#[link(name = "glycin-2")]
unsafe extern "C" {
    fn gly_loader_new_for_bytes(bytes: *mut glib::ffi::GBytes) -> *mut GlyLoader;
    fn gly_loader_set_sandbox_selector(loader: *mut GlyLoader, selector: i32);
    fn gly_loader_set_accepted_memory_formats(loader: *mut GlyLoader, formats: u32);
    fn gly_loader_set_apply_transformations(loader: *mut GlyLoader, apply: glib::ffi::gboolean);
    fn gly_loader_set_color_convert_icc_srgb(loader: *mut GlyLoader, convert: glib::ffi::gboolean);
    fn gly_loader_load(loader: *mut GlyLoader, error: *mut *mut glib::ffi::GError)
        -> *mut GlyImage;
    fn gly_frame_request_new() -> *mut GlyFrameRequest;
    fn gly_frame_request_set_scale(request: *mut GlyFrameRequest, width: u32, height: u32);
    fn gly_frame_request_set_loop_animation(
        request: *mut GlyFrameRequest,
        loop_animation: glib::ffi::gboolean,
    );
    fn gly_image_get_specific_frame(
        image: *mut GlyImage,
        request: *mut GlyFrameRequest,
        error: *mut *mut glib::ffi::GError,
    ) -> *mut GlyFrame;
    fn gly_image_get_mime_type(image: *mut GlyImage) -> *const std::ffi::c_char;
    fn gly_frame_get_delay(frame: *mut GlyFrame) -> i64;
    fn gly_frame_get_width(frame: *mut GlyFrame) -> u32;
    fn gly_frame_get_height(frame: *mut GlyFrame) -> u32;
    fn gly_frame_get_stride(frame: *mut GlyFrame) -> u32;
    fn gly_frame_get_buf_bytes(frame: *mut GlyFrame) -> *mut glib::ffi::GBytes;
    fn gly_frame_get_memory_format(frame: *mut GlyFrame) -> i32;
}

fn main() {
    if let Err(error) = run() {
        eprintln!("ricekit-preview: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    install_limits()?;
    if !trusted_system_executable(Path::new("/usr/bin/bwrap")) {
        return Err("Bubblewrap is unavailable".into());
    }
    #[cfg(feature = "integration-test")]
    if let Ok(data_dir) = std::env::var("RICEKIT_DIAGNOSTIC_GLYCIN_DATA_DIR") {
        // The diagnostic selector is deliberately unavailable in ordinary
        // binaries. It is applied before Glycin creates its cached loader
        // configuration for this isolated integration process.
        std::env::set_var("GLYCIN_DATA_DIR", data_dir);
    }
    let mut arguments = std::env::args_os();
    let _program = arguments.next();
    let command = arguments.next().ok_or("missing helper command")?;
    let extension = arguments.next().ok_or("missing preview extension")?;
    if command != "--decode-stdin" || arguments.next().is_some() {
        return Err("usage: ricekit-preview --decode-stdin EXTENSION".into());
    }
    let extension = extension.to_string_lossy().to_ascii_lowercase();
    if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return Err("preview format is not supported".into());
    }
    let bytes = read_input()?;
    let decoded = decode(bytes, &extension)?;
    write_protocol(&decoded)
}

fn trusted_system_executable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return false;
    };
    let mode = metadata.mode();
    if !metadata.file_type().is_file() || mode & 0o111 == 0 || mode & 0o022 != 0 {
        return false;
    }
    if metadata.uid() != 0 {
        return false;
    }
    let mut ancestor = path.parent();
    while let Some(directory) = ancestor {
        let Ok(metadata) = std::fs::symlink_metadata(directory) else {
            return false;
        };
        if !metadata.file_type().is_dir() || metadata.mode() & 0o022 != 0 {
            return false;
        }
        if directory == Path::new("/") {
            break;
        }
        ancestor = directory.parent();
    }
    true
}

fn install_limits() -> Result<(), String> {
    set_limit(libc::RLIMIT_AS, 256 * 1024 * 1024)?;
    set_limit(libc::RLIMIT_CPU, 6)?;
    set_limit(libc::RLIMIT_FSIZE, 160 * 1024 * 1024)?;
    set_limit(libc::RLIMIT_NOFILE, 64)?;
    unsafe {
        if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        if libc::setpgid(0, 0) != 0 {
            return Err(io::Error::last_os_error().to_string());
        }
    }
    Ok(())
}

fn set_limit(resource: libc::__rlimit_resource_t, limit: libc::rlim_t) -> Result<(), String> {
    let limits = libc::rlimit {
        rlim_cur: limit,
        rlim_max: limit,
    };
    if unsafe { libc::setrlimit(resource, &limits) } != 0 {
        return Err(format!(
            "cannot set resource limit {resource}: {}",
            io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn read_input() -> Result<Vec<u8>, String> {
    let stdin = io::stdin();
    let mut bytes = Vec::new();
    stdin
        .lock()
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err("preview exceeds the encoded input limit".into());
    }
    Ok(bytes)
}

struct Decoded {
    width: u32,
    height: u32,
    stride: u32,
    bytes: Vec<u8>,
}

fn decode(bytes: Vec<u8>, extension: &str) -> Result<Decoded, String> {
    let glib_bytes = glib::Bytes::from_owned(bytes);
    let file_bytes = glib_bytes.to_glib_none().0;
    let loader = unsafe { gly_loader_new_for_bytes(file_bytes) };
    if loader.is_null() {
        return Err("Glycin could not create a loader".into());
    }
    let result = decode_with_loader(loader, extension);
    unsafe { glib::gobject_ffi::g_object_unref(loader.cast()) };
    result
}

fn decode_with_loader(loader: *mut GlyLoader, extension: &str) -> Result<Decoded, String> {
    unsafe {
        gly_loader_set_sandbox_selector(loader, GLY_SANDBOX_SELECTOR_BWRAP);
        gly_loader_set_accepted_memory_formats(loader, GLY_MEMORY_SELECTION_R8G8B8A8_PREMULTIPLIED);
        gly_loader_set_apply_transformations(loader, 1);
        gly_loader_set_color_convert_icc_srgb(loader, 1);
    }
    let mut error = std::ptr::null_mut();
    let image = unsafe { gly_loader_load(loader, &mut error) };
    if image.is_null() {
        return Err(take_error(error, "Glycin loader failed"));
    }
    let result = decode_image(image, extension);
    unsafe { glib::gobject_ffi::g_object_unref(image.cast()) };
    result
}

fn decode_image(image: *mut GlyImage, extension: &str) -> Result<Decoded, String> {
    let mime = unsafe { gly_image_get_mime_type(image) };
    let mime = if mime.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(mime) }
            .to_string_lossy()
            .into_owned()
    };
    let expected_mime = match extension {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => return Err("preview format is not supported".into()),
    };
    if mime != expected_mime {
        return Err("preview MIME type does not match its accepted format".into());
    }
    let request = unsafe { gly_frame_request_new() };
    if request.is_null() {
        return Err("Glycin could not create a bounded frame request".into());
    }
    unsafe {
        gly_frame_request_set_scale(
            request,
            ricekit::content::MAX_THUMBNAIL_DIMENSION,
            ricekit::content::MAX_THUMBNAIL_DIMENSION,
        );
        gly_frame_request_set_loop_animation(request, 0);
    }
    let mut error = std::ptr::null_mut();
    let frame = unsafe { gly_image_get_specific_frame(image, request, &mut error) };
    unsafe { glib::gobject_ffi::g_object_unref(request.cast()) };
    if frame.is_null() {
        return Err(take_error(error, "Glycin frame request failed"));
    }
    let result = inspect_frame(frame);
    unsafe { glib::gobject_ffi::g_object_unref(frame.cast()) };
    result
}

fn inspect_frame(frame: *mut GlyFrame) -> Result<Decoded, String> {
    let delay = unsafe { gly_frame_get_delay(frame) };
    if delay != 0 {
        return Err("animated previews are not supported".into());
    }
    let width = unsafe { gly_frame_get_width(frame) };
    let height = unsafe { gly_frame_get_height(frame) };
    let stride = unsafe { gly_frame_get_stride(frame) };
    if stride < width.saturating_mul(4) {
        return Err("decoder returned an invalid row stride".into());
    }
    let expected = ricekit::content::checked_decoded_size(width, height, 4)
        .map_err(|error| error.to_string())?;
    let byte_count = usize::try_from(stride)
        .ok()
        .and_then(|row| {
            usize::try_from(height)
                .ok()
                .and_then(|rows| row.checked_mul(rows))
        })
        .ok_or("decoded pixel buffer size overflow")?;
    if byte_count as u64 > ricekit::content::MAX_DECODED_IMAGE_BYTES
        || (byte_count as u64) < expected
    {
        return Err("decoded pixel buffer exceeds the content-security limit".into());
    }
    let format = unsafe { gly_frame_get_memory_format(frame) };
    if format != GLY_MEMORY_R8G8B8A8_PREMULTIPLIED {
        return Err("decoder returned an unexpected pixel format".into());
    }
    let bytes = unsafe { gly_frame_get_buf_bytes(frame) };
    if bytes.is_null() {
        return Err("decoder returned no pixel data".into());
    }
    let mut length = 0usize;
    let data = unsafe { glib::ffi::g_bytes_get_data(bytes, &mut length) } as *const u8;
    if data.is_null() || length != byte_count {
        return Err("decoder pixel data length did not match the frame".into());
    }
    let pixels = unsafe { std::slice::from_raw_parts(data, length) }.to_vec();
    Ok(Decoded {
        width,
        height,
        stride,
        bytes: pixels,
    })
}

fn take_error(error: *mut glib::ffi::GError, prefix: &str) -> String {
    if error.is_null() {
        return prefix.to_string();
    }
    let message = unsafe {
        if (*error).message.is_null() {
            "unknown error".into()
        } else {
            CStr::from_ptr((*error).message)
                .to_string_lossy()
                .into_owned()
        }
    };
    unsafe { glib::ffi::g_error_free(error) };
    format!("{prefix}: {message}")
}

fn write_protocol(decoded: &Decoded) -> Result<(), String> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    output.write_all(MAGIC).map_err(|error| error.to_string())?;
    output
        .write_all(&PROTOCOL_VERSION.to_le_bytes())
        .map_err(|error| error.to_string())?;
    output
        .write_all(&decoded.width.to_le_bytes())
        .map_err(|error| error.to_string())?;
    output
        .write_all(&decoded.height.to_le_bytes())
        .map_err(|error| error.to_string())?;
    output
        .write_all(&decoded.stride.to_le_bytes())
        .map_err(|error| error.to_string())?;
    output
        .write_all(&GLY_MEMORY_R8G8B8A8_PREMULTIPLIED.to_le_bytes())
        .map_err(|error| error.to_string())?;
    output
        .write_all(&(decoded.bytes.len() as u64).to_le_bytes())
        .map_err(|error| error.to_string())?;
    output
        .write_all(&decoded.bytes)
        .map_err(|error| error.to_string())?;
    output.flush().map_err(|error| error.to_string())
}
