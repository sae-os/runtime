//! `<search.h>`: hash tables of a fixed size, and `<utmp.h>`.

#![allow(dead_code)]

use crate::c::{calloc, free, strcmp};
use crate::errno::{Errno, set_errno};
use core::ffi::{CStr, c_char, c_int, c_short, c_uint, c_void};
use core::ptr;
use saeos_c_api_macros::c_api;

#[c_api(header = "search.h", name = "ENTRY", typedef)]
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SearchEntry {
    pub key: *mut c_char,
    pub data: *mut c_void,
}

#[c_api(header = "search.h", name = "hsearch_data")]
#[repr(C)]
pub struct HashTable {
    /// `size` entries, free ones with a null key.
    pub table: *mut SearchEntry,
    pub size: c_uint,
    pub filled: c_uint,
}

#[c_api(header = "search.h")]
pub const FIND: c_int = 0;
#[c_api(header = "search.h")]
pub const ENTER: c_int = 1;

/// Make a table for at least `count` entries. Returns 0 on failure.
#[c_api(header = "search.h")]
pub unsafe extern "C" fn hcreate_r(count: usize, table: *mut HashTable) -> c_int {
    let size = u32::try_from(count.max(1))
        .ok()
        .and_then(u32::checked_next_power_of_two);
    let Some(size) = size else {
        set_errno(Errno::ENOMEM);
        return 0;
    };
    let entries = calloc(size as usize, size_of::<SearchEntry>()).cast::<SearchEntry>();
    if entries.is_null() {
        return 0;
    }
    unsafe {
        table.write(HashTable {
            table: entries,
            size,
            filled: 0,
        });
    }
    1
}

#[c_api(header = "search.h")]
pub unsafe extern "C" fn hdestroy_r(table: *mut HashTable) {
    unsafe {
        free((*table).table.cast());
        table.write(HashTable {
            table: ptr::null_mut(),
            size: 0,
            filled: 0,
        });
    }
}

/// Find the entry with the key of `item`, or add `item` if `action` is
/// `ENTER`. Returns 0 on failure.
#[c_api(header = "search.h")]
pub unsafe extern "C" fn hsearch_r(
    item: SearchEntry,
    action: c_int,
    result: *mut *mut SearchEntry,
    table: *mut HashTable,
) -> c_int {
    let table = unsafe { &mut *table };
    // FNV-1a.
    let hash = unsafe { CStr::from_ptr(item.key) }
        .to_bytes()
        .iter()
        .fold(0x811c_9dc5u32, |hash, &byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        });
    for step in 0..table.size {
        let index = hash.wrapping_add(step) & (table.size - 1);
        let entry = unsafe { table.table.add(index as usize) };
        let key = unsafe { (*entry).key };
        if key.is_null() {
            if action != ENTER {
                break;
            }
            unsafe {
                entry.write(item);
                result.write(entry);
            }
            table.filled += 1;
            return 1;
        }
        if unsafe { strcmp(key, item.key) } == 0 {
            unsafe { result.write(entry) };
            return 1;
        }
    }
    unsafe { result.write(ptr::null_mut()) };
    set_errno(if action == ENTER {
        Errno::ENOMEM
    } else {
        Errno::ESRCH
    });
    0
}

#[c_api(header = "utmp.h", name = "exit_status")]
#[repr(C)]
pub struct ExitStatus {
    pub e_termination: c_short,
    pub e_exit: c_short,
}

#[c_api(header = "utmp.h", name = "__saeos_utmp_time")]
#[repr(C)]
pub struct UtmpTime {
    pub tv_sec: c_int,
    pub tv_usec: c_int,
}

/// A login record, as in glibc.
#[c_api(header = "utmp.h", name = "utmp")]
#[repr(C)]
pub struct Utmp {
    pub ut_type: c_short,
    pub ut_pid: c_int,
    pub ut_line: [c_char; 32],
    pub ut_id: [c_char; 4],
    pub ut_user: [c_char; 32],
    pub ut_host: [c_char; 256],
    pub ut_exit: ExitStatus,
    pub ut_session: c_int,
    pub ut_tv: UtmpTime,
    pub ut_addr_v6: [c_int; 4],
    pub __reserved: [c_char; 20],
}

#[c_api(header = "utmp.h")]
pub const EMPTY: c_int = 0;
#[c_api(header = "utmp.h")]
pub const RUN_LVL: c_int = 1;
#[c_api(header = "utmp.h")]
pub const BOOT_TIME: c_int = 2;
#[c_api(header = "utmp.h")]
pub const NEW_TIME: c_int = 3;
#[c_api(header = "utmp.h")]
pub const OLD_TIME: c_int = 4;
#[c_api(header = "utmp.h")]
pub const INIT_PROCESS: c_int = 5;
#[c_api(header = "utmp.h")]
pub const LOGIN_PROCESS: c_int = 6;
#[c_api(header = "utmp.h")]
pub const USER_PROCESS: c_int = 7;
#[c_api(header = "utmp.h")]
pub const DEAD_PROCESS: c_int = 8;

#[c_api(header = "utmp.h")]
pub extern "C" fn setutent() {}

/// SaeOS keeps no login records, so there is never one to return.
#[c_api(header = "utmp.h")]
pub extern "C" fn getutent() -> *mut Utmp {
    ptr::null_mut()
}

#[c_api(header = "utmp.h")]
pub extern "C" fn endutent() {}
