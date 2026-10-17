//! Stateful Set-1 decoding. The action catalog owns function-key meaning.
use crate::actions;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Byte(u8),
    Shortcut(u8),
    DocumentNext(bool),
    History(bool),
    Text(crate::text_navigation::Command, bool),
    Navigation(Navigation),
    Edit(Edit),
    SelectEdit(Edit),
    SelectNavigate(Navigation),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Left,
    Right,
    Home,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Navigation {
    Up,
    Down,
    PageUp,
    PageDown,
}

pub struct Keyboard {
    left_shift: bool,
    right_shift: bool,
    left_alt: bool,
    right_alt: bool,
    left_ctrl: bool,
    right_ctrl: bool,
    caps: bool,
    caps_down: bool,
    extended: bool,
    pause_left: u8,
}

impl Keyboard {
    pub const fn new() -> Self {
        Self {
            left_shift: false,
            right_shift: false,
            left_alt: false,
            right_alt: false,
            left_ctrl: false,
            right_ctrl: false,
            caps: false,
            caps_down: false,
            extended: false,
            pause_left: 0,
        }
    }

    pub fn feed(&mut self, raw: u8) -> Option<Key> {
        if self.pause_left != 0 {
            self.pause_left -= 1;
            return None;
        }
        if raw == 0xe1 {
            self.extended = false;
            self.pause_left = 5;
            return None;
        }
        if raw == 0xe0 {
            self.extended = true;
            return None;
        }
        let extended = core::mem::replace(&mut self.extended, false);
        let released = raw & 0x80 != 0;
        let code = raw & 0x7f;
        match (extended, code) {
            (false, 0x2a) => {
                self.left_shift = !released;
                return None;
            }
            (false, 0x36) => {
                self.right_shift = !released;
                return None;
            }
            (false, 0x1d) => {
                self.left_ctrl = !released;
                return None;
            }
            (true, 0x1d) => {
                self.right_ctrl = !released;
                return None;
            }
            (false, 0x38) => {
                self.left_alt = !released;
                return None;
            }
            (true, 0x38) => {
                self.right_alt = !released;
                return None;
            }
            (false, 0x3a) => {
                if !released && !self.caps_down {
                    self.caps = !self.caps;
                }
                self.caps_down = !released;
                return None;
            }
            _ => {}
        }
        if released {
            return None;
        }
        if extended && (self.left_alt || self.right_alt) && matches!(code, 0x4b | 0x4d) {
            return Some(Key::History(code == 0x4d));
        }
        if self.left_ctrl || self.right_ctrl {
            use crate::text_navigation::Command as C;
            let command = match (extended, code) {
                (true, 0x4b) => Some(C::WordLeft),
                (true, 0x4d) => Some(C::WordRight),
                (true, 0x47) => Some(C::Start),
                (true, 0x4f) => Some(C::End),
                (false, 0x0e) => Some(C::DeleteBefore),
                (true, 0x53) => Some(C::DeleteAfter),
                _ => None,
            };
            if let Some(command) = command {
                return Some(Key::Text(command, self.left_shift || self.right_shift));
            }
        }
        if extended {
            let key = match code {
                0x4b => Some(Key::Edit(Edit::Left)),
                0x4d => Some(Key::Edit(Edit::Right)),
                0x47 => Some(Key::Edit(Edit::Home)),
                0x4f => Some(Key::Edit(Edit::End)),
                0x48 => Some(Key::Navigation(Navigation::Up)),
                0x50 => Some(Key::Navigation(Navigation::Down)),
                0x49 => Some(Key::Navigation(Navigation::PageUp)),
                0x51 => Some(Key::Navigation(Navigation::PageDown)),
                0x1c => Some(Key::Byte(b'\n')),
                0x35 => Some(Key::Byte(b'/')),
                0x53 => Some(Key::Byte(0x7f)),
                _ => None,
            };
            return if self.left_shift || self.right_shift {
                match key {
                    Some(Key::Edit(k)) => Some(Key::SelectEdit(k)),
                    Some(Key::Navigation(k)) => Some(Key::SelectNavigate(k)),
                    _ => key,
                }
            } else {
                key
            };
        }
        if code == 0x39 && (self.left_ctrl || self.right_ctrl) {
            return Some(Key::Shortcut(8));
        }
        if code == 0x0f && (self.left_ctrl || self.right_ctrl) {
            return Some(Key::DocumentNext(self.left_shift || self.right_shift));
        }
        if code == 0x0f && (self.left_alt || self.right_alt) {
            return Some(Key::Shortcut(9));
        }
        if let Some(action) = actions::by_scan_code(code) {
            return Some(Key::Shortcut(action.id));
        }
        let shift = self.left_shift || self.right_shift;
        let (plain, shifted) = match code {
            0x02..=0x0d => {
                let at = (code - 0x02) as usize;
                (b"1234567890-="[at], b"!@#$%^&*()_+"[at])
            }
            0x10..=0x19 => {
                let b = b"qwertyuiop"[(code - 0x10) as usize];
                (b, b.to_ascii_uppercase())
            }
            0x1e..=0x26 => {
                let b = b"asdfghjkl"[(code - 0x1e) as usize];
                (b, b.to_ascii_uppercase())
            }
            0x2c..=0x32 => {
                let b = b"zxcvbnm"[(code - 0x2c) as usize];
                (b, b.to_ascii_uppercase())
            }
            0x1a => (b'[', b'{'),
            0x1b => (b']', b'}'),
            0x27 => (b';', b':'),
            0x28 => (b'\'', b'"'),
            0x29 => (b'`', b'~'),
            0x2b => (b'\\', b'|'),
            0x33 => (b',', b'<'),
            0x34 => (b'.', b'>'),
            0x35 => (b'/', b'?'),
            0x39 => (b' ', b' '),
            0x1c => (b'\n', b'\n'),
            0x0e => (0x08, 0x08),
            0x0f => (b'\t', b'\t'),
            0x01 => (0x1b, 0x1b),
            _ => return None,
        };
        let byte = if plain.is_ascii_lowercase() {
            if shift ^ self.caps { shifted } else { plain }
        } else if shift {
            shifted
        } else {
            plain
        };
        if (self.left_ctrl || self.right_ctrl) && plain.is_ascii_lowercase() {
            return Some(Key::Byte(plain & 0x1f));
        }
        Some(Key::Byte(byte))
    }
}

pub fn shortcut(number: u8) -> &'static [u8] {
    actions::input(number)
}
