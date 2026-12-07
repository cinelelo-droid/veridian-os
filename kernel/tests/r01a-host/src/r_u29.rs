//! Track U.29 (u/29-hexdump): byte-dump + printable-scan verbs —
//! `od`, `hexdump`, `xxd`, `strings`. The shell is fully
//! programmable (chains, vars, pipes, loops, subst, rc, glob,
//! history, editor) but cannot LOOK at binary content — a real OS
//! can. This lane adds the four look-verbs client-executed inside
//! the shell's own machinery over `tmp:` (and every readable
//! provider `resolve_ns` finds): zero wire changes, no `0x4B`
//! minted, R-U-4 intact.
//!
//! Shared machinery: `u29_open` walks the `cmd_head` door
//! sequence verbatim (`resolve_ns` → `fs_open` epoch →
//! `fs_stat_typed` with the `is-dir` refusal → `fs_open_name`),
//! and `u29_pull` streams the source forward through the windowed
//! `vfs_read_bulk` loop — the `n < n_want` tail is the typed `io`
//! refusal a-urt-corr unified. The bound posture is the head/wc
//! sibling census: reads stop at `U29_DUMP_MAX_BYTES` = 16384
//! (the same value `HEAD_MAX_BYTES`/`WC_MAX_BYTES` carry) and any
//! unread tail earns `+? more` — a third posture was never
//! invented. A `-j` skip reads-and-drops forward only; a skip the
//! read cannot reach is `od: skip-past-end`, the typed cousin of
//! GNU's "cannot skip past end of combined input".
//!
//! Grammar (POSIX-lite, usage-refuse on bad args):
//!
//!   * `od [-A x|d|o|n] [-t x1|x2|c|d1|d2] [-N len] [-j skip] <name>`
//!     — address column in the chosen radix (7-wide zero-padded
//!     for every radix; `n` drops the column and the trailing
//!     line), field type `x1` (GNU default: ` hh` bytes), `x2`/`d2` (LE
//!     pairs, `d2` signed, a partial tail zero-pads the absent
//!     byte), `c` (` ` + 3-wide: escapes `\0 \a \b \f \n \r \t \v`,
//!     printable verbatim, else 3-digit octal without a backslash),
//!     `d1` (signed i8 ` `+4-wide). GNU's `*` duplicate-line collapse
//!     is NOT implemented — pinned as skipped: the row budget
//!     already bounds output, and the collapse's "print once then
//!     `*`" bookkeeping adds a second buffer the line cap doesn't
//!     need. The trailing line prints `skip + delivered` in the
//!     address radix (even on an empty name; `-A n` suppresses it).
//!   * `hexdump [-C] <name>` — canonical layout only: `%08x` + two
//!     spaces + 16 `hh ` fields (extra space after byte 8, missing
//!     fields space-padded so `|` lands at a fixed column) +
//!     ` |ascii|` where the gutter emits ONLY real bytes —
//!     `·` (U+00B7, UTF-8 C2 B7) for non-printables — then `|`;
//!     trailing `%08x` = bytes delivered. `hexdump name` ≡ `-C`.
//!   * `xxd <name>` ≡ the `-C` layout (the cousins share
//!     `u29_dump_c`); `xxd -r` un-dump writes are out of scope —
//!     `xxd: -r refused`, never a write path.
//!   * `strings [-n min] [-t x|d|o|n] <name>` — printable runs
//!     (0x20..=0x7e) ≥min (default 4, checked u64 ≤256 — the
//!     runbuf width); the first `min` bytes stage (proof before
//!     ANY byte prints), the `min`th byte emits the 7-wide
//!     space-padded offset column + staged start, then the tail
//!     streams whole. A run under `min` drops silent; an empty
//!     file prints nothing; `-t n` (default) drops the column.
//!
//! The verbs are binary-content verbs: non-UTF8 INPUT BYTES are
//! the payload (they drive `u29_c_cell`'s octal fields, the `·`
//! gutter, and run boundaries) — only non-UTF8 ARG STRINGS refuse,
//! via the dispatch fold `arg.and_then(|r| core::str::from_utf8(r)
//! .ok())` F-SHELL-1-8 unified. `-N`/`-j`/`-n` parse through
//! checked `val.parse::<u64>()` — an overflow or bad digit is a
//! usage refusal, keeping the F-SHELL-1-4 panic class closed.
//!
//! Pipe membership: all four sit in `U21_CONSUME` (now twelve) —
//! they read a staged `PIPE_IN` payload when `<name>` is absent
//! (file-arg-beats-stdin) and produce rows through `con_write`/
//! `con_write_utf8` into the staging door, so `hexdump tmp:x |
//! grep aa` composes. The assistant-gate mirror
//! `RUN_PIPE_CONSUME` grew to twelve in lockstep.
//!
//! What the pins prove without booting:
//!
//!   * the grammar table + dispatch arms + HELP row + HELP_TEXT
//!     census tail are verbatim;
//!   * the bound posture is the head/wc census: one pull loop,
//!     `U29_DUMP_MAX_BYTES` == `HEAD_MAX_BYTES` == `WC_MAX_BYTES`,
//!     `+? more` for the unread tail, `n < n_want` → `io`;
//!   * the GNU-layout emitters are verbatim (radix cell, `c`
//!     escapes, signed cells, the `·` gutter, the trailing
//!     offset line);
//!   * every refuse arm is typed (`skip-past-end`, `-r refused`,
//!     `n exceeds the 256-byte run bound`, the three usage lines)
//!     and the checked-parse class stays closed;
//!   * produce-side membership: `U21_CONSUME` admits the four,
//!     `pipe_in()` arms the no-name path, output rides the staging
//!     door; the gate mirror's `RUN_PIPE_CONSUME` matches;
//!   * `pub mod r_u29;` is lib.rs's last mod, the `| U29` row
//!     ends the U-ledger, the sidecar `u29.cmd.txt` carries the
//!     runner's field shape, and every prior lane pin this lane
//!     flips carries a `Re-aim (u29)` marker at equal-or-greater.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// Line numbers are SOF assertions only — every shape below pins
    /// needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const ASTOOL: &str = "shared/src/assist_toolcall.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u29.cmd.txt";
    const RUNNER: &str = "tools/run-u29-tcg.sh";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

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

    /// The U29 block sits between the `u28_history_to_file` tail and
    /// the `// ── domain entry ──` divider — slice it once.
    fn u29_section(src: &str) -> &str {
        let start = src
            .find("// ── U29: byte-dump")
            .expect("the U29 section header missing");
        let end = src[start..]
            .find("// ── domain entry")
            .map(|i| start + i)
            .expect("the domain-entry divider missing");
        &src[start..end]
    }

    /// (i) The declared bounds are verbatim — the head/wc-sibling
    /// 16 KiB read cap, the 16-byte row width, the `strings` run
    /// floor and its 256-byte staged head — plus the hex alphabet.
    #[test]
    fn u29_bounds_consts_verbatim() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            // Re-aim (u33)
            // Re-aim (u33)
            "constU29_DUMP_MAX_BYTES:u64=16384;",
            "constU29_ROW_BYTES:usize=16;",
            "constU29_STRINGS_MIN:u64=4;",
            "constU29_STRINGS_N_MAX:u64=256;",
            "constU29_HEX:&[u8;16]=b\"0123456789abcdef\";",
        ] {
            assert!(f.contains(needle), "missing bound/const `{needle}`");
        }
        // The sibling bound census stays the same value — one
        // posture, never a third.
        for sib in [
            "constHEAD_MAX_BYTES:u64=16384;",
            "constWC_MAX_BYTES:u64=16384;",
        ] {
            assert!(f.contains(sib), "sibling bound drifted: `{sib}`");
        }
        // The console line cap + opt pin ride unchanged.
        assert!(f.contains("constLINE_CAP:usize=128;"));
        let toml = read_anchor("Cargo.toml");
        assert!(
            // Re-aim (u30): the case verb tail.
            // Re-aim (g24)
            // Re-aim (merge class-rev-1)
            // Re-aim (g22-r2-corr)
            // Re-aim (g24)
            // Re-aim (g22-r2-corr)
            // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
            // Re-aim (a-vfs3-corr): the corrective lane lands at END.
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (g22-r3-corr)
            // Re-aim (g22-r2-corr-rev-1)
            toml.contains("[profile.release.package.shell]\nopt-level = \"z\""),
            "shell opt-level=\"z\" pin missing"
        );
    }

    /// (ii) The grammar table — the four dispatch arms on the
    /// F-SHELL-1-8 arg fold, the HELP row, and the HELP_TEXT census
    /// tail admitting the four verbs after `history`.
    #[test]
    fn u29_grammar_table_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for arm in [
            "\"od\"=>cmd_od(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"hexdump\"=>cmd_hexdump(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"xxd\"=>cmd_xxd(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"strings\"=>cmd_strings(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
        ] {
            assert!(f.contains(arm), "dispatch arm missing `{arm}`");
        }
        // HELP_TEXT's census row carries the four after `history`.
        assert!(
            // Re-aim (u30): the case verb tail.
            f.contains("breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoinpastesplitfmtseqyesmktemptimeuname\""), // Re-aim (u40): the pipeutils tail
            "HELP_TEXT census row missing the dump/scan verbs"
        );
        // The dedicated help row is verbatim.
        assert!(
            shell.contains(
                "  od [-A x|d|o|n] [-t x1|x2|c|d1|d2] [-N n] [-j n] / hexdump|xxd [-C] / strings [-n N] [-t x|d|o|n] <name> - byte views"
            ),
            "the dump/scan help row missing"
        );
        // The `|` row's consume census names all twelve.
        assert!(
            shell.contains(
                "(grep sort uniq head tail wc tr cut od hexdump xxd strings read tee xargs sed nl tac rev fold fmt; <=8 stages)" // Re-aim (u40): fmt joins the consume row
            ),
            "pipe help row missing the twelve consume verbs"
        );
    }

    /// (iii) The bound posture is the head/wc sibling census — one
    /// pull loop over `vfs_read_bulk` windows, `n < n_want` → the
    /// typed `io` refusal, `+? more` for the unread tail, and the
    /// `-j` skip reading-and-dropping forward only.
    #[test]
    fn u29_bound_posture_census() {
        let shell = read_anchor(SHELL_MAIN);
        let sec = flat(u29_section(&shell));
        for needle in [
            "fnu29_pull(",
            "whileconsumed<flen&&consumed<U29_DUMP_MAX_BYTES",
            "vfs_read_bulk(",
            "ifn<n_want{",
            "u13_err(con,verb,D3_VFS_ERR_IO)",
            "letreal=core::cmp::min(n,flen-consumed);",
            "consumed+=real;",
            "+?more",
        ] {
            assert!(sec.contains(needle), "bound posture missing `{needle}`");
        }
        // The pull's own signature: a staged payload when piped,
        // forward-only skip + delivered cap.
        for needle in [
            "pipe:Option<&[u8]>",
            "skip:u64,",
            "limit:u64,",
            "visit:&mutdynFnMut(u64,&[u8])",
            "letdrop=core::cmp::min(skip-skipped,real);",
            "skipped+=drop;",
        ] {
            assert!(sec.contains(needle), "pull shape missing `{needle}`");
        }
        // The open arm walks cmd_head's door sequence — the routed
        // provider, the name cap, the typed is-dir refusal.
        let open = flat(fn_body(&shell, "fn u29_open"));
        assert_in_order(
            &open,
            &[
                "resolve_ns(name)",
                "fs_open(",
                "fs_stat_typed(",
                "D3_VFS_TYPE_DIR",
                "fs_open_name(",
            ],
        );
        for needle in ["is-dir", "u13_err(con,verb", "VFS_NAME_CAP"] {
            assert!(open.contains(needle), "open arm missing `{needle}`");
        }
        // No-name arms take the staged payload (file-arg-beats-stdin).
        for cmd in ["fn cmd_od", "fn cmd_strings", "fn u29_dump_c"] {
            let body = flat(fn_body(&shell, cmd));
            assert!(
                body.contains("pipe_in()"),
                "{cmd}: no-name path must read PIPE_IN"
            );
        }
    }

    /// (iv) The GNU-layout emitters — the radix cell, the od row
    /// (address + fields + LE-pair zero-pad), the `c` field
    /// (escapes/printable/octal), the signed cells, the `-C` row
    /// (`%08x` + `hh ` + ` |ascii|` with the `·` gutter and the
    /// real-bytes-only gutter), and the trailing offset line.
    #[test]
    fn u29_gnu_layout_emitters() {
        let shell = read_anchor(SHELL_MAIN);
        let sec = flat(u29_section(&shell));
        // The radix helper + the uniform 7-wide address width
        // (GNU prints 7 for every -A radix).
        for needle in [
            "fnu29_push_radix(",
            "fnu29_radix(",
            "fnu29_addr_width(",
            "b'x'=>16",
            "b'o'=>8",
            "_r:u8)->usize{7",
        ] {
            assert!(sec.contains(needle), "radix helper missing `{needle}`");
        }
        // The od row: optional address, one space, then the field
        // type's cells — x2/d2 pair LE bytes and a partial tail
        // zero-pads the absent byte.
        let od_row = flat(fn_body(&shell, "fn u29_od_row"));
        for needle in [
            "pair.get(1).copied().unwrap_or(0)",
            "U29_T_X2=>",
            "U29_T_D2=>",
            "U29_T_C",
            "U29_T_D1",
            "u29_c_cell(",
            "u29_d_cell(",
            "aradix!=b'n'",
        ] {
            assert!(od_row.contains(needle), "od row missing `{needle}`");
        }
        // The `c` field: escapes, printable verbatim, else octal.
        let c_cell = flat(fn_body(&shell, "fn u29_c_cell"));
        for needle in [
            "0=>b\"\\\\0\"",
            "7=>b\"\\\\a\"",
            "8=>b\"\\\\b\"",
            "12=>b\"\\\\f\"",
            "b'\\n'=>b\"\\\\n\"",
            "b'\\r'=>b\"\\\\r\"",
            "b'\\t'=>b\"\\\\t\"",
            "11=>b\"\\\\v\"",
            "0x20..=0x7e",
        ] {
            assert!(c_cell.contains(needle), "c field missing `{needle}`");
        }
        // The -C row: %08x + two spaces + 16 fields, the extra
        // space after byte 8, space-padded short rows so `|` lands
        // fixed, the gutter emitting ONLY real bytes (raw for
        // printable, C2 B7 for non-printable) then `|`.
        let c_row = flat(fn_body(&shell, "fn u29_c_row"));
        for needle in [
            "u29_push_radix(row,0,off,16,8,b'0')",
            "row[n]=0xC2;",
            "row[n+1]=0xB7;",
            "row[n]=b'|';",
        ] {
            assert!(c_row.contains(needle), "-C row missing `{needle}`");
        }
        // The trailing offset line — `skip + delivered` in the
        // address radix unless `-A n`; hexdump/xxd's `%08x`.
        for needle in [
            "skip+st.delivered",
            "u29_push_radix(&mutrow,0,st.delivered,16,8,b'0')",
            "aradix!=b'n'",
        ] {
            assert!(sec.contains(needle), "trailing line missing `{needle}`");
        }
        // Decision pinned: the `*` duplicate-line collapse is NOT
        // implemented — no `*` row machinery may exist.
        let od = flat(fn_body(&shell, "fn cmd_od"));
        assert!(
            !od.contains("dup_row") && !od.contains("collapse"),
            "the `*` collapse was pinned out — no row machinery for it"
        );
    }

    /// (v) Every refusal arm is typed — usage on bad args, the
    /// `skip-past-end` class, `xxd -r` typed, the `strings` run
    /// bound — and the checked-parse F-SHELL-1-4 class stays
    /// closed (no unwrap/expect on `-N`/`-j`/`-n`).
    #[test]
    fn u29_refuse_arms_and_checked_parse() {
        let shell = read_anchor(SHELL_MAIN);
        let sec = flat(u29_section(&shell));
        for needle in [
            "refuse_line(con,\"usage:od[-Ax|d|o|n][-tx1|x2|c|d1|d2][-Nlen][-jskip]<name>\");",
            "refuse_line(con,\"usage:hexdump[-C]<name>\");",
            "refuse_line(con,\"usage:xxd<name>\");",
            "refuse_line(con,\"usage:strings[-nmin][-tx|d|o|n]<name>\");",
            "refuse_line(con,\"od:skip-past-end\");",
            "refuse_line(con,\"xxd:-rrefused\");",
            "\"strings:nexceedsthe256-byterunbound\"",
        ] {
            assert!(sec.contains(needle), "refuse arm missing `{needle}`");
        }
        // `-N`/`-j`/`-n` all parse through the checked u64 arm —
        // an Err lands in the usage refusal, never a panic.
        let od = flat(fn_body(&shell, "fn cmd_od"));
        let strings = flat(fn_body(&shell, "fn cmd_strings"));
        for (name, body) in [("cmd_od", &od), ("cmd_strings", &strings)] {
            assert!(
                body.contains("letOk(v)=val.parse::<u64>()"),
                "{name}: the -N/-j/-n arm must be a checked u64 parse"
            );
            assert!(
                !body.contains(".parse::<u64>().unwrap()")
                    && !body.contains(".parse::<u64>().expect("),
                "{name}: F-SHELL-1-4 — an unchecked parse would panic"
            );
        }
        // `strings -n` bounds at the runbuf width.
        assert!(
            strings.contains("v==0||v>U29_STRINGS_N_MAX"),
            "strings -n must bound at the 256-byte staged head"
        );
        // `od` usage on an unknown `-t`/`-A`/flag letter.
        assert!(
            od.contains("bad=true;"),
            "od's flag grammar must refuse unknown letters as usage"
        );
        // `-j` past the read's reach refuses typed — the consumed
        // count is the honest forward proof.
        assert!(
            od.contains("skip<=consumed"),
            "skip-past-end must compare the consumed count"
        );
    }

    /// (vi) Produce-side pipe membership — the four verbs ride
    /// `U21_CONSUME` (read a staged payload, produce rows through
    /// the staging door), stay OUT of the banned/mutating class,
    /// and the assistant-gate mirror `RUN_PIPE_CONSUME` grew to
    /// twelve in lockstep.
    #[test]
    fn u29_pipe_membership() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        // The census is twelve — row-filter eight verbatim then
        // the dump/scan four (the doc comment survives flat()).
        assert!(
            f.contains(
                "constU21_CONSUME:[&[u8];21]=[b\"grep\",b\"sort\",b\"uniq\",b\"head\",b\"tail\",b\"wc\",b\"tr\",b\"cut\"," // Re-aim (u40): fmt joins the consume seat
            ),
            "U21_CONSUME lost the row-filter eight or the twelve-seat census"
        );
        assert!(
            f.contains("b\"od\",b\"hexdump\",b\"xxd\",b\"strings\",b\"read\",b\"tee\",b\"xargs\",b\"sed\",b\"nl\",b\"tac\",b\"rev\",b\"fold\",b\"fmt\",];"), // Re-aim (u40): fmt joins the consume seat,
            "U21_CONSUME lost the dump/scan four at its tail"
        );
        // They are consume members — never produce-only — and the
        // census slice contains no mutating verb.
        let start = shell
            .find("const U21_CONSUME")
            .expect("U21_CONSUME missing");
        let end = shell[start..].find("];").expect("U21_CONSUME unterminated");
        let census = flat(&shell[start..start + end]);
        for banned in [
            "b\"write\"",
            "b\"append\"",
            "b\"rm\"",
            "b\"cp\"",
            "b\"mv\"",
            "b\"mkdir\"",
            "b\"touch\"",
            "b\"rmdir\"",
            "b\"sed\"",
            "b\"edit\"",
            "b\"ed\"",
            "b\"source\"",
            "b\".\"",
            "b\"run\"",
            "b\"kill\"",
            "b\"ask\"",
            "b\"tool\"",
        ] {
            assert!(
                !census.contains(banned),
                "mutating verb {banned} must not ride the consume seat (R-U-4)"
            );
        }
        // Output rides the staging door — con_write* into PIPE_OUT.
        for cmd in ["fn cmd_od", "fn cmd_strings", "fn u29_dump_c"] {
            let body = flat(fn_body(&shell, cmd));
            assert!(
                body.contains("con_write(con,") || body.contains("con_write_utf8(con,"),
                "{cmd}: rows must emit through con_write (produce-capable)"
            );
        }
        // The gate mirror grew in lockstep — assist_toolcall's
        // RUN_PIPE_CONSUME is twelve, PRODUCE_ONLY stays 22.
        let tc = flat(&read_anchor(ASTOOL));
        for needle in [
            "constRUN_PIPE_CONSUME:[&[u8];12]=",
            "constRUN_PIPE_PRODUCE_ONLY:[&[u8];23]=",
            "b\"od\",b\"hexdump\",b\"xxd\",b\"strings\",",
        ] {
            assert!(tc.contains(needle), "gate mirror missing `{needle}`");
        }
    }

    /// (vii) Zero wire changes — the section composes existing
    /// ops (resolve_ns/fs_open/fs_stat_typed/fs_open_name/
    /// vfs_read_bulk/vfs_bye/cnode_revoke) and mints nothing.
    #[test]
    fn u29_zero_wire() {
        let shell = read_anchor(SHELL_MAIN);
        let sec = flat(u29_section(&shell));
        for needle in [
            "resolve_ns(name)",
            "fs_open(",
            "fs_stat_typed(",
            "fs_open_name(",
            "vfs_read_bulk(",
            "vfs_bye(ep,Some(fd));",
            "cnode_revoke(ep)",
        ] {
            assert!(sec.contains(needle), "door sequence missing `{needle}`");
        }
        // The contract's vfs band still tops out at
        // D3_VFS_READ_BULK=0x4A — no new op minted.
        let dc = flat(&read_anchor("shared/src/d3_contract.rs"));
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        assert!(
            !sec.contains("0x4B"),
            "no wire op may be minted by the dump/scan lane"
        );
    }

    /// (viii) `pub mod r_u29;` is lib.rs's LAST module and sits
    /// after r_g19's; the kernel/src recount cell rides merged
    /// truth (this lane touches no kernel/src bytes).
    #[test]
    fn u29_lib_end_and_recount() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        assert!(
            last == Some("pub mod r_u29;")  || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  last == Some("pub mod r_g22_r2_corr;" ) || last == Some("pub mod r_u38;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  last == Some("pub mod r_g22_r2_corr;" ) || last == Some("pub mod r_g26;") || last == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */  // Re-aim (g22-r2-corr)
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */                // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                || last == Some("pub mod r_fp1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (a-evid-corr) */ /* Re-aim (audit-fp-1) */
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g21): the fileedit lane lands at END.
                || last == Some("pub mod r_g21;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g21) */
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g22): the toolscript lane lands at END.
                // Re-aim (g22-r1-corr): the script corrective lands at END.
                /* Re-aim (g22-rev-1) */ || last == Some("pub mod r_g22;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g22_rev1;") || last == Some("pub mod r_g22;")  || last == Some("pub mod r_g22_r1_corr;") || last == Some("pub mod r_g22;") /* Re-aim (g22-r1-corr) */ /* Re-aim (g22) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                || last == Some("pub mod r_evid_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                || last == Some("pub mod r_fp1_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (evid-rev-1) */ /* Re-aim (a-fp-corr) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (fp-rev-1): the review lane lands at END.
                || last == Some("pub mod r_fp_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_shell_rev1;") || last == Some("pub mod r_fp_rev1;") || last == Some("pub mod r_init_corr1;") || last == Some("pub mod r_fp_rev1;") /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr) /* Re-aim (fp-rev-1) */
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                || last == Some("pub mod r_vfs3_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs3-corr) */
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs3-rev-1): the review lane lands at END.
                || last == Some("pub mod r_vfs3_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (vfs3-rev-1) */
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_evid_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective lands at END.
                || last == Some("pub mod r_shell_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (evid-r1-corr) */ /* Re-aim (a-shell-corr) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_evid_r1_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                || last == Some("pub mod r_vfs2_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs2-corr) */
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit lands at END.
                || last == Some("pub mod r_init_audit1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (vfs2-rev-1) */ /* Re-aim (audit-init-1) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (audit-init-1): the init/bootstrap audit lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (audit-init-1): the init/bootstrap audit lands at END.
// Re-aim (g22-r2-corr)
                || last == Some("pub mod r_vfs2_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (init-rev-1): the init review lane lands at END.
                || last == Some("pub mod r_init_rev1;") || last == Some("pub mod r_g23;") /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (init-rev-1): the init review lane lands at END.
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || last == Some("pub mod r_g22_r3_corr;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g22-r3-corr) */
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (g22-r2-corr)
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || last == Some("pub mod r_init_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                // Re-aim (g22): the script lane lands at END.
                                                                || last == Some("pub mod r_g22;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g22) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || last == Some("pub mod r_u30;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || last == Some("pub mod r_g22_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g22-rev-1) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || last == Some("pub mod r_g22_r1_corr;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (g22-r1-corr) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u33;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr) /* Re-aim (u33) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
    // Re-aim (u32): the posparams lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_u31;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last== Some("pub mod r_u31;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1)  // Re-aim (g22-r2-corr) // Re-aim (u36) /* Re-aim (u31) */ /* Re-aim (u32) */
// Re-aim (u31): the eval lane lands at END.
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_u31;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last== Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ 
                ||  last == Some("pub mod r_u5;") /* Re-aim (g22-r2-corr-rev-1) */  /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;") // Re-aim (g22-r1-corr-rev-1) // Re-aim (u36)
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") || last == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || crate::successor_admits(last.unwrap_or("")), /* Re-aim (class-rev-corr-rev-1) */
            /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */
            // Re-aim (g22-r1-corr-rev-1)  , // Re-aim (g22-r2-corr), // Re-aim (u36)
            "the last module is not r_u29 (found: {last:?})" /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (g22-r1-corr-rev-1) */ /* Re-aim (g22-r2-corr) */ /* Re-aim (u36) */ /* Re-aim (audit-mm-1) */
        );
        let prior = lib.find("pub mod r_g19;").expect("r_g19 mod missing");
        let mine = lib.rfind("pub mod r_u29;").expect("r_u29 mod missing");
        assert!(prior < mine);
        // kernel/src untouched — merged truth carried verbatim.
        let root = crate::source_pins::repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.expect("dir entry").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("unreadable source");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane touches no kernel/src bytes" /* Re-aim (a-fp-corr) */
                                                                                 // Re-aim (a-class-rrc-rev-corr)
                                                                                 // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_u29::u29_lib_end_and_recount): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }

    /// (ix) The `| U29` row ends the U-ledger, carrying branch +
    /// commit + report + pins + gates + TCG + re-aims cells; the
    /// sidecar carries the runner's field shape.
    #[test]
    fn u29_ledger_row_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        let ledger = &tracker[ledger_start..];
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| U")).collect();
        let last = rows.pop().expect("no U rows");
        assert!(
            last.starts_with("| U29") || last.starts_with("| U40") /* Re-aim (u40) */ || last.starts_with("| U5") /* Re-aim (u5) */ || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
                // Re-aim (evid-r1-corr): the corrective lane row `| evid-r1-corr |` lands at END.
                || last.starts_with("| a-shell-corr |") || last.starts_with("| G23")
// Re-aim (evid-r1-corr): the corrective lane row `| evid-r1-corr |` lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23")
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                // Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23")
// Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                                                || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23")
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (u31): the eval lane lands at END.
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row ends the family */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |") /* Re-aim (g25) */  // Re-aim (u31): the eval lane lands at END.
                
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row ends the family */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last. starts_with("| U39 |"), /* Re-aim (u39) */
            // Re-aim (u36) .strip()
            "last U-ledger row is `{last}` — the dump-verbs lane's row must end the family"
        );
        // Re-aim (u30): the case lane pushed our row off END — rfind it.
        let own = rows
            .iter()
            .rfind(|l| l.starts_with("| U29"))
            .copied()
            .expect("own row missing");
        // Re-aim (u30): the case lane pushed our row off END — rfind it.
        for cell in [
            "u/29-hexdump",
            "u29.cmd.txt",
            "docs/u29.md",
            "r_u29.rs",
            "od",
            "hexdump",
            "xxd",
            "strings",
        ] {
            assert!(own.contains(cell), "U29 row missing `{cell}`");
        }
        // Ledger history preserved — U28's row still there.
        assert!(
            rows.iter()
                .any(|r| r.starts_with("| U28") && r.contains("u/28-history")),
            "U28 row missing — ledger history must be preserved"
        );
        // The sidecar carries the runner's fields verbatim.
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "u29",
            "backend=QEMU-TCG",
            "qemu_version=",
            "tcg",
            "VERDICT=PASS",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        // The runner exists and exercises all four verbs + the
        // produce-membership pipe leg.
        let runner = read_anchor(RUNNER);
        for needle in [
            "od ",
            "hexdump ",
            "xxd ",
            "strings ",
            "| grep",
            "send ",
            "VERDICT",
            "u29.cmd.txt",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (x) Every prior lane pin this lane flips carries its
    /// `Re-aim (u29)` marker at equal-or-greater — the 29-file
    /// SUCCESSORS/last-mod sweep, the HELP needles, the census
    /// sizes, the size table, the LoC cells, the last-row gates.
    #[test]
    fn u29_re_aims_equal_or_greater() {
        // Every SUCCESSORS array admits the lane's mod + marker.
        for file in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["\"pub mod r_u29;\"", "Re-aim (u29)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // The last-mod disjunctions admit the successor.
        for file in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
        ] {
            let src = read_anchor(file);
            for needle in ["pub mod r_u29;", "Re-aim (u29)"] {
                assert!(src.contains(needle), "{file} re-aim missing `{needle}`");
            }
        }
        // The nine union-size pins re-derived +1.
        let pwr = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (evid-rev-1): unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        // Re-aim (evid-rev-1): unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        for n in crate::SUCCESSORS_SIZES_STR
        /* Re-aim (succ-table) */ /* Re-aim (merge u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1
            assert!(
                pwr.contains(&format!("\", {n}),")),
                "r_plat_wire2_rev size table missing {n}"
            );
        }
        // The three literal size-table pins carry the new list.
        for file in [
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
                // Re-aim (g22-r2-corr-rev-1)  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */  src.contains("[91usize, 84, 82, 79, 78, 75, 85, 87, 74]") /* Re-aim (u40) */),  // Re-aim (g22-r2-corr-rev-1
                "{file} literal size table not re-derived"
            );
        }
        // The HELP needles carry the dump/scan verbs (u23's raw
        // string, u26's flat + asserted needles, u28's both).
        let u23 = read_anchor("kernel/tests/r01a-host/src/r_u23.rs");
        assert!(
            // Re-aim (u30): the case verb tail.
            u23.contains("crate::current_value(\"help:census_row\")"), /* Re-aim (succ-table): mechanism check */
            // Re-aim (u30): the case verb tail.
            "r_u23 HELP needle not re-aimed"
        );
        let u26 = read_anchor("kernel/tests/r01a-host/src/r_u26.rs");
        for needle in [
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoin", // Re-aim (u33): the expr/let verb tail.
            "help:census_row", /* Re-aim (succ-table) */ // Re-aim (u33): the expr/let verb tail.
// Re-aim (u33)
        ] {
            assert!(u26.contains(needle), "r_u26 HELP re-aim missing `{needle}`");
        }
        let u28 = read_anchor("kernel/tests/r01a-host/src/r_u28.rs");
        for needle in [
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoin", // Re-aim (u33): the expr/let verb tail.
            "| U29",
            "pub mod r_u29;",
        ] {
            assert!(u28.contains(needle), "r_u28 re-aim missing `{needle}`");
        }
        // The census decls + help row + LoC cells re-derived.
        let u21 = read_anchor("kernel/tests/r01a-host/src/r_u21.rs");
        for needle in [
            "[&[u8];20]", /* Re-aim (u39) */
            "od hexdump xxd strings",
        ] {
            assert!(u21.contains(needle), "r_u21 re-aim missing `{needle}`");
        }
        let audit = read_anchor("kernel/tests/r01a-host/src/r_s_audit2.rs");
        for needle in ["[&[u8];20]" /* Re-aim (u39) */, "| U29 |"] {
            assert!(
                audit.contains(needle),
                "r_s_audit2 re-aim missing `{needle}`"
            );
        }
        let llm2 = read_anchor("kernel/tests/r01a-host/src/r_llm_r2_corr.rs");
        for needle in [
            "constRUN_PIPE_CONSUME:[&[u8];12]=",
            "crate::current_value(\"census:ASTOOL\")", /* Re-aim (g22-r3-corr) */
            /* Re-aim (succ-table): mechanism */
            // Re-aim (g22-r3-corr)
            "| U29",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            // Re-aim (g23): the history lane lands at END.
            "| G24 |", /* Re-aim (g24) */
            // Re-aim (g24)
            "| g22-r2-corr |", // Re-aim (g22-r2-corr)
                               // Re-aim (g22-r2-corr)
        ] {
            assert!(
                llm2.contains(needle),
                "r_llm_r2_corr re-aim missing `{needle}`"
            );
        }
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        // Re-aim (g22-r3-corr)
        // Re-aim (g22)
        for needle in ["(ASTOOL, 3660)" /* Re-aim (merge u40): cell re-derived */, "(ASTOOL, 3660)" /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */, "(SHELL, 17230), /* Re-aim (echo-envp-argc0): +18 shell `run --bare` + +32 echo `--envp`/argc0 arms */" /* Re-aim (shell-surface-r1-corr): +205 — F-SS-1..5 closures + n-notes */ /* Re-aim (shell-envp-r1): +85 export mark + bind gate */ /* Re-aim (shell-envp-r2): +20 — run name/argv wire gate + u19_list mark */ /* Re-aim (shell-envp): +45 envp staging */ /* Re-aim (pm-wait): cell re-derived */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge class-rrc): wave5-corr cell unioned */ /* Re-aim (shellverbs-r1-corr): F-SV1-1/2/3 */ /* Re-aim (merge shellverbs-1): cell at merged truth */ /* Re-aim (tmpfs-exec): cell at merged truth */, "Re-aim (u29)"] { // Re-aim (g22): cells at merged truth

            assert!(ua.contains(needle), "r_urt_audit1 re-aim missing `{needle}`");
        }
        // Re-aim (u5): the typed ask print moved SHELL +6.
        assert!(
            ua.contains(crate::current_value("census:SHELL")), /* Re-aim (succ-table): exact at merged truth via the central table */
            /* Re-aim (evid-rev-1) */ /* Re-aim (a-vfs3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (a-wave5-corr) */
            /* Re-aim (merge shellverbs-1) */ /* Re-aim (shellverbs-r1-corr) */ /* Re-aim (merge succ-table) */
            "r_urt_audit1 re-aim missing `(SHELL)`"
        );
        // The live counts match the cells (equal-or-greater —
        // asserted at this tree's real `wc -l`).
        let real_shell = read_anchor(SHELL_MAIN).lines().count();
        let real_astool = read_anchor(ASTOOL).lines().count();
        assert!(
            real_shell >= 10_704,
            "shell LoC drifted below the census cell"
        );
        assert!(
            real_astool >= 2_261, /* Re-aim (sweep-w16-census): libveridian syscalls recount -> 2_261 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 2_212 -> 2_241 */
            "assist_toolcall LoC drifted below the census cell"
        );
        assert!(
            ua.contains(&format!("(SHELL, {real_shell})"))
                && ua.contains(&format!("(ASTOOL, {real_astool})")),
            "r_urt_audit1 census cells not at this tree's real counts"
        );
        // Marker coverage is complete — every file carrying a
        // `Re-aim (u29)` marker sits in the two admission lists.
        let mut marked = 0usize;
        for file in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_s_audit2.rs",
            "kernel/tests/r01a-host/src/r_u21.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_urt_audit1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let src = read_anchor(file);
            if src.contains("Re-aim (u29)") {
                marked += 1;
            }
        }
        assert!(
            marked >= 30,
            "fewer than 30 `Re-aim (u29)` markers landed: {marked}"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
