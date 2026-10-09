//! KERNEL-FIX LANE -- `fix-w25-virtio-dev` (branched off
//! `origin/wave1/integration` tip `4e2ff5df8`): closes the four
//! findings of the `w25-audit-virtio-dev` record lane (PR #724,
//! doc `docs/tracku/reviews/w25-virtio-dev.md`, ledger rows
//! F-VD-1..4 in `docs/tracku/AUDIT_FINDINGS.md`).
//!
//!   * F-VD-1 (P3) -- `vmm_smoke/src/virtio/queue.rs`: the chain
//!     walks (`walk_chain` direct leg + `walk_indirect_table`) now
//!     enforce `SPEC_MAX_TOTAL_BYTES` after the `checked_add`
//!     accumulate, same comparison point and `TotalBytesOverflow`
//!     error class as the kernel mirrors (chain.rs / packed
//!     chain.rs `> max_total_bytes` -> ByteLimit).
//!   * F-VD-2 (P3, SUSPECT) -- `vmm_smoke/src/linux_leg.rs`
//!     `w11_mmio_service` (the dispatch's `kernel/src/boot/
//!     linux_leg.rs` name is drifted; the audit's own scope list
//!     carries the vmm_smoke path): device-side writes are STAGED
//!     during the op match and committed only after every retire
//!     writeback (`w11_write_gpr` + `vcpu_reg_write` RIP) has
//!     succeeded, so a failed writeback that re-faults and replays
//!     the access can never double-apply a non-idempotent
//!     `Rmw`/`Xchg`. The ordering invariant is documented at the
//!     commit point.
//!   * F-VD-3 (n) -- `vmm_smoke/src/virtio/console.rs`
//!     `service_rx`: the `queue_engine(Q_RX).is_none()` routed
//!     violation now precedes the `rx_len == 0` empty-wire
//!     early-out, matching the net.rs sibling order -- a doorbell
//!     on an unconfigured RX queue can no longer hide behind an
//!     empty staging FIFO.
//!   * F-VD-4 (n) -- `vmm_smoke/src/virtio/pci.rs` `msix_decide`:
//!     `PCI_COMMAND.BUS_MASTER` added to the delivery gate (MSI-X
//!     messages are posted DMA writes, BME-gated on real
//!     hardware).
//!
//! The audit pin's `defect_state_pins` needles flip on all four
//! findings (F-VD-3's `self.pop(` proxy was re-aimed in the audit
//! module to the `queue_engine` gate the heal actually installs --
//! `pop` still sits after the early-out in healed code).
//!
//! Evidence: `kernel/logs/fix-w25-virtio-dev/` (own-pins log +
//! audit-module flip tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_VIRTIO_DEV.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-virtio-dev.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_virtio_dev.rs";
    /// The lane's own records head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "TBD-UNSET";
    const BASE: &str = "4e2ff5df8";
    const LANE: &str = "w25-virtio-dev";
    const QUEUE_RS: &str = "vmm_smoke/src/virtio/queue.rs";
    const CONSOLE_RS: &str = "vmm_smoke/src/virtio/console.rs";
    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_virtio_dev.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_VIRTIO_DEV.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-virtio-dev.cmd.txt";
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

    // === F-VD-1: SPEC_MAX_TOTAL_BYTES enforced in both walks.

    /// The indirect-table leg compares the accumulated
    /// `*total_bytes` against `SPEC_MAX_TOTAL_BYTES` immediately
    /// after the `checked_add`, returning `TotalBytesOverflow` --
    /// the kernel chain.rs comparison point (`> max_bytes` after
    /// accumulate) and the documented error class.
    #[test]
    fn fix_vd1_indirect_leg_enforces_bound() {
        let src = read_anchor(QUEUE_RS);
        let win = window_text(&src, "fn walk_indirect_table(", "pub fn walk_chain(");
        let accum = win
            .find("checked_add(u64::from(d.len))")
            .expect("accumulate");
        let bound = win
            .find("*total_bytes > SPEC_MAX_TOTAL_BYTES")
            .expect("F-VD-1: bound check missing in walk_indirect_table");
        assert!(
            accum < bound,
            "the bound check must follow the checked_add accumulate"
        );
        let tail = &win[bound..];
        assert!(
            tail.contains("return Err(VirtqError::TotalBytesOverflow);"),
            "the bound must return TotalBytesOverflow"
        );
    }

    /// The direct-table leg enforces the same bound at the same
    /// point; the whole file carries exactly two `>
    /// SPEC_MAX_TOTAL_BYTES` comparisons and both arms return the
    /// named variant.
    #[test]
    fn fix_vd1_direct_leg_enforces_bound() {
        let src = read_anchor(QUEUE_RS);
        let win = window_text(&src, "pub fn walk_chain(", "fn walk_indirect(");
        let accum = win
            .find("checked_add(u64::from(d.len))")
            .expect("accumulate");
        let bound = win
            .find("if total_bytes > SPEC_MAX_TOTAL_BYTES")
            .expect("F-VD-1: bound check missing in walk_chain");
        assert!(
            accum < bound,
            "the bound check must follow the checked_add accumulate"
        );
        let tail = &win[bound..];
        assert!(
            tail.contains("return Err(VirtqError::TotalBytesOverflow);"),
            "the bound must return TotalBytesOverflow"
        );
        assert_eq!(
            src.matches("> SPEC_MAX_TOTAL_BYTES").count(),
            2,
            "expected exactly two bound comparisons (direct + indirect legs)"
        );
        // The declaration and the documented variant stay put.
        assert!(
            src.contains("pub const SPEC_MAX_TOTAL_BYTES: u64 = 1 << 32;"),
            "SPEC_MAX_TOTAL_BYTES declaration drifted"
        );
        assert!(
            src.contains("TotalBytesOverflow"),
            "the TotalBytesOverflow variant was removed"
        );
    }

    // === F-VD-2: retire-before-effect in w11_mmio_service.

    /// Every write arm stages its effect (`staged = Some(..)`) --
    /// five stage sites: Write, WriteImm, Rmw, Xchg-cmpxchg
    /// conditional, Xchg unconditional -- and the single
    /// `dev.write(` lives at the fn tail, AFTER the last
    /// `w11_write_gpr`/`vcpu_reg_write` retire commit, behind the
    /// `if let Some(..) = staged` gate. The ordering-invariant
    /// comment is present.
    #[test]
    fn fix_vd2_writeback_before_effect() {
        let src = read_anchor(LEG_RS);
        let win = window_text(&src, "fn w11_mmio_service(", "/// W9 census: the halt-arm");
        assert_eq!(
            win.matches("staged = Some(").count(),
            5,
            "the write arms must stage their device effect (Write/WriteImm/Rmw/Xchg x2)"
        );
        assert_eq!(
            win.matches("dev.write(").count(),
            1,
            "the device write must be committed once, at the tail"
        );
        let last_gpr_wb = win.rfind("w11_write_gpr").expect("gpr writeback");
        let rip_wb = win.find("vcpu_reg_write(").expect("RIP writeback");
        let effect = win.find("dev.write(").expect("device write");
        assert!(
            last_gpr_wb < rip_wb && rip_wb < effect,
            "ordering invariant broken: writebacks must precede the device write"
        );
        let gate = win
            .find("if let Some((v, size)) = staged")
            .expect("staged gate");
        assert!(
            rip_wb < gate && gate < effect,
            "the staged commit must sit between the RIP write and the device write"
        );
        assert!(
            win.contains("Ordering invariant (F-VD-2): retire commits precede device"),
            "the ordering-invariant comment is missing"
        );
        // The match arms no longer apply an effect directly.
        let match_open = win.find("match dec.op").expect("the op match");
        let match_close = win[match_open..].find("if *logs < 48").expect("log block") + match_open;
        let match_body = &win[match_open..match_close];
        assert!(
            !match_body.contains("dev.write("),
            "a write arm still applies dev.write inside the match"
        );
        assert_eq!(
            match_body.matches("apply_ok = w11_write_gpr").count(),
            4,
            "the four writeback arms (Read/ReadExt/Xchg x2) drifted"
        );
    }

    // === F-VD-3: console service_rx engine-check order.

    /// `service_rx` consults `self.dev.queue_engine(Q_RX)` and
    /// routes `NotifyUnconfiguredQueue` through `self.fail` (which
    /// sets NEEDS_RESET) BEFORE the `rx_len == 0` empty-wire
    /// early-out -- the net.rs order.
    #[test]
    fn fix_vd3_engine_check_precedes_empty_out() {
        let src = read_anchor(CONSOLE_RS);
        let win = window_text(&src, "pub fn service_rx(", "pub fn service_tx(");
        let gate = win
            .find("self.dev.queue_engine(Q_RX).is_none()")
            .expect("F-VD-3: queue_engine existence gate missing");
        let empty = win.find("self.rx_len == 0").expect("empty-wire check");
        let viol = win
            .find("VirtioPciError::NotifyUnconfiguredQueue { qid: Q_RX }")
            .expect("routed violation missing");
        assert!(
            gate < empty,
            "the engine-existence check must precede the empty-wire early-out"
        );
        assert!(
            gate < viol && viol < empty,
            "NotifyUnconfiguredQueue must be routed before the early-out"
        );
    }

    // === F-VD-4: BUS_MASTER in the MSI-X gate.

    /// `msix_decide` consults `PCI_COMMAND_BUS_MASTER` inside its
    /// delivery gate -- MSI/MSI-X messages are posted DMA writes
    /// gated by bus-master-enable on real hardware.
    #[test]
    fn fix_vd4_bus_master_in_msix_gate() {
        let src = read_anchor(PCI_RS);
        let win = window_text(&src, "pub fn msix_decide(", "pub fn raise_queue_irq(");
        assert!(
            win.contains("PCI_COMMAND_BUS_MASTER"),
            "F-VD-4: msix_decide still ignores bus-master-enable"
        );
        assert!(
            win.contains("self.command() & PCI_COMMAND_BUS_MASTER == 0"),
            "the BME gate is not a PCI_COMMAND bit test"
        );
        let gate = win.find("PCI_COMMAND_BUS_MASTER").expect("BME test");
        let disabled = win.find("InjectDecision::Disabled").expect("Disabled arm");
        assert!(
            gate < disabled,
            "the BME test must sit inside the gate that returns Disabled"
        );
    }

    // === Lane records: findings ledger, scope, bookkeeping.

    /// The audit ledger keeps the F-VD-1..4 rows pointed at this
    /// lane; the lane doc dispositions each finding.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor(AUDIT);
        for id in ["F-VD-1", "F-VD-2", "F-VD-3", "F-VD-4"] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            assert!(row.contains("fix-w25-virtio-dev"), "{id} row lost the lane");
        }
        let doc = read_anchor(LANE_DOC);
        for id in ["F-VD-1", "F-VD-2", "F-VD-3", "F-VD-4", LANE] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-virtio-dev |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(row.contains("fix/w25-virtio-dev"), "row lost the branch");
        assert!(row.contains("F-VD-"), "row lost the findings");
    }

    /// The audit pin's F-VD-3 needle was re-aimed: the defect
    /// ordering assert now names the `queue_engine` gate the heal
    /// installs, with the re-aim tagged -- the `self.pop(` proxy
    /// cannot see an existence gate that sits before it.
    #[test]
    fn fix_vd3_audit_pin_reaim_verbatim() {
        let pin = read_anchor(AUDIT_PIN);
        assert!(
            pin.contains("Re-aim (fix-w25-virtio-dev)"),
            "the F-VD-3 re-aim tag is missing"
        );
        assert!(
            pin.contains("self.dev.queue_engine(Q_RX)"),
            "the re-aimed needle does not name the healed gate"
        );
        assert!(
            !pin.contains("expect(\"pop/engine contact\")"),
            "stale engine-contact proxy survives"
        );
    }

    /// vmm_smoke delta == exactly the four finding sites
    /// (queue.rs + console.rs + pci.rs + linux_leg.rs); zero
    /// kernel/src production bytes.
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C2");
        let kern = diff_names(&["kernel/src"]);
        assert!(
            kern.is_empty(),
            "kernel/src touched outside the grant: {kern:?}"
        );
        let vmm = diff_names(&["vmm_smoke"]);
        assert_eq!(
            vmm,
            vec![
                LEG_RS.to_string(),
                CONSOLE_RS.to_string(),
                PCI_RS.to_string(),
                QUEUE_RS.to_string(),
            ],
            "vmm_smoke touched outside the four finding sites: {vmm:?}"
        );
    }

    /// The declared file set inside the lane window: the four
    /// production sites + the re-aimed audit pin + this pin +
    /// lib.rs + tracker + doc + .gitignore only -- sidecar +
    /// evidence land above LANE_HEAD by convention.
    #[test]
    fn fix_declared_files_only() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C2");
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == QUEUE_RS
                || p == CONSOLE_RS
                || p == PCI_RS
                || p == LEG_RS
                || p == AUDIT_PIN
                || p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == SIDECAR
                || p == ".gitignore"
                || p.starts_with("kernel/logs/fix-w25-virtio-dev/")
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
            last_row.starts_with("| w25-virtio-dev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-virtio-dev |"))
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
            last_mod == "pub mod r_fix_w25_virtio_dev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_virtio_dev;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_virtio_dev\""), "MODS admit");
        assert!(lib.contains("\"| w25-virtio-dev |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_broker_dropbomb" <
        // "r_fix_w25_virtio_dev" < "r_fp1".
        let mine = line_idx(&lib, "\"r_fix_w25_virtio_dev\"");
        let prev = line_idx(&lib, "\"r_fix_w25_broker_dropbomb\"");
        let next = line_idx(&lib, "\"r_fp1\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-vfs-mock |" <
        // "| w25-virtio-dev |" < "| w25-vmm-atomicity |".
        let my_row = line_idx(&lib, "\"| w25-virtio-dev |\"");
        let prev_row = line_idx(&lib, "\"| w25-vfs-mock |\"");
        let next_row = line_idx(&lib, "\"| w25-vmm-atomicity |\"");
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
            .filter(|l| l.contains("r_fix_w25_virtio_dev") || l.contains(LANE))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
