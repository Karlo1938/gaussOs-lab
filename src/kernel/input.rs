use super::LINE_LIMIT;

#[derive(Debug, PartialEq)]
pub enum Event<'a> {
    Echo(u8),
    Backspace,
    Cancel,
    Submit(&'a str),
    Overflow,
    Ignore,
}

pub struct Input {
    bytes: [u8; LINE_LIMIT],
    len: usize,
    cr: bool,
    overflow: bool,
    escape: bool,
}

impl Input {
    pub fn new() -> Self {
        Self {
            bytes: [0; LINE_LIMIT],
            len: 0,
            cr: false,
            overflow: false,
            escape: false,
        }
    }

    pub fn push(&mut self, byte: u8) -> Event<'_> {
        let last_cr = self.cr;
        self.cr = byte == b'\r';
        match byte {
            b'\n' if last_cr => Event::Ignore,
            3 | 21 => {
                self.len = 0;
                self.overflow = false;
                self.escape = false;
                Event::Cancel
            }
            b'\r' | b'\n' => {
                let len = core::mem::take(&mut self.len);
                self.escape = false;
                if core::mem::take(&mut self.overflow) {
                    return Event::Overflow;
                }
                Event::Submit(core::str::from_utf8(&self.bytes[..len]).unwrap())
            }
            _ if self.overflow => Event::Ignore,
            27 => {
                self.escape = true;
                Event::Ignore
            }
            _ if self.escape => {
                if byte.is_ascii_alphabetic() || byte == b'~' {
                    self.escape = false;
                }
                Event::Ignore
            }
            8 | 127 if self.len > 0 => {
                self.len -= 1;
                Event::Backspace
            }
            128..=255 | 9 => {
                self.overflow = true;
                Event::Ignore
            }
            32..=126 if self.len == LINE_LIMIT => {
                self.overflow = true;
                Event::Ignore
            }
            32..=126 => {
                self.bytes[self.len] = byte;
                self.len += 1;
                Event::Echo(byte)
            }
            _ => Event::Ignore,
        }
    }
}

#[test]
fn editing_arrows_and_crlf() {
    let mut keys = Input::new();
    for &byte in b"helx\x7fp\x1b[A" {
        keys.push(byte);
    }
    assert_eq!(keys.push(13), Event::Submit("help"));
    assert_eq!(keys.push(10), Event::Ignore);
    keys.push(b'x');
    assert_eq!(keys.push(21), Event::Cancel);
    assert_eq!(keys.push(10), Event::Submit(""));
}

#[test]
fn overflow_never_executes_a_partial_command() {
    let mut keys = Input::new();
    for _ in 0..=LINE_LIMIT {
        keys.push(b'x');
    }
    assert_eq!(keys.push(10), Event::Overflow);
    assert_eq!(keys.push(b'y'), Event::Echo(b'y'));
    assert_eq!(keys.push(10), Event::Submit("y"));
}
