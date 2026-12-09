//! Console keyboard map: PS/2 Set-1 make-code -> character.
//!
//! Pure function with no guest dependencies so host tests can pin it via
//! `#[path]` import (same pattern as `grant_sources.rs`). Source of truth
//! for the guest keyboard driver in `main.rs`.
//!
//! Shell commands are lowercase, so letters map to lowercase. Backspace
//! (make code `0x0E`) maps to `'\x08'`, which `shell_main` already erases
//! from the command buffer. Release codes (`0x80` bit set) never reach this
//! function — the keyboard driver filters them — and unmapped make codes
//! return `None` so the driver logs them as unknown instead of injecting
//! bytes into the shell.

/// Translate a PS/2 Set-1 make code to the character it types.
///
/// Returns `None` for unmapped codes (caller logs them as unknown keys).
pub(crate) fn scancode_to_char(scancode: u8) -> Option<char> {
    match scancode {
        0x1E => Some('a'),
        0x30 => Some('b'),
        0x2E => Some('c'),
        0x20 => Some('d'),
        0x12 => Some('e'),
        0x21 => Some('f'),
        0x22 => Some('g'),
        0x23 => Some('h'),
        0x17 => Some('i'),
        0x24 => Some('j'),
        0x25 => Some('k'),
        0x26 => Some('l'),
        0x32 => Some('m'),
        0x31 => Some('n'),
        0x18 => Some('o'),
        0x19 => Some('p'),
        0x10 => Some('q'),
        0x13 => Some('r'),
        0x1F => Some('s'),
        0x14 => Some('t'),
        0x16 => Some('u'),
        0x2F => Some('v'),
        0x11 => Some('w'),
        0x2D => Some('x'),
        0x15 => Some('y'),
        0x2C => Some('z'),
        0x02 => Some('1'),
        0x03 => Some('2'),
        0x04 => Some('3'),
        0x05 => Some('4'),
        0x06 => Some('5'),
        0x07 => Some('6'),
        0x08 => Some('7'),
        0x09 => Some('8'),
        0x0A => Some('9'),
        0x0B => Some('0'),
        0x39 => Some(' '),
        0x1C => Some('\n'),
        0x0E => Some('\x08'),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::scancode_to_char;

    #[test]
    fn letters_map_to_lowercase() {
        let cases: [(u8, char); 26] = [
            (0x1E, 'a'),
            (0x30, 'b'),
            (0x2E, 'c'),
            (0x20, 'd'),
            (0x12, 'e'),
            (0x21, 'f'),
            (0x22, 'g'),
            (0x23, 'h'),
            (0x17, 'i'),
            (0x24, 'j'),
            (0x25, 'k'),
            (0x26, 'l'),
            (0x32, 'm'),
            (0x31, 'n'),
            (0x18, 'o'),
            (0x19, 'p'),
            (0x10, 'q'),
            (0x13, 'r'),
            (0x1F, 's'),
            (0x14, 't'),
            (0x16, 'u'),
            (0x2F, 'v'),
            (0x11, 'w'),
            (0x2D, 'x'),
            (0x15, 'y'),
            (0x2C, 'z'),
        ];
        for (scancode, expected) in cases {
            assert_eq!(scancode_to_char(scancode), Some(expected), "scancode {scancode:#04X}");
        }
    }

    #[test]
    fn digits_space_and_enter_map() {
        let cases: [(u8, char); 12] = [
            (0x02, '1'),
            (0x03, '2'),
            (0x04, '3'),
            (0x05, '4'),
            (0x06, '5'),
            (0x07, '6'),
            (0x08, '7'),
            (0x09, '8'),
            (0x0A, '9'),
            (0x0B, '0'),
            (0x39, ' '),
            (0x1C, '\n'),
        ];
        for (scancode, expected) in cases {
            assert_eq!(scancode_to_char(scancode), Some(expected), "scancode {scancode:#04X}");
        }
    }

    #[test]
    fn backspace_make_code_maps_to_erase_control() {
        // 0x0E is Backspace; '\x08' is what shell_main erases on.
        assert_eq!(scancode_to_char(0x0E), Some('\x08'));
    }

    #[test]
    fn unknown_and_release_codes_map_to_none() {
        // Unmapped make codes (modifiers, arrows, F-keys, ...) stay unknown
        // so the driver logs them instead of injecting bytes.
        for scancode in [0x00, 0x01, 0x0D, 0x0F, 0x1D, 0x2A, 0x36, 0x38, 0x3A, 0x3B, 0x48, 0xAA]
        {
            assert_eq!(scancode_to_char(scancode), None, "scancode {scancode:#04X}");
        }
        // Release codes carry the 0x80 bit; the driver filters them before
        // calling, but the map must not resolve them either.
        for scancode in [0x8E, 0x9E, 0xB0, 0x9C] {
            assert_eq!(scancode_to_char(scancode), None, "scancode {scancode:#04X}");
        }
    }
}
