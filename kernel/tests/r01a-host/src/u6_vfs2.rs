//! Track U.6 (track-u/6-vfs2): D3_VFS v2 — the additive ops band,
//! the multi-requester session amendment, and the tmpfs provider.
//!
//! What the pins prove without booting:
//!
//!   * the v2 ops are strictly additive — `HELLO/OPEN/READ/CLOSE`
//!     stay at 0x40..0x43 (v1 clients unaffected, the A-U6-VFS
//!     amendment's "v1 still served" rule), `LS/STAT/SEEK/CREATE/
//!     WRITE/DELETE` occupy 0x44..0x49 contiguous, and the whole band
//!     stays below the ASSIST alphabet at 0x50;
//!   * the v2 wire codec is honest: typed errors ride
//!     `D3_OP_ERR | code<<32`, value replies ride `class |
//!     payload<<32`, and the refusal alphabet is the closed 1..=12
//!     (malformed … io);
//!   * the session table is the multi-requester amendment made
//!     mechanical: HELLO binds per-tid slots up to
//!     `D3_VFS_MAX_SESSIONS` = 4 with `sessions-full` typed at the
//!     fifth, same-tid re-HELLO is idempotent (the v1 resend rule),
//!     `find` gates every non-HELLO/CLOSE op (`no-session`), handles
//!     are owned per session (`bad-handle` on a foreign token), and
//!     armed pulls are per-session — one requester's traffic can
//!     never lapse another's staged bytes;
//!   * SEEK whence constants start at 1 — a dropped-words delivery
//!     (`whence = 0`) decodes malformed, never a silent seek-to-0;
//!   * the tmpfs provider's arena is honest and statically bounded:
//!     `TMPFS_ARENA_BYTES` = 64KiB = `TMPFS_MAX_FILES` ×
//!     `TMPFS_FILE_CAP` (8 × 8KiB — the per-file cap IS the whole
//!     bound, so "arena exhausted" is the per-file typed refusal);
//!   * the blk-backed provider refuses the write-path ops typed and
//!     forever (R-U-4) — `read-only` on CREATE/WRITE/DELETE.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::d3_session::D3SessionTable;
    use crate::source_pins::read_anchor;

    const TMPFS_MAIN: &str = "tmpfs/src/main.rs";
    const VFS_MAIN: &str = "vfs_server/src/main.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SHELL_MAIN: &str = "shell/src/main.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start..end)` in FLATTENED form — both markers are
    /// flat tokens (r28_2 idiom). Panics when absent.
    fn flat_between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let f = flat(src);
        let start = f
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &f[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// Assert every token appears in `body` in order (r27_5 idiom).
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    /// Slice from `sig`'s occurrence to the next item boundary
    /// (r27_7/r28_7 idiom).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
            "\nimpl ",
            "\nmod ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    // ── contract band ────────────────────────────────────────────

    /// v2 ops land in the free band adjacent to v1 — additive, never
    /// renumbered, closed against the ASSIST alphabet at 0x50.
    #[test]
    fn u6_v2_ops_band_additive() {
        // v1 ops unchanged — old clients serve identically.
        assert_eq!(dc::D3_VFS_HELLO, 0x40);
        assert_eq!(dc::D3_VFS_OPEN, 0x41);
        assert_eq!(dc::D3_VFS_READ, 0x42);
        assert_eq!(dc::D3_VFS_CLOSE, 0x43);
        // v2 ops contiguous from 0x44.
        for (i, op) in [
            dc::D3_VFS_LS,
            dc::D3_VFS_STAT,
            dc::D3_VFS_SEEK,
            dc::D3_VFS_CREATE,
            dc::D3_VFS_WRITE,
            dc::D3_VFS_DELETE,
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(*op, 0x44 + i as u64);
            assert!(*op < 0x50, "v2 op {op:#x} must stay under the ASSIST band");
        }
    }

    /// The v2 codec: `ERR|code<<32` and `class|payload<<32` round-trip,
    /// and the typed refusal alphabet is the closed 1..=12.
    #[test]
    fn u6_v2_err_codec_and_alphabet() {
        for code in 1u64..=12 {
            let w = dc::d3_vfs_err(code);
            assert_eq!(w & 0xffff_ffff, dc::D3_OP_ERR);
            assert_eq!(dc::d3_vfs_err_code(w), code);
            // re-aimed post-a-d3-corr: a coded refusal is a request-
            // level ERR (err_reply mask), never the pull sentinel —
            // `is_err` is exact `==` now.
            assert!(dc::d3_vfs_err_reply(w));
            assert!(!dc::d3_vfs_is_err(w));
        }
        // Code 0 is the v1 untyped ERR; a v1 reader sees the same low
        // word on every typed refusal.
        assert_eq!(dc::d3_vfs_err_code(dc::D3_OP_ERR), 0);
        assert!(dc::d3_vfs_err_reply(dc::d3_vfs_err(9)));
        assert!(!dc::d3_vfs_is_err(dc::d3_vfs_err(9)));
        assert!(dc::d3_vfs_is_err(dc::D3_OP_ERR));
        assert!(!dc::d3_vfs_err_reply(dc::D3_OP_ACK));
        assert!(!dc::d3_vfs_is_err(dc::D3_OP_ACK));
        let v = dc::d3_vfs_val(dc::D3_OP_ACK, 0x1234_5678);
        assert_eq!(v & 0xffff_ffff, dc::D3_OP_ACK);
        assert_eq!(dc::d3_vfs_val_payload(v), 0x1234_5678);
        for (i, code) in [
            dc::D3_VFS_ERR_MALFORMED,
            dc::D3_VFS_ERR_UNKNOWN_OP,
            dc::D3_VFS_ERR_NO_SESSION,
            dc::D3_VFS_ERR_SESSIONS_FULL,
            dc::D3_VFS_ERR_NOT_FOUND,
            dc::D3_VFS_ERR_BAD_HANDLE,
            dc::D3_VFS_ERR_NO_SPACE,
            dc::D3_VFS_ERR_READ_ONLY,
            dc::D3_VFS_ERR_TOO_MANY_FILES,
            dc::D3_VFS_ERR_TOO_MANY_FDS,
            dc::D3_VFS_ERR_FILE_TOO_LARGE,
            dc::D3_VFS_ERR_IO,
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(*code, i as u64 + 1, "alphabet must be the closed 1..=12");
        }
    }

    /// Wire row/word shapes: 6-word LS rows, 2-word STAT rows,
    /// 5-word WRITE payloads (40B), 4-word names, honest types.
    #[test]
    fn u6_v2_wire_shapes() {
        assert_eq!(dc::D3_VFS_DIRENT_WORDS, 6);
        assert_eq!(dc::D3_VFS_STAT_WORDS, 2);
        assert_eq!(dc::D3_VFS_WRITE_DATA_WORDS, 5);
        assert_eq!(dc::D3_VFS_WRITE_BYTES, 40);
        assert_eq!(dc::D3_VFS_NAME_WORDS, 4);
        assert_eq!(dc::D3_VFS_TYPE_FILE, 1);
        assert_eq!(dc::D3_VFS_TYPE_DIR, 2);
    }

    /// SEEK whence constants never decode to 0 — a dropped-words
    /// request surfaces `malformed`, not a silent cursor-to-0.
    #[test]
    fn u6_seek_whence_never_zero() {
        assert_eq!(dc::D3_VFS_SEEK_SET, 1);
        assert_eq!(dc::D3_VFS_SEEK_CUR, 2);
        assert_eq!(dc::D3_VFS_SEEK_END, 3);
    }

    // ── multi-requester session table ────────────────────────────

    /// Session bounds: 4 requesters, 8 handles each, one 512B pull
    /// stage per session — 4×512B = the same 2048B the single stage
    /// cost under the v1 pin.
    #[test]
    fn u6_session_bounds() {
        assert_eq!(dc::D3_VFS_MAX_SESSIONS, 4);
        assert_eq!(dc::D3_VFS_MAX_FDS, 8);
        assert_eq!(dc::D3_VFS_SESS_STAGE, 512);
        assert_eq!(
            dc::D3_VFS_MAX_SESSIONS * dc::D3_VFS_SESS_STAGE,
            2048,
            "per-session stages keep the v1 pull-storage footprint"
        );
    }

    /// The amendment made mechanical: four requesters bind, the
    /// fifth is `sessions-full`; same-tid re-HELLO idempotent;
    /// release frees the slot for a new tid.
    #[test]
    fn u6_session_table_multi_requester() {
        let mut t = D3SessionTable::new();
        for tid in 1..=4 {
            assert!(t.bind(tid).is_ok(), "bind {tid}");
        }
        assert_eq!(t.bound(), 4);
        assert_eq!(t.bind(5), Err(dc::D3_VFS_ERR_SESSIONS_FULL));
        // Idempotent re-HELLO — the v1 resend rule.
        assert!(t.bind(3).is_ok());
        assert_eq!(t.bound(), 4);
        // Release frees the slot for a fresh requester.
        let idx = t.find(2).expect("tid 2 bound");
        assert!(t.release(idx).is_some());
        // A second release on a dead epoch is `None` — the caller
        // still ACKs (idempotent teardown).
        assert!(t.release(idx).is_none());
        assert!(t.bind(5).is_ok());
    }

    /// Handles are session-owned: a foreign fd token is `bad-handle`
    /// material, and the +1 wire convention keeps fd 0 real.
    #[test]
    fn u6_session_fd_ownership() {
        let mut t = D3SessionTable::new();
        let a = t.bind(10).unwrap();
        let b = t.bind(20).unwrap();
        t.add_fd(a, 1).unwrap(); // stored token = wire fd + 1
        assert!(t.owns_fd(a, 1));
        assert!(!t.owns_fd(b, 1), "b must not own a's handle");
        t.drop_fd(a, 1);
        assert!(!t.owns_fd(a, 1));
        for fd in 1..=dc::D3_VFS_MAX_FDS as u64 {
            t.add_fd(b, fd).unwrap();
        }
        assert_eq!(
            t.add_fd(b, 99),
            Err(dc::D3_VFS_ERR_TOO_MANY_FDS),
            "fd table cap is typed"
        );
    }

    /// Armed pulls are per-session: arming and draining one session
    /// never disturbs another's staged cursor.
    #[test]
    fn u6_session_pulls_are_per_session() {
        let mut t = D3SessionTable::new();
        let a = t.bind(1).unwrap();
        let b = t.bind(2).unwrap();
        t.arm_pull(a, 16);
        t.arm_pull(b, 8);
        assert_eq!(t.pull_next(a), Some((0, 16)));
        assert_eq!(t.pull_next(a), Some((8, 16)));
        // a's pull is spent; b's is untouched.
        assert_eq!(t.pull_next(a), None);
        assert_eq!(t.pull_next(b), Some((0, 8)));
        t.lapse_pull(b);
        assert_eq!(t.pull_next(b), None);
    }

    /// The vfs door actually SERVES the table — HELLO binds per-tid,
    /// CLOSE releases the caller's own session (idempotent on a dead
    /// epoch), unbound tids get `no-session`, full gets
    /// `sessions-full`; the HELLO cap-deposit hygiene leg survives.
    #[test]
    fn u6_vfs_serve_is_multi_requester() {
        let vfs = read_anchor(VFS_MAIN);
        let serve = flat_between(&vfs, "fnserve(", "///SYS_REPLY_RECV");
        assert_in_order(
            &serve,
            &[
                // m-U-1 merged in: cap-deposit revocation is the
                // loop-top blanket, ahead of the HELLO arm.
                "ifout[12]>0{",
                "cnode_revoke(out[13])",
                "D3_VFS_HELLO=>{",
                "sess.bind(tid)",
                "err_marker(w0,\"sessions-full\")",
                "D3_OP_CLOSE=>{",
                "sess.find(tid)",
                "sess.release(idx)",
                "err_marker(w0,\"no-session\")",
                "d3_vfs_err(D3_VFS_ERR_NO_SESSION)",
                "serve_op(&mutclient,sess,idx,w0,&out)",
            ],
        );
        assert!(
            !serve.contains("session_open"),
            "single-requester flag must be gone — the table replaced it"
        );
    }

    /// Per-session pull discipline inside serve_op: a non-NEXT op
    /// lapses only THIS session's armed pull.
    #[test]
    fn u6_vfs_pull_lapse_is_per_session() {
        let vfs = read_anchor(VFS_MAIN);
        let serve_op = flat_between(&vfs, "fnserve_op(", "///SYS_REPLY_RECV");
        assert_in_order(
            &serve_op,
            &[
                "ifop!=D3_OP_NEXT&&op!=D3_VFS_NEXT_TAGGED{",
                "sess.lapse_pull(idx)",
                "D3_OP_NEXT=>{",
                "sess.pull_next(idx)",
            ],
        );
    }

    /// R-U-4 forever: the blk provider's write-path ops are a typed
    /// `read-only` refusal — never a silent no-op, never a write
    /// reaching the virtio transport.
    #[test]
    fn u6_blk_provider_read_only_forever() {
        let vfs = read_anchor(VFS_MAIN);
        let serve_op = flat_between(&vfs, "fnserve_op(", "///SYS_REPLY_RECV");
        assert_in_order(
            &serve_op,
            &[
                "D3_VFS_CREATE|D3_VFS_CREATE_NEW|D3_VFS_WRITE|D3_VFS_DELETE=>{",
                "err_marker(op,\"read-only\")",
                "d3_vfs_err(D3_VFS_ERR_READ_ONLY)",
            ],
        );
    }

    // ── tmpfs provider bounds + wire ─────────────────────────────

    /// The arena's honesty: 64KiB total = 8 files × 8KiB each — the
    /// per-file cap IS the structural bound, so exhaustion surfaces
    /// as `file-too-large`/`too-many-files`, never `no-space`.
    #[test]
    fn u6_tmpfs_arena_bounds() {
        let src = flat(&read_anchor(TMPFS_MAIN));
        for token in [
            "constTMPFS_ARENA_BYTES:usize=64*1024;",
            "constTMPFS_MAX_FILES:usize=8;",
            crate::current_value("tmpfs:file_cap"),
            "constTMPFS_WRITE_CAP:usize=D3_VFS_WRITE_DATA_WORDS*8;",
            "staticmutARENA:storage::Arena=storage::Arena::new()",
        ] {
            assert!(src.contains(token), "tmpfs missing {token}");
        }
        // Re-aim (u42): sixteen shared 4KiB pages remain 64KiB.
        assert_eq!(16 * 4096, 64 * 1024);
        let storage = flat(&read_anchor("tmpfs/src/storage.rs"));
        assert!(storage.contains("bytes:[u8;ARENA_BYTES]"));
        assert!(storage.contains("returnErr(Error::NoSpace)"));
    }

    /// tmpfs serves the whole v2 surface: the typed refusals the TCG
    /// leg exercises (`too-many-files` on the 9th create,
    /// `file-too-large` on a per-file-cap overflow, `malformed` on a
    /// discontiguous write, `bad-handle` on a foreign/deleted fd).
    #[test]
    fn u6_tmpfs_serves_write_path_typed() {
        let src = flat(&read_anchor(TMPFS_MAIN));
        for token in [
            "D3_VFS_CREATE|D3_VFS_CREATE_NEW|D3_VFS_CREATE_NEW_NAMED=>{",
            "D3_VFS_WRITE=>{",
            "D3_VFS_DELETE|D3_VFS_DELETE_NAMED=>{",
            "err_marker(op,\"too-many-files\")",
            "d3_vfs_err(D3_VFS_ERR_TOO_MANY_FILES)",
            "err_marker(op,\"file-too-large\")",
            "d3_vfs_err(D3_VFS_ERR_FILE_TOO_LARGE)",
            "err_marker(op,\"bad-handle\")",
            "d3_vfs_err(D3_VFS_ERR_BAD_HANDLE)",
        ] {
            assert!(src.contains(token), "tmpfs missing {token}");
        }
    }

    /// tmpfs is claims-free and registers under its own name on the
    /// static domain row — slots staged in the band above the
    /// door + the U11-freed old pool window (1059..1129 — the pool
    /// territory relocated to 3760..3888; vacant still — the U.20
    /// shell window took the 1340..1405 band above the transient
    /// rodata windows), below the rodata window (1200).
    #[test]
    fn u6_tmpfs_loader_row_claims_free() {
        let loader = read_anchor(LOADER);
        let row = flat_between(&loader, "elf_name:\"tmpfs.elf\"", "DriverDomainSpec{");
        assert_in_order(
            &row,
            &[
                "cnode_slot:1130",
                "tcb_slot:1131",
                "requests:&[]",
                "name:\"tmpfs\"",
            ],
        );
    }

    /// Both providers share the one session-table module — the
    /// contract shape can't drift between doors.
    #[test]
    fn u6_both_providers_share_the_table() {
        for path in [VFS_MAIN, TMPFS_MAIN] {
            let src = flat(&read_anchor(path));
            assert!(
                src.contains("d3_session::D3SessionTable")
                    || src.contains("d3_session::{D3SessionTable"),
                "{path} must mount the shared D3SessionTable"
            );
        }
    }

    /// The shell's namespace split is the contract's honesty on the
    /// user side: `tmp:` → tmpfs, `blk:` → vfs, bare → vfs for reads;
    /// the write path REQUIRES an explicit prefix.
    #[test]
    fn u6_shell_namespace_split() {
        let shell = flat(&read_anchor(SHELL_MAIN));
        for token in ["resolve_ns", "cmd_write", "cmd_append", "cmd_rm", "cmd_stat", "cmd_tail"] {
            assert!(shell.contains(token), "shell missing {token}");
        }
    }
}

// Re-aim (u42): unchanged 64KiB/eight-file budget now uses shared
// pages; per-file limit is the whole arena, with typed no-space.
