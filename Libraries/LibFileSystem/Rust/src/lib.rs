/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Path operations behind Libraries/LibFileSystem/FileSystem.h. Every exported function returns 0 on success or an
// errno-style code on failure, so the C++ header only has to turn that code into an Error.

#[cfg(feature = "allocator")]
extern crate ladybird_allocator;

#[path = "../../../RustDemangle.rs"]
mod rust_demangle;

#[path = "../../../RustPanic.rs"]
mod rust_panic;

use std::env;
use std::ffi::OsString;
#[cfg(not(unix))]
use std::fs::FileTimes;
use std::fs::{self, DirBuilder, File, Metadata, OpenOptions, Permissions};
use std::io;
use std::path::{Path, PathBuf};
use std::ptr;
use std::slice;

#[cfg(unix)]
use std::ffi::CString;
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
#[cfg(unix)]
use std::os::unix::io::AsRawFd;

#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// Values match Ladybird's PreserveMode bit flags in FileSystem.h.
pub const FS_PRESERVE_PERMISSIONS: u32 = 1 << 0;
pub const FS_PRESERVE_OWNERSHIP: u32 = 1 << 1;
pub const FS_PRESERVE_TIMESTAMPS: u32 = 1 << 2;

pub const FS_KIND_OTHER: u8 = 0;
pub const FS_KIND_REGULAR: u8 = 1;
pub const FS_KIND_DIRECTORY: u8 = 2;
pub const FS_KIND_SYMLINK: u8 = 3;

// errno values. Windows has no libc, so the few codes used there are spelled out.
#[cfg(unix)]
mod code {
    pub use libc::{EEXIST, EINVAL, EIO, ENOENT, EXDEV};
}
#[cfg(windows)]
mod code {
    pub const EEXIST: i32 = 17;
    pub const EINVAL: i32 = 22;
    pub const EIO: i32 = 5;
    pub const ENOENT: i32 = 2;
    pub const EXDEV: i32 = 18;
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FsStat {
    pub kind: u8,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub size: i64,
    pub atime_sec: i64,
    pub atime_nsec: i64,
    pub mtime_sec: i64,
    pub mtime_nsec: i64,
}

// Bytes owned by Rust. Release them with fs_free_buffer.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FsBuffer {
    pub data: *mut u8,
    pub len: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FsDiskSpace {
    pub free_bytes: u64,
    pub total_bytes: u64,
}

fn errno_of(error: &io::Error) -> i32 {
    if let Some(raw) = error.raw_os_error() {
        return raw;
    }
    if error.kind() == io::ErrorKind::AlreadyExists {
        return code::EEXIST;
    }
    code::EIO
}

fn invalid_input() -> io::Error {
    io::Error::from_raw_os_error(code::EINVAL)
}

fn ffi_status(operation: impl FnOnce() -> io::Result<()>) -> i32 {
    match operation() {
        Ok(()) => 0,
        Err(error) => errno_of(&error),
    }
}

// Views the path bytes passed across the boundary. Empty paths name nothing, like stat("") does.
unsafe fn path_from_raw(data: *const u8, len: usize) -> io::Result<PathBuf> {
    if len == 0 {
        return Err(io::Error::from_raw_os_error(code::ENOENT));
    }
    if data.is_null() {
        return Err(invalid_input());
    }
    let bytes = unsafe { slice::from_raw_parts(data, len) };
    #[cfg(unix)]
    {
        Ok(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
    }
    #[cfg(not(unix))]
    {
        std::str::from_utf8(bytes)
            .map(PathBuf::from)
            .map_err(|_| invalid_input())
    }
}

fn path_bytes(path: &Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        path.as_os_str().as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        path.to_string_lossy().into_owned().into_bytes()
    }
}

fn buffer_from_bytes(bytes: Vec<u8>) -> FsBuffer {
    let boxed = bytes.into_boxed_slice();
    let len = boxed.len();
    let data = Box::into_raw(boxed) as *mut u8;
    FsBuffer { data, len }
}

#[cfg(unix)]
fn c_path(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes()).map_err(|_| invalid_input())
}

#[cfg(unix)]
fn current_umask() -> u32 {
    unsafe {
        let mask = libc::umask(0);
        libc::umask(mask);
        mask as u32
    }
}

// Like the C++ implementation, a filesystem that does not support an attribute is not an error.
#[cfg(unix)]
fn ignore_unsupported(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.raw_os_error() == Some(libc::ENOTSUP) => Ok(()),
        other => other,
    }
}

#[cfg(not(unix))]
fn split_time(time: io::Result<std::time::SystemTime>) -> (i64, i64) {
    match time
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
    {
        Some(duration) => (duration.as_secs() as i64, duration.subsec_nanos() as i64),
        None => (0, 0),
    }
}

impl FsStat {
    #[cfg(unix)]
    fn from_metadata(metadata: &Metadata) -> Self {
        Self {
            kind: kind_of(metadata),
            mode: metadata.mode(),
            uid: metadata.uid(),
            gid: metadata.gid(),
            size: metadata.size() as i64,
            atime_sec: metadata.atime(),
            atime_nsec: metadata.atime_nsec(),
            mtime_sec: metadata.mtime(),
            mtime_nsec: metadata.mtime_nsec(),
        }
    }

    #[cfg(not(unix))]
    fn from_metadata(metadata: &Metadata) -> Self {
        let readonly = metadata.permissions().readonly();
        let is_directory = metadata.is_dir();
        let mode = match (is_directory, readonly) {
            (true, true) => 0o555,
            (true, false) => 0o777,
            (false, true) => 0o444,
            (false, false) => 0o666,
        };
        let (atime_sec, atime_nsec) = split_time(metadata.accessed());
        let (mtime_sec, mtime_nsec) = split_time(metadata.modified());
        Self {
            kind: kind_of(metadata),
            mode,
            uid: 0,
            gid: 0,
            size: metadata.len() as i64,
            atime_sec,
            atime_nsec,
            mtime_sec,
            mtime_nsec,
        }
    }
}

fn kind_of(metadata: &Metadata) -> u8 {
    let file_type = metadata.file_type();
    if file_type.is_symlink() {
        FS_KIND_SYMLINK
    } else if file_type.is_dir() {
        FS_KIND_DIRECTORY
    } else if file_type.is_file() {
        FS_KIND_REGULAR
    } else {
        FS_KIND_OTHER
    }
}

#[cfg(unix)]
fn canonical_path(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path)
}

// Windows real_path does not resolve symlinks, so it only makes the path absolute.
#[cfg(not(unix))]
fn canonical_path(path: &Path) -> io::Result<PathBuf> {
    std::path::absolute(path)
}

#[cfg(unix)]
fn is_cross_device(error: &io::Error) -> bool {
    error.raw_os_error() == Some(code::EXDEV)
}

// ERROR_NOT_SAME_DEVICE
#[cfg(not(unix))]
fn is_cross_device(error: &io::Error) -> bool {
    error.raw_os_error() == Some(17)
}

fn create_directory(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o755);
    builder.create(path)
}

fn parent_or_current(path: &Path) -> PathBuf {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

// Applies the attributes of a copied file to its open handle.
#[cfg(unix)]
fn apply_file_attributes(file: &File, source: &FsStat, preserve: u32) -> io::Result<()> {
    // NB: Set-uid and set-gid bits are only copied when permissions are preserved.
    let mut excluded = current_umask();
    if preserve & FS_PRESERVE_PERMISSIONS == 0 {
        excluded |= 0o6000;
    }
    ignore_unsupported(file.set_permissions(Permissions::from_mode(source.mode & !excluded & 0o7777)))?;

    if preserve & FS_PRESERVE_OWNERSHIP != 0 && unsafe { libc::fchown(file.as_raw_fd(), source.uid, source.gid) } != 0 {
        ignore_unsupported(Err(io::Error::last_os_error()))?;
    }

    if preserve & FS_PRESERVE_TIMESTAMPS != 0 {
        let times = [
            libc::timespec {
                tv_sec: source.atime_sec as libc::time_t,
                tv_nsec: source.atime_nsec as libc::c_long,
            },
            libc::timespec {
                tv_sec: source.mtime_sec as libc::time_t,
                tv_nsec: source.mtime_nsec as libc::c_long,
            },
        ];
        if unsafe { libc::futimens(file.as_raw_fd(), times.as_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn apply_file_attributes(file: &File, source: &FsStat, preserve: u32) -> io::Result<()> {
    let mut permissions = file.metadata()?.permissions();
    permissions.set_readonly(source.mode & 0o200 == 0);
    file.set_permissions(permissions)?;

    if preserve & FS_PRESERVE_TIMESTAMPS != 0 {
        let accessed = system_time(source.atime_sec, source.atime_nsec);
        let modified = system_time(source.mtime_sec, source.mtime_nsec);
        file.set_times(FileTimes::new().set_accessed(accessed).set_modified(modified))?;
    }
    Ok(())
}

#[cfg(windows)]
fn system_time(seconds: i64, nanoseconds: i64) -> SystemTime {
    let base = if seconds >= 0 {
        UNIX_EPOCH + Duration::from_secs(seconds as u64)
    } else {
        UNIX_EPOCH - Duration::from_secs(seconds.unsigned_abs())
    };
    base + Duration::from_nanos(nanoseconds.max(0) as u64)
}

fn copy_file(destination: &Path, source: &Path, preserve: u32) -> io::Result<()> {
    let source_file = File::open(source)?;
    let source_metadata = source_file.metadata()?;
    let source_stat = FsStat::from_metadata(&source_metadata);

    let destination_file = create_destination(destination, source)?;
    if source_metadata.len() > 0 {
        destination_file.set_len(source_metadata.len())?;
    }
    io::copy(&mut &source_file, &mut &destination_file)?;

    // NB: Attributes go on the handle that was written, so they land on the copy even when destination is a directory.
    apply_file_attributes(&destination_file, &source_stat, preserve)
}

fn destination_open_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(0o666);
    options
}

// If destination is a directory, the copy goes inside it under the source's file name.
fn create_destination(destination: &Path, source: &Path) -> io::Result<File> {
    let destination_is_directory = fs::metadata(destination)
        .map(|metadata| metadata.is_dir())
        .unwrap_or(false);
    if destination_is_directory {
        let name = source.file_name().ok_or_else(invalid_input)?;
        return destination_open_options().open(destination.join(name));
    }
    destination_open_options().open(destination)
}

#[cfg(unix)]
fn apply_directory_attributes(path: &Path, source: &FsStat, preserve: u32) -> io::Result<()> {
    let mode = source.mode & !current_umask() & 0o7777;
    fs::set_permissions(path, Permissions::from_mode(mode))?;

    let c_destination = c_path(path)?;
    if preserve & FS_PRESERVE_OWNERSHIP != 0
        && unsafe { libc::chown(c_destination.as_ptr(), source.uid, source.gid) } != 0
    {
        return Err(io::Error::last_os_error());
    }
    if preserve & FS_PRESERVE_TIMESTAMPS != 0 {
        let times = [
            libc::timespec {
                tv_sec: source.atime_sec as libc::time_t,
                tv_nsec: source.atime_nsec as libc::c_long,
            },
            libc::timespec {
                tv_sec: source.mtime_sec as libc::time_t,
                tv_nsec: source.mtime_nsec as libc::c_long,
            },
        ];
        if unsafe { libc::utimensat(libc::AT_FDCWD, c_destination.as_ptr(), times.as_ptr(), 0) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

// Windows does not keep the directory timestamps here; only the read-only bit is carried over.
#[cfg(not(unix))]
fn apply_directory_attributes(path: &Path, source: &FsStat, _preserve: u32) -> io::Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_readonly(source.mode & 0o200 == 0);
    fs::set_permissions(path, permissions)
}

fn copy_directory(
    destination: &Path,
    source: &Path,
    source_stat: &FsStat,
    link: bool,
    preserve: u32,
) -> io::Result<()> {
    create_directory(destination)?;

    let mut source_prefix = path_bytes(&canonical_path(source)?);
    source_prefix.push(b'/');
    let mut destination_prefix = path_bytes(&canonical_path(destination)?);
    destination_prefix.push(b'/');
    if destination_prefix.starts_with(&source_prefix) {
        return Err(invalid_input());
    }

    for entry in fs::read_dir(source)? {
        let name = entry?.file_name();
        copy_file_or_directory(
            &destination.join(&name),
            &source.join(&name),
            true,
            link,
            true,
            preserve,
        )?;
    }

    apply_directory_attributes(destination, source_stat, preserve)
}

fn copy_file_or_directory(
    destination: &Path,
    source: &Path,
    recursive: bool,
    link: bool,
    add_duplicate_marker: bool,
    preserve: u32,
) -> io::Result<()> {
    let final_destination = if add_duplicate_marker {
        duplicate_file_name(destination)?
    } else {
        destination.to_path_buf()
    };

    let source_file = File::open(source)?;
    let source_metadata = source_file.metadata()?;
    drop(source_file);

    if source_metadata.is_dir() {
        if !recursive {
            return Err(io::Error::from_raw_os_error(code::EINVAL));
        }
        return copy_directory(
            &final_destination,
            source,
            &FsStat::from_metadata(&source_metadata),
            link,
            preserve,
        );
    }

    if link {
        return fs::hard_link(source, &final_destination);
    }
    copy_file(&final_destination, source, preserve)
}

// Appends " (n)" to the file name until no file of that name exists.
fn duplicate_file_name(path: &Path) -> io::Result<PathBuf> {
    let parent = parent_or_current(path);
    let basename = path.file_name().ok_or_else(invalid_input)?;
    let mut current = parent.join(basename);
    let mut duplicate_count = 0;
    while fs::metadata(&current).is_ok() {
        duplicate_count += 1;
        let mut name = OsString::from(basename);
        name.push(format!(" ({duplicate_count})"));
        current = parent.join(name);
    }
    Ok(current)
}

fn move_file(destination: &Path, source: &Path, preserve: u32) -> io::Result<()> {
    match fs::rename(source, destination) {
        Ok(()) => Ok(()),
        Err(error) if is_cross_device(&error) => {
            copy_file(destination, source, preserve)?;
            fs::remove_file(source)
        }
        Err(error) => Err(error),
    }
}

// Copies the file to a destination that must not exist yet. The destination is private to the user until the copy
// is complete.
#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn fcopyfile(from: libc::c_int, to: libc::c_int, state: *mut libc::c_void, flags: u32) -> libc::c_int;
}

fn copy_to_new_file(destination: &Path, source: &Path) -> io::Result<()> {
    let source_file = File::open(source)?;
    let source_metadata = source_file.metadata()?;

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let destination_file = options.open(destination)?;

    let result = (|| -> io::Result<()> {
        #[cfg(target_os = "macos")]
        {
            // COPYFILE_XATTR | COPYFILE_DATA
            let flags = (1 << 2) | (1 << 3);
            if unsafe {
                fcopyfile(
                    source_file.as_raw_fd(),
                    destination_file.as_raw_fd(),
                    ptr::null_mut(),
                    flags,
                )
            } < 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            io::copy(&mut &source_file, &mut &destination_file)?;
        }
        #[cfg(unix)]
        destination_file.set_permissions(Permissions::from_mode(source_metadata.mode() & 0o7777))?;
        Ok(())
    })();

    let Err(error) = result else {
        return Ok(());
    };

    // NB: A failed copy removes the file it created, but not another that has taken its place since.
    let created = destination_file.metadata().ok();
    drop(destination_file);
    if let Some(created) = created
        && let Ok(at_destination) = fs::symlink_metadata(destination)
        && is_same_file(&created, &at_destination)
    {
        let _ = fs::remove_file(destination);
    }
    Err(error)
}

#[cfg(unix)]
fn is_same_file(a: &Metadata, b: &Metadata) -> bool {
    a.dev() == b.dev() && a.ino() == b.ino()
}

// Without inode numbers, the file is taken to be ours; it was created with create_new just before.
#[cfg(not(unix))]
fn is_same_file(_a: &Metadata, _b: &Metadata) -> bool {
    true
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn renamex_np(from: *const libc::c_char, to: *const libc::c_char, flags: libc::c_uint) -> libc::c_int;
}

#[cfg(windows)]
unsafe extern "system" {
    fn MoveFileExW(existing: *const u16, new_name: *const u16, flags: u32) -> i32;
}

// Renames within one file system, failing with EEXIST instead of replacing an existing destination. A file system
// that cannot do that atomically gets a copy in a destination file created only if none exists.
fn rename_without_replacing(destination: &Path, source: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        const RENAME_EXCL: libc::c_uint = 0x0000_0004;
        let c_source = c_path(source)?;
        let c_destination = c_path(destination)?;
        if unsafe { renamex_np(c_source.as_ptr(), c_destination.as_ptr(), RENAME_EXCL) } == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ENOTSUP) {
            return Err(error);
        }
    }

    #[cfg(target_os = "linux")]
    {
        const RENAME_NOREPLACE: libc::c_uint = 1;
        let c_source = c_path(source)?;
        let c_destination = c_path(destination)?;
        let result = unsafe {
            libc::syscall(
                libc::SYS_renameat2,
                libc::AT_FDCWD,
                c_source.as_ptr(),
                libc::AT_FDCWD,
                c_destination.as_ptr(),
                RENAME_NOREPLACE,
            )
        };
        if result == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::EINVAL) && error.raw_os_error() != Some(libc::ENOSYS) {
            return Err(error);
        }
    }

    #[cfg(windows)]
    {
        use std::iter::once;
        let wide_source: Vec<u16> = source.as_os_str().encode_wide().chain(once(0)).collect();
        let wide_destination: Vec<u16> = destination.as_os_str().encode_wide().chain(once(0)).collect();
        if unsafe { MoveFileExW(wide_source.as_ptr(), wide_destination.as_ptr(), 0) } != 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::AlreadyExists {
            return Err(io::Error::from_raw_os_error(code::EEXIST));
        }
        Err(error)
    }

    // NB: Hard linking fails when the destination exists, and is the fallback for file systems that cannot rename
    //     without replacing. One that cannot link either gets a copy.
    #[cfg(not(windows))]
    {
        match fs::hard_link(source, destination) {
            Ok(()) => {}
            Err(error) if errno_of(&error) == code::EEXIST => return Err(error),
            Err(_) => copy_to_new_file(destination, source)?,
        }

        // NB: The file is at its destination now, and a source left behind is only an extra copy of it.
        let _ = fs::remove_file(source);
        Ok(())
    }
}

// Removes the path. With recursive set, a directory is emptied first. Symbolic links are removed as links, and
// their targets are left alone.
fn remove_path(path: &Path, recursive: bool) -> io::Result<()> {
    if recursive && fs::symlink_metadata(path)?.is_dir() {
        for entry in fs::read_dir(path)? {
            remove_path(&entry?.path(), true)?;
        }
        fs::remove_dir(path)
    } else {
        fs::remove_file(path)
    }
}

#[cfg(unix)]
fn can_delete_or_move_path(path: &Path) -> bool {
    let directory = parent_or_current(path);
    let Ok(c_directory) = c_path(&directory) else {
        return false;
    };
    if unsafe { libc::access(c_directory.as_ptr(), libc::W_OK) } != 0 {
        return false;
    }

    let directory_metadata = fs::metadata(&directory).ok();
    let directory_mode = directory_metadata.as_ref().map_or(0, |metadata| metadata.mode());
    let directory_uid = directory_metadata.as_ref().map_or(0, |metadata| metadata.uid());
    let is_directory_sticky = directory_mode & 0o1000 != 0;
    if !is_directory_sticky {
        return true;
    }

    // Only the file owner, the directory owner and root can modify entries in a sticky directory.
    let user_id = unsafe { libc::geteuid() };
    let file_uid = fs::metadata(path).map_or(0, |metadata| metadata.uid());
    user_id == 0 || directory_uid == user_id || file_uid == user_id
}

#[cfg(not(unix))]
fn can_delete_or_move_path(_path: &Path) -> bool {
    true
}

#[cfg(windows)]
unsafe extern "system" {
    fn GetDiskFreeSpaceExA(directory: *const u8, free: *mut u64, total: *mut u64, total_free: *mut u64) -> i32;
}

fn compute_disk_space(path: &Path) -> io::Result<FsDiskSpace> {
    #[cfg(unix)]
    {
        let c_name = c_path(path)?;
        let mut stats: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c_name.as_ptr(), &raw mut stats) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(FsDiskSpace {
            free_bytes: stats.f_bavail as u64 * stats.f_frsize as u64,
            total_bytes: stats.f_blocks as u64 * stats.f_frsize as u64,
        })
    }
    #[cfg(windows)]
    {
        let mut bytes = path_bytes(path);
        bytes.push(0);
        let mut free = 0u64;
        let mut total = 0u64;
        if unsafe { GetDiskFreeSpaceExA(bytes.as_ptr(), &mut free, &mut total, ptr::null_mut()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(FsDiskSpace {
            free_bytes: free,
            total_bytes: total,
        })
    }
}

// Writes an owned result through an out pointer.
unsafe fn write_out<T>(out: *mut T, value: T) -> io::Result<()> {
    if out.is_null() {
        return Err(invalid_input());
    }
    unsafe { out.write(value) };
    Ok(())
}

/// # Safety
/// `path` must point to `len` readable bytes, and `out` must be a valid pointer to an FsStat.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fs_stat(path: *const u8, len: usize, follow_links: bool, out: *mut FsStat) -> i32 {
    ffi_status(|| {
        let path = unsafe { path_from_raw(path, len)? };
        let metadata = if follow_links {
            fs::metadata(&path)?
        } else {
            fs::symlink_metadata(&path)?
        };
        unsafe { write_out(out, FsStat::from_metadata(&metadata)) }
    })
}

/// # Safety
/// `out` must be a valid pointer to an FsBuffer. Free the buffer with fs_free_buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fs_current_working_directory(out: *mut FsBuffer) -> i32 {
    ffi_status(|| {
        let directory = env::current_dir()?;
        unsafe { write_out(out, buffer_from_bytes(path_bytes(&directory))) }
    })
}

/// # Safety
/// `path` must point to `len` readable bytes, and `out` must be a valid pointer to an FsBuffer. Free the buffer with
/// fs_free_buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fs_real_path(path: *const u8, len: usize, out: *mut FsBuffer) -> i32 {
    ffi_status(|| {
        let path = unsafe { path_from_raw(path, len)? };
        let real = canonical_path(&path)?;
        unsafe { write_out(out, buffer_from_bytes(path_bytes(&real))) }
    })
}

/// # Safety
/// `buffer` must come from an FFI call in this crate and must not be freed twice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fs_free_buffer(buffer: FsBuffer) {
    if buffer.data.is_null() {
        return;
    }
    unsafe {
        drop(Box::from_raw(ptr::slice_from_raw_parts_mut(buffer.data, buffer.len)));
    }
}

/// # Safety
/// `path` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fs_remove(path: *const u8, len: usize, recursive: bool) -> i32 {
    ffi_status(|| {
        let path = unsafe { path_from_raw(path, len)? };
        remove_path(&path, recursive)
    })
}

/// # Safety
/// Both paths must point to their given number of readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fs_move(
    destination: *const u8,
    destination_len: usize,
    source: *const u8,
    source_len: usize,
    preserve: u32,
) -> i32 {
    ffi_status(|| {
        let destination = unsafe { path_from_raw(destination, destination_len)? };
        let source = unsafe { path_from_raw(source, source_len)? };
        move_file(&destination, &source, preserve)
    })
}

/// # Safety
/// Both paths must point to their given number of readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fs_copy_file_or_directory(
    destination: *const u8,
    destination_len: usize,
    source: *const u8,
    source_len: usize,
    recursive: bool,
    link: bool,
    add_duplicate_marker: bool,
    preserve: u32,
) -> i32 {
    ffi_status(|| {
        let destination = unsafe { path_from_raw(destination, destination_len)? };
        let source = unsafe { path_from_raw(source, source_len)? };
        copy_file_or_directory(&destination, &source, recursive, link, add_duplicate_marker, preserve)
    })
}

/// # Safety
/// Both paths must point to their given number of readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fs_rename_without_replacing(
    destination: *const u8,
    destination_len: usize,
    source: *const u8,
    source_len: usize,
) -> i32 {
    ffi_status(|| {
        let destination = unsafe { path_from_raw(destination, destination_len)? };
        let source = unsafe { path_from_raw(source, source_len)? };
        rename_without_replacing(&destination, &source)
    })
}

/// # Safety
/// `path` must point to `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fs_can_delete_or_move(path: *const u8, len: usize) -> bool {
    match unsafe { path_from_raw(path, len) } {
        Ok(path) => can_delete_or_move_path(&path),
        Err(_) => false,
    }
}

/// # Safety
/// `path` must point to `len` readable bytes, and `out` must be a valid pointer to an FsDiskSpace.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fs_compute_disk_space(path: *const u8, len: usize, out: *mut FsDiskSpace) -> i32 {
    ffi_status(|| {
        let path = unsafe { path_from_raw(path, len)? };
        let space = compute_disk_space(&path)?;
        unsafe { write_out(out, space) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // A fresh directory for one test, so that parallel tests do not share files.
    fn scratch_dir(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("libfilesystem-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copies_a_tree_into_a_new_destination() {
        let dir = scratch_dir("copy-tree");
        let source = dir.join("source");
        fs::create_dir_all(source.join("nested")).unwrap();
        fs::write(source.join("nested/file.txt"), b"abc").unwrap();

        let destination = dir.join("destination");
        copy_file_or_directory(&destination, &source, true, false, false, 0).unwrap();

        assert_eq!(fs::read(destination.join("nested/file.txt")).unwrap(), b"abc");
    }

    #[test]
    fn duplicate_marker_appends_a_counter() {
        let dir = scratch_dir("duplicate-marker");
        let existing = dir.join("file.txt");
        fs::write(&existing, b"one").unwrap();
        fs::write(dir.join("file.txt (1)"), b"two").unwrap();

        assert_eq!(duplicate_file_name(&existing).unwrap(), dir.join("file.txt (2)"));
    }

    #[test]
    fn copy_into_existing_directory_uses_source_name() {
        let dir = scratch_dir("copy-into-directory");
        let source = dir.join("source.txt");
        fs::write(&source, b"payload").unwrap();
        let target = dir.join("target");
        fs::create_dir(&target).unwrap();

        copy_file_or_directory(&target, &source, true, false, false, 0).unwrap();

        assert_eq!(fs::read(target.join("source.txt")).unwrap(), b"payload");
    }

    #[test]
    fn rename_without_replacing_refuses_an_existing_destination() {
        let dir = scratch_dir("no-replace");
        let source = dir.join("source.txt");
        let destination = dir.join("destination.txt");
        fs::write(&source, b"new").unwrap();
        fs::write(&destination, b"old").unwrap();

        let error = rename_without_replacing(&destination, &source).unwrap_err();

        assert_eq!(errno_of(&error), code::EEXIST);
        assert_eq!(fs::read(&destination).unwrap(), b"old");
        assert_eq!(fs::read(&source).unwrap(), b"new");
    }

    #[test]
    fn rename_without_replacing_moves_to_a_free_name() {
        let dir = scratch_dir("move-free");
        let source = dir.join("source.txt");
        let destination = dir.join("destination.txt");
        fs::write(&source, b"data").unwrap();

        rename_without_replacing(&destination, &source).unwrap();

        assert_eq!(fs::read(&destination).unwrap(), b"data");
        assert!(!source.exists());
    }

    #[test]
    fn move_file_moves_within_one_file_system() {
        let dir = scratch_dir("move-file");
        let source = dir.join("source.txt");
        let destination = dir.join("destination.txt");
        fs::write(&source, b"moved").unwrap();

        move_file(&destination, &source, 0).unwrap();

        assert_eq!(fs::read(&destination).unwrap(), b"moved");
        assert!(!source.exists());
    }

    #[test]
    fn remove_recursive_empties_a_directory() {
        let dir = scratch_dir("remove-recursive");
        let target = dir.join("tree");
        fs::create_dir_all(target.join("inner")).unwrap();
        fs::write(target.join("inner/file.txt"), b"x").unwrap();

        remove_path(&target, true).unwrap();

        assert!(!target.exists());
    }

    #[cfg(unix)]
    #[test]
    fn remove_recursive_does_not_follow_a_symlink_into_a_directory() {
        let dir = scratch_dir("remove-symlink");
        let kept = dir.join("kept");
        fs::create_dir(&kept).unwrap();
        fs::write(kept.join("file.txt"), b"keep me").unwrap();
        let link = dir.join("link");
        std::os::unix::fs::symlink(&kept, &link).unwrap();

        remove_path(&link, true).unwrap();

        assert!(!link.exists() && fs::symlink_metadata(&link).is_err());
        assert_eq!(fs::read(kept.join("file.txt")).unwrap(), b"keep me");
    }

    #[test]
    fn stat_reports_the_file_kind() {
        let dir = scratch_dir("stat-kind");
        let file = dir.join("file.txt");
        fs::write(&file, b"x").unwrap();

        let stat = FsStat::from_metadata(&fs::metadata(&file).unwrap());
        let directory_stat = FsStat::from_metadata(&fs::metadata(&dir).unwrap());

        assert_eq!(stat.kind, FS_KIND_REGULAR);
        assert_eq!(stat.size, 1);
        assert_eq!(directory_stat.kind, FS_KIND_DIRECTORY);
    }

    #[test]
    fn disk_space_is_reported() {
        let space = compute_disk_space(&env::temp_dir()).unwrap();

        assert!(space.total_bytes > 0);
        assert!(space.free_bytes <= space.total_bytes);
    }
}
