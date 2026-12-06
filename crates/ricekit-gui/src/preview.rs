// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded preview requests through the separate Glycin helper process.
//!
//! The GUI never gives an untrusted path to GTK. The helper reads the source
//! with no-follow semantics, asks the system Glycin loader to use Bubblewrap,
//! and returns only a bounded, validated RGBA buffer.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::{
    fs::{MetadataExt, OpenOptionsExt},
    process::CommandExt,
};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use ricekit::content::{self, PreviewDecision};
use ricekit::system::filesystem::RicekitPaths;
use sha2::{Digest, Sha256};

const MAGIC: &[u8; 4] = b"RKP1";
const CACHE_MAGIC: &[u8; 4] = b"RPC1";
const PROTOCOL_VERSION: u32 = 1;
const PROTOCOL_HEADER_BYTES: u64 = 32;
const POLL_INTERVAL: Duration = Duration::from_millis(10);

#[derive(Debug)]
pub enum PreviewError {
    Rejected(&'static str),
    SandboxUnavailable,
    Cancelled,
    Timeout,
    Helper(String),
}

#[derive(Debug)]
pub struct DecodedPreview {
    pub width: i32,
    pub height: i32,
    pub stride: usize,
    pub bytes: Vec<u8>,
}

struct PreviewSource {
    extension: String,
    bytes: Vec<u8>,
}

struct DecoderSlots {
    active: Mutex<usize>,
    changed: Condvar,
}

static DECODER_SLOTS: OnceLock<DecoderSlots> = OnceLock::new();

fn slots() -> &'static DecoderSlots {
    DECODER_SLOTS.get_or_init(|| DecoderSlots {
        active: Mutex::new(0),
        changed: Condvar::new(),
    })
}

struct DecoderPermit;

impl Drop for DecoderPermit {
    fn drop(&mut self) {
        if let Ok(mut active) = slots().active.lock() {
            *active = active.saturating_sub(1);
            slots().changed.notify_one();
        }
    }
}

fn acquire_decoder(
    cancelled: &Arc<std::sync::atomic::AtomicBool>,
) -> Result<DecoderPermit, PreviewError> {
    let mut active = slots()
        .active
        .lock()
        .map_err(|_| PreviewError::Helper("decoder slot lock was poisoned".into()))?;
    while *active >= content::MAX_CONCURRENT_DECODERS {
        if cancelled.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(PreviewError::Cancelled);
        }
        let (next, _) = slots()
            .changed
            .wait_timeout(active, POLL_INTERVAL)
            .map_err(|_| PreviewError::Helper("decoder slot lock was poisoned".into()))?;
        active = next;
    }
    *active += 1;
    Ok(DecoderPermit)
}

pub fn helper_path() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?;
    let parent = executable.parent()?;
    let direct = parent.join("ricekit-preview");
    if trusted_executable(&direct) {
        return Some(direct);
    }
    if parent.file_name().is_some_and(|name| name == "deps") {
        let sibling = parent.parent()?.join("ricekit-preview");
        if trusted_executable(&sibling) {
            return Some(sibling);
        }
    }
    None
}

fn trusted_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return false;
    };
    let mode = metadata.mode();
    if !metadata.file_type().is_file() || mode & 0o111 == 0 || mode & 0o022 != 0 {
        return false;
    }
    let effective_uid = unsafe { libc::geteuid() } as u32;
    if metadata.uid() != 0 && metadata.uid() != effective_uid {
        return false;
    }

    let mut ancestor = path.parent();
    while let Some(directory) = ancestor {
        let Ok(metadata) = fs::symlink_metadata(directory) else {
            return false;
        };
        let mode = metadata.mode();
        if !metadata.file_type().is_dir() || mode & 0o022 != 0 {
            return false;
        }
        if metadata.uid() != 0 && metadata.uid() != effective_uid {
            return false;
        }
        if directory == Path::new("/") {
            break;
        }
        ancestor = directory.parent();
    }
    true
}

pub fn helper_available() -> bool {
    helper_path().is_some()
}

pub fn decode(
    path: &Path,
    cancelled: Arc<std::sync::atomic::AtomicBool>,
) -> Result<DecodedPreview, PreviewError> {
    match content::preview_decision(path) {
        PreviewDecision::Rejected(reason) => return Err(PreviewError::Rejected(reason)),
        PreviewDecision::SandboxUnavailable => {}
    }
    let source = read_source(path)?;
    let digest = format!("{:x}", Sha256::digest(&source.bytes));
    let cache_root = RicekitPaths::from_env().cache_dir().join("previews");
    let key = content::thumbnail_cache_key(
        &digest,
        content::MAX_THUMBNAIL_DIMENSION,
        content::MAX_THUMBNAIL_DIMENSION,
        content::PREVIEW_POLICY_VERSION,
    )
    .map_err(|error| PreviewError::Helper(error.to_string()))?;
    let cache_path = content::thumbnail_cache_path(&cache_root, &key)
        .map_err(|error| PreviewError::Helper(error.to_string()))?;
    if let Some(cached) = read_cache_entry(&cache_path) {
        return Ok(cached);
    }
    if cache_path.exists() {
        let metadata = fs::symlink_metadata(&cache_path).map_err(|error| {
            PreviewError::Helper(format!("cannot inspect thumbnail cache entry: {error}"))
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.nlink() > 1 {
            return Err(PreviewError::Helper(
                "thumbnail cache entry has unsafe file identity".into(),
            ));
        }
        fs::remove_file(&cache_path).map_err(|error| {
            PreviewError::Helper(format!(
                "cannot discard invalid thumbnail cache entry: {error}"
            ))
        })?;
    }
    let helper = helper_path().ok_or(PreviewError::SandboxUnavailable)?;
    let _permit = acquire_decoder(&cancelled)?;
    let decoded = decode_uncached(&helper, &source.extension, source.bytes, cancelled)?;
    let cache_record = encode_cache_entry(&decoded)?;
    let _ = content::publish_thumbnail(&cache_root, &key, &cache_record);
    Ok(decoded)
}

fn read_source(path: &Path) -> Result<PreviewSource, PreviewError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|_| PreviewError::Rejected("preview is unavailable"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(PreviewError::Rejected("preview is not a regular file"));
    }
    if metadata.len() > content::MAX_PREVIEW_BYTES {
        return Err(PreviewError::Rejected(
            "preview exceeds the compressed input limit",
        ));
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return Err(PreviewError::Rejected("preview format is not supported"));
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
        .map_err(|error| PreviewError::Helper(format!("cannot open preview: {error}")))?;
    let mut bytes = Vec::with_capacity(usize::try_from(metadata.len()).unwrap_or(0));
    file.take(content::MAX_PREVIEW_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| PreviewError::Helper(format!("cannot read preview: {error}")))?;
    if bytes.len() as u64 > content::MAX_PREVIEW_BYTES {
        return Err(PreviewError::Rejected(
            "preview exceeds the compressed input limit",
        ));
    }
    Ok(PreviewSource { extension, bytes })
}

fn decode_uncached(
    helper: &Path,
    extension: &str,
    source: Vec<u8>,
    cancelled: Arc<std::sync::atomic::AtomicBool>,
) -> Result<DecodedPreview, PreviewError> {
    let mut command = Command::new(helper);
    command
        .arg("--decode-stdin")
        .arg(extension)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", "/nonexistent")
        .env("XDG_CONFIG_HOME", "/nonexistent")
        .env("XDG_CONFIG_DIRS", "/etc/xdg")
        .env("XDG_DATA_DIRS", "/usr/share:/usr/local/share")
        .env("XDG_DATA_HOME", "/nonexistent")
        .env("GIO_USE_VFS", "local")
        .env("LC_ALL", "C")
        .current_dir("/");
    #[cfg(feature = "integration-test")]
    if let Ok(data_dir) = std::env::var("RICEKIT_DIAGNOSTIC_GLYCIN_DATA_DIR") {
        command.env("GLYCIN_DATA_DIR", data_dir);
    }
    unsafe {
        command.pre_exec(|| {
            if libc::setpgid(0, 0) != 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::close_range(3, u32::MAX, 0) != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command.stdin(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| PreviewError::Helper(format!("cannot start decoder helper: {error}")))?;
    let pid = child.id() as i32;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| PreviewError::Helper("decoder helper stdout was unavailable".into()))?;
    let (output_sender, output_receiver) = std::sync::mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut output = Vec::new();
        let result = stdout
            .take(PROTOCOL_HEADER_BYTES + content::MAX_DECODED_IMAGE_BYTES + 1)
            .read_to_end(&mut output)
            .and_then(|_| {
                if output.len() as u64 > PROTOCOL_HEADER_BYTES + content::MAX_DECODED_IMAGE_BYTES {
                    Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "decoder output exceeds the bounded protocol limit",
                    ))
                } else {
                    Ok(output)
                }
            });
        let _ = output_sender.send(result);
    });
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| PreviewError::Helper("decoder helper stdin was unavailable".into()))?;
    thread::spawn(move || {
        let result = stdin.write_all(&source).and_then(|_| stdin.flush());
        let _ = result;
    });

    let deadline = Instant::now() + Duration::from_millis(content::MAX_DECODE_MILLIS);
    loop {
        if cancelled.load(std::sync::atomic::Ordering::SeqCst) {
            terminate_process_group(&mut child, pid);
            return Err(PreviewError::Cancelled);
        }
        if let Some(status) = child
            .try_wait()
            .map_err(|error| PreviewError::Helper(format!("decoder status failed: {error}")))?
        {
            let output = output_receiver
                .recv_timeout(Duration::from_secs(1))
                .map_err(|_| PreviewError::Helper("decoder output did not close".into()))?
                .map_err(|error| PreviewError::Helper(format!("decoder output failed: {error}")))?;
            if !status.success() {
                return Err(PreviewError::Helper(format!(
                    "decoder helper exited with {status}"
                )));
            }
            return parse_protocol(&output);
        }
        if Instant::now() >= deadline {
            terminate_process_group(&mut child, pid);
            return Err(PreviewError::Timeout);
        }
        thread::sleep(POLL_INTERVAL);
    }
}

fn encode_cache_entry(decoded: &DecodedPreview) -> Result<Vec<u8>, PreviewError> {
    let length = u64::try_from(decoded.bytes.len())
        .map_err(|_| PreviewError::Helper("thumbnail size overflow".into()))?;
    let mut output = Vec::with_capacity(4 + 4 * 3 + 8 + decoded.bytes.len());
    output.extend_from_slice(CACHE_MAGIC);
    output.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
    output.extend_from_slice(&(decoded.width as u32).to_le_bytes());
    output.extend_from_slice(&(decoded.height as u32).to_le_bytes());
    output.extend_from_slice(&(decoded.stride as u32).to_le_bytes());
    output.extend_from_slice(&length.to_le_bytes());
    output.extend_from_slice(&decoded.bytes);
    Ok(output)
}

fn read_cache_entry(path: &Path) -> Option<DecodedPreview> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.nlink() > 1 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    if bytes.len() < 4 || &bytes[..4] != CACHE_MAGIC {
        return None;
    }
    let mut offset = 4;
    let version = read_u32(&bytes, &mut offset).ok()?;
    if version != PROTOCOL_VERSION {
        return None;
    }
    let width = read_u32(&bytes, &mut offset).ok()?;
    let height = read_u32(&bytes, &mut offset).ok()?;
    let stride = read_u32(&bytes, &mut offset).ok()? as usize;
    let length = usize::try_from(read_u64(&bytes, &mut offset).ok()?).ok()?;
    if width == 0
        || height == 0
        || width > content::MAX_THUMBNAIL_DIMENSION
        || height > content::MAX_THUMBNAIL_DIMENSION
    {
        return None;
    }
    let row_bytes = usize::try_from(width).ok()?.checked_mul(4)?;
    let expected = stride.checked_mul(usize::try_from(height).ok()?)?;
    if stride < row_bytes
        || expected != length
        || u64::try_from(expected).ok()? > content::MAX_DECODED_IMAGE_BYTES
        || ricekit::content::checked_decoded_size(width, height, 4).is_err()
    {
        return None;
    }
    let end = offset.checked_add(length)?;
    if end != bytes.len() {
        return None;
    }
    Some(DecodedPreview {
        width: i32::try_from(width).ok()?,
        height: i32::try_from(height).ok()?,
        stride,
        bytes: bytes[offset..end].to_vec(),
    })
}

fn terminate_process_group(child: &mut Child, pid: i32) {
    unsafe {
        let _ = libc::kill(-pid, libc::SIGKILL);
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn read_u32(data: &[u8], offset: &mut usize) -> Result<u32, PreviewError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| PreviewError::Helper("preview protocol overflow".into()))?;
    let bytes = data
        .get(*offset..end)
        .ok_or_else(|| PreviewError::Helper("preview protocol is truncated".into()))?;
    *offset = end;
    Ok(u32::from_le_bytes(bytes.try_into().expect("four bytes")))
}

fn read_u64(data: &[u8], offset: &mut usize) -> Result<u64, PreviewError> {
    let end = offset
        .checked_add(8)
        .ok_or_else(|| PreviewError::Helper("preview protocol overflow".into()))?;
    let bytes = data
        .get(*offset..end)
        .ok_or_else(|| PreviewError::Helper("preview protocol is truncated".into()))?;
    *offset = end;
    Ok(u64::from_le_bytes(bytes.try_into().expect("eight bytes")))
}

fn parse_protocol(data: &[u8]) -> Result<DecodedPreview, PreviewError> {
    if data.len() < 4 || &data[..4] != MAGIC {
        return Err(PreviewError::Helper(
            "invalid preview protocol header".into(),
        ));
    }
    let mut offset = 4;
    let version = read_u32(data, &mut offset)?;
    if version != PROTOCOL_VERSION {
        return Err(PreviewError::Helper(
            "unsupported preview protocol version".into(),
        ));
    }
    let width = read_u32(data, &mut offset)?;
    let height = read_u32(data, &mut offset)?;
    let stride = read_u32(data, &mut offset)? as usize;
    let format = read_u32(data, &mut offset)?;
    let byte_count = read_u64(data, &mut offset)? as usize;
    if format != 2 {
        return Err(PreviewError::Helper(
            "decoder returned an unsafe pixel format".into(),
        ));
    }
    let expected = ricekit::content::checked_decoded_size(width, height, 4)
        .map_err(|error| PreviewError::Helper(error.to_string()))?;
    let row_bytes = usize::try_from(width)
        .ok()
        .and_then(|value| value.checked_mul(4))
        .ok_or_else(|| PreviewError::Helper("preview row size overflow".into()))?;
    let expected_bytes = stride
        .checked_mul(
            usize::try_from(height)
                .map_err(|_| PreviewError::Helper("preview height overflow".into()))?,
        )
        .ok_or_else(|| PreviewError::Helper("preview buffer size overflow".into()))?;
    if stride < row_bytes
        || expected_bytes != byte_count
        || u64::try_from(expected_bytes).unwrap_or(u64::MAX) < expected
        || u64::try_from(expected_bytes).unwrap_or(u64::MAX)
            > ricekit::content::MAX_DECODED_IMAGE_BYTES
    {
        return Err(PreviewError::Helper(
            "decoder returned an invalid pixel buffer".into(),
        ));
    }
    let end = offset
        .checked_add(byte_count)
        .ok_or_else(|| PreviewError::Helper("preview protocol overflow".into()))?;
    let bytes = data
        .get(offset..end)
        .ok_or_else(|| PreviewError::Helper("preview pixel data is truncated".into()))?
        .to_vec();
    if end != data.len() {
        return Err(PreviewError::Helper(
            "preview protocol has trailing data".into(),
        ));
    }
    Ok(DecodedPreview {
        width: i32::try_from(width)
            .map_err(|_| PreviewError::Helper("preview width overflow".into()))?,
        height: i32::try_from(height)
            .map_err(|_| PreviewError::Helper("preview height overflow".into()))?,
        stride,
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_malformed_helper_protocol() {
        assert!(parse_protocol(b"RKP1").is_err());
        assert!(parse_protocol(b"nope").is_err());
    }

    #[test]
    fn rejects_corrupt_cache_records() {
        let root = tempfile::tempdir().unwrap();
        let entry = root.path().join("corrupt.thumb");
        std::fs::write(&entry, b"RPC1\x01\x00\x00\x00broken").unwrap();
        assert!(read_cache_entry(&entry).is_none());
    }

    #[test]
    fn rejects_untrusted_helper_locations() {
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().unwrap();
        let helper = root.path().join("ricekit-preview");
        std::fs::write(&helper, b"not an executable").unwrap();
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(!trusted_executable(&helper));

        let symlink = root.path().join("ricekit-preview-link");
        std::os::unix::fs::symlink(&helper, &symlink).unwrap();
        assert!(!trusted_executable(&symlink));
    }

    #[test]
    fn protocol_output_limit_is_bounded_by_policy() {
        assert_eq!(PROTOCOL_HEADER_BYTES, 32);
        assert_eq!(
            PROTOCOL_HEADER_BYTES + ricekit::content::MAX_DECODED_IMAGE_BYTES,
            32 + 128 * 1024 * 1024
        );
    }

    #[test]
    fn cancellation_terminates_decoder_process_group() {
        use std::os::unix::fs::PermissionsExt;
        use std::sync::atomic::{AtomicBool, Ordering};

        let root = tempfile::tempdir().unwrap();
        let helper = root.path().join("slow-preview-helper");
        std::fs::write(&helper, b"#!/bin/sh\nprintf 'RKP1'\nsleep 30\n").unwrap();
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
        let cancelled = Arc::new(AtomicBool::new(false));
        let trigger = Arc::clone(&cancelled);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            trigger.store(true, Ordering::SeqCst);
        });

        let started = Instant::now();
        let result = decode_uncached(&helper, "png", Vec::new(), cancelled);
        assert!(matches!(result, Err(PreviewError::Cancelled)));
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn deadline_terminates_active_decoder_process_group() {
        use std::os::unix::fs::PermissionsExt;
        use std::sync::mpsc;

        let root = tempfile::tempdir().unwrap();
        let helper = root.path().join("deadline-preview-helper");
        let pid_marker = root.path().join("decoder.pid");
        let script = format!(
            "#!/bin/sh\nprintf '%s' \"$$\" > '{}'\nsleep 30\n",
            pid_marker.display()
        );
        std::fs::write(&helper, script).unwrap();
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();

        let cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (sender, receiver) = mpsc::channel();
        let helper_for_thread = helper.clone();
        let cancelled_for_thread = Arc::clone(&cancelled);
        let started = Instant::now();
        std::thread::spawn(move || {
            let result =
                decode_uncached(&helper_for_thread, "png", Vec::new(), cancelled_for_thread);
            sender.send((result, started.elapsed())).unwrap();
        });

        let marker_deadline = Instant::now() + Duration::from_secs(2);
        while !pid_marker.exists() && Instant::now() < marker_deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(pid_marker.exists(), "decoder did not start before deadline");

        let (result, elapsed) = receiver.recv_timeout(Duration::from_secs(8)).unwrap();
        assert!(matches!(result, Err(PreviewError::Timeout)));
        assert!(elapsed < Duration::from_secs(7));
        let pid: i32 = std::fs::read_to_string(pid_marker)
            .unwrap()
            .parse()
            .unwrap();
        let cleanup_deadline = Instant::now() + Duration::from_secs(2);
        while unsafe { libc::kill(pid, 0) } == 0 && Instant::now() < cleanup_deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_ne!(
            unsafe { libc::kill(pid, 0) },
            0,
            "decoder process was not reaped"
        );
    }

    #[test]
    fn pre_exec_closes_inherited_fd_and_keeps_standard_streams() {
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::io::AsRawFd;

        let root = tempfile::tempdir().unwrap();
        let helper = root.path().join("fd-probe-helper");
        let inherited_marker = root.path().join("inherited-fd-visible");
        let standard_marker = root.path().join("standard-fds-visible");
        let script = format!(
            "#!/bin/sh\nif [ -e /proc/self/fd/100 ]; then printf leaked > '{}'; fi\nif [ -e /proc/self/fd/0 ] && [ -e /proc/self/fd/1 ] && [ -e /proc/self/fd/2 ]; then printf standard > '{}'; fi\nprintf '\\122\\113\\120\\061\\001\\000\\000\\000\\001\\000\\000\\000\\001\\000\\000\\000\\004\\000\\000\\000\\002\\000\\000\\000\\004\\000\\000\\000\\000\\000\\000\\000\\000\\000\\000\\000'\n",
            inherited_marker.display(),
            standard_marker.display(),
        );
        std::fs::write(&helper, script).unwrap();
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
        let sentinel = std::fs::File::open(&helper).unwrap();
        assert_eq!(unsafe { libc::dup2(sentinel.as_raw_fd(), 100) }, 100);

        let mut positive = Command::new(&helper)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        assert!(positive.wait().unwrap().success());
        assert!(inherited_marker.exists());
        std::fs::remove_file(&inherited_marker).unwrap();

        let cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let decoded = decode_uncached(&helper, "png", Vec::new(), cancelled).unwrap();
        assert_eq!(
            (decoded.width, decoded.height, decoded.bytes.len()),
            (1, 1, 4)
        );
        assert!(!inherited_marker.exists());
        assert_eq!(
            std::fs::read_to_string(&standard_marker).unwrap(),
            "standard"
        );
        unsafe {
            libc::close(100);
        }
    }
}
