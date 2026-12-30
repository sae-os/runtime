//! Shell patterns, as `glob` matches them.

fn next_char(text: &[u8]) -> Option<(u32, usize)> {
    let length = match *text.first()? {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => 1,
    };
    let decoded = text
        .get(..length)
        .and_then(|bytes| core::str::from_utf8(bytes).ok())
        .and_then(|text| text.chars().next());
    // A byte that is not UTF-8 counts as one character and equals only itself.
    Some(decoded.map_or((0x11_0000 + u32::from(text[0]), 1), |c| {
        (u32::from(c), length)
    }))
}

fn class_contains(name: &[u8], c: u32) -> bool {
    let Some(c) = char::from_u32(c) else {
        return false;
    };
    match name {
        b"alnum" => c.is_alphanumeric(),
        b"alpha" => c.is_alphabetic(),
        b"blank" => c == ' ' || c == '\t',
        b"cntrl" => c.is_control(),
        b"digit" => c.is_ascii_digit(),
        b"graph" => !c.is_control() && !c.is_whitespace(),
        b"lower" => c.is_lowercase(),
        b"print" => !c.is_control(),
        b"punct" => c.is_ascii_punctuation(),
        b"space" => c.is_whitespace(),
        b"upper" => c.is_uppercase(),
        b"xdigit" => c.is_ascii_hexdigit(),
        _ => false,
    }
}

/// Match `c` against the set after a `[`. Returns the result and the length of
/// the set with its `]`, or `None` if no `]` ends it.
fn set_matches(set: &[u8], c: u32, escape: bool) -> Option<(bool, usize)> {
    let inverted = matches!(set.first(), Some(b'!' | b'^'));
    let start = usize::from(inverted);
    let mut at = start;
    let mut found = false;
    loop {
        let rest = set.get(at..)?;
        match *rest.first()? {
            b']' if at > start => return Some((found != inverted, at + 1)),
            b'[' if rest.get(1) == Some(&b':') => {
                if let Some(end) = rest[2..].windows(2).position(|pair| pair == b":]") {
                    found |= class_contains(&rest[2..2 + end], c);
                    at += end + 4;
                    continue;
                }
            }
            _ => {}
        }
        let character = |at: &mut usize| {
            *at += usize::from(escape && set.get(*at) == Some(&b'\\'));
            let (c, length) = next_char(set.get(*at..)?)?;
            *at += length;
            Some(c)
        };
        let first = character(&mut at)?;
        let is_range = set.get(at) == Some(&b'-') && set.get(at + 1).is_some_and(|&b| b != b']');
        let last = if is_range {
            at += 1;
            character(&mut at)?
        } else {
            first
        };
        found |= (first..=last).contains(&c);
    }
}

/// Whether all of `name`, which has no `/`, matches `pattern`. With `escape`, a
/// backslash makes the next character ordinary.
pub fn matches(pattern: &[u8], name: &[u8], escape: bool) -> bool {
    let (mut p, mut n) = (0, 0);
    // After the last star, and where in the name to go on if the rest fails.
    let mut star = None;
    loop {
        let step = match (pattern.get(p), next_char(&name[n..])) {
            (None, None) => return true,
            (Some(b'*'), _) => {
                p += 1;
                star = Some((p, n));
                continue;
            }
            (Some(b'?'), Some((_, length))) => Some((1, length)),
            (Some(b'['), Some((c, length))) => match set_matches(&pattern[p + 1..], c, escape) {
                Some((matched, set)) => matched.then_some((1 + set, length)),
                None => (c == u32::from(b'[')).then_some((1, length)),
            },
            (Some(&first), Some(_)) => {
                let skip = usize::from(escape && first == b'\\' && p + 1 < pattern.len());
                (pattern[p + skip] == name[n]).then_some((skip + 1, 1))
            }
            _ => None,
        };
        if let Some((pattern_step, name_step)) = step {
            p += pattern_step;
            n += name_step;
        } else if let Some((after, from)) = star
            && let Some((_, length)) = next_char(&name[from..])
        {
            star = Some((after, from + length));
            (p, n) = (after, from + length);
        } else {
            return false;
        }
    }
}

/// Whether `text` needs matching at all.
pub fn is_pattern(text: &[u8], escape: bool) -> bool {
    let mut bytes = text.iter();
    while let Some(byte) = bytes.next() {
        match byte {
            b'*' | b'?' | b'[' => return true,
            b'\\' if escape => {
                bytes.next();
            }
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{is_pattern, matches};

    #[test]
    fn stars_and_questions() {
        for (pattern, name, expected) in [
            ("*", "", true),
            ("*.conf", "a.conf", true),
            ("*.conf", "a.conf.bak", false),
            ("a*b*c", "aXbYbZc", true),
            ("a*b*c", "aXbYbZ", false),
            ("**a", "bba", true),
            ("?", "\u{e9}", true),
            ("??", "\u{e9}", false),
            ("?", "", false),
            ("", "a", false),
            ("\u{e9}*", "\u{e9}a", true),
        ] {
            assert_eq!(
                matches(pattern.as_bytes(), name.as_bytes(), true),
                expected,
                "{pattern} {name}"
            );
        }
        assert!(matches(b"?", b"\xff", true));
    }

    #[test]
    fn sets() {
        for (pattern, name, expected) in [
            ("[abc]", "b", true),
            ("[!abc]", "b", false),
            ("[^a-c]x", "dx", true),
            ("[]a]", "]", true),
            ("[!]a]", "]", false),
            ("[a-]", "-", true),
            ("[[:digit:]x]", "7", true),
            ("[[:upper:]]", "a", false),
            ("[\u{e9}-\u{ef}]", "\u{ea}", true),
            ("[a", "[a", true),
            ("[a", "a", false),
            ("[\\]]", "]", true),
            ("*[0-9].c", "foo12.c", true),
        ] {
            assert_eq!(
                matches(pattern.as_bytes(), name.as_bytes(), true),
                expected,
                "{pattern} {name}"
            );
        }
    }

    #[test]
    fn escapes() {
        assert!(matches(b"\\*", b"*", true));
        assert!(!matches(b"\\*", b"a", true));
        assert!(matches(b"\\*", b"\\a", false));
        assert!(!is_pattern(b"a\\*b", true));
        assert!(is_pattern(b"a\\*b", false));
        assert!(is_pattern(b"[a]", true));
    }
}
