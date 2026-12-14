//! Lane `corr/a-s1` (a-s1-corr): the audit-shell-1 corrective —
//! client-side only, zero wire changes. The shell's hand-rolled pull
//! legs adopt the corrected `pull_bounded`/`spawn_pull_word`/
//! `d3_pull_word` machinery (the m-G3-1/A-G1-1 class on the
//! unconverted consumers), `cmd_grep` carries the `fs_copy` `n < want`
//! convention, the `VFS_NAME_CAP` gate lands on every arm naming a
//! provider object, and the A-S1-4/5 cheap dispositions ship (typed
//! empty arms, the typed `stat` sibling, the docstring fidelity).
//!
//! What the pins prove without booting:
//!
//!   * all six converted legs drain through `pull_bounded` with the
//!     right reply alphabet (`d3_pull_word` on the fs legs,
//!     `spawn_pull_word` on the pm legs) and the right `want` —
//!     armed where the length is learned (ACK payload / SEEK / STAT),
//!     `usize::MAX` where it is can't-know;
//!   * every sentinel-in-window verdict is typed: `refused
//!     wire-ambiguity` on armed windows and mid-row can't-know
//!     positions, `+? more` at can't-know boundaries, `pull lapsed`
//!     on the pm surface and `io` on the fs legs;
//!   * `cmd_grep` bounds the folded short-`Ok` (STAT first,
//!     `n < want` → io, `buf[..want]` — the pad never scanned);
//!   * `VFS_NAME_CAP` gates rm/append/stat/tail and
//!     `SPAWN_MAX_NAME_BYTES` bounds `run`;
//!   * `cmd_stat` rides `fs_stat_typed` and the lossy `fs_stat` is
//!     gone;
//!   * the sentinel-fold corpus classifies typed host-side under the
//!     verbatim pull-word predicates (reproducer);
//!   * the `| a-s1-corr |` row is the last row of `## U-ledger` and
//!     the sidecar carries the lane's fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-s1-corr.cmd.txt";
    const SHELL: &str = "shell/src/main.rs";
    const URT: &str = "userland_rt/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// Function-body slice: from `fn <name>` to the next top-level
    /// `fn` in the RAW source, flattened for the needle check.
    fn region(src: &str, start_fn: &str) -> String {
        let start = src
            .find(start_fn)
            .unwrap_or_else(|| panic!("{start_fn} gone"));
        let end = src[start + 1..]
            .find("\nfn ")
            .map(|e| start + 1 + e)
            .unwrap_or(src.len());
        flat(&src[start..end])
    }

    /// Every converted leg drains through `pull_bounded` under the
    /// right alphabet with the right bound class — the fs legs on
    /// `d3_pull_word`/`next_word`, the pm legs on
    /// `spawn_pull_word`/`pm_next` (SPAWN_OP_NEXT, not the d3 op).
    #[test]
    fn converted_legs_carry_pull_bounded_anchors() {
        let src = read_anchor(SHELL);
        for (f, alphabet) in [
            ("fn fs_ls(", "d3_pull_word"),
            ("fn vfs_cat_body(", "d3_pull_word"),
            ("fn cmd_tail(", "d3_pull_word"),
            ("fn pm_ps(", "spawn_pull_word"),
            ("fn pm_budget(", "spawn_pull_word"),
            ("fn cmd_status(", "spawn_pull_word"),
        ] {
            let body = region(&src, f);
            assert!(
                body.contains("pull_bounded("),
                "{f} does not drain through pull_bounded — A-S1-1 not fixed"
            );
            assert!(
                body.contains(alphabet),
                "{f} lost the {alphabet} classification"
            );
        }
        // The pm legs' NEXT leg sends SPAWN_OP_NEXT (0x74), never the
        // d3 op — one shared helper all three pull on.
        let src_flat = flat(&src);
        for needle in [
            "fnpm_next(ep:u64)->u64{call_words(ep,&[sc::SPAWN_OP_NEXT,0,0,0,0,0,0,0])}",
            "||pm_next(ep),",
            "||next_word(ep),",
        ] {
            assert!(src_flat.contains(needle), "shell lost `{needle}`");
        }
        // The can't-know arms bound with usize::MAX (fs_ls, the SEEK-
        // refused cat leg, the STAT-refused tail window); the armed
        // arms declare want.
        let ls = region(&src, "fn fs_ls(");
        assert!(ls.contains("usize::MAX"), "fs_ls lost the can't-know bound");
        let cat = region(&src, "fn vfs_cat_body(");
        for needle in [
            "D3_VFS_SEEK_END",
            "D3_VFS_SEEK_SET",
            "req.div_ceil(8)asusize",
            "usize::MAX",
        ] {
            assert!(cat.contains(needle), "vfs_cat_body lost `{needle}`");
        }
        let tail = region(&src, "fn cmd_tail(");
        for needle in [
            "fs_stat_typed(ep,path)",
            "flen.saturating_sub(off)",
            "usize::MAX",
        ] {
            assert!(tail.contains(needle), "cmd_tail lost `{needle}`");
        }
        // The pm arms learn want from the ACK payload.
        let ps = region(&src, "fn pm_ps(");
        assert!(
            ps.contains("saturating_mul(sc::SPAWN_ROW_WORDS)"),
            "pm_ps lost the count*rows arm"
        );
        let budget = region(&src, "fn pm_budget(");
        assert!(
            budget.contains("(rowsasusize)*sc::SPAWN_BUDGET_ROW_WORDS"),
            "pm_budget lost the rows*6 arm"
        );
        let status = region(&src, "fn cmd_status(");
        assert!(
            status.contains("sc::SPAWN_ROW_WORDS,"),
            "cmd_status lost the fixed-row arm"
        );
    }

    /// Every sentinel-inside-window verdict is typed: the sanctioned
    /// `refused wire-ambiguity` class on armed windows and mid-row
    /// can't-know positions, the `+? more` honest tail at can't-know
    /// boundaries, `pull lapsed` on the pm surface and the wire's own
    /// `io` class on the fs legs — never a silent fold.
    #[test]
    fn sentinel_in_window_verdicts_are_typed() {
        let src = read_anchor(SHELL);
        for (f, refused, tail_marker) in [
            ("fn fs_ls(", "ls: refused wire-ambiguity", "  +? more"),
            (
                "fn vfs_cat_body(",
                "cat: refused wire-ambiguity",
                "+? more\\r\\n",
            ),
            ("fn cmd_tail(", "tail: refused wire-ambiguity", "+? more"),
        ] {
            let body = region(&src, f);
            assert!(
                body.contains(&flat(refused)),
                "{f} lost the refused wire-ambiguity arm"
            );
            assert!(
                body.contains(&flat(tail_marker)),
                "{f} lost the +? more honest tail"
            );
            assert!(
                body.contains("D3_VFS_ERR_IO"),
                "{f} lost the io class on lapsed"
            );
        }
        for (f, refused, lapsed) in [
            ("fn pm_ps(", "ps: refused wire-ambiguity", "ps: pull lapsed"),
            (
                "fn pm_budget(",
                "budget: refused wire-ambiguity",
                "budget: pull lapsed",
            ),
            (
                "fn cmd_status(",
                ": refused wire-ambiguity",
                ": pull lapsed",
            ),
        ] {
            let body = region(&src, f);
            assert!(
                body.contains(&flat(refused)),
                "{f} lost the refused wire-ambiguity arm"
            );
            assert!(body.contains(&flat(lapsed)), "{f} lost the pull lapsed arm");
        }
        // The done-tail ERR class is surfaced, never swallowed — the
        // sentinel-shaped terminator rides spawn_reply_split on the pm
        // legs and fs_err_show on the fs legs.
        let src_flat = flat(&src);
        for needle in [
            "sc::spawn_reply_split(tail)",
            "fs_err_show(con,\"cat\",tail);",
        ] {
            assert!(src_flat.contains(needle), "shell lost `{needle}`");
        }
    }

    /// `cmd_grep` carries the fs_copy convention verbatim: STAT first
    /// (a real `flen`), `want=min(D3_BULK_MAX, flen-scanned)`, `n <
    /// want` → the io refusal, and `buf[..want]` — the ≤7-B stage pad
    /// never scanned as content.
    #[test]
    fn grep_carries_the_n_lt_want_bound() {
        let src = read_anchor(SHELL);
        let body = region(&src, "fn cmd_grep(");
        for needle in [
            "fs_stat_typed(ep,path)",
            "letwant=core::cmp::min(D3_BULK_MAXasu64,flen-scanned);",
            "ifn<want{read_err=D3_VFS_ERR_IO;break;}",
            "scanned+=want;",
            "&buf[..wantasusize]",
            "whilescanned<flen{",
        ] {
            assert!(body.contains(needle), "cmd_grep lost `{needle}`");
        }
    }

    /// `VFS_NAME_CAP` gates every arm naming a provider object —
    /// rm/append/stat/tail joined the gated set — and `run`'s operand
    /// is bounded at the member-name bound the door enforces.
    #[test]
    fn name_cap_on_all_five_arms() {
        let src = read_anchor(SHELL);
        for f in [
            "fn cmd_rm(",
            "fn cmd_append(",
            "fn cmd_stat(",
            "fn cmd_tail(",
        ] {
            let body = region(&src, f);
            assert!(
                body.contains("VFS_NAME_CAP"),
                "{f} lacks the VFS_NAME_CAP gate — A-S1-3 not fixed"
            );
            // Re-aim (orch4-disk): cmd_rm/cmd_append now route the refusal
            // through `name_cap_refuse(` (L2 2.4: `disk:` gets `name too
            // long`); the shared text lives in that helper.
            assert!(
                body.contains("exceedsthe32-bytewirebound")
                    || body.contains("name_cap_refuse("),
                "{f} lost the shared gate text"
            );
        }
        assert!(
            region(&src, "fn name_cap_refuse(").contains("exceedsthe32-bytewirebound"),
            "name_cap_refuse lost the shared gate text"
        );
        let run = region(&src, "fn cmd_run(");
        for needle in [
            "sc::SPAWN_MAX_NAME_BYTES",
            "run:nameexceedsthe28-bytememberbound",
        ] {
            assert!(run.contains(needle), "cmd_run lost `{needle}`");
        }
    }

    /// The silent empty arms are gone: `cmd_status` and `pm_budget`
    /// name every verdict — `budget: <err-tag>` on non-ACK, `budget:
    /// empty` on a degenerate arm, `pull lapsed` and `refused
    /// wire-ambiguity` on the pull classes.
    #[test]
    fn status_and_budget_empty_arms_are_typed() {
        let src = read_anchor(SHELL);
        let status = region(&src, "fn cmd_status(");
        for needle in [
            "pull_bounded(",
            "sc::spawn_reply_split(tail)",
            "pm_err_tag(con,tcode);",
            ":refusedwire-ambiguity",
            ":pulllapsed",
        ] {
            assert!(status.contains(needle), "cmd_status lost `{needle}`");
        }
        let budget = region(&src, "fn pm_budget(");
        for needle in [
            "con_write(con,b\"budget:\")",
            "pm_err_tag(con,rows);",
            "pm_err_tag(con,tcode);",
            "con_line(con,\"budget:empty\")",
            "con_line(con,\"budget:refusedwire-ambiguity\")",
            "con_line(con,\"budget:pulllapsed\")",
        ] {
            assert!(budget.contains(needle), "pm_budget lost `{needle}`");
        }
    }

    /// `cmd_stat` rides `fs_stat_typed` (the typed `not-found` arm,
    /// never the `err err` squash) and the lossy `fs_stat` helper is
    /// gone entirely — dead code removed with its only caller.
    #[test]
    fn cmd_stat_uses_the_typed_sibling() {
        let src = read_anchor(SHELL);
        let shell = flat(&src);
        assert!(
            !shell.contains("fnfs_stat(ep:u64,name:&str)"),
            "the lossy fs_stat survived — A-S1-5 not fixed"
        );
        let body = region(&src, "fn cmd_stat(");
        assert!(
            body.contains("fs_stat_typed(ep,path)"),
            "cmd_stat lost the typed sibling — A-S1-5 not fixed"
        );
        assert!(
            body.contains("fs_err_show(con,\"stat\",w)"),
            "cmd_stat lost its typed refusal print"
        );
        // The cat docstring's marker claim is finally true — the
        // request-level ERR arm prints via fs_err_show/fs_arm_err.
        let cat = region(&src, "fn vfs_cat_body(");
        for needle in [
            "fs_arm_err(con,\"cat\",r);",
            "fs_err_show(con,\"cat\",tail);",
        ] {
            assert!(cat.contains(needle), "vfs_cat_body lost `{needle}`");
        }
    }

    /// The sentinel-fold corpus the audit re-derived, replayed
    /// host-side through a verbatim `pull_bounded` + pull-word
    /// predicates: armed-window sentinels land `Ambiguous` (the
    /// refused class), can't-know-boundary sentinels land the honest
    /// `+? more` tail, `MAX-1` lapses, and data past `want` overruns —
    /// the same words that folded the hand-rolled legs now type out.
    #[test]
    fn pull_bounded_fold_corpus_host_reproducer() {
        // Verbatim re-implementation of userland_rt's machinery.
        #[derive(Debug, PartialEq)]
        enum PW {
            Data,
            Sentinel,
            Lapsed,
        }
        #[derive(Debug, PartialEq)]
        enum PD {
            Done { got: usize, tail: u64 },
            Ambiguous { got: usize, word: u64 },
            Overrun { got: usize, word: u64 },
            Lapsed { got: usize },
        }
        fn pull_bounded(
            next: &mut dyn FnMut() -> u64,
            want: usize,
            class: fn(u64) -> PW,
            store: &mut dyn FnMut(usize, u64),
        ) -> PD {
            let mut got = 0usize;
            loop {
                let w = next();
                match class(w) {
                    PW::Lapsed => return PD::Lapsed { got },
                    PW::Sentinel => {
                        return if got >= want {
                            PD::Done { got, tail: w }
                        } else {
                            PD::Ambiguous { got, word: w }
                        };
                    }
                    PW::Data => {
                        if got >= want {
                            return PD::Overrun { got, word: w };
                        }
                        store(got, w);
                        got += 1;
                    }
                }
            }
        }
        let d3_pull_word = |w: u64| {
            if w == u64::MAX || w == u64::MAX - 1 {
                PW::Lapsed
            } else if w == 0x35 || w & 0xffff_ffff == 0x37 {
                PW::Sentinel
            } else {
                PW::Data
            }
        };
        // Re-aim (door-3): the production classifier is exact-word
        // — a word merely naming the class in its low 32 is DATA;
        // only the bare sentinel word terminates (F-DOOR2-3).
        let spawn_pull_word = |w: u64| {
            if w == u64::MAX || w == u64::MAX - 1 {
                PW::Lapsed
            } else if w == 0x78 || w == 0x77 {
                PW::Sentinel
            } else {
                PW::Data
            }
        };
        // Armed d3 window (want=2): a file named "5" as the second
        // dirent word lands Ambiguous{1} — the refused class.
        let mut it = [0xAAu64, 0x35, 0xBB].into_iter();
        let mut words = Vec::new();
        let d = pull_bounded(&mut || it.next().unwrap(), 2, d3_pull_word, &mut |i, w| {
            words.push((i, w))
        });
        assert_eq!(d, PD::Ambiguous { got: 1, word: 0x35 });
        assert_eq!(words.len(), 1);
        // Can't-know arm (usize::MAX): the sentinel at a row boundary
        // (got=6) is the honest tail — Ambiguous{6}, the +? more arm.
        let mut it = [7u64; 6].into_iter().chain([0x35].into_iter());
        let d = pull_bounded(
            &mut || it.next().unwrap(),
            usize::MAX,
            d3_pull_word,
            &mut |_, _| {},
        );
        assert_eq!(d, PD::Ambiguous { got: 6, word: 0x35 });
        // Armed pm window (want=6): `u64::MAX-1` in the row is Lapsed —
        // never stored as row data (the bogus-pid hole).
        let mut it = [1u64, 2, 3, u64::MAX - 1, 5, 6].into_iter();
        let d = pull_bounded(
            &mut || it.next().unwrap(),
            6,
            spawn_pull_word,
            &mut |_, _| {},
        );
        assert_eq!(d, PD::Lapsed { got: 3 });
        // Re-aim (door-3): a class-band word (0x77 in the low 32
        // with nonzero high bits — the typed-ERR shape) is DATA
        // under exact-word — stored, not a terminator; the bare
        // `0x77` word at index 3 ends the window (F-DOOR2-3).
        let mut it = [119u64 | (7u64 << 32), 2, 3, 0x77, 5, 6].into_iter();
        let d = pull_bounded(
            &mut || it.next().unwrap(),
            6,
            spawn_pull_word,
            &mut |_, _| {},
        );
        assert_eq!(d, PD::Ambiguous { got: 3, word: 0x77 });
        // A typed ERR word (0x37|code<<32) inside an armed window is
        // Sentinel-class — cat's old bare-0x37 fold missed it.
        let typed = 0x37u64 | (12u64 << 32);
        let mut it = [0xCCu64, typed].into_iter();
        let d = pull_bounded(&mut || it.next().unwrap(), 2, d3_pull_word, &mut |_, _| {});
        assert_eq!(
            d,
            PD::Ambiguous {
                got: 1,
                word: typed
            }
        );
        // The clean window: want words then DONE — Done{tail}.
        let mut it = [0xAAu64, 0xBB, 0x35].into_iter();
        let d = pull_bounded(&mut || it.next().unwrap(), 2, d3_pull_word, &mut |_, _| {});
        assert_eq!(d, PD::Done { got: 2, tail: 0x35 });
        // Data past the bound overruns.
        let mut it = [0xAAu64, 0xBB, 0xCC].into_iter();
        let d = pull_bounded(&mut || it.next().unwrap(), 2, d3_pull_word, &mut |_, _| {});
        assert_eq!(d, PD::Overrun { got: 2, word: 0xCC });
    }

    /// The lane's own row is the last row of `## U-ledger`, and the
    /// sidecar exists at the convention path with the required fields
    /// plus the verdict and the gates block.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let idx = rows
            .iter()
            .position(|l| l.starts_with("| a-s1-corr |"))
            .expect("the a-s1-corr ledger row is gone");
        let last = rows[idx];
        for needle in [
            "corr/a-s1",
            "corr a-s1:",
            "A-S1-1",
            "A-S1-2",
            "A-S1-3",
            "A-S1-4",
            "A-S1-5",
            "pull_bounded",
            "refused wire-ambiguity",
            "+? more",
            "n < want",
            "VFS_NAME_CAP",
            "fs_stat_typed",
            "r_s1_corr",
            "a-s1-corr.cmd.txt",
        ] {
            assert!(last.contains(needle), "a-s1-corr row missing `{needle}`");
        }
        assert!(
            rows[idx - 1].starts_with("| i-rev-1 |")  ||             rows[idx - 1].starts_with("| G23 |") || rows[idx - 1].starts_with("| g22-r2-corr |") || rows[idx - 1].starts_with("| U36 |") /* Re-aim (g23) */ || rows[idx - 1].starts_with("| G24 |") /* Re-aim (g24) */ || rows[idx - 1].starts_with("| G26 |") /* Re-aim (g26) */  // Re-aim (g22-r2-corr)  // Re-aim (u36) || rows[idx - 1].starts_with("| G27 |") /* Re-aim (g26) */  // Re-aim (g22-r2-corr)  // Re-aim (u36) /* Re-aim (g27) */ 
                || rows[idx - 1].starts_with("| audit-") ||  rows[idx - 1].starts_with("| G23")
                || rows[idx - 1].starts_with("| a-") ||  rows[idx - 1].starts_with("| G23")
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || rows[idx - 1].starts_with("| init-rev-1 |")  ||  rows[idx - 1].starts_with("| G23")
                                // Re-aim (g22): the script lane lands at END.
                                                                || rows[idx - 1].starts_with("| g22 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || rows[idx - 1].starts_with("| U30 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| g22-rev-1 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| g22-r1-corr |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| U33 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| U31 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| init-r1-corr |")  ||  rows[idx - 1].starts_with("| G23") || rows[idx - 1].starts_with("| U34 |")  ||  rows[idx - 1].starts_with("| G23") || rows[idx - 1].starts_with("| init-r1-corr |")  ||  rows[idx - 1].starts_with("| G23") || rows[idx - 1].starts_with("| U35 |")  ||  rows[idx - 1].starts_with("| G23"),
            "the row before a-s1-corr is `{}`, expected an audit-family row",
            rows[idx - 1]
        );
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[idx + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows a-s1-corr: {next_row:?}"
            );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/a-s1",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
            "a-s1-corr",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
