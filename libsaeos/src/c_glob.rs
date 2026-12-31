//! `<glob.h>`: find files by a shell pattern.

use crate::c::{free, getenv, malloc, realloc, strcmp};
use crate::c_fs::{closedir, lstat, opendir, readdir, stat};
use crate::c_process::getpwnam;
use crate::c_types::{S_IFDIR, S_IFMT, Stat};
use crate::errno::{Errno, errno};
use crate::pattern::{is_pattern, matches};
use alloc::vec::Vec;
use core::ffi::{CStr, c_char, c_int};
use core::{mem, ptr};
use saeos_c_api_macros::c_api;

#[c_api(header = "glob.h", name = "glob_t", typedef)]
#[repr(C)]
pub struct Glob {
    /// The matches in `gl_pathv`, which a null pointer follows.
    pub gl_pathc: usize,
    pub gl_pathv: *mut *mut c_char,
    /// Null pointers before the matches, with `GLOB_DOOFFS`.
    pub gl_offs: usize,
}

#[c_api(header = "glob.h")]
pub const GLOB_ERR: c_int = 0x1;
#[c_api(header = "glob.h")]
pub const GLOB_MARK: c_int = 0x2;
#[c_api(header = "glob.h")]
pub const GLOB_NOSORT: c_int = 0x4;
#[c_api(header = "glob.h")]
pub const GLOB_DOOFFS: c_int = 0x8;
#[c_api(header = "glob.h")]
pub const GLOB_NOCHECK: c_int = 0x10;
#[c_api(header = "glob.h")]
pub const GLOB_APPEND: c_int = 0x20;
#[c_api(header = "glob.h")]
pub const GLOB_NOESCAPE: c_int = 0x40;
/// Replace a leading `~` or `~user` with the home directory.
#[c_api(header = "glob.h")]
pub const GLOB_TILDE: c_int = 0x1000;
#[c_api(header = "glob.h")]
pub const GLOB_NOSPACE: c_int = 1;
#[c_api(header = "glob.h")]
pub const GLOB_ABORTED: c_int = 2;
#[c_api(header = "glob.h")]
pub const GLOB_NOMATCH: c_int = 3;

type OnError = Option<unsafe extern "C" fn(*const c_char, c_int) -> c_int>;

struct Search {
    flags: c_int,
    on_error: OnError,
    /// Paths with their null byte.
    found: Vec<Vec<u8>>,
}

fn terminated(path: &[u8]) -> Vec<u8> {
    let mut path = path.to_vec();
    path.push(0);
    path
}

impl Search {
    fn escape(&self) -> bool {
        self.flags & GLOB_NOESCAPE == 0
    }

    fn add(&mut self, path: &[u8]) {
        let mut path = terminated(path);
        let mut info: Stat = unsafe { mem::zeroed() };
        if unsafe { lstat(path.as_ptr().cast(), &mut info) } != 0 {
            return;
        }
        if self.flags & GLOB_MARK != 0
            && path[path.len() - 2] != b'/'
            && unsafe { stat(path.as_ptr().cast(), &mut info) } == 0
            && info.st_mode & S_IFMT == S_IFDIR
        {
            path.insert(path.len() - 1, b'/');
        }
        self.found.push(path);
    }

    /// Match `pattern` below `path`, which is empty or ends with a slash.
    fn expand(&mut self, path: &mut Vec<u8>, mut pattern: &[u8]) -> Result<(), ()> {
        let start = path.len();
        while !pattern.is_empty() {
            let slashes = pattern.iter().take_while(|&&byte| byte == b'/').count();
            let end = pattern[slashes..]
                .iter()
                .position(|&byte| byte == b'/')
                .map_or(pattern.len(), |end| slashes + end);
            path.extend_from_slice(&pattern[..slashes]);
            let part = &pattern[slashes..end];
            pattern = &pattern[end..];
            if is_pattern(part, self.escape()) {
                let result = self.expand_directory(path, part, pattern);
                path.truncate(start);
                return result;
            }
            let mut bytes = part.iter();
            while let Some(&byte) = bytes.next() {
                let escaped = byte == b'\\' && self.escape();
                path.push(if escaped {
                    *bytes.next().unwrap_or(&byte)
                } else {
                    byte
                });
            }
        }
        if !path.is_empty() {
            self.add(path);
        }
        path.truncate(start);
        Ok(())
    }

    fn expand_directory(&mut self, path: &mut Vec<u8>, part: &[u8], rest: &[u8]) -> Result<(), ()> {
        let name = terminated(if path.is_empty() { b"." } else { path });
        let directory = unsafe { opendir(name.as_ptr().cast()) };
        if directory.is_null() {
            let error = errno();
            if error == Errno::ENOENT || error == Errno::ENOTDIR {
                return Ok(());
            }
            let stop = self.on_error.is_some_and(
                |report| unsafe { report(name.as_ptr().cast(), error.0 as c_int) } != 0,
            );
            return if stop || self.flags & GLOB_ERR != 0 {
                Err(())
            } else {
                Ok(())
            };
        }
        // Close the directory before going deeper.
        let mut names = Vec::new();
        loop {
            let entry = unsafe { readdir(directory) };
            if entry.is_null() {
                break;
            }
            let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) }.to_bytes();
            let hidden = name[0] == b'.' && !part.starts_with(b".") && !part.starts_with(b"\\.");
            if !hidden && matches(part, name, self.escape()) {
                names.push(name.to_vec());
            }
        }
        unsafe { closedir(directory) };
        let length = path.len();
        for name in names {
            path.extend_from_slice(&name);
            let result = self.expand(path, rest);
            path.truncate(length);
            result?;
        }
        Ok(())
    }
}

/// The path with the home directory in place of `~`, if there is one.
fn expand_tilde(pattern: &[u8], escape: bool) -> Option<Vec<u8>> {
    let rest = pattern.strip_prefix(b"~")?;
    let end = rest
        .iter()
        .position(|&byte| byte == b'/')
        .unwrap_or(rest.len());
    let home = if end == 0 {
        unsafe { getenv(c"HOME".as_ptr()) }.cast_const()
    } else {
        let user = unsafe { getpwnam(terminated(&rest[..end]).as_ptr().cast()) };
        if user.is_null() {
            ptr::null()
        } else {
            unsafe { (*user).pw_dir }.cast_const()
        }
    };
    if home.is_null() {
        return None;
    }
    let mut path = Vec::new();
    for &byte in unsafe { CStr::from_ptr(home) }.to_bytes() {
        if escape && matches!(byte, b'*' | b'?' | b'[' | b'\\') {
            path.push(b'\\');
        }
        path.push(byte);
    }
    path.extend_from_slice(&rest[end..]);
    Some(path)
}

/// Append `paths` to the matches of `output`.
unsafe fn store(output: &mut Glob, offset: usize, paths: &[Vec<u8>]) -> c_int {
    let old = output.gl_pathc;
    let slots = offset + old + paths.len() + 1;
    let list = unsafe { realloc(output.gl_pathv.cast(), slots * size_of::<*mut c_char>()) };
    if list.is_null() {
        return GLOB_NOSPACE;
    }
    let list = list.cast::<*mut c_char>();
    output.gl_pathv = list;
    if old == 0 {
        for slot in 0..offset {
            unsafe { list.add(slot).write(ptr::null_mut()) };
        }
    }
    for path in paths {
        let copy = malloc(path.len()).cast::<u8>();
        let slot = unsafe { list.add(offset + output.gl_pathc) };
        unsafe { slot.write(copy.cast()) };
        if copy.is_null() {
            return GLOB_NOSPACE;
        }
        unsafe { copy.copy_from_nonoverlapping(path.as_ptr(), path.len()) };
        output.gl_pathc += 1;
    }
    unsafe { list.add(offset + output.gl_pathc).write(ptr::null_mut()) };
    0
}

#[c_api(header = "glob.h")]
pub unsafe extern "C" fn glob(
    pattern: *const c_char,
    flags: c_int,
    errfunc: Option<unsafe extern "C" fn(*const c_char, c_int) -> c_int>,
    pglob: *mut Glob,
) -> c_int {
    let output = unsafe { &mut *pglob };
    let original = unsafe { CStr::from_ptr(pattern) }.to_bytes();
    let offset = if flags & GLOB_DOOFFS != 0 {
        output.gl_offs
    } else {
        0
    };
    if flags & GLOB_APPEND == 0 {
        output.gl_pathc = 0;
        output.gl_pathv = ptr::null_mut();
        output.gl_offs = offset;
    }
    let mut search = Search {
        flags,
        on_error: errfunc,
        found: Vec::new(),
    };
    let expanded = (flags & GLOB_TILDE != 0)
        .then(|| expand_tilde(original, search.escape()))
        .flatten();
    let result = search.expand(&mut Vec::new(), expanded.as_deref().unwrap_or(original));
    if flags & GLOB_NOSORT == 0 {
        search.found.sort_unstable_by(|left, right| {
            unsafe { strcmp(left.as_ptr().cast(), right.as_ptr().cast()) }.cmp(&0)
        });
    }
    let nothing = result.is_ok() && search.found.is_empty();
    if nothing && flags & GLOB_NOCHECK != 0 {
        search.found.push(terminated(original));
    }
    let stored = unsafe { store(output, offset, &search.found) };
    match result {
        Err(()) => GLOB_ABORTED,
        Ok(()) if stored == 0 && nothing && flags & GLOB_NOCHECK == 0 => GLOB_NOMATCH,
        Ok(()) => stored,
    }
}

#[c_api(header = "glob.h")]
pub unsafe extern "C" fn globfree(pglob: *mut Glob) {
    let output = unsafe { &mut *pglob };
    if !output.gl_pathv.is_null() {
        for index in 0..output.gl_pathc {
            unsafe { free((*output.gl_pathv.add(output.gl_offs + index)).cast()) };
        }
        unsafe { free(output.gl_pathv.cast()) };
    }
    output.gl_pathc = 0;
    output.gl_pathv = ptr::null_mut();
}
