//! The kernel log: reading `/dev/kmsg`, and `syslog(2)`.
use crate::errno::check;
use crate::io::File;
pub use crate::klog_parse::Record;
use crate::{Errno, Result, raw};
use alloc::string::String;

const CLEAR: i32 = 5;
const CONSOLE_LEVEL: i32 = 8;

/// Longer than any record.
const MAX_RECORD: usize = 8192;

/// # Safety
/// For the actions that fill a buffer, `buffer` must be writable for `length`
/// bytes.
pub(crate) unsafe fn syslog(action: i32, buffer: *mut u8, length: i32) -> i64 {
    unsafe { raw::syscall3(raw::nr::SYSLOG, action as u64, buffer as u64, length as u64) }
}

/// Hide everything logged so far from new readers.
pub fn clear() -> Result<()> {
    check(unsafe { syslog(CLEAR, core::ptr::null_mut(), 0) }).map(|_| ())
}

/// Print only messages below `level` (1 to 8) on the console.
pub fn set_console_level(level: u8) -> Result<()> {
    check(unsafe { syslog(CONSOLE_LEVEL, core::ptr::null_mut(), i32::from(level)) }).map(|_| ())
}

/// Reads the messages logged since the last [`clear`].
pub struct Reader {
    file: File,
    buffer: [u8; MAX_RECORD],
}

impl Reader {
    /// With `follow`, reading waits for new messages at the end.
    pub fn open(follow: bool) -> Result<Self> {
        const SEEK_DATA: u32 = 3;
        let file = if follow {
            File::open("/dev/kmsg")?
        } else {
            File::open_nonblocking("/dev/kmsg")?
        };
        check(raw::lseek(file.fd(), 0, SEEK_DATA))?;
        Ok(Self {
            file,
            buffer: [0; MAX_RECORD],
        })
    }

    /// The next message, or `None` at the end. Messages that were overwritten
    /// before they could be read are skipped.
    pub fn next_record(&mut self) -> Result<Option<Record>> {
        loop {
            match self.file.read(&mut self.buffer) {
                Ok(count) => {
                    let line = String::from_utf8_lossy(&self.buffer[..count]);
                    return crate::klog_parse::record(&line).map(Some).ok_or(Errno::EIO);
                }
                Err(Errno::EPIPE | Errno::EINTR) => {}
                Err(Errno::EAGAIN) => return Ok(None),
                Err(error) => return Err(error),
            }
        }
    }
}
