//! Pure input logic shared by `console` (rx echo policy) and `shell`
//! (line editor). No syscalls, no allocation: everything the two
//! userland domains do with an input byte is a function of the byte
//! and a few bytes of state, so it is host-testable (L1 task 1.2).
//!
//! Contract between the two halves:
//!   * the console echoes ONLY printable ASCII (0x20..=0x7e) and one
//!     CRLF per line terminator; control bytes and ESC key reports
//!     never echo (they used to be echoed verbatim -- D2);
//!   * the shell, which alone knows the line and the cursor, writes
//!     every other terminal update (erase, cursor moves, tail
//!     redraw) through [`Out`];
//!   * both sides parse ESC sequences with the same [`EscParser`], so
//!     the bytes the console suppresses are exactly the bytes the
//!     shell consumes.
#![no_std]

mod complete;
mod echo;
mod editor;
mod esc;
mod history;
mod out;
mod pushback;
mod quiet;

pub use complete::{context, split_ns, Ctx, ListFmt, Matcher, Ns, NAME_CAP, NS_NAMES};
pub use echo::EchoState;
pub use editor::{Event, LineEditor};
pub use history::{should_record, Entries, Nav, NoEntries, STASH_CAP};
pub use esc::{Esc, EscParser, Key};
pub use out::Out;
pub use pushback::Pushback;
pub use quiet::Quiet;

#[cfg(test)]
mod tests;
