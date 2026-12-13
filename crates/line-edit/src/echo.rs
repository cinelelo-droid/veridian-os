use crate::esc::{Esc, EscParser};
use crate::out::Out;

/// Console rx echo policy: what the wire shows for one accepted byte.
///   * printable ASCII (0x20..=0x7e) echoes verbatim;
///   * CR, LF echo exactly one CRLF per line break (the tail of a
///     CRLF / LFCR pair is swallowed, both orders);
///   * everything else -- DEL, BS, ^C, ^U, ^L, TAB, ESC key reports,
///     8-bit bytes -- echoes nothing. The shell never accepts those as
///     line bytes and draws its own erase / cursor updates, so a raw
///     echo only desynced the terminal from the line (D2).
///
/// Call this only for bytes the rx ring accepted, so the parser here
/// sees exactly the stream the shell's parser sees.
pub struct EchoState {
    term: u8,
    esc: EscParser,
}

impl EchoState {
    pub const fn new() -> Self {
        EchoState { term: 0, esc: EscParser::new() }
    }

    pub fn echo(&mut self, byte: u8, out: &mut Out) {
        match self.esc.feed(byte) {
            Esc::Eaten | Esc::Key(_) => return,
            Esc::Pass => {}
        }
        match byte {
            b'\r' | b'\n' => {
                let other = if byte == b'\r' { b'\n' } else { b'\r' };
                if self.term == other {
                    self.term = 0; // tail of a pair: one break already drawn
                } else {
                    out.extend(b"\r\n");
                    self.term = byte;
                }
            }
            0x20..=0x7e => {
                self.term = 0;
                out.push(byte);
            }
            _ => {}
        }
    }
}

impl Default for EchoState {
    fn default() -> Self {
        Self::new()
    }
}
