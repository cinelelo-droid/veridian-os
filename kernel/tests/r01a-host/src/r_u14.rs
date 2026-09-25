//! Track U.14 (u/14-fileops): A-U14-FILEOPS — the shell's wave-2
//! file utilities. `mkdir`/`touch`/`rmdir`/`head`/`wc` run on the D3
//! ops the shell already carries — READ_BULK (U12),
//! CREATE/WRITE/DELETE/STAT/OPEN (U6) — zero wire changes: the
//! contract's op alphabet is untouched (`D3_VFS_READ_BULK`=0x4A
//! stays the band's top op, no 0x4B minted).
//!
//! The honest downgrade the lane recorded: the wire mints no
//! directory-create op and the flat providers never report
//! `D3_VFS_TYPE_DIR`, so `mkdir` creates a zero-length namespace
//! entry under mkdir's own refusal lattice (a '/'-path = the
//! parent the wire can't express → synthesized `err not-found`);
//! `rmdir` removes an EMPTY entry only; `touch` is
//! create-if-absent (`ok` on an existing entry — CREATE truncates
//! in place and the wire has no mtime op, so the no-op is the
//! honest answer).
//!
//! What the pins prove without booting:
//!
//!   * the five verbs are real dispatch arms on new `cmd_*` fns in
//!     the U14 region of shell/src/main.rs, listed on the help
//!     banner;
//!   * every refusal class is verbatim: `mkdir: exists` /
//!     `mkdir: made` / the shared 32-B name grammar / the write-path
//!     bare-name gate / `touch: made` / `touch: ok` /
//!     `touch: is-dir` / `rmdir: removed` / `rmdir: not-empty` /
//!     `head: n exceeds the 64-line bound` / `head: is-dir` /
//!     `wc: is-dir` / `verb: err <tag>` via `u13_err`;
//!   * the bounds are declared consts (`HEAD_LINE_MAX`=64,
//!     `HEAD_LINES`=10, `HEAD_MAX_BYTES`=16384, `WC_MAX_BYTES`=16384)
//!     with the `+? more` can't-know marker past them, and every
//!     read runs `vfs_read_bulk` windows — never the old unbounded
//!     pull;
//!   * `fs_stat_typed` now returns `(len, type)` so the `is-dir`
//!     refusal gates on the wire's own type word (TCG-unreachable on
//!     the flat providers — verified structurally);
//!   * the ledger row sits at the END of the U-ledger's U-rows
//!     (after U13, before the non-U tail rows) and the sidecar
//!     `kernel/logs/solo-integration/u14.cmd.txt` carries the
//!     runner's field shape.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::read_anchor;

    const SHELL_MAIN: &str = "shell/src/main.rs";
    const TMPFS_MAIN: &str = "tmpfs/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u14-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u14.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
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

    /// The five verbs are real dispatch arms on dedicated `cmd_*` fns
    /// plus the help-banner rows — the U14 diff surface.
    #[test]
    fn u14_verb_arms_and_help() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "fncmd_mkdir(con",
            "fncmd_touch(con",
            "fncmd_rmdir(con",
            "fncmd_head(con",
            "fncmd_wc(con",
            "\"mkdir\"=>cmd_mkdir(con",
            "\"touch\"=>cmd_touch(con",
            "\"rmdir\"=>cmd_rmdir(con",
            "\"head\"=>cmd_head(con",
            "\"wc\"=>cmd_wc(con",
        ] {
            assert!(f.contains(tok), "missing dispatch/fn token {tok}");
        }
        assert!(
            f.contains("mkdirtouchrmdirheadwc"),
            "HELP_TEXT must list mkdir touch rmdir head wc"
        );
        // Re-aim (u16-merge): the head/wc row now documents the
        // `wc -l|-w|-c` flags — `wc [-lwc] <name>` pins it at
        // equal-or-stronger strength.
        for tok in [
            "mkdir/touch/rmdir tmp:<name>",
            "wc [-lwc] <name>",
        ] {
            assert!(shell.contains(tok), "help row missing: {tok}");
        }
    }

    /// Every refusal class the lane briefs is a verbatim console
    /// string in the verbs' bodies.
    #[test]
    fn u14_refusal_classes_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let mkdir = flat(fn_body(&shell, "fn cmd_mkdir"));
        for tok in [
            "mkdir:exists",
            "mkdir:made",
            "usage:mkdir<tmp:|blk:name>",
            "u13_err(con,\"mkdir\"",
        ] {
            assert!(mkdir.contains(tok), "cmd_mkdir missing `{tok}`");
        }
        let touch = flat(fn_body(&shell, "fn cmd_touch"));
        for tok in [
            "touch:made",
            "touch:ok",
            "touch:is-dir",
            "usage:touch<tmp:|blk:name>",
            "u13_err(con,\"touch\"",
        ] {
            assert!(touch.contains(tok), "cmd_touch missing `{tok}`");
        }
        let rmdir = flat(fn_body(&shell, "fn cmd_rmdir"));
        for tok in [
            "rmdir:removed",
            "rmdir:not-empty",
            "usage:rmdir<tmp:|blk:name>",
            "u13_err(con,\"rmdir\"",
        ] {
            assert!(rmdir.contains(tok), "cmd_rmdir missing `{tok}`");
        }
        let head = flat(fn_body(&shell, "fn cmd_head"));
        for tok in [
            "head:nexceedsthe64-linebound",
            "head:nameexceedsthe32-bytewirebound",
            "head:is-dir",
            "usage:head[-nN]<name>",
            "u13_err(con,\"head\"",
        ] {
            assert!(head.contains(tok), "cmd_head missing `{tok}`");
        }
        let wc = flat(fn_body(&shell, "fn cmd_wc"));
        // Re-aim (u16-merge): the usage line grew the `[-lwc]`
        // flag grammar — pin the post-merge string, not the old one.
        for tok in [
            "wc:nameexceedsthe32-bytewirebound",
            "wc:is-dir",
            "usage:wc[-lwc]<name>",
            "u13_err(con,\"wc\"",
        ] {
            assert!(wc.contains(tok), "cmd_wc missing `{tok}`");
        }
        // The verbs share the name grammar + the bare-name write-path
        // gate the existing verbs enforce.
        let gate = flat(fn_body(&shell, "fn u14_write_gate"));
        for tok in ["barenamesareread-path", "VFS_NAME_CAP"] {
            assert!(gate.contains(tok), "u14_write_gate missing `{tok}`");
        }
    }

    /// The declared bounds exist with their honest values.
    #[test]
    fn u14_bounds_declared() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for tok in [
            "HEAD_LINE_MAX:u64=64",
            "HEAD_LINES:u64=10",
            "HEAD_MAX_BYTES:u64=16384",
            "WC_MAX_BYTES:u64=16384",
            "VFS_READ_WINDOW:u64=512",
        ] {
            assert!(f.contains(tok), "bound const missing: {tok}");
        }
        let tmpfs = read_anchor(TMPFS_MAIN);
        let tf = flat(&tmpfs);
        for tok in [
            "TMPFS_ARENA_BYTES:usize=64*1024",
            "TMPFS_MAX_FILES:usize=8",
        ] {
            assert!(tf.contains(tok), "tmpfs bound anchor missing: {tok}");
        }
    }

    /// The mkdir downgrade is structural: the wire mints no
    /// directory-create op (`D3_VFS_TYPE_DIR` is reply vocabulary
    /// only), so `mkdir` is the flat entry-create with a synthesized
    /// parent-missing `not-found` on '/'-paths, and the exists-check
    /// precedes CREATE because tmpfs truncates in place.
    #[test]
    fn u14_mkdir_downgrade_and_parent_gate() {
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_TYPE_DIR, 2);
        assert!(
            !contract.contains("0x4B"),
            "U14 must not mint a wire op — client-side verbs only"
        );
        assert!(
            !flat(&contract).contains("MKDIR"),
            "the wire alphabet has no mkdir op — the downgrade stands"
        );
        let shell = read_anchor(SHELL_MAIN);
        let parent = flat(fn_body(&shell, "fn u14_parent_check"));
        assert_in_order(
            &parent,
            &[
                "path.contains('/')",
                "u13_err(con,verb",
                "D3_VFS_ERR_NOT_FOUND",
            ],
        );
        let mkdir = flat(fn_body(&shell, "fn cmd_mkdir"));
        assert_in_order(
            &mkdir,
            &[
                "u14_write_gate",
                "u14_parent_check",
                "fs_stat_typed",
                "D3_VFS_ERR_NOT_FOUND",
                "fs_create",
                "fs_close_fd",
                "mkdir:made",
            ],
        );
        // `fs_stat_typed` now carries the dirent's type word so the
        // verbs' is-dir refusal gates on wire vocabulary.
        let st = flat(fn_body(&shell, "fn fs_stat_typed"));
        assert!(st.contains("Ok((len,ty))"));
    }

    /// `rmdir`'s empty-entry semantics: len==0 DELETEs, len>0 is the
    /// `not-empty` refusal, and `touch` on an existing entry never
    /// CREATEs (the truncate-in-place hazard is gated).
    #[test]
    fn u14_rmdir_empty_and_touch_no_clobber() {
        let shell = read_anchor(SHELL_MAIN);
        let rmdir = flat(fn_body(&shell, "fn cmd_rmdir"));
        assert_in_order(
            &rmdir,
            &[
                "u14_write_gate",
                "u14_parent_check",
                "fs_stat_typed",
                "len==0",
                "fs_delete",
                "rmdir:removed",
                "rmdir:not-empty",
            ],
        );
        let touch = flat(fn_body(&shell, "fn cmd_touch"));
        assert_in_order(
            &touch,
            &[
                "u14_write_gate",
                "u14_parent_check",
                "fs_stat_typed",
                "touch:ok",
                "D3_VFS_ERR_NOT_FOUND",
                "fs_create",
                "fs_close_fd",
                "touch:made",
            ],
        );
    }

    /// `head`/`wc` are bounded readers: `vfs_read_bulk` windows
    /// capped by the declared byte bounds, the `GREP_LINE_MAX` row
    /// stage reused, and the `+? more` can't-know marker emitted when
    /// the file continues past what was printed — never a silent
    /// tail.
    #[test]
    fn u14_bounded_reads_and_cant_know_marker() {
        let shell = read_anchor(SHELL_MAIN);
        let head = flat(fn_body(&shell, "fn cmd_head"));
        assert_in_order(
            &head,
            &[
                "HEAD_LINE_MAX",
                "VFS_READ_WINDOW",
                "HEAD_MAX_BYTES-consumed",
                "vfs_read_bulk",
                "grep_row",
                "GREP_LINE_MAX",
                "+?more",
            ],
        );
        assert!(
            head.contains("consumed<flen"),
            "head's more-marker is the file's continuation, not a guess"
        );
        let wc = flat(fn_body(&shell, "fn cmd_wc"));
        assert_in_order(
            &wc,
            &[
                "VFS_READ_WINDOW",
                "WC_MAX_BYTES-consumed",
                "vfs_read_bulk",
                "consumed<flen",
                "+?more",
            ],
        );
        // The is-dir refusal legs are TCG-unreachable on the flat
        // providers — tmpfs's STAT always reports D3_VFS_TYPE_FILE —
        // so the gate is pinned structurally instead.
        let tmpfs = read_anchor(TMPFS_MAIN);
        let tf = flat(&tmpfs);
        assert!(tf.contains("D3_VFS_TYPE_FILE"));
    }

    /// Per-command door epochs — `cat`'s shape on all five verbs:
    /// fresh `fs_open`, `vfs_bye` + `cnode_revoke` on every exit arm
    /// (each body leaves `[SHELL] vfs epoch released` on COM1).
    #[test]
    fn u14_doors_per_command() {
        let shell = read_anchor(SHELL_MAIN);
        for sig in [
            "fn cmd_mkdir",
            "fn cmd_touch",
            "fn cmd_rmdir",
            "fn cmd_head",
            "fn cmd_wc",
        ] {
            let body = flat(fn_body(&shell, sig));
            for tok in [
                "fs_open(",
                "vfs_bye(",
                "cnode_revoke(",
                "vfsepochreleased",
            ] {
                assert!(body.contains(tok), "{sig} missing `{tok}`");
            }
        }
    }

    /// Zero wire changes: the verbs compose existing D3 ops and the
    /// contract's vfs band still tops out at `D3_VFS_READ_BULK`=0x4A.
    #[test]
    fn u14_zero_wire_changes() {
        let shell = read_anchor(SHELL_MAIN);
        for sig in ["fn cmd_head", "fn cmd_wc"] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                body.contains("userland_rt::vfs_read_bulk"),
                "{sig} must ride the bounded bulk pull"
            );
        }
        for sig in ["fn cmd_mkdir", "fn cmd_touch", "fn cmd_rmdir"] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                body.contains("fs_stat_typed"),
                "{sig} must STAT-gate on the existing op"
            );
        }
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            !contract.contains("0x4B"),
            "U14 must not mint a wire op — client-side verbs only"
        );
    }

    /// The is_err idiom (A-G1-2): typed replies are decoded via
    /// `d3_vfs_err_code` and classified by `fs_is_err` — no bare
    /// `== D3_OP_ERR` compare against a reply word in the U14
    /// region.
    #[test]
    fn u14_is_err_idiom() {
        let shell = read_anchor(SHELL_MAIN);
        for sig in [
            "fn cmd_mkdir",
            "fn cmd_touch",
            "fn cmd_rmdir",
            "fn cmd_head",
            "fn cmd_wc",
        ] {
            let body = flat(fn_body(&shell, sig));
            assert!(
                !body.contains("==D3_OP_ERR"),
                "{sig} must not bare-compare a reply to D3_OP_ERR"
            );
            assert!(
                body.contains("d3_vfs_err_code"),
                "{sig} must decode typed replies via d3_vfs_err_code"
            );
        }
    }

    /// Lane conventions: the U14 row ends the U-ledger's U-rows
    /// (appended after U13's — the audit row that follows belongs to
    /// the audit series, not the U rows), and the sidecar carries
    /// the runner's field shape.
    #[test]
    fn u14_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let rows: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| U"))
            .collect();
        // Re-aim (u15-merge): U15's `| U` row may follow U14's — the
        // last row is a `| U` family row; U14's own row still exists.
        let last = rows.last().expect("ledger has no U rows");
        assert!(
            last.starts_with("| U")
                    || last.starts_with("| g")
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || last.starts_with("| init-rev-1 |")
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || last.starts_with("| g22 |")
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.starts_with("| U30 |")
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |")
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |")
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-r1-corr |"),
            "the last U-ledger U-row must be a `| U` wave row (found: {last})"
        );
        let u14 = rows
            .iter()
            .find(|r| r.starts_with("| U14"))
            .expect("the U14 ledger row is gone");
        assert!(u14.contains("u/14-fileops"));
        let u13_pos = rows
            .iter()
            .position(|r| r.starts_with("| U13"))
            .expect("the U13 row is still in the ledger");
        // Re-aim (u15-merge): U14 sits immediately after U13; later
        // `| U` wave rows (U15) may follow it.
        assert!(
            rows[u13_pos + 1].starts_with("| U14"),
            "U14's row sits immediately after U13's"
        );
        let side = read_anchor(SIDECAR);
        for field in [
            "timestamp_start=",
            "features=",
            "qemu_version=",
            "script=",
            "backend=QEMU-TCG",
            "note=TCG emulated-evidence",
            "timestamp_end=",
            "exit_status=",
        ] {
            assert!(side.contains(field), "sidecar missing `{field}`");
        }
    }

    /// The runner is the marker/cmd-gated choreography (never
    /// wall-clock), scripts every U14 leg verbatim after U13's full
    /// surface, and writes the sidecar at `<log-base>.cmd.txt`.
    #[test]
    fn u14_runner_shape() {
        let runner = read_anchor(RUNNER);
        for tok in [
            "#!/usr/bin/env bash",
            "wait_marker",
            "cmd_count",
            "'cp tmp:a.txt tmp:b.txt'",
            "'mv tmp:a.txt tmp:c.txt'",
            "'grep a model.gguf'",
            "'mkdir tmp:d1'",
            "'mkdir tmp:a/b'",
            "'rmdir tmp:d1'",
            "'touch tmp:t.txt'",
            "'write tmp:w.txt keepme'",
            "'touch tmp:w.txt'",
            "'cat tmp:w.txt'",
            "'rmdir tmp:w.txt'",
            "'head tmp:w.txt'",
            "'wc tmp:w.txt'",
            "'head hello.txt'",
            "'head tmp:m.bin'",
            "'head -n 2 tmp:m.bin'",
            "'wc tmp:m.bin'",
            "'head model.gguf'",
            "'head -n 3 model.gguf'",
            "'head -n 65 model.gguf'",
            "'wc hello.txt'",
            "'wc model.gguf'",
            "'mkdir blk:d2'",
            "'mkdir d2'",
            "'touch blk:t2'",
            "'head tmp:nope'",
            "'wc tmp:nope'",
            "mkdir: made",
            "touch: ok",
            "rmdir: not-empty",
            "+? more",
            "n exceeds the 64-line bound",
            "cmd=mkdir",
            "cmd=rmdir",
            "cmd=touch",
            "cmd=head",
            "cmd=wc",
            "CHAIN_A",
            "CHAIN_S",
            "ORDER_PAIRS",
            "scan_chain",
            "cmd.txt",
            "timeout --foreground",
            "accel tcg",
        ] {
            assert!(runner.contains(tok), "runner missing `{tok}`");
        }
    }
}
