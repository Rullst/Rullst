//! Free space on the filesystem a transfer writes to, checked before it
//! starts. The check is advisory: other processes can use the space between
//! the check and the write, which then fails with an I/O error.

use super::StreamError;
use std::path::Path;

/// Fails with [`StreamError::InsufficientSpace`] when the filesystem holding
/// the existing directory `dir` reports fewer than `needed` bytes available
/// to this process. Passes where the platform cannot tell.
pub(crate) fn ensure_room(dir: &Path, needed: u64) -> Result<(), StreamError> {
    check_room(dir, needed, available_bytes(dir))
}

/// [`ensure_room`] with the available bytes already read.
pub(crate) fn check_room(
    dir: &Path,
    needed: u64,
    available: Option<u64>,
) -> Result<(), StreamError> {
    match available {
        Some(available) if available < needed => Err(StreamError::InsufficientSpace {
            path: dir.to_path_buf(),
            needed,
            available,
        }),
        _ => Ok(()),
    }
}

/// Bytes available to unprivileged users on the filesystem holding `path`
/// (`statvfs`, so the reserve kept for the administrator is not counted).
#[cfg(unix)]
#[allow(unsafe_code)]
// The field types differ between platforms (`u32` on some, `u64` on others).
#[allow(clippy::useless_conversion)]
pub(crate) fn available_bytes(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;

    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `path` is a NUL-terminated string that lives until the call
    // returns, and `stat` points to writable storage of the size `statvfs`
    // fills. `stat` is read only after the call reports success, when it is
    // initialized; nothing keeps either pointer after the call.
    let stat = unsafe {
        if libc::statvfs(path.as_ptr(), stat.as_mut_ptr()) != 0 {
            return None;
        }
        stat.assume_init()
    };
    u64::from(stat.f_bavail).checked_mul(u64::from(stat.f_frsize))
}

/// Bytes available to this user on the volume holding `path`, quotas included.
#[cfg(windows)]
#[allow(unsafe_code)]
// The mutation campaign runs on Linux, where this is not compiled; the
// Windows test jobs run `free_space_is_reported_and_checked`.
#[cfg_attr(mutants, mutants::skip)]
pub(crate) fn available_bytes(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut available = 0_u64;
    // SAFETY: `wide` is a NUL-terminated UTF-16 path that lives until the call
    // returns; `available` is writable storage for one `u64`, and the two
    // totals Windows may also report are null, which it accepts. Windows
    // keeps no pointer after the call.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(available)
}

/// Other platforms do not report free space here; the check passes.
#[cfg(not(any(unix, windows)))]
#[cfg_attr(mutants, mutants::skip)] // not compiled where the campaign runs
pub(crate) fn available_bytes(_path: &Path) -> Option<u64> {
    None
}
