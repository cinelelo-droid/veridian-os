//! Shell-output verification helpers for init Phase 6 (console + shell).
//!
//! The Phase 6 check drains the shell c2p shmem queue byte by byte. Judging
//! each drained byte in isolation (`str::contains` on a 1-byte `str`) can
//! never match a multi-byte marker, so the old gate always warned and then
//! certified the shell anyway. Accumulate the drained window and search the
//! whole window with [`bytes_contain`] instead.
//!
//! `core`-only on purpose: this module is also included by path in the
//! r01a-host test harness, so no syscalls, no fixed addresses, no asm.

/// Byte substring search: true when `needle` occurs in `haystack`.
pub(crate) fn bytes_contain(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if needle.len() > haystack.len() {
        return false;
    }
    let mut i = 0usize;
    while i + needle.len() <= haystack.len() {
        let mut j = 0usize;
        while j < needle.len() && haystack[i + j] == needle[j] {
            j += 1;
        }
        if j == needle.len() {
            return true;
        }
        i += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::bytes_contain;

    #[test]
    fn single_drained_byte_never_matches_a_marker() {
        // Shape of the old Phase 6 bug: `s` held exactly one drained byte,
        // so `s.contains("help")` was always false and the gate could never
        // genuinely verify. The matcher must be run over the accumulated
        // window, never over one byte.
        for b in [b'h', b'e', b'l', b'p', b'\n', b' '] {
            assert!(!bytes_contain(&[b], b"help"));
            assert!(!bytes_contain(&[b], b"echo"));
            assert!(!bytes_contain(&[b], b"Telemetry"));
            assert!(!bytes_contain(&[b], b"System"));
        }
    }

    #[test]
    fn help_window_matches_help_markers() {
        let window = b"Available commands:\r\n  help          Show this help message\r\n  echo <msg>    Echo the message back\r\n";
        assert!(bytes_contain(window, b"help"));
        assert!(bytes_contain(window, b"echo"));
        assert!(!bytes_contain(window, b"Telemetry"));
    }

    #[test]
    fn mem_window_matches_telemetry_markers() {
        let window = b"System Telemetry Statistics:\r\n  Context Switches: 42\r\n  System Calls:     7\r\n";
        assert!(bytes_contain(window, b"Telemetry"));
        assert!(bytes_contain(window, b"System"));
        assert!(!bytes_contain(window, b"help"));
    }

    #[test]
    fn per_byte_accumulation_recovers_split_markers() {
        // Mirror the fixed validate loop: feed bytes one at a time into a
        // bounded buffer (as `shmem_pop` yields them), then match once.
        let mut acc = [0u8; 512];
        let mut len = 0usize;
        let stream = b"veridian> help\r\nAvailable commands:\r\n";
        for &b in stream {
            if len < acc.len() {
                acc[len] = b;
                len += 1;
            }
        }
        assert!(bytes_contain(&acc[..len], b"help"));
    }

    #[test]
    fn empty_window_reports_unverified() {
        // Console-srv may win the race for every c2p byte; an empty window
        // must read as "no evidence", never as a pass.
        assert!(!bytes_contain(&[], b"help"));
        assert!(!bytes_contain(&[], b"System"));
    }

    #[test]
    fn edge_cases() {
        assert!(bytes_contain(b"abc", b""));
        assert!(bytes_contain(b"abc", b"abc"));
        assert!(!bytes_contain(b"ab", b"abc"));
        assert!(bytes_contain(b"aaaa", b"aa"));
        assert!(!bytes_contain(b"abxd", b"abc"));
    }
}
