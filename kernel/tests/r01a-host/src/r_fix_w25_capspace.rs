//! KERNEL-FIX LANE -- `fix-w25-capspace` (branched off
//! `origin/wave1/integration` tip `d287f7a23`): heals the three
//! findings of the `w25-audit-capspace` record lane (PR #728,
//! doc `docs/tracku/reviews/w25-capspace.md`, ledger rows
//! F-CS-1..3 in `docs/tracku/AUDIT_FINDINGS.md`).
//!
//!   * F-CS-1 (n, CONFIRMED) -- `cdt.rs::alloc_node` consumed a
//!     free-list node and advanced `free_head` BEFORE the
//!     `NODE_GEN_RETIRED` check that returned `None` outright --
//!     one spurious allocation failure while free nodes queued
//!     behind the retired head. The heal parks retired nodes in a
//!     skip loop ahead of the exhaustion check, so a retired head
//!     can never masquerade as arena exhaustion.
//!   * F-CS-2 (n, CONFIRMED latent) -- `insert_cap_slot` minted
//!     the CDT root edge (`ensure_root_cdt_node`) before the
//!     fallible `cnode.insert` -- an Err would leak an allocated,
//!     unreferenced CDT node; the heal revokes the minted edge in
//!     the insert Err arm (the file's own `CDT.lock().revoke`
//!     rollback idiom). `move_cap_between_slots` removed the
//!     source slot before `dest_cnode.insert` -- an Err would
//!     drop a live cap; the heal runs the fallible insert first
//!     and removes the source only after the commit.
//!   * F-CS-3 (n, SUSPECT) -- `frame.dma_ref_count` incremented
//!     via `checked_add(1).unwrap_or(u32::MAX)` while decrements
//!     ran `saturating_sub(1)`: asymmetric saturation, undocumented.
//!     All three increment sites (`dma_domain_map`,
//!     `dma_retain_phys_range`, `sharedframe_map`) are now
//!     explicit `saturating_add(1)` with the retention-safe
//!     invariant documented -- a saturated count can never wrap
//!     to 0, the fail-closed direction.
//!
//! The audit pin's `defect_state_pins` flips red on all three
//! findings (F-CS-1 ordering assert, F-CS-2a `insert...?` needle
//! rot, F-CS-2b ordering flip, F-CS-3 literal census); the
//! integrator re-aims them at merge. The audit module itself is
//! untouched -- zero records-side needle re-aims this lane.
//!
//! Evidence: `kernel/logs/fix-w25-capspace/` (own-pins log +
//! audit-module flip tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_CAPSPACE.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-capspace.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_capspace.rs";
    /// The lane's own records head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD. Filled by the
    /// records commit that follows the content commit.
    const LANE_HEAD: &str = "ab9fbcb69";
    const BASE: &str = "d287f7a23";
    const LANE: &str = "w25-capspace";
    const CDT_RS: &str = "kernel/src/cap/cdt.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_capspace.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_CAPSPACE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-capspace.cmd.txt";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `(start, end)` line numbers of the window opening at the
    /// line carrying `open` .. the line before the line carrying
    /// `next` -- the sibling-window idiom.
    fn fn_window(text: &str, open: &str, next: &str) -> (usize, usize) {
        let start = line_idx(text, open);
        let end = line_idx(text, next);
        assert!(start < end, "window inverted: {open} .. {next}");
        (start, end)
    }

    /// The raw (unstripped) text of the window.
    fn window_text(text: &str, open: &str, next: &str) -> String {
        let (start, end) = fn_window(text, open, next);
        text.lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n")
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

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-CS-1: alloc_node parks retired nodes before judging
    //     exhaustion.

    /// The retired-generation check precedes the free-head pop: a
    /// `while` skip loop walks retired heads off the free list
    /// (parking each as allocated+invalid, the intended retire
    /// mechanics) before the exhaustion arm runs -- so a retired
    /// node can never produce a spurious `None` while live free
    /// nodes still queue behind it.
    #[test]
    fn fix_cs1_retired_check_precedes_pop() {
        let cdt = read_anchor(CDT_RS);
        let alloc = window_text(&cdt, "fn alloc_node(", "fn free_node(");
        let skip = alloc
            .find("while self.free_head != CDT_NONE")
            .expect("F-CS-1: retired-skip loop missing");
        let retired = alloc
            .find("self.nodes[self.free_head as usize].generation == NODE_GEN_RETIRED")
            .expect("F-CS-1: retired check on the free head missing");
        let pop = alloc
            .find("self.free_head = self.nodes[idx].next_sibling")
            .expect("free-head advance");
        assert!(
            retired < pop,
            "the retired check must precede the free-head pop"
        );
        // The skip loop parks the consumed retired node (allocated +
        // invalid + counted) instead of returning -- the parked
        // bookkeeping sits inside the loop body, before the
        // exhaustion arm.
        let exhaust = alloc
            .find("if self.free_head == CDT_NONE")
            .expect("exhaustion arm");
        let loop_body = &alloc[skip..exhaust];
        assert!(
            loop_body.contains("self.nodes[idx].allocated = true")
                && loop_body.contains("self.nodes[idx].valid = false")
                && loop_body.contains("self.count += 1"),
            "the skip loop must park consumed retired nodes"
        );
        assert!(
            !loop_body.contains("return None"),
            "F-CS-1: a retired node still reports exhaustion -- the spurious None arm survived"
        );
        // Exactly two `return None` arms remain, both AFTER the skip
        // loop: the real exhaustion arm and the documented-dead
        // checked_add witness arm.
        assert_eq!(
            alloc.matches("return None").count(),
            2,
            "alloc_node lost an arm or gained a spurious one"
        );
        assert!(
            alloc.find("return None").expect("first None") > skip,
            "a return-None arm still precedes the skip loop"
        );
    }

    /// The exhaustion refusal keeps its observability line and the
    /// arena still grants `Some` on the live path.
    #[test]
    fn fix_cs1_exhaustion_observability_kept() {
        let cdt = read_anchor(CDT_RS);
        let alloc = window_text(&cdt, "fn alloc_node(", "fn free_node(");
        assert!(
            alloc.contains("[CDT] node arena exhausted used={}/{}"),
            "the exhaustion serial-print drifted"
        );
        assert!(
            alloc.contains("return Some((id, next_gen))") || alloc.contains("Some((id, next_gen))"),
            "the live alloc arm drifted"
        );
    }

    // === F-CS-2a: insert_cap_slot rolls the minted edge back on
    //     a refused install.

    /// `insert_cap_slot` no longer `?`-propagates a bare
    /// `cnode.insert`: the Err arm revokes the CDT root edge minted
    /// in this call (and only that edge -- a cap that arrived
    /// already stamped keeps its edge) so an insert error cannot
    /// strand an allocated, unreferenced CDT node.
    #[test]
    fn fix_cs2a_insert_rolls_back_edge() {
        let space = read_anchor(SPACE_RS);
        let funnel = window_text(
            &space,
            "fn insert_cap_slot(",
            "fn destination_slot_is_empty(",
        );
        let minted = funnel
            .find("let minted_edge = cap.cdt_node == CDT_NODE_NONE")
            .expect("F-CS-2a: minted-edge capture missing");
        let mint = funnel
            .find("Self::ensure_root_cdt_node(&mut cap)?")
            .expect("root-edge mint moved");
        let ins = funnel
            .find("match cnode.insert(slot, cap)")
            .expect("F-CS-2a: the fallible insert is not matched");
        assert!(
            minted < mint && mint < ins,
            "minted-edge capture -> mint -> insert ordering drifted"
        );
        let arm = &funnel[ins..];
        assert!(
            arm.contains("Err(err)") && arm.contains("CDT.lock().revoke(edge)"),
            "the insert Err arm does not revoke the minted edge"
        );
        assert!(
            arm.contains("if minted_edge"),
            "a pre-stamped cap's edge must not be rolled back"
        );
        assert!(
            arm.contains("return Err(err)"),
            "the refused insert must still propagate the error"
        );
        assert!(
            !funnel.contains("let replaced = cnode.insert(slot, cap)?;"),
            "F-CS-2a: the bare `?` insert survived -- the edge can still leak"
        );
        assert!(
            funnel.contains("debug_assert!(replaced.is_none());"),
            "the no-replace postcondition drifted"
        );
    }

    // === F-CS-2b: move_cap_between_slots inserts before it
    //     removes.

    /// The move pair is transactional: the fallible
    /// `dest_cnode.insert` commits before the destructive
    /// `cn.remove(source_slot)`, whose result feeds the IoPort
    /// verdict via a documented-impossible fallback (the source
    /// slot was verified occupied inside the same hold).
    #[test]
    fn fix_cs2b_move_inserts_before_remove() {
        let space = read_anchor(SPACE_RS);
        let mv = window_text(
            &space,
            "pub(crate) fn move_cap_between_slots(",
            "/// Compute the first four",
        );
        let ins = mv
            .find("dest_cnode.insert(dest_slot, cap)?")
            .expect("F-CS-2b: dest insert moved");
        let rm = mv
            .find("cn.remove(source_slot)")
            .expect("F-CS-2b: source remove moved");
        assert!(
            ins < rm,
            "the fallible insert must precede the destructive remove"
        );
        // The insert is still the verbatim commit line (the audit
        // pin + sibling flat needles keep seeing it); the remove
        // result is consumed by the verdict, never `?`-dropped.
        assert!(
            mv.contains("let replaced = dest_cnode.insert(dest_slot, cap)?;"),
            "the verbatim insert line drifted"
        );
        assert!(
            mv.contains("debug_assert!(moved.is_some());")
                && mv.contains("moved.unwrap_or(source_cap)"),
            "the remove must be infallible-by-hold with the moved verdict preserved"
        );
        assert!(
            mv.contains(
                "let moved_ioport = moved.unwrap_or(source_cap).cap_type == CapType::IoPort;"
            ),
            "the IoPort verdict no longer derives from the moved cap"
        );
        assert!(mv.contains("Ok(moved_ioport)"), "the move return drifted");
    }

    // === F-CS-3: dma_ref_count saturation is symmetric and
    //     documented.

    /// Every `dma_ref_count` increment saturates explicitly
    /// (`saturating_add(1)` at all three sites: `dma_domain_map`,
    /// `dma_retain_phys_range`, `sharedframe_map`); the asymmetric
    /// `checked_add(1).unwrap_or(u32::MAX)` literal is gone;
    /// Re-aim (fix-w25-pmm-cdt, F-PC-4): the four decrement sites
    /// route through `dma_ref_dec`'s floor diagnostic -- no bare
    /// `saturating_sub(1)` remains; the retention-safe invariant is
    /// documented at the audit-cited site.
    #[test]
    fn fix_cs3_dma_refcount_saturating_symmetry() {
        let space = read_anchor(SPACE_RS);
        assert!(
            !space.contains("checked_add(1).unwrap_or(u32::MAX)"),
            "F-CS-3: an asymmetric increment site survived"
        );
        assert_eq!(
            space
                .matches("frame.dma_ref_count = frame.dma_ref_count.saturating_add(1);")
                .count(),
            3,
            "expected exactly three saturating increment sites"
        );
        // Re-aim (fix-w25-pmm-cdt, F-PC-4): the bare saturating_sub
        // decs are gone -- every decrement routes through dma_ref_dec.
        assert_eq!(
            space
                .matches("frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);")
                .count(),
            0,
            "a bare saturating_sub decrement site drifted back"
        );
        assert_eq!(
            space.matches("Self::dma_ref_dec(").count(),
            4,
            "dma_ref_dec site census drifted"
        );
        assert!(
            space.contains("F-CS-3: saturate, never wrap"),
            "the saturate-retains invariant comment is missing"
        );
    }

    /// Behavioral re-derivation of the saturate-retains invariant:
    /// a count that saturates at u32::MAX is retained (never wraps
    /// to 0 -- the wrapping direction would free a live frame),
    /// and saturating decrement walks it back honestly.
    #[test]
    fn fix_cs3_saturate_retains_model() {
        assert_eq!(u32::MAX.saturating_add(1), u32::MAX, "add must not wrap");
        assert_eq!(
            u32::MAX.wrapping_add(1),
            0,
            "wrapping frees a live frame -- the defect direction"
        );
        assert_eq!(
            u32::MAX.saturating_add(1).saturating_sub(1),
            u32::MAX - 1,
            "a saturated count unwinds honestly"
        );
        assert_eq!(0u32.saturating_sub(1), 0, "decrement saturates at 0");
        for v in [0u32, 1, 42, u32::MAX - 1, u32::MAX] {
            assert!(v.saturating_add(1) >= v, "increment is monotone");
            assert!(v.saturating_sub(1) <= v, "decrement is monotone");
            assert_ne!(v.saturating_add(1), 0, "increment can never produce 0");
        }
    }

    // === Lane records: findings ledger, audit pin, scope,
    //     bookkeeping.

    /// The audit ledger keeps the F-CS-1..3 rows pointed at this
    /// lane; the integrator flips the status cell at merge, so
    /// the live rows assert the merged state. The lane doc
    /// dispositions each finding; the TRACK-U row carries the
    /// branch + finding ids. Re-aim (merge-fix-w25-capspace
    /// integrator): status cell flipped at merge.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor(AUDIT);
        for id in ["F-CS-1", "F-CS-2", "F-CS-3"] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            assert!(row.contains("fix-w25-capspace"), "{id} row lost the lane");
            assert!(row.contains("MERGED"), "{id} row not merged");
        }
        let doc = read_anchor(LANE_DOC);
        for id in ["F-CS-1", "F-CS-2", "F-CS-3", LANE] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-capspace |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(row.contains("fix/w25-capspace"), "row lost the branch");
        assert!(row.contains("F-CS-"), "row lost the findings");
    }

    /// Re-aim (corr-w25-fix-capspace-rev): the audit pin was re-aimed
    /// by the integrator heal `1054b35f2` -- its asserts now pin the
    /// HEALED literals (retired-before-advance, minted_edge + match,
    /// dins_pos < rm_pos, saturating forms). This pin re-verifies the
    /// healed needles are present AND that each flip is REAL on the
    /// live text.
    #[test]
    fn fix_audit_pin_untouched_and_flips() {
        let pin = read_anchor(AUDIT_PIN);
        for needle in [
            "retired < advance",
            "let minted_edge = cap.cdt_node == CDT_NODE_NONE;",
            "match cnode.insert(slot, cap)",
            "dins_pos < rm_pos",
            "frame.dma_ref_count = frame.dma_ref_count.saturating_add(1);",
            "frame.dma_ref_count = frame.dma_ref_count.saturating_sub(1);",
        ] {
            assert!(pin.contains(needle), "audit pin drifted: {needle}");
        }
        // F-CS-1 flip: retired check precedes the pop on the live
        // text -- the audit's `advance < retired` assert fails.
        let cdt = read_anchor(CDT_RS);
        let alloc = &cdt[cdt.find("fn alloc_node").expect("alloc_node")..];
        let advance = alloc
            .find("self.free_head = self.nodes[idx].next_sibling")
            .expect("free-head advance");
        let retired = alloc.find("NODE_GEN_RETIRED").expect("retired check");
        assert!(retired < advance, "F-CS-1 flip did not land");
        // F-CS-2a flip: the bare `?` insert is gone -- the audit's
        // `ins_pos` expect() panics.
        let space = read_anchor(SPACE_RS);
        let ics = &space[space.find("fn insert_cap_slot").expect("insert_cap_slot")..];
        assert!(
            ics.find("cnode.insert(slot, cap)?").is_none(),
            "F-CS-2a flip did not land"
        );
        // F-CS-2b flip: `rm_pos < dins_pos` fails on the live text
        // (remove now sits after the verbatim insert line).
        let mv = &space[space
            .find("fn move_cap_between_slots")
            .expect("move_cap_between_slots")..];
        let rm_pos = mv.find("cn.remove(source_slot)").expect("source remove");
        let dins_pos = mv
            .find("dest_cnode.insert(dest_slot, cap)?")
            .expect("dest insert");
        assert!(dins_pos < rm_pos, "F-CS-2b flip did not land");
        // F-CS-3 flip: the asymmetric literal is gone from space.rs.
        assert!(
            !space.contains(
                "frame.dma_ref_count = frame.dma_ref_count.checked_add(1).unwrap_or(u32::MAX);"
            ),
            "F-CS-3 flip did not land"
        );
    }

    /// kernel/src delta == exactly the two granted files
    /// (`cap/cdt.rs` + `cap/space.rs`); nothing else under
    /// kernel/src moved.
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C2");
        let kern = diff_names(&["kernel/src"]);
        assert_eq!(
            kern,
            vec![CDT_RS.to_string(), SPACE_RS.to_string()],
            "kernel/src touched outside the cap/ grant: {kern:?}"
        );
    }

    /// The declared file set inside the lane window: the two
    /// production sites + this pin + lib.rs + tracker + doc +
    /// audit ledger + .gitignore only -- sidecar + evidence land
    /// above LANE_HEAD by convention.
    #[test]
    fn fix_declared_files_only() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C2");
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == CDT_RS
                || p == SPACE_RS
                || p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == SIDECAR
                || p == AUDIT
                || p == ".gitignore"
                || p.starts_with("kernel/logs/fix-w25-capspace/")
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// lib.rs admits (sorted MODS + sorted ROWS + END decl with
    /// the successor_admits hatch), the TRACK-U END row,
    /// doc/sidecar presence, and US-ASCII on every authored
    /// surface.
    #[test]
    fn fix_bookkeeping() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C2");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-capspace |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-capspace |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_capspace;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_capspace;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_capspace\""), "MODS admit");
        assert!(lib.contains("\"| w25-capspace |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_broker_dropbomb" <
        // "r_fix_w25_capspace" < "r_fix_w25_virtio_dev".
        let mine = line_idx(&lib, "\"r_fix_w25_capspace\"");
        let prev = line_idx(&lib, "\"r_fix_w25_broker_dropbomb\"");
        let next = line_idx(&lib, "\"r_fix_w25_virtio_dev\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| corr-w25-cap-prctl |" <
        // "| w25-capspace |" < "| w25-cfg8-fixes |".
        let my_row = line_idx(&lib, "\"| w25-capspace |\"");
        let prev_row = line_idx(&lib, "\"| corr-w25-cap-prctl |\"");
        let next_row = line_idx(&lib, "\"| w25-cfg8-fixes |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        for p in [LANE_DOC, SIDECAR] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        // Whole-file ASCII on every surface this lane authored.
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_w25_capspace") || l.contains(LANE))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
