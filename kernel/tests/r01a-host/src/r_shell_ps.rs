//! Lane `feat/shell-ps` (r_shell_ps): pins for the shell's `ps`
//! verb — the live proc table off the pm door's LIST pull.
//!
//! The verb itself landed with Track U.5 (`pm_ps`/`cmd_ps`, the
//! spawn-door merge `15dc2212`): `ps`/`domains` open the `pm` epoch,
//! arm the LIST pull (`SPAWN_OP_LIST` `0x72` → `ACK | count<<32`),
//! drain `count * SPAWN_ROW_WORDS` staged words one
//! `SPAWN_OP_NEXT` (`0x74`) per call until the door's staged end
//! (`SPAWN_OP_DONE` `0x78`), decode each `[pid, state|code<<32,
//! name_w0..w3]` row, and print it — then CLOSE. When `pm` is
//! unbound the verb degrades to the registry-probe table (the U4
//! `domains` shape, kept honest). This lane pins the merged-truth
//! wire shape end to end — no ABI/wire change, LIST/NEXT/DONE and
//! the row layout are the contract's own.
//!
//! What the pins prove without booting:
//!
//!   * `ps` is a real verb — dispatch arm, help row, and the
//!     U21 produce-only pipe seat all name it;
//!   * the pull drives the contract's sequence verbatim — HELLO via
//!     `pm_open`, `SPAWN_OP_LIST` arms the pull, `pm_next` issues one
//!     `SPAWN_OP_NEXT` per staged word, `pull_bounded` under
//!     `spawn_pull_word` classifies each reply (DONE/ERR sentinels,
//!     kernel lapse band), and `pm_close` ends the epoch;
//!   * the decode is bounded — `want` is the ACK'd `count *
//!     SPAWN_ROW_WORDS`, the 6-word `row_buf` recycles per row, a
//!     sentinel inside the armed window is `Ambiguous` (refused
//!     wire-ambiguity), a word past it is `Overrun`, a missing reply
//!     is `Lapsed` — never a silent fold mid-table;
//!   * every refusal is typed — a non-ACK LIST falls back to the
//!     probe table, an ERR terminator prints `ps: <errtag>`, and
//!     wire anomalies print `ps: refused wire-ambiguity` /
//!     `ps: pull lapsed`;
//!   * the door side stages the honest bound — LIST arms
//!     `proc_table::len()` rows under `PULL_WORDS_CAP`
//!     (`PROC_TABLE_MAX * SPAWN_ROW_WORDS`), an idle/unarmed NEXT is
//!     `DONE` by definition, and `name_field_pull_safe` keeps a
//!     minted proc name from ever colliding with stream control;
//!   * deliverables: MODS/ROWS admit `r_shell_ps` / `| shell-ps |`
//!     at sorted positions, lib.rs END decl, TRACK-U row at END,
//!     sidecar fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SHELL: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/spawn_contract.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const TABLE: &str = "pm/src/proc_table.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shell-ps.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Slice from `sig`'s occurrence to the next item boundary —
    /// the pin files' top-level fns need only the unindented
    /// terminators (no `    fn ` marker, so this slicer does not
    /// join the r_evid1 over-slice census).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\nimpl ",
            "\nmod ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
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

    /// `ps` is a registered verb: the dispatch arm aliases it to
    /// `domains` (one proc-table verb, two names), the help row
    /// documents it, and it holds a produce-only pipe seat (a `ps`
    /// stage emits rows, never reads PIPE_IN).
    #[test]
    fn ps_verb_registered() {
        let shell = read_anchor(SHELL);
        assert!(shell.contains("\"ps\" | \"domains\" => cmd_ps(con)"));
        assert!(shell.contains("  ps/domains - pm door LIST + band budget; probe fallback"));
        assert!(shell.contains("b\"ps\", b\"domains\""));
        // cmd_ps tries the pm door first; the probe table is only the
        // degradation path.
        let body = fn_body(&shell, "fn cmd_ps");
        assert_in_order(
            body,
            &[
                "if pm_ps(con) {",
                "return;",
                "domains by registry probe (no thread door - R-U-6):",
                "PROBE_NAMES",
            ],
        );
    }

    /// The wire call pattern: `pm_ps` binds the epoch, issues LIST,
    /// splits the reply, then drains the armed pull through
    /// `pm_next`/`pull_bounded` under the spawn alphabet — and only
    /// then runs the budget footer and closes. `pm_next` itself is
    /// the single `SPAWN_OP_NEXT` word on the bound epoch.
    #[test]
    fn list_next_done_wire_shape() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn pm_ps");
        assert_in_order(
            body,
            &[
                "let Some(ep) = pm_open()",
                "call_words(ep, &[sc::SPAWN_OP_LIST, 0, 0, 0, 0, 0, 0, 0])",
                "let (class, count) = sc::spawn_reply_split(reply);",
                "if class != sc::SPAWN_OP_ACK {",
                "con_line(con, \"processes (pm door LIST):\");",
                "pull_bounded(",
                "pm_budget(con, ep);",
                "pm_close(ep);",
                "true",
            ],
        );
        let next = fn_body(&shell, "fn pm_next");
        assert!(next.contains("call_words(ep, &[sc::SPAWN_OP_NEXT, 0, 0, 0, 0, 0, 0, 0])"));
        // The contract's op band the verb rides — unchanged (no §13
        // amendment: LIST/NEXT/DONE predate this lane).
        let sc = read_anchor(CONTRACT);
        for needle in [
            "pub const SPAWN_OP_LIST: u64 = 0x72;",
            "pub const SPAWN_OP_NEXT: u64 = 0x74;",
            "pub const SPAWN_OP_DONE: u64 = 0x78;",
            "pub const SPAWN_OP_ACK: u64 = 0x76;",
            "pub const SPAWN_OP_ERR: u64 = 0x77;",
            "pub const SPAWN_ROW_WORDS: usize = 6;",
        ] {
            assert!(sc.contains(needle), "contract missing `{needle}`");
        }
    }

    /// The pull is bounded on both ends: `want` is exactly the ACK'd
    /// row count times the row stride (a sentinel inside the window
    /// is a proven collision, a word past it an overrun), and the
    /// 6-word row buffer is consumed by `pm_row_print` only when a
    /// full row staged.
    #[test]
    fn row_decode_bounded() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn pm_ps");
        for needle in [
            "let want = (count as usize).saturating_mul(sc::SPAWN_ROW_WORDS);",
            "let mut row_buf = [0u64; 6];",
            "spawn_pull_word",
            "row_buf[i % sc::SPAWN_ROW_WORDS] = w;",
            "if i % sc::SPAWN_ROW_WORDS == sc::SPAWN_ROW_WORDS - 1 {",
            "pm_row_print(con, &row_buf);",
        ] {
            assert!(body.contains(needle), "pm_ps missing `{needle}`");
        }
        // The row decode: `[pid, state|code<<32, name_w0..w3]` —
        // state is the low-32 class (ADR-0013 splits the kernel code
        // off the high half), name bytes ride the four tail words
        // little-endian, and every SPAWN_STATE_* class prints a tag.
        let row = fn_body(&shell, "fn pm_row_print");
        for needle in [
            "let pid = row_buf[0];",
            "let state = row_buf[1] & 0xFFFF_FFFF;",
            "let code = row_buf[1] >> 32;",
            "row_buf[2 + i]",
            "sc::SPAWN_STATE_LIVE",
            "sc::SPAWN_STATE_EXITED",
            "sc::SPAWN_STATE_KILLED",
            "sc::SPAWN_STATE_FAULTED",
            "  pid ",
        ] {
            assert!(row.contains(needle), "pm_row_print missing `{needle}`");
        }
        let sc = read_anchor(CONTRACT);
        for needle in [
            "pub const SPAWN_STATE_LIVE: u64 = 1;",
            "pub const SPAWN_STATE_EXITED: u64 = 2;",
            "pub const SPAWN_STATE_KILLED: u64 = 3;",
            "pub const SPAWN_STATE_FAULTED: u64 = 4;",
        ] {
            assert!(sc.contains(needle), "contract missing `{needle}`");
        }
    }

    /// Every refusal path is typed: a door that won't ACK the LIST
    /// degrades to the probe table (`pm_ps` → `false`), a mid-stream
    /// ERR terminator prints its tag, an in-window sentinel or a
    /// past-window data word refuses as wire-ambiguity, and a
    /// transport lapse prints `ps: pull lapsed` — never a hang,
    /// never a fabricated row.
    #[test]
    fn refusal_paths_typed() {
        let shell = read_anchor(SHELL);
        let body = fn_body(&shell, "fn pm_ps");
        assert_in_order(
            body,
            &[
                "let Some(ep) = pm_open() else {\n        return false;",
                "if class != sc::SPAWN_OP_ACK {\n        pm_close(ep);\n        return false;",
                "PullDrain::Done { tail, .. } => {",
                "if tc == sc::SPAWN_OP_ERR {",
                "pm_err_tag(con, tcode);",
                "PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {",
                "ps: refused wire-ambiguity",
                "PullDrain::Lapsed { .. } => {",
                "ps: pull lapsed",
            ],
        );
        // The NEXT-leg classifier the pull rides: bare DONE/ERR words
        // are stream control and the kernel lapse band is a lapse —
        // a typed `ERR | code<<32` mid-stream stays DATA by the
        // exact-word rule (F-DOOR2-3), so a row word can never be
        // misread as a terminator.
        let urt = read_anchor(URT);
        let class = fn_body(&urt, "pub fn spawn_pull_word");
        for needle in [
            "is_lapse_word(w)",
            "PullWord::Lapsed",
            "w == spawn_contract::SPAWN_OP_DONE",
            "w == spawn_contract::SPAWN_OP_ERR",
            "PullWord::Sentinel",
            "PullWord::Data",
        ] {
            assert!(class.contains(needle), "spawn_pull_word missing `{needle}`");
        }
    }

    /// Door side, the honest bound: LIST arms exactly the live proc
    /// table (`proc_table::len()` rows staged under
    /// `PULL_WORDS_CAP` = `PROC_TABLE_MAX` × `SPAWN_ROW_WORDS`), an
    /// unarmed or exhausted pull serves `DONE` (idle NEXT is DONE),
    /// and `name_field_pull_safe` funnels every recorded name clear
    /// of the pull sentinels — so the shell's decode bound is the
    /// door's own staged bound.
    #[test]
    fn door_side_bounded_table() {
        let door = read_anchor(DOOR);
        assert!(door.contains(
            "const PULL_WORDS_CAP: usize = crate::proc_table::PROC_TABLE_MAX * sc::SPAWN_ROW_WORDS;"
        ));
        assert_in_order(
            &door,
            &[
                "sc::SPAWN_OP_LIST => {",
                "let count = proc_table::len();",
                "pull.arm_rows(0, count);",
                "sc::spawn_reply(sc::SPAWN_OP_ACK, count as u64)",
            ],
        );
        let next_arm = fn_body(&door, "sc::SPAWN_OP_NEXT => {");
        for needle in [
            "if pull.armed && pull.cursor < pull.len {",
            "sc::spawn_reply(sc::SPAWN_OP_DONE, 0)",
        ] {
            assert!(next_arm.contains(needle), "NEXT arm missing `{needle}`");
        }
        let table = read_anchor(TABLE);
        assert!(table.contains("pub const PROC_TABLE_MAX: usize = 20;"));
        assert!(table.contains("fn name_field_pull_safe"));
        assert!(table.contains(
            "word == sc::SPAWN_OP_DONE || word == sc::SPAWN_OP_ERR || is_lapse_word(word)"
        ));
    }

    /// Deliverables per lane convention: MODS/ROWS sorted admits,
    /// lib.rs END decl, the TRACK-U row at END, the sidecar shape.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_shell_ps;"), "MODS missing");
        assert!(successor_admits("| shell-ps |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_shell_ps;" || crate::successor_admits(last_mod.trim()),
            "r_shell_ps must be the lib.rs END decl or a successor"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| shell-ps |"), "ledger row missing");
        // The lane row is the ledger's last `| ` row.
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no table rows in TRACK-U");
        assert!(
            last_row.starts_with("| shell-ps |") || crate::successor_admits(last_row.trim()),
            "shell-ps row must close the ledger (found: {last_row})"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(sc.contains("feat/shell-ps"), "sidecar missing branch name");
    }
}
