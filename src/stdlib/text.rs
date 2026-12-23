//! Text operations whose exact behaviour the C runtime repeats.
use super::error;

/// `-?[0-9]+`. Syntax is decided before range.
pub fn parse_i64(text: &str) -> Result<i64, i64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(error::PARSE_SYNTAX);
    }
    text.parse().map_err(|_| error::PARSE_RANGE)
}

pub fn from_scalars(codes: &[i64]) -> Result<String, i64> {
    codes
        .iter()
        .map(|code| {
            u32::try_from(*code)
                .ok()
                .and_then(char::from_u32)
                .ok_or(error::NOT_UTF8)
        })
        .collect()
}

pub fn slice_bytes(text: &str, start: i64, end: i64) -> Result<&str, i64> {
    if start < 0 || end < start || end > text.len() as i64 {
        return Err(error::SLICE_RANGE);
    }
    text.get(start as usize..end as usize)
        .ok_or(error::SLICE_BOUNDARY)
}

/// Splits at LF or CRLF. A final break does not open an empty line.
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split_terminator('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
}

pub fn split<'a>(text: &'a str, separator: &str) -> Vec<&'a str> {
    if separator.is_empty() {
        vec![text]
    } else {
        text.split(separator).collect()
    }
}

/// Fills with spaces up to `width` scalars.
pub fn pad(text: &str, width: i64, at_start: bool) -> String {
    let missing = width.saturating_sub(text.chars().count() as i64);
    let fill = " ".repeat(usize::try_from(missing).unwrap_or(0));
    if at_start {
        fill + text
    } else {
        text.to_owned() + &fill
    }
}

fn shift(c: u32, by: i32) -> char {
    c.checked_add_signed(by)
        .and_then(char::from_u32)
        .expect("closed case table")
}

/// One to one upper case for Latin, basic Greek and Cyrillic. The rest of
/// Unicode is left alone so that both back ends agree without its tables.
pub fn upper(ch: char) -> char {
    let c = u32::from(ch);
    match c {
        0x61..=0x7A | 0xE0..=0xF6 | 0xF8..=0xFE | 0x430..=0x44F => shift(c, -32),
        0xFF => '\u{178}',
        0x100..=0x12F | 0x132..=0x137 | 0x14A..=0x177 if c % 2 == 1 => shift(c, -1),
        0x139..=0x148 | 0x179..=0x17E if c.is_multiple_of(2) => shift(c, -1),
        0x3AC => '\u{386}',
        0x3AD..=0x3AF => shift(c, -37),
        0x3C2 => '\u{3A3}',
        0x3B1..=0x3CB => shift(c, -32),
        0x3CC => '\u{38C}',
        0x3CD | 0x3CE => shift(c, -63),
        0x450..=0x45F => shift(c, -80),
        _ => ch,
    }
}

pub fn lower(ch: char) -> char {
    let c = u32::from(ch);
    match c {
        0x41..=0x5A | 0xC0..=0xD6 | 0xD8..=0xDE | 0x410..=0x42F => shift(c, 32),
        0x178 => '\u{FF}',
        0x100..=0x12F | 0x132..=0x137 | 0x14A..=0x177 if c.is_multiple_of(2) => shift(c, 1),
        0x139..=0x148 | 0x179..=0x17E if c % 2 == 1 => shift(c, 1),
        0x386 => '\u{3AC}',
        0x388..=0x38A => shift(c, 37),
        0x391..=0x3A1 | 0x3A3..=0x3AB => shift(c, 32),
        0x38C => '\u{3CC}',
        0x38E | 0x38F => shift(c, 63),
        0x400..=0x40F => shift(c, 80),
        _ => ch,
    }
}
