/// A decoded key report.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Up,
    Down,
    Right,
    Left,
    Home,
    End,
    Delete,
    /// Any other complete report (F-keys, PgUp, Insert, ...): consumed.
    Other,
}

/// Result of feeding one byte to the parser.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Esc {
    /// Not part of a key report: the caller handles the byte.
    Pass,
    /// Swallowed (head or middle of a key report, or an ESC-prefixed
    /// byte that is dropped).
    Eaten,
    /// A complete key report.
    Key(Key),
}

/// ESC / CSI (`ESC [`) / SS3 (`ESC O`) recogniser.
///
/// CR, LF and ^C inside an unfinished report abandon it and pass
/// through: a lone ESC must never swallow the Enter that follows.
#[derive(Clone, Copy)]
pub struct EscParser {
    state: u8, // 0 idle, 1 after ESC, 2 CSI, 3 SS3
    param: u16,
}

impl EscParser {
    pub const fn new() -> Self {
        EscParser { state: 0, param: 0 }
    }

    pub fn active(&self) -> bool {
        self.state != 0
    }

    pub fn feed(&mut self, byte: u8) -> Esc {
        if self.state == 0 {
            if byte == 0x1b {
                self.state = 1;
                return Esc::Eaten;
            }
            return Esc::Pass;
        }
        if matches!(byte, 0x0d | 0x0a | 0x03) {
            self.state = 0;
            return Esc::Pass;
        }
        if byte == 0x1b {
            self.state = 1;
            return Esc::Eaten;
        }
        match self.state {
            1 => {
                match byte {
                    b'[' => {
                        self.state = 2;
                        self.param = 0;
                    }
                    b'O' => self.state = 3,
                    _ => self.state = 0, // Alt-<key>: dropped
                }
                Esc::Eaten
            }
            2 => match byte {
                b'0'..=b'9' => {
                    self.param = self.param.saturating_mul(10).saturating_add((byte - b'0') as u16);
                    Esc::Eaten
                }
                0x40..=0x7e => {
                    self.state = 0;
                    Esc::Key(match byte {
                        b'A' => Key::Up,
                        b'B' => Key::Down,
                        b'C' => Key::Right,
                        b'D' => Key::Left,
                        b'H' => Key::Home,
                        b'F' => Key::End,
                        b'~' => match self.param {
                            1 | 7 => Key::Home,
                            4 | 8 => Key::End,
                            3 => Key::Delete,
                            _ => Key::Other,
                        },
                        _ => Key::Other,
                    })
                }
                _ => Esc::Eaten, // ';' ':' and intermediates
            },
            _ => {
                if (0x40..=0x7e).contains(&byte) {
                    self.state = 0;
                    Esc::Key(match byte {
                        b'A' => Key::Up,
                        b'B' => Key::Down,
                        b'C' => Key::Right,
                        b'D' => Key::Left,
                        b'H' => Key::Home,
                        b'F' => Key::End,
                        _ => Key::Other,
                    })
                } else {
                    Esc::Eaten
                }
            }
        }
    }
}

impl Default for EscParser {
    fn default() -> Self {
        Self::new()
    }
}
