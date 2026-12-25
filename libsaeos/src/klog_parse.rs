//! The record format of `/dev/kmsg`: `priority,seq,usec,flags[,...];text`,
//! where unprintable bytes of the text are `\xNN`.
use alloc::{string::String, vec::Vec};

#[derive(Debug, PartialEq, Eq)]
pub struct Record {
    /// 0 (emergency) to 7 (debug).
    pub level: u8,
    pub sequence: u64,
    /// Since boot.
    pub microseconds: u64,
    /// `T<task>` or `C<cpu>`; may be missing.
    pub caller: Option<String>,
    pub text: String,
}

pub fn record(line: &str) -> Option<Record> {
    let (header, text) = line.split_once(';')?;
    let mut fields = header.split(',');
    let priority: u32 = fields.next()?.parse().ok()?;
    Some(Record {
        level: (priority & 7) as u8,
        sequence: fields.next()?.parse().ok()?,
        microseconds: fields.next()?.parse().ok()?,
        caller: fields
            .find_map(|field| field.strip_prefix("caller="))
            .map(String::from),
        // Lines after the first would be `KEY=value` properties.
        text: unescape(text.lines().next().unwrap_or("")),
    })
}

/// Undo `\xNN`, except for control characters that could drive a terminal.
fn unescape(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, tail @ ..] = rest {
        let escaped = match tail {
            [b'x', high, low, ..] if *first == b'\\' => digit(*high)
                .zip(digit(*low))
                .map(|(high, low)| high << 4 | low)
                .filter(|byte| !byte.is_ascii_control() || matches!(byte, b'\n' | b'\t')),
            _ => None,
        };
        bytes.push(escaped.unwrap_or(*first));
        rest = if escaped.is_some() { &tail[3..] } else { tail };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn digit(byte: u8) -> Option<u8> {
    char::from(byte).to_digit(16).map(|digit| digit as u8)
}
