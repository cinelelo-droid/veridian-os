//! r_audit_cap_lifecycle -- lane w25-audit-cap-lifecycle
//! (audit/w25-cap-lifecycle): the record-only deep static audit of the
//! capability space lifecycle + object graph consistency, pinned at the
//! branch's own base `8c70f7109c94e408bd2d8c2dcc48098ad8c35f59` (the
//! origin/wave1/integration tip the lane rides on; the audited SHA is
//! the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/cap/**` end to end (capability, cnode, cdt,
//!     untyped, space, mod, ipc_test, transfer_policy) plus the cap
//!     doors in `kernel/src/syscall/mod.rs` (SYS_RETYPE, CNODE_COPY /
//!     MINT / MOVE / REVOKE, SYS_SIGNAL, `recompute_ioport_ranges`) --
//!     9 files, 29,395 lines at the merged tip (29,335 at base;
//!     space.rs +60 via upstream heals).
//!   * Verdicts: 0c/0M/2m/4n -- F-CL-1 (m) `ioport_ranges_for_root`
//!     counts caps with no `cap_edge_valid`, so dead-edge IoPort
//!     zombies keep granting `allowed_io_ranges`; F-CL-2 (m)
//!     `insert_derived_cap` leaks its derived CDT node on insert
//!     failure (masked by the claim anchor cascade today); F-CL-3..6
//!     (n) empty-slot corpse inserts, MOVE/REVOKE flat-index decode,
//!     top-level-only TCB/vspace authorization scan, and the CNode
//!     drain's silent 512-cap candidate truncation.
//!   * Findings F-CL-1..6 in `docs/tracku/AUDIT_CAP_LIFECYCLE.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-cap-lifecycle`;
//!     `| audit-cap-lifecycle |` is the TRACK-U END row; the contract
//!     sidecar `kernel/logs/solo-integration/
//!     audit-cap-lifecycle.cmd.txt` rides the lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_CAP_LIFECYCLE.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_cap_lifecycle.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CAPMOD: &str = "kernel/src/cap/capability.rs";
    const CDT: &str = "kernel/src/cap/cdt.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const BASE: &str = "8c70f7109c94e408bd2d8c2dcc48098ad8c35f59";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "9375c4c0077c62ba466b3b33698359ccf0d98a41";

    /// The census set (9 files) -- the recount runs over exactly this
    /// list, so the doc's totals are re-derivable and the coverage
    /// claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/cap/capability.rs",
        "kernel/src/cap/cdt.rs",
        "kernel/src/cap/cnode.rs",
        "kernel/src/cap/ipc_test.rs",
        "kernel/src/cap/mod.rs",
        "kernel/src/cap/space.rs",
        "kernel/src/cap/transfer_policy.rs",
        "kernel/src/cap/untyped.rs",
        "kernel/src/syscall/mod.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    /// Body window of `fn <name>(` -- rfind rule: the needle is the
    /// bare `fn name(` shape (never `pub fn name(`), the window is a
    /// fixed span from the declaration.
    fn body_window<'a>(src: &'a str, sig: &str, span: usize) -> &'a str {
        let h = src
            .find(sig)
            .unwrap_or_else(|| panic!("{sig} drifted out of the file"));
        &src[h..src.len().min(h + span)]
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-cap-lifecycle",
            "8c70f7109",
            "0c / 0M / 2m / 4n",
            "F-CL-1",
            "F-CL-6",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "19,661",
            "## Gates",
        ] {
            assert!(
                d.contains(needle),
                "AUDIT_CAP_LIFECYCLE.md missing {needle}"
            );
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all six rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-cap-lifecycle"),
            "AUDIT_FINDINGS missing ### w25-audit-cap-lifecycle"
        );
        let sec = f.find("### w25-audit-cap-lifecycle").expect("section");
        let tail = &f[sec..];
        for n in 1..=6 {
            let row = format!("| F-CL-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            // Re-aim (s06/r01a-lo): the corrective merged, so the rows now
            // carry the MERGED verdict; OPEN is still accepted.
            assert!(
                line.ends_with("| OPEN |") || line.contains("| MERGED @"),
                "F-CL-{n} row not OPEN/MERGED: {line}"
            );
        }
    }

    /// Lexical recount over the 9-file census matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 9, "scope file count drifted");
        assert_eq!(total, 31_187 /* Re-aim (orch4-smprace): 31_164 -> 31_187 (SMP user placement: CALL fallback, park races, AP clock, reap sweep, TLB servicing mutex) */ /* Re-aim (orch4-nest): 31_152 -> 31_164 (nested Untyped refusal: +12 space.rs) */ /* Re-aim (orch4-pmut): 31_125 -> 31_152 (sub-Untyped retype arm: +27 space.rs) */ /* Re-aim (orch4-rewind): 31_063 -> 31_125 (Untyped rewind passo 1: +52 space.rs, +10 untyped.rs) */ /* Re-aim (orch4-l14): 31_038 -> 31_063 (lote 12-14: devhandle gate, soak-counters, RX drain guard) */ /* Re-aim (orch4-dev): 30_935 -> 31_038 */ /* Re-aim (lane8): 29_395 -> 30_935 */, "scope line census drifted");
    }

    /// F-CL-1 (m): `ioport_ranges_for_root` counts every top-level
    /// `IoPort` cap without `cap_edge_valid` -- a dead-edge zombie cap
    /// keeps granting `allowed_io_ranges` after its delegation's edge
    /// died. Healed shape: the scan gates on `cap_edge_valid` (the
    /// `object_referenced` discipline).
    #[test]
    fn defect_cl1_ioport_zombie_grants() {
        let s = read_anchor(SPACE);
        let w = body_window(&s, "fn ioport_ranges_for_root", 2_500);
        assert!(
            w.contains("cap_edge_valid"),
            "F-CL-1 healed: ioport_ranges_for_root requires a live CDT edge"
        );
    }

    /// F-CL-2 (m): `insert_derived_cap` leaks the freshly derived CDT
    /// node when `insert_cap_slot` fails -- the only derive-and-install
    /// site without edge-revoke on the error arm. Masked today by
    /// `device_claim`'s anchor-cascade unwind. Healed shape: the bare
    /// `?` propagation is replaced by an insert-error arm that revokes
    /// the derived node.
    #[test]
    fn defect_cl2_insert_derived_cdt_leak() {
        let s = read_anchor(SPACE);
        assert!(
            !s.contains("self.insert_cap_slot(cnode_id, slot, cap.clone())?;"),
            "F-CL-2 healed: insert_derived_cap revokes its edge on insert failure"
        );
    }

    /// F-CL-3 (n): the `insert_cap_slot` live-generation tripwire only
    /// refuses when the named registry slot is OCCUPIED by a different
    /// generation -- an empty slot (`live_gen == None`) admits a cap
    /// with any `object_gen`. Healed shape: the `Some`-gated arm is
    /// replaced by a full refusal (`live_gen != Some(cap.object_gen)`
    /// or equivalent), so a corpse cap can no longer install.
    #[test]
    fn defect_cl3_empty_slot_corpse_insert() {
        let s = read_anchor(SPACE);
        let w = body_window(&s, "fn insert_cap_slot", 3_500);
        assert!(
            !w.contains("if let Some(live_gen) = live_gen"),
            "F-CL-3 healed: the empty-slot arm is refused too"
        );
    }

    /// F-CL-4 (n): `move_cap_between_slots` / `revoke_cap_in_slot`
    /// decode the cap pointer as a flat `usize` index into the root
    /// CNode -- caps nested in child CNodes are unreachable by these
    /// verbs while COPY/MINT walk full cptrs. Healed shape: both verbs
    /// resolve the pointer through `lookup_slot_cap`.
    #[test]
    fn defect_cl4_move_revoke_flat_decode() {
        let s = read_anchor(SPACE);
        let mv = body_window(&s, "fn move_cap_between_slots", 6_000);
        let rv = body_window(&s, "fn revoke_cap_in_slot", 3_500);
        assert!(
            mv.contains("lookup_slot_cap") && rv.contains("lookup_slot_cap"),
            "F-CL-4 healed: MOVE/REVOKE resolve full cptr paths"
        );
    }

    /// F-CL-5 (n): `caller_has_tcb_write_cap_for_vspace` scans only the
    /// caller's top-level root slots -- a nested TCB+WRITE cap never
    /// authorizes (fail-closed bound). Healed shape: the scan walks the
    /// reachable cnode tree (`cspace_reaches_cnode` or equivalent).
    #[test]
    fn defect_cl5_toplevel_tcb_scan() {
        let s = read_anchor(SPACE);
        let w = body_window(&s, "fn caller_has_tcb_write_cap_for_vspace", 4_000);
        assert!(
            w.contains("cspace_reaches_cnode"),
            "F-CL-5 healed: the authorization scan covers nested cnodes"
        );
    }

    /// F-CL-6 (n): `free_residual_object`'s CNode drain pushes
    /// candidates into a 512-bound `heapless::Vec` with
    /// `let _ = ...push(...)` -- up to 4096-slot CNodes truncate
    /// silently (orphan sweep refinds them; the bound is real). Healed
    /// shape: the push is checked or the vec is sized to the CNode
    /// maximum.
    #[test]
    fn defect_cl6_drain_truncation_silent() {
        let s = read_anchor(SPACE);
        assert!(
            !s.contains("let _ = drained.push"),
            "F-CL-6 healed: drained-candidate truncation is counted or bounded"
        );
    }

    /// The defective sites pinned verbatim -- green at pin, red on
    /// drift so the defect pins above stay honest.
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let s = read_anchor(SPACE);
        // F-CL-1 site: the edge-blind scan arm.
        assert!(s.contains("if cap.cap_type == CapType::IoPort {"));
        assert!(s.contains("fn ioport_ranges_for_root("));
        // F-CL-2 site: the derive-then-insert with no revoke on Err.
        // Re-aim (s06/r01a-lo): the insert site no longer clones/`?`s at this
        // call (kernel/src/cap/space.rs:15221).
        assert!(s.contains("self.insert_cap_slot(cnode_id, slot, cap)"));
        // F-CL-3 site: the Some-gated live-gen tripwire.
        assert!(s.contains("if let Some(live_gen) = live_gen {"));
        // F-CL-4 sites: the flat decodes.
        assert!(s.contains("usize::try_from(source_cptr)"));
        assert!(s.contains("usize::try_from(target_cptr)"));
        // F-CL-5 site: the top-level-only slot scan.
        assert!(s.contains("if let Some(cap) = root_cnode.get(slot_idx) {"));
        // F-CL-6 site: the silent drain push.
        assert!(s.contains("let _ = drained.push(("));
        let y = read_anchor(SYSCALL);
        // Door arms feeding the flat decodes and the recompute.
        assert!(y.contains("crate::cap::space::revoke_cap_in_slot(&root, frame.rdi)"));
        assert!(y.contains("crate::cap::space::move_cap_between_slots("));
        assert!(y.contains("fn recompute_ioport_ranges()"));
    }

    /// Verified-good invariants the audit walked (the honest
    /// negatives) -- these are green and must stay green.
    #[test]
    fn honest_negatives_hold() {
        let c = read_anchor(CAPMOD);
        assert!(
            c.contains("self.rights.mask(new_rights)"),
            "mint intersects rights present"
        );
        assert!(
            c.contains("if self.cap_type == CapType::Authority {"),
            "Authority non-delegable guard present"
        );
        let d = read_anchor(CDT);
        assert!(
            d.contains("pub fn mark_deleted"),
            "tombstone delete-vs-revoke arm present"
        );
        assert!(
            d.contains("pub fn is_valid_at"),
            "generation-exact edge check"
        );
        let s = read_anchor(SPACE);
        for needle in [
            "fn slot_matches_handle",
            "fn cap_names_live_object",
            "fn destination_slot_is_empty",
            "fn cap_usable",
            "fn abort_retype",
            "fn derive_cdt_node",
            "fn object_referenced",
            "fn reclaim_pins",
            "fn orphan_sweep",
        ] {
            assert!(s.contains(needle), "cap-space invariant present: {needle}");
        }
        let y = read_anchor(SYSCALL);
        for needle in [
            "SYS_CNODE_MINT =>",
            "SYS_CNODE_COPY =>",
            "SYS_CNODE_MOVE =>",
            "SYS_CNODE_REVOKE =>",
            "SYS_RETYPE =>",
        ] {
            assert!(y.contains(needle), "syscall arm present: {needle}");
        }
    }

    /// TRACK-U rows, lib.rs `pub mod` decls, whole-tree `fn defect_`
    /// sites, kernel/src loc by the newline convention -- every cell
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_210 -> 1_307 */,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_423 -> 1_530 */,
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 9, "6 defect pins + 3 self-referential needles");
        assert_eq!(sites, 1_464 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_459 -> 1_464 */ /* Re-aim (merge-corr-w25-space-doors): base 1_457 -> 1_459 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_453 -> 1_457 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_449 -> 1_453 */ /* Re-aim (merge-audit-vm-runloop): base 1_389 -> 1_449 */, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 172_843, "kernel/src total loc");
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-cap-lifecycle/")
                    || line == "kernel/logs/solo-integration/audit-cap-lifecycle.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-cap-lifecycle |"),
            "TRACK-U missing | audit-cap-lifecycle | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_cap_lifecycle\""),
            "lib.rs MODS missing r_audit_cap_lifecycle"
        );
        assert!(
            lib.contains("| audit-cap-lifecycle |"),
            "lib.rs ROWS missing | audit-cap-lifecycle |"
        );
        assert!(
            lib.contains("pub mod r_audit_cap_lifecycle;"),
            "lib.rs missing END decl pub mod r_audit_cap_lifecycle;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-cap-lifecycle |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_cap_lifecycle;" || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-cap-lifecycle/**/*.log",
            "!kernel/logs/audit-cap-lifecycle/**/*.txt",
            "!kernel/logs/solo-integration/audit-cap-lifecycle.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-cap-lifecycle");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-cap-lifecycle/sites.txt",
            "kernel/logs/audit-cap-lifecycle/census.txt",
            "kernel/logs/audit-cap-lifecycle/suite.log",
            "kernel/logs/solo-integration/audit-cap-lifecycle.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.is_ascii(), "non-ASCII bytes in {rel}");
        }
    }
}
