//! Lane `rev-w25-virtio-dev`: the hostile independent review of the
//! merged audit-virtio-dev fix chain -- audit lane
//! `lane/w25-audit-virtio-dev` (merge 6dde870e8, PR #724, lane head
//! f6e82ff4d), fix lane `fix/w25-virtio-dev` (merge 00b80bb9e, PR
//! #727, lane head 30062b651), plus the integrator's post-merge
//! re-aims c64338e53 + 56bb0c814 on r_audit_virtio_dev.rs (defect
//! pins flipped to the healed state, NEEDS_RESET 50->51, scope lines
//! 60685->60737). Reviewed at merged tip 875fdaec6.
//! Review doc docs/tracku/reviews/rev-w25-virtio-dev.md; sidecar
//! kernel/logs/solo-integration/rev-w25-virtio-dev.cmd.txt; evidence
//! kernel/logs/rev-w25-virtio-dev/.
//!
//! Independent re-derivations (none trusted): every heal site
//! re-read at the merged tip (bound comparison in BOTH queue.rs
//! chain-walk legs; staged-then-commit ordering in w11_mmio_service;
//! console service_rx engine gate before the empty-wire early-out;
//! BUS_MASTER conjunct in msix_decide); both merge junctions diffed
//! byte-level against the lane heads; the scope census + NEEDS_RESET
//! recount re-run on this lane's own file list.
//!
//! Findings: CLEAN -- 0c/0M/0m/5n.
//!   F-VR-1 (n) durable records restate the pin count as "8" --
//!     FIX_W25_VIRTIO_DEV.md gates claim "PASS (8/8)", the TRACK-U
//!     row says "8 tests"/"(8/8)", the fix commit subject says
//!     "8 finding/re-derivation + 3 frozen-window pins" -- but the
//!     module carries 10 #[test] fns and the evidence/sidecar record
//!     "10 passed". Verdict-neutral stale restatement.
//!   F-VR-2 (n) AUDIT_FINDINGS F-VD-2's site cell names
//!     `kernel/src/boot/linux_leg.rs:2880-2990` -- a path that does
//!     not exist (the real file is vmm_smoke/src/linux_leg.rs; the
//!     fix doc and sidecar disclose the drift but the ledger cell
//!     was never re-anchored -- F-M26-1 class).
//!   F-VR-3 (n) the re-aimed F-VD-4 pin assert needles the bare
//!     token `BUS_MASTER`; the gate's own `//` comment (pci.rs:1467-
//!     1469) carries the word inside the pinned window, so the
//!     assert is satisfiable by the comment alone -- weaker than
//!     the healed-state claim ("gates on bus-master"). The conjunct
//!     itself is covered only by the fix pin's
//!     `PCI_COMMAND_BUS_MASTER == 0` needle.
//!   F-VR-4 (n) the re-aimed F-VD-1 pin asserts presence (`contains`)
//!     of the bound comparison -- a single-leg heal greens it while
//!     the pin comment claims "both chain-walk legs". The two-site
//!     coverage lives only in the fix pin's `count() == 2`.
//!   F-VR-5 (n) residual effect-before-retire family in the PIO `in`
//!     leg: consuming device reads (uart_rx.reg_read RBR drain,
//!     pit/pit2/rtc/pic reads, w11_cf8.read, and the virtio io_read
//!     sites whose pci.rs:1035-1038 ISR touch is read-to-clear)
//!     commit their device effect before the fallible
//!     `vcpu_reg_write(RAX)` retire at :23332 -- a failed writeback
//!     replays `in` and drops the consumed state (ISR bit, RX byte).
//!     The audit's interception-layer row claims "F-VD-2 SUSPECT;
//!     else clean" -- the read-side mirror of F-VD-2 is unnamed.
//!     Same unproven-trigger caveat as F-VD-2 itself (no observed
//!     writeback failure), so n.
//!
//! Own pins: 8 green re-derivation/bookkeeping pins + 5 expected-red
//! defect_* pins asserting the corrected shapes (flip green when a
//! corr lane heals the records/needles/residual).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_virtio_dev.rs";
    /// The reviewed chain's merged tip -- this lane's base.
    const BASE: &str = "875fdaec6d654d1e09d52e30f38560015b2e53ea";
    /// The audit lane tip (its merge's second parent).
    const AUDIT_TIP: &str = "b684ed094";
    /// The fix lane tip (its merge's second parent).
    const FIX_TIP: &str = "6adc7b67c";
    /// The audit merge (PR #724) and fix merge (PR #727).
    const AUDIT_MERGE: &str = "6dde870e8";
    const FIX_MERGE: &str = "00b80bb9e";
    const LANE_HEAD: &str = "3adfeb20f";
    const LANE: &str = "w25-virtio-dev-rev";
    const LANE_DOC: &str = "docs/tracku/reviews/rev-w25-virtio-dev.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_VIRTIO_DEV.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-virtio-dev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_virtio_dev.rs";

    /// The audited scope's 25 files (this lane's own copy -- the
    /// recount is re-derived, not trusted from the audit pin's SCOPE).
    const SCOPE: &[&str] = &[
        "vmm_smoke/src/virtio/guestmem.rs",
        "vmm_smoke/src/virtio/queue.rs",
        "vmm_smoke/src/virtio/pci.rs",
        "vmm_smoke/src/virtio/blk.rs",
        "vmm_smoke/src/virtio/net.rs",
        "vmm_smoke/src/virtio/console.rs",
        "vmm_smoke/src/virtio/rng.rs",
        "vmm_smoke/src/virtio/vsock.rs",
        "vmm_smoke/src/virtio/mod.rs",
        "vmm_smoke/src/boot/insn.rs",
        "vmm_smoke/src/linux_leg.rs",
        "vmm_smoke/src/pt_leg.rs",
        "vmm_smoke/src/pt/mod.rs",
        "vmm_smoke/src/pt/teardown.rs",
        "vmm_smoke/src/pt/cfgshadow.rs",
        "vmm_smoke/src/pt/barmirror.rs",
        "vmm_smoke/src/pt/bookkeep.rs",
        "vmm_smoke/src/pt/ioapic.rs",
        "vmm_smoke/src/pt/msi.rs",
        "vmm_smoke/src/iommu.rs",
        "kernel/src/vm.rs",
        "kernel/src/vm/guest_apic_runtime.rs",
        "kernel/src/arch/x86_64/vmx.rs",
        "kernel/src/arch/x86_64/svm.rs",
        "kernel/src/arch/x86_64/vmxrun.rs",
    ];

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn non_ascii(path: &str) -> usize {
        read_anchor(path).bytes().filter(|b| !b.is_ascii()).count()
    }

    fn assert_ascii(path: &str) {
        assert_eq!(non_ascii(path), 0, "{path} carries non-ASCII bytes");
    }

    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .unwrap_or(usize::MAX)
    }

    /// Every records surface this lane publishes exists, plus the
    /// reviewed chain's records it rests on.
    #[test]
    fn review_records_present() {
        for p in [SELF_RS, LANE_DOC, SIDECAR, FIX_DOC, FINDINGS, AUDIT_PIN] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-VR-1",
            "F-VR-2",
            "F-VR-3",
            "F-VR-4",
            "F-VR-5",
            "875fdaec6",
            "00b80bb9e",
            "6dde870e8",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let ledger = read_anchor(TRACKER);
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-virtio-dev-rev |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U review row missing");
        assert!(my_row.is_ascii(), "the review row is non-ASCII");
        assert!(
            my_row.contains("r_rev_w25_virtio_dev"),
            "review row does not name this pin"
        );
        // The review's findings landed on the ledger as OPEN rows.
        let findings = read_anchor(FINDINGS);
        for tag in ["F-VR-1", "F-VR-2", "F-VR-3", "F-VR-4", "F-VR-5"] {
            let row = findings.lines().find(|l| l.contains(tag)).unwrap_or("");
            assert!(row.contains("OPEN"), "{tag} row absent or not OPEN");
        }
        // The reviewed fix lane's own records are intact.
        let fix_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-virtio-dev |"))
            .unwrap_or("");
        assert!(!fix_row.is_empty(), "fix lane TRACK-U row missing");
        assert!(
            anchor_path("kernel/logs/solo-integration/fix-w25-virtio-dev.cmd.txt").exists(),
            "fix sidecar missing"
        );
    }

    /// F-VD-1 heal, re-derived: BOTH chain-walk legs compare the
    /// accumulated total against SPEC_MAX_TOTAL_BYTES after the
    /// checked_add and return TotalBytesOverflow -- the kernel
    /// chain.rs/packed chain.rs post-accumulate `> max` comparison
    /// point and error class.
    #[test]
    fn heal_vd1_bound_both_legs() {
        let q = read_anchor("vmm_smoke/src/virtio/queue.rs");
        assert!(
            q.contains("pub const SPEC_MAX_TOTAL_BYTES: u64 = 1 << 32;"),
            "bound decl drifted"
        );
        let sites = q.matches("total_bytes > SPEC_MAX_TOTAL_BYTES").count();
        assert_eq!(sites, 2, "bound comparison site count drifted");
        let ind = &q[q.find("fn walk_indirect_table").expect("indirect leg")..];
        let ind_end = ind.find("pub fn walk_chain").unwrap_or(ind.len());
        let ind_body = &ind[..ind_end];
        assert!(
            ind_body.contains("checked_add") && ind_body.contains("TotalBytesOverflow"),
            "indirect leg lost the bound"
        );
        let dir = &q[q.find("fn walk_chain").expect("direct leg")..];
        let dir_end = dir.find("fn walk_indirect(").unwrap_or(dir.len());
        let dir_body = &dir[..dir_end];
        assert!(
            dir_body.contains("checked_add") && dir_body.contains("TotalBytesOverflow"),
            "direct leg lost the bound"
        );
        // Kernel mirrors: the same post-accumulate `> max` comparison
        // point and error class.
        let kc = read_anchor("kernel/src/virtio/queue/chain.rs");
        assert!(kc.contains("self.total_bytes > self.max_bytes"));
        let kp = read_anchor("kernel/src/virtio/queue/packed/chain.rs");
        assert!(kp.contains("new_total > limits.max_total_bytes"));
    }

    /// F-VD-2 heal, re-derived: every write arm's device effect is
    /// staged and the single dev.write commits only after the
    /// !apply_ok bail and the RIP writeback succeed; the match arm
    /// block itself carries no dev.write; reads stay &self pure.
    #[test]
    fn heal_vd2_staged_commit_order() {
        let ll = read_anchor("vmm_smoke/src/linux_leg.rs");
        let w = &ll[ll.find("fn w11_mmio_service").expect("w11_mmio_service")..];
        let w_end = w.find("fn w9_halt_census").unwrap_or(w.len());
        let w = &w[..w_end];
        let staged = w.matches("staged = Some(").count();
        assert_eq!(staged, 5, "staged site count drifted: {staged}");
        let bail = w.find("if !apply_ok").expect("apply_ok bail");
        // The RIP writeback is the first VCPU_REG_RIP site after the
        // bail -- an earlier one (:2866) is the decode read and later
        // ones belong to the debug-print path.
        let rip = bail + w[bail..].find("VCPU_REG_RIP").expect("RIP writeback");
        let commit = w.find("dev.write(off, v, size)").expect("commit");
        assert!(bail < rip && rip < commit, "ordering invariant regressed");
        // No arm applies the device effect: the whole match block
        // (arms through the bail) carries no dev.write.
        let match_at = w.find("match dec.op").expect("match dec.op");
        let arm_block = &w[match_at..bail];
        assert!(
            !arm_block.contains("dev.write("),
            "an arm still applies the device write"
        );
        // The Mmio read half is &self pure -- the staging change did
        // not touch read paths.
        let m = &ll[ll.find("impl Mmio").expect("impl Mmio")..];
        let m_end = m.find("fn write(&mut self").unwrap_or(m.len());
        let m = &m[..m_end];
        assert!(m.contains("fn read(&self"), "Mmio::read no longer &self");
        assert!(
            !m.contains("fn read(&mut self"),
            "Mmio::read became mutable"
        );
    }

    /// F-VD-3 heal, re-derived: console service_rx consults the queue
    /// engine BEFORE the empty-wire early-out and fails with
    /// NotifyUnconfiguredQueue + NEEDS_RESET (net.rs order).
    #[test]
    fn heal_vd3_engine_gate_needs_reset() {
        let con = read_anchor("vmm_smoke/src/virtio/console.rs");
        let svc = &con[con.find("fn service_rx").expect("service_rx")..];
        let svc_end = svc.find("pub fn service_tx").unwrap_or(svc.len());
        let svc = &svc[..svc_end];
        let engine = svc.find("self.dev.queue_engine(Q_RX)").expect("gate");
        let empty = svc.find("self.rx_len == 0").expect("early-out");
        assert!(engine < empty, "gate no longer precedes early-out");
        let gate_arm = &svc[engine..empty.min(svc.len())];
        assert!(
            gate_arm.contains("NotifyUnconfiguredQueue"),
            "gate lost NotifyUnconfiguredQueue"
        );
        // NEEDS_RESET lands through fail() -> set_needs_reset; fail()
        // is the last item in the impl, so the tail IS its body.
        let fail = &con[con.find("fn fail(&mut self").expect("fail")..];
        assert!(
            fail.contains("set_needs_reset"),
            "fail() no longer latches NEEDS_RESET"
        );
        // net.rs keeps the reference order for cross-checks.
        let net = read_anchor("vmm_smoke/src/virtio/net.rs");
        let n = &net[net.find("fn service_rx").expect("net service_rx")..];
        let n_end = n.find("fn idle(qid").unwrap_or(n.len());
        let n = &n[..n_end];
        let ne = n.find("queue_engine").expect("net gate");
        // The gate's own comment carries the `rx_len() == 0` literal
        // in backticks -- needle the call site, not the token.
        let nx = n.find("backend.rx_len() == 0").expect("net early-out");
        assert!(ne < nx, "net.rs reference order drifted");
    }

    /// F-VD-4 heal, re-derived: msix_decide's Disabled gate carries
    /// the PCI_COMMAND_BUS_MASTER conjunct (real code, not the
    /// comment).
    #[test]
    fn heal_vd4_bus_master_conjunct() {
        let pci = read_anchor("vmm_smoke/src/virtio/pci.rs");
        let dec = &pci[pci.find("fn msix_decide").expect("msix_decide")..];
        let dec_end = dec.find("\n    ///").unwrap_or(dec.len());
        let body = &dec[..dec_end.min(6_000)];
        assert!(
            body.contains("PCI_COMMAND_BUS_MASTER == 0"),
            "msix_decide lost the bus-master conjunct"
        );
        assert!(pci.contains("PCI_COMMAND_BUS_MASTER: u16 = 4"));
    }

    /// Byte-honesty of both merges, re-derived: the lane-owned files
    /// are byte-identical between each lane head and its merge (no
    /// silent grafts/edits), and no vmm_smoke production byte drifted
    /// outside the fix lane's declared four sites across the chain.
    #[test]
    fn chain_window_byte_honest() {
        // Audit merge: the lane's authored files identical at merge.
        for f in [
            "docs/tracku/reviews/w25-virtio-dev.md",
            "kernel/tests/r01a-host/src/r_audit_virtio_dev.rs",
            "kernel/logs/solo-integration/w25-audit-virtio-dev.cmd.txt",
        ] {
            let d = git(&["diff", "--name-only", AUDIT_TIP, AUDIT_MERGE, "--", f]);
            assert!(d.trim().is_empty(), "audit merge grafted {f}");
        }
        // Fix merge: production heals + records identical at merge.
        for f in [
            "vmm_smoke/src/virtio/queue.rs",
            "vmm_smoke/src/virtio/console.rs",
            "vmm_smoke/src/virtio/pci.rs",
            "vmm_smoke/src/linux_leg.rs",
            "kernel/tests/r01a-host/src/r_fix_w25_virtio_dev.rs",
            "docs/tracku/FIX_W25_VIRTIO_DEV.md",
        ] {
            let d = git(&["diff", "--name-only", FIX_TIP, FIX_MERGE, "--", f]);
            assert!(d.trim().is_empty(), "fix merge grafted {f}");
        }
        // Across the whole chain (audit base -> tip), vmm_smoke drift
        // is confined to the fix lane's declared four files.
        let drift = git(&["diff", "--name-only", "4e2ff5df8", BASE, "--", "vmm_smoke/"]);
        let mut names: Vec<&str> = drift.lines().collect();
        names.sort_unstable();
        assert_eq!(
            names,
            vec![
                "vmm_smoke/src/linux_leg.rs",
                "vmm_smoke/src/virtio/console.rs",
                "vmm_smoke/src/virtio/pci.rs",
                "vmm_smoke/src/virtio/queue.rs",
            ],
            "vmm_smoke drift beyond the declared fix surface"
        );
    }

    /// Integrator re-aims, re-derived: the flipped defect asserts are
    /// the healed state (the pin carries the re-aim tags), the scope
    /// census recounts to 60,771 on this lane's own file list, and
    /// NEEDS_RESET recounts to 51 (the +1 is the gate's comment
    /// literal; the behavioral emit rides fail() -> set_needs_reset,
    /// still 14).
    #[test]
    fn reaim_fidelity_honest() {
        let audit = read_anchor(AUDIT_PIN);
        assert!(audit.contains("Re-aim (merge-fix-w25-virtio-dev integrator)"));
        assert!(audit.contains("60_771"), "scope re-aim absent");
        assert!(
            audit.contains("Re-aim (fix-w25-virtio-dev)"),
            "F-VD-3 needle re-aim tag absent"
        );
        // This lane's own census re-derivation over its own file copy.
        let mut lines = 0usize;
        let mut resets = 0usize;
        for f in SCOPE {
            let body = read_anchor(f);
            lines += body.lines().count();
            resets += body.matches("NEEDS_RESET").count();
        }
        // Re-aim (corr-w25-virtio-dev-rev, F-VR-5): 60,737 -> 60,771
        // (+34 = the w25in_stage replay-journal consult the heal
        // installs in the `in` leg).
        assert_eq!(lines, 60_771, "scope line recount drifted");
        assert_eq!(resets, 51, "NEEDS_RESET recount drifted");
    }

    /// Lane bookkeeping: LANE_HEAD frozen to the authored-evidence
    /// commit, the authored window carries records only, the TRACK-U
    /// END row + lib.rs admits + .gitignore negations exist, and every
    /// authored surface is US-ASCII.
    #[test]
    fn lane_bookkeeping_and_ascii() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the content commit"
        );
        let window = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for name in window.lines() {
            assert!(
                name == LANE_DOC
                    || name == SELF_RS
                    || name.starts_with("kernel/logs/rev-w25-virtio-dev/"),
                "non-record file in lane window: {name}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-virtio-dev-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_rev_w25_virtio_dev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_rev_w25_virtio_dev;"));
        assert!(lib.contains("\"r_rev_w25_virtio_dev\""), "MODS admit");
        assert!(lib.contains("\"| w25-virtio-dev-rev |\""), "ROWS admit");
        // Sorted MODS seat: "r_rev_w25_vfs_links" <
        // "r_rev_w25_virtio_dev" < "r_rev_w25_xattr".
        let mine = line_idx(&lib, "\"r_rev_w25_virtio_dev\"");
        let prev = line_idx(&lib, "\"r_rev_w25_vfs_links\"");
        let next = line_idx(&lib, "\"r_rev_w25_xattr\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-virtio-dev |" <
        // "| w25-virtio-dev-rev |" < "| w25-vmm-atomicity |".
        let my_row = line_idx(&lib, "\"| w25-virtio-dev-rev |\"");
        let prev_row = line_idx(&lib, "\"| w25-virtio-dev |\"");
        let next_row = line_idx(&lib, "\"| w25-vmm-atomicity |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        // .gitignore negations for the evidence dir + sidecar.
        let gi = read_anchor(".gitignore");
        assert!(gi.contains("!kernel/logs/rev-w25-virtio-dev/**/*.log"));
        assert!(gi.contains("!kernel/logs/rev-w25-virtio-dev/**/*.txt"));
        assert!(gi.contains("!kernel/logs/solo-integration/rev-w25-virtio-dev.cmd.txt"));
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_rev_w25_virtio_dev") || l.contains(LANE))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }

    // ----- expected-red defect_* pins: each asserts the corrected
    // state of one F-VR finding; green only after a corr lane heals
    // the records/needles/residual. -----

    /// F-VR-1 (n): durable records must not restate the pin count as
    /// 8 -- the module carries 10 tests (own-pins.log + sidecar are
    /// honest at 10). Corrected state: the fix doc gates and the
    /// TRACK-U row carry the true count.
    #[test]
    fn defect_n_vdrev1_test_count_restate() {
        let doc = read_anchor(FIX_DOC);
        assert!(
            !doc.contains("(8/8)"),
            "F-VR-1: FIX_W25_VIRTIO_DEV.md still claims (8/8)"
        );
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-virtio-dev |"))
            .unwrap_or("");
        assert!(
            !row.contains("8 tests") && !row.contains("(8/8)"),
            "F-VR-1: TRACK-U fix row still claims 8 tests"
        );
    }

    /// F-VR-2 (n): AUDIT_FINDINGS F-VD-2's site cell names
    /// `kernel/src/boot/linux_leg.rs` -- a path that does not exist.
    /// Corrected state: the cell names vmm_smoke/src/linux_leg.rs.
    #[test]
    fn defect_n_vdrev2_findings_site_cell() {
        let findings = read_anchor(FINDINGS);
        let row = findings
            .lines()
            .find(|l| l.contains("F-VD-2"))
            .unwrap_or("");
        assert!(
            !row.contains("kernel/src/boot/linux_leg.rs"),
            "F-VR-2: F-VD-2 site cell still names a nonexistent path"
        );
        assert!(
            row.contains("vmm_smoke/src/linux_leg.rs"),
            "F-VR-2: F-VD-2 site cell not re-anchored to vmm_smoke"
        );
    }

    /// F-VR-3 (n): the re-aimed F-VD-4 assert needles the bare token
    /// `BUS_MASTER`, which the gate's own comment already satisfies.
    /// Corrected state: the audit pin needles the conjunct
    /// `PCI_COMMAND_BUS_MASTER == 0` itself.
    #[test]
    fn defect_n_vdrev3_vd4_bare_token_needle() {
        let audit = read_anchor(AUDIT_PIN);
        let dsp = &audit[audit
            .find("fn defect_state_pins")
            .expect("defect_state_pins")..];
        let dsp_end = dsp.find("\n    ///").unwrap_or(dsp.len());
        let dsp = &dsp[..dsp_end];
        assert!(
            dsp.contains("PCI_COMMAND_BUS_MASTER == 0"),
            "F-VR-3: F-VD-4 pin still needles the comment-satisfiable bare token"
        );
    }

    /// F-VR-4 (n): the re-aimed F-VD-1 assert is presence-only
    /// (`contains`) though the pin claims both legs. Corrected state:
    /// the audit pin counts the comparison sites.
    #[test]
    fn defect_n_vdrev4_vd1_presence_only() {
        let audit = read_anchor(AUDIT_PIN);
        let dsp = &audit[audit
            .find("fn defect_state_pins")
            .expect("defect_state_pins")..];
        let vd1_end = dsp.find("fn service_rx").unwrap_or(dsp.len());
        let vd1 = &dsp[..vd1_end];
        assert!(
            vd1.contains(".count()") || vd1.contains("matches("),
            "F-VR-4: F-VD-1 pin still presence-only (no two-site check)"
        );
    }

    /// F-VR-5 (n): the PIO `in` leg commits consuming device reads
    /// before the fallible `vcpu_reg_write(RAX)` retire -- the
    /// read-side mirror of F-VD-2. Corrected state: no consuming-read
    /// call executes unguarded before the retire writeback
    /// (staged/peek-commit restructure, the calls moved after it, or
    /// a retry-safe consult). The needle is the ordering; a
    /// differently-shaped heal re-aims it.
    ///
    /// Re-aim (corr-w25-virtio-dev-rev): the heal is the retry-safe
    /// consult -- the value chain is journal-guarded by `w25in_stage`
    /// (armed ahead of the fallible retire, consulted at chain head
    /// so a writeback-failed replay serves the staged value, retired
    /// on writeback success). The consuming calls keep their seats
    /// inside the guarded window, so the asserted ordering is
    /// consult < needle < writeback < disarm.
    #[test]
    fn defect_n_vdrev5_inleg_consuming_reads() {
        let ll = read_anchor("vmm_smoke/src/linux_leg.rs");
        let consult = ll.find("match w25in_stage").expect("in-leg stage consult");
        let arm = ll.find("w25in_stage = Some(").expect("in-leg stage arm");
        let rax = ll
            .find("if vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, v).is_err()")
            .expect("in-leg RAX writeback");
        let disarm = ll[rax..]
            .find("w25in_stage = None")
            .map(|i| rax + i)
            .expect("in-leg stage disarm");
        assert!(
            consult < arm && arm < rax && rax < disarm,
            "F-VR-5: w25in_stage consult/arm/retire/disarm ordering broken"
        );
        for needle in [
            "uart_rx.reg_read(",
            "pit.read_data(",
            "pit2.read(",
            "rtc.read_data()",
            "pic.read_data(",
            "w11_cf8.read(",
            "w11_blk.io_read(",
            "w12_net.io_read(",
            "w13_rng.io_read(",
            "w22_con.io_read(",
        ] {
            let i = ll.find(needle).unwrap_or(usize::MAX);
            assert!(
                consult < i && i < rax,
                "F-VR-5: consuming read {needle} outside the journal-guarded window"
            );
        }
    }
}
