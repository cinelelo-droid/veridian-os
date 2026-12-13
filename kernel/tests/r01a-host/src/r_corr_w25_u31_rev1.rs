//! CORRECTIVE leg -- lane `corr-w25-u31-rev1` closing the one
//! open finding of the hostile review `rev-corr-vmx-rip-order`
//! (verdict SOUND -- 0c/0M/0m/1n, report
//! `docs/tracku/REV_CORR_VMX_RIP_ORDER.md`, reviewing merge
//! `b61fea65e` = PR #817). This lane branched off the
//! `wave1/integration` tip `f2f7bed5a` (already carrying the
//! review merge). The armed defect assert
//! `defect_n_u31rev1_u31_loc_cell_stale` in
//! `kernel/tests/r01a-host/src/r_rev_corr_vmx_rip_order.rs`
//! names the corrected state -- the tuple's pinned loc cell
//! equals the live newline-byte recipe; this module re-derives
//! the healed state host-side. Zero edits to the review pins,
//! the review doc's frozen content (append-only addendum), and
//! every frozen surface inside the lane window. The ledger row
//! is updated in place (assignee cell, status stays OPEN for
//! the integrator flip); the review doc closes by an
//! append-only `## Corrective addendum (corr-w25-u31-rev1)`
//! section.
//!
//! Finding + closure:
//!
//!  F-U31-REV-1 (n) -- `r_u31::u31_lib_end_and_recount`'s tuple
//!     loc cell read `174_753` while the live newline-byte
//!     recipe measured 174,804: the corr-w25-vcpu-lifecycle-order
//!     merge `0e082167d` grew kernel/src +51 (cap/space.rs +19,
//!     vm.rs +6, vm/guest_apic_runtime.rs +26) and neither the
//!     merge nor its janitorial re-aim pass touched `r_u31.rs`
//!     -- the first miss in an unbroken five-merge re-aim chain
//!     (space-doors / vmx-rip-order / ipc-pairing / pmm-freedoc /
//!     pending-relatch each re-aimed the cell). Form-vs-value
//!     defect: the cell was stale, the recipe live. CLOSED: the
//!     loc cell re-aimed `174_753` -> `174_804` with
//!     `Re-aim (corr-w25-u31-rev1)` provenance.
//!
//! SWEEP (same miss class): every cell of the tuple checked,
//!     not just the stale one -- files (250), unsafe (834), asm
//!     (171) all equal their live recipes (honest negatives,
//!     verbatim). The suite's other kernel/src census literals
//!     were re-aimed by the lifecycle merge already (`174_942`
//!     dir_loc cells); `r_u31.rs` was the only file the chain
//!     missed.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_u31_rev1.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "ec319f2e0694fc33bd2897d3874bcdbef7681abb";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`f2f7bed5a`, already
    /// carrying the rev-corr-vmx-rip-order merge).
    const LANE_FORK: &str = "f2f7bed5a";
    /// The healed file: the u31 lane's own pin (a records
    /// surface -- zero kernel/src bytes).
    const U31_PIN: &str = "kernel/tests/r01a-host/src/r_u31.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_VMX_RIP_ORDER.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_U31_REV1.md";
    /// The frozen pins inside the lane window: the review pin
    /// arming the defect + the reviewed corr pin (never edited
    /// by this lane).
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_vmx_rip_order.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_vmx_rip_order.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-u31-rev1";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-u31-rev1";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-u31-rev1";
    /// The finding id this lane closes.
    const FINDING: &str = "F-U31-REV-1";
    /// The armed defect-pin name (bare -- no `fn ` prefix so this
    /// file contributes ZERO defect-site census occurrences).
    const PIN_U31REV1: &str = "defect_n_u31rev1_u31_loc_cell_stale";
    /// The healed file's own recount test -- flips green on the
    /// same real literal.
    const U31_RECOUNT: &str = "u31_lib_end_and_recount";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent) --
    /// the same `pos` the armed defect pin runs.
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// The defect pin's own loc-cell extraction, verbatim:
    /// after the `(files, loc, unsafe_n, asm_n)` needle, take the
    /// text past `"250,"`, then the first digit/underscore run
    /// inside 600 chars, parsed with `_` stripped.
    fn armed_loc_cell(u31: &str) -> usize {
        let tuple = &u31[pos(&u31, "(files, loc, unsafe_n, asm_n)")..];
        let after = &tuple[pos(tuple, "250,") + 4..];
        let loc_txt: String = after
            .chars()
            .take(600)
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|&c| c.is_ascii_digit() || c == '_')
            .collect();
        loc_txt.replace('_', "").parse().expect("u31 loc cell")
    }

    /// The tuple's four pinned literal cells (files, loc, unsafe,
    /// asm) with every `/* */` block comment stripped -- the
    /// digits the `assert_eq!` expected tuple actually pins.
    fn tuple_pinned_cells(u31: &str) -> Vec<usize> {
        let t = &u31[pos(&u31, "(files, loc, unsafe_n, asm_n)")..];
        let open = pos(t, "(\n");
        let close = pos(&t[open..], "\n            )") + open;
        let block = &t[open..close];
        // Strip /* */ comments (none nest here).
        let mut out = String::with_capacity(block.len());
        let mut i = 0usize;
        let b = block.as_bytes();
        while i < b.len() {
            if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
                let end = block[i + 2..].find("*/").expect("comment close") + i + 2;
                i = end + 2;
            } else {
                out.push(b[i] as char);
                i += 1;
            }
        }
        out.chars()
            .fold(String::new(), |mut s, c| {
                s.push(if c.is_ascii_digit() || c == '_' {
                    c
                } else {
                    ' '
                });
                s
            })
            .split_whitespace()
            .map(|tok| tok.replace('_', "").parse().expect("tuple cell"))
            .collect()
    }

    /// The r_u31 recipe: newline-byte count only (no unterminated
    /// bonus) over .rs files -- identical to the armed pin's
    /// `nl_loc` and to `u31_lib_end_and_recount`'s `loc` leg.
    fn nl_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in std::fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    total += std::fs::read(&p)
                        .unwrap()
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        total
    }

    /// The full `u31_lib_end_and_recount` recipe over `dir`:
    /// (file count, newline loc, unsafe hits, asm! hits) -- the
    /// same four legs the healed test re-derives.
    fn u31_recipe(dir: &Path) -> (usize, usize, usize, usize) {
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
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
        (files, loc, unsafe_n, asm_n)
    }

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file is
    /// non-empty and lacks a trailing newline -- the dir_loc recipe
    /// the census pins assert (`test.rs` edge included).
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries non-ASCII bytes");
    }

    /// F-U31-REV-1 healed: the tuple's loc cell now carries the
    /// live newline-byte recipe -- `174_804` at this lane's head --
    /// so the armed defect pin flips green via the real literal
    /// (the frozen asserts were never edited), and the healed
    /// file's own recount test passes on the same literal.
    #[test]
    fn healed_literal_rederivation() {
        let u31 = read_anchor(U31_PIN);
        // The defect pin's own parse lands on the healed literal.
        let pinned = armed_loc_cell(&u31);
        let live = nl_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            pinned, 174_999,
            /* Re-aim (merge-corr-w25-io-irte): 174_941 -> 174_999 (+58 iommu heals) */ /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_804 -> 174_941 (+137 loader heals) */
            "healed loc cell literal drifted"
        );
        assert_eq!(
            pinned, live,
            "loc cell {pinned} != live nl_loc {live} -- the defect stays armed"
        );
        // The whole tuple now equals the live recipe.
        let cells = tuple_pinned_cells(&u31);
        assert_eq!(
            cells,
            vec![250, 174_999, 836, 171], /* Re-aim (merge-corr-w25-io-irte): loc 174_941 -> 174_999 */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): loc 174_804 -> 174_941, unsafe 834 -> 836 */
            "pinned tuple cells drifted: {cells:?}"
        );
        let recipe = u31_recipe(&repo_root().join("kernel/src"));
        assert_eq!(
            cells,
            vec![recipe.0, recipe.1, recipe.2, recipe.3],
            "pinned tuple cells != live u31 recipe"
        );
        // The armed defect pin was never edited: still present
        // in the frozen review pin, and neither frozen pin file
        // carries this lane's re-aim tag.
        assert!(
            read_anchor(REV_PIN).contains(PIN_U31REV1),
            "frozen review pin lost its defect assert"
        );
        for pin in [REV_PIN, CORR_PIN] {
            assert!(
                !read_anchor(pin).contains(&format!("Re-aim ({MARK}")),
                "frozen pin {pin} carries this lane's re-aim tag"
            );
        }
        // The healed file carries the lane's provenance mark
        // exactly once, and the displaced literal survives in it.
        assert_eq!(
            u31.matches(&format!("Re-aim ({MARK})")).count(),
            1,
            "exactly one corr re-aim mark on the healed cell"
        );
        assert!(
            u31.contains("174_753 -> 174_804"),
            "heal provenance string absent"
        );
    }

    /// Sweep, same miss class: the stale cell was the ONLY stale
    /// cell in the tuple -- files/unsafe/asm pinned cells all
    /// equal their live recipe legs (honest negatives, verbatim),
    /// and the lane's r_u31.rs delta is exactly the one loc-cell
    /// line each way (no second literal moved).
    #[test]
    fn tuple_sweep_honest_negatives() {
        let live = u31_recipe(&repo_root().join("kernel/src"));
        assert_eq!(
            live,
            (250, 174_999, 836, 171), /* Re-aim (merge-corr-w25-io-irte): loc 174_941 -> 174_999 */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): loc 174_804 -> 174_941, unsafe 834 -> 836 */
            "live u31 recipe drifted from the healed tuple"
        );
        let u31 = read_anchor(U31_PIN);
        let cells = tuple_pinned_cells(&u31);
        // Honest negatives: the cells the merge did NOT stale
        // carry no corr-w25-u31-rev1 mark.
        assert_eq!(
            (cells[0], cells[2], cells[3]),
            (live.0, live.2, live.3),
            "files/unsafe/asm pinned cells != live recipe legs"
        );
        // The heal delta is exactly one line each way.
        let d = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            U31_PIN,
        ]);
        let removed = d
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = d
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (1, 1),
            "r_u31.rs delta beyond the single loc-cell line"
        );
    }

    /// The review pins and the reviewed corr pin stay byte-verbatim
    /// inside the frozen lane window; the review doc delta is
    /// append-only; the ledger delta is the one in-place assignee
    /// cell; zero kernel/src production bytes.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            diff_names(LANE_FORK, &["kernel/src"]).is_empty(),
            "corr lane touched kernel/src production bytes"
        );
        for frozen in [REV_PIN, CORR_PIN] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The review doc delta is append-only: the frozen base
        // content is a strict prefix of the live file.
        let rev = read_anchor(REVIEW_DOC);
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
        // The ledger delta is the F-U31-REV-1 row's assignee cell
        // only: one line replaced by one line.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (1, 1),
            "ledger delta beyond the F-U31-REV-1 row"
        );
    }

    /// The review doc carries the append-only corrective addendum
    /// marking F-U31-REV-1 CLOSED and naming the armed defect pin;
    /// the frozen findings stay verbatim; the ledger row is
    /// updated in place and stays OPEN for the integrator flip.
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        let mark = "## Corrective addendum (corr-w25-u31-rev1)";
        assert!(rev.contains(mark), "addendum heading absent");
        let add = &rev[rev.find(mark).unwrap()..];
        for needle in [
            "F-U31-REV-1 | CLOSED",
            "defect_n_u31rev1_u31_loc_cell_stale",
            "174_804",
            "174,804",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        assert!(
            rev.contains("| F-U31-REV-1 |"),
            "review doc lost the finding row"
        );
        // Ledger: assignee updated in place, status stays OPEN.
        let ledger = read_anchor(LEDGER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| F-U31-REV-1 |"))
            .expect("F-U31-REV-1 ledger row missing");
        // Re-aim (merge-corr-w25-u31-rev1): integrator flips OPEN -> MERGED at merge.
        assert!(
            row.contains(MARK) && (row.contains("| OPEN |") || row.contains("| MERGED |")),
            "F-U31-REV-1 row not updated in place: {row}"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-site occurrences across the suite, `dir_loc`
    /// kernel/src -- all re-derived at the lane head (corr lanes
    /// author zero production bytes and zero defect pins). This
    /// file carries ZERO defect-site text by construction (the
    /// census needle is assembled), so `mine` is 0.
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(
            rows, 1_307 /* Re-aim (lane8): 1_249 -> 1_307 */, /* Re-aim (merge-corr-w25-io-irte): +1 row */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 row */
            /* Re-aim (merge-w25-audit-sched): +1 END row */ /* Re-aim (merge-rev-corr-u31-rev1): +1 END row */ /* Re-aim (merge-w25-audit-iommu): +1 END row */ /* Re-aim (merge-w25-audit-loader): +1 END row */ /* Re-aim (merge-corr-w25-u31-rev1): 1_240 -> 1_243 (+3 newer rows incl. own) */
            "TRACK-U row census drifted"
        );
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(
            decls, 1_530 /* Re-aim (lane8): 1_463 -> 1_530 */, /* Re-aim (merge-corr-w25-io-irte): +1 decl */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): +1 decl */
            /* Re-aim (merge-w25-audit-sched): +1 END decl */ /* Re-aim (merge-rev-corr-u31-rev1): +1 END decl */ /* Re-aim (merge-w25-audit-iommu): +1 END decl */ /* Re-aim (merge-w25-audit-loader): +1 END decl */ /* Re-aim (merge-corr-w25-u31-rev1): 1_454 -> 1_457 (+3 newer decls incl. own) */
            "lib.rs decl census drifted"
        );
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        for e in std::fs::read_dir(anchor_path("kernel/tests/r01a-host/src")).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                sites += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches(&needle)
                    .count();
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        assert_eq!(mine, 0, "this pin must carry zero defect-site text");
        assert_eq!(
            sites,
            1_569 + mine,
            /* Re-aim (merge-w25-audit-sched): base 1_555 -> 1_569 (+14) */ /* Re-aim (merge-rev-corr-u31-rev1): +9 pin occurrences */ /* Re-aim (merge-w25-audit-iommu): +7 pin occurrences */ /* Re-aim (merge-w25-audit-loader): +7 pin occurrences */ /* Re-aim (merge-corr-w25-u31-rev1): base 1_512 -> 1_532 (+20 sibling pin occurrences) */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_000,
            /* Re-aim (merge-corr-w25-io-irte): 174_942 -> 175_000 */ /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */
            "kernel/src dir_loc drifted"
        );
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the rev-corr-vmx-rip-order row, END decl +
    /// successor_admits hatch), corr doc + sidecar present,
    /// .gitignore negations, gate evidence files, and ASCII on
    /// every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after
        // the review lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |"))
                > line_idx(&ledger, "| rev-corr-vmx-rip-order |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_u31_rev1;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_u31_rev1;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_u31_rev1\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_timerfd <
        // r_corr_w25_u31_rev1 < r_corr_w25_udp_datagram.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_u31_rev1\"");
        let prev = line_idx(&lib, "\"r_corr_w25_timerfd\"");
        let next = line_idx(&lib, "\"r_corr_w25_udp_datagram\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the vmx-rip-order
        // review row.
        let rev_row_idx = line_idx(&lib, "\"| rev-corr-vmx-rip-order |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in ["F-U31-REV-1", "174_804", "Honest negatives", "CLOSED"] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB/U31_PIN carry pre-existing
        // non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        let u31 = read_anchor(U31_PIN);
        for line in u31
            .lines()
            .filter(|l| l.contains("Re-aim (corr-w25-u31-rev1)"))
        {
            assert!(line.is_ascii(), "non-ASCII heal line in r_u31.rs");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_u31_rev1") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains(FINDING)) {
            assert!(line.is_ascii(), "non-ASCII F-U31-REV-1 row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-u31-rev1/ --
        // the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-u31-rev1/suite.txt",
            "kernel/logs/corr-w25-u31-rev1/rev-flip.txt",
            "kernel/logs/corr-w25-u31-rev1/abi-freeze.txt",
            "kernel/logs/corr-w25-u31-rev1/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-u31-rev1/**/*.{log,txt}",
            "!kernel/logs/corr-w25-u31-rev1/**/*.log",
            "!kernel/logs/corr-w25-u31-rev1/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-u31-rev1.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }

    /// The defect pin's parse targets exactly the healed cell:
    /// its `"250,"` anchor still lands on the files cell and the
    /// first digit run past it is the healed `174_804` (not a
    /// provenance-comment digit), so the armed pin reads the same
    /// literal this lane wrote -- no parse drift, no second stale
    /// literal hiding inside the parse window.
    #[test]
    fn armed_pin_parse_targets_healed_cell() {
        let u31 = read_anchor(U31_PIN);
        let tuple = &u31[pos(&u31, "(files, loc, unsafe_n, asm_n)")..];
        // The files cell is still the tuple's first literal.
        let after = &tuple[pos(tuple, "250,") + 4..];
        // The 600-char parse window must not reach the unsafe
        // cell (834) -- only the loc cell + comment chain bytes.
        let window: String = after.chars().take(600).collect();
        assert!(
            window.contains("174_999"), /* Re-aim (merge-corr-w25-io-irte): needle 174_941 -> 174_999 */
            /* Re-aim (merge-corr-w25-ld2-bootinfo): needle 174_804 -> 174_941 */
            "parse window lost the healed literal"
        );
        // The first digit run inside the window is the healed
        // cell itself (preceded only by whitespace).
        let pre = &window[..window.find("174_999,").unwrap()];
        assert!(
            pre.chars().all(|c| !c.is_ascii_digit()),
            "a digit precedes the loc cell inside the parse window"
        );
        // And the parse stops at the comma -- `174_804`, never a
        // fused `174_804174_753`-style literal.
        assert_eq!(armed_loc_cell(&u31), 174_999); /* Re-aim (merge-corr-w25-io-irte): 174_941 -> 174_999 */
 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_804 -> 174_941 */
        // Both armed surfaces read the same live truth.
        assert!(u31.contains(U31_RECOUNT), "u31 recount test missing");
        let rev = read_anchor(REV_PIN);
        assert!(
            rev.contains(PIN_U31REV1),
            "armed defect pin absent from the review pin"
        );
    }
}
