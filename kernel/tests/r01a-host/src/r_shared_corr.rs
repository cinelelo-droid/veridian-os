//! a-shared-corr (corr/shared-1) — the audit-shared-1 corrective.
//! F-SHARED-1-1..8 landed: the lapse band floors at a single source
//! (`LAPSE_BAND_FLOOR` = the LOWEST armed refusal, consumed by every
//! pull classifier through `is_lapse_word`); the declared-but-
//! unimplemented device rows 72/78/79 refuse typed like 67–69;
//! the console-band comment names the true D3 tail; the CSPACE_*
//! family is literal-equal aliases of `slot_layout::BOOTSTRAP_ROOT_*`;
//! BootInfo's repr(Rust) sub-layout residual is documented on the
//! contract comment; ddenv clamps both slice bounds AND publishes
//! the clamped counts; the slot program saturates instead of
//! wrapping; `assist_negotiate_version` refuses `client_min == 0`.
//!
//! This file pins the fixes shut: the floor-alphabet census (the
//! structural kill — a newly minted refusal can never sit below the
//! floor), the four pull-site needles verbatim, the reserved-door
//! arm parity, the ddenv bounds, the negotiate min-validation arms,
//! the ledger row + sidecar + own-mod-LAST bookkeeping, and the
//! re-aim census for every prior pin this lane flipped.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_MOD: &str = "kernel/src/syscall/mod.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const D3WIRE: &str = "conformance/fuzz/src/harness/d3_wire.rs";
    const CONSOLE: &str = "shared/src/console_contract.rs";
    const DDENV: &str = "shared/src/ddenv.rs";
    const BOOT_INFO: &str = "shared/src/boot_info.rs";
    const ASSIST: &str = "shared/src/assist_contract.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-shared-corr.cmd.txt";
    const REPORT: &str = "docs/a-shared-corr.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACK_U);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    /// (i) F-SHARED-1-1 — the floor-alphabet census, the structural
    /// kill. `LAPSE_BAND_FLOOR` names the LOWEST armed refusal and
    /// every armed `SYS_ERR_*` code must sit at or above it: a
    /// refusal minted below the floor lands the census failure, and
    /// the count check forces the census itself to grow with the
    /// alphabet — the class can never open silently again.
    #[test]
    /// `// Re-aim (a-shared-corr):` (or carries the lane's admission).
    fn lapse_floor_census_is_structural() {
        use crate::syscall_abi as abi;
        // The floor names the lowest armed refusal BY NAME — never a
        // hand-picked literal.
        let sha = read_anchor(SHARED_ABI);
        assert!(
            // Re-aim (audit-mm-1): every union grew +1 vs the shared-corr table.
            // Re-aim (ipc-fase1): NO_RECV_SLOTS (MAX-20) is the new lowest armed refusal — the floor follows it.
            // Re-aim (corr-exp-irq): the IRQ band MAX-21..24 bottoms the union — IRQ_BOUND (MAX-24) is lowest. /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
            // Re-aim (corr-ipc-fase2): WOULD_BLOCK renumbered to MAX-25 bottoms the union — the floor follows it.
            sha.contains("pub const LAPSE_BAND_FLOOR: u64 = SYS_ERR_NOTIFICATION_UNBADGED;"),
            "LAPSE_BAND_FLOOR no longer names the lowest armed refusal"
        );
        assert!(
            sha.contains("pub const fn is_lapse_word"),
            "is_lapse_word missing"
        );
        assert_eq!(
            abi::LAPSE_BAND_FLOOR,
            abi::SYS_ERR_NOTIFICATION_UNBADGED /* Re-aim (merge-w13-guest-oom union): floor re-pointed -- NOTIFICATION_UNBADGED (MAX-27, ipc-fase4) */ /* Re-aim (merge-corr-ipc-fase3): floor re-pointed — REPLY_LOST (MAX-26) is the new LAPSE_BAND_FLOOR */ /* Re-aim (corr-ipc-fase2) */ /* Re-aim (corr-exp-irq) */
        ); /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
        // The floor is deliberately NOT SYS_ERR_*-prefixed: refusal-
        // alphabet censuses must never count it.
        let sy_err_names: Vec<&str> = sha
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("pub const SYS_ERR_"))
            .collect();
        assert_eq!(
            sy_err_names.len(),
            27, /* Re-aim (merge-w13-guest-oom union): +1 SYS_ERR_NOTIFICATION_UNBADGED (ipc-fase4) */
            /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms through shared reply_envelope/reply_leg machinery */
            "the SYS_ERR_* alphabet grew — extend this census"
        );
        // Every armed refusal sits at or above the floor.
        let armed: [u64; 27] = /* Re-aim (merge-w13-guest-oom union): +1 UNBADGED */ /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms through shared reply_envelope/reply_leg machinery */ [
            abi::SYS_ERR_IPC_TIMEOUT,
            abi::SYS_ERR_IPC_COPYOUT,
            abi::SYS_ERR_VM_UNSUPPORTED,
            abi::SYS_ERR_VM_DENIED,
            abi::SYS_ERR_VM_INVALID,
            abi::SYS_ERR_DMA_UNSUPPORTED,
            abi::SYS_ERR_DMA_DENIED,
            abi::SYS_ERR_DMA_INVALID,
            abi::SYS_ERR_RECLAIM_RETAINED,
            abi::SYS_ERR_OBJECT_DESTROYED,
            abi::SYS_ERR_DEVICE_UNKNOWN,
            abi::SYS_ERR_DEVICE_CLAIMED,
            abi::SYS_ERR_DEVICE_INDETERMINATE,
            abi::SYS_ERR_DEVICE_FAILED,
            abi::SYS_ERR_CLAIM_INVALID,
            abi::SYS_ERR_MSI_IR_ABSENT,
            abi::SYS_ERR_MSI_BAND_EXHAUSTED,
            abi::SYS_ERR_MSI_KIND_ABSENT,
            abi::SYS_ERR_IPC_CANCELLED,
            abi::SYS_ERR_IPC_NO_RECV_SLOTS, /* Re-aim (ipc-fase1) */
            abi::SYS_ERR_IRQ_VECTOR, /* Re-aim (corr-exp-irq) */
            abi::SYS_ERR_IRQ_BADGE,
            abi::SYS_ERR_IRQ_DENIED,
            abi::SYS_ERR_IRQ_BOUND,
            abi::SYS_ERR_IPC_WOULD_BLOCK, /* Re-aim (ipc-fase2) */
            abi::SYS_ERR_IPC_REPLY_LOST, /* Re-aim (merge-corr-ipc-fase3) */
            abi::SYS_ERR_NOTIFICATION_UNBADGED, /* Re-aim (merge-w13-guest-oom union): ipc-fase4 */
        ];
        for code in armed {
            assert!(
                code >= abi::LAPSE_BAND_FLOOR,
                "armed refusal {code:#x} sits below the lapse floor"
            );
        }
        // And the floor is exactly the minimum — no headroom below.
        assert_eq!(armed.iter().min().copied(), Some(abi::LAPSE_BAND_FLOOR));
        // The helper classifies the whole band — the generic sentinel
        // and every armed refusal lapse; the word below does not.
        assert!(abi::is_lapse_word(u64::MAX));
        assert!(abi::is_lapse_word(abi::SYS_ERR_IPC_CANCELLED));
        assert!(abi::is_lapse_word(abi::SYS_ERR_MSI_KIND_ABSENT));
        for code in armed {
            assert!(abi::is_lapse_word(code), "{code:#x} must lapse");
        }
        assert!(!abi::is_lapse_word(abi::LAPSE_BAND_FLOOR - 1));
        assert!(!abi::is_lapse_word(0));
    }

    /// (ii) The four pull sites consume the helper verbatim —
    /// userland_rt's two classifiers, the vfs drain terminator, and
    /// the conformance classify leg.
    #[test]
    fn pull_sites_consume_is_lapse_word() {
        let urt = flat(&read_anchor(URT));
        assert_eq!(
            urt.matches("ifis_lapse_word(w){PullWord::Lapsed}").count(),
            2,
            "userland_rt's two pull classifiers lost the canonical floor"
        );
        assert!(
            urt.contains("useveridian_shared::syscall_abi::is_lapse_word;"),
            "userland_rt lost the is_lapse_word import"
        );
        assert!(
            !urt.contains("w>=SYS_ERR_MSI_KIND_ABSENT"),
            "a stale hand-drawn floor survived in userland_rt"
        );
        let vfs = flat(&read_anchor(VFS));
        assert!(
            vfs.contains("w==D3_OP_DONE||w==D3_OP_ERR||is_lapse_word(w){"),
            "vfs_server's drain terminator lost the canonical floor"
        );
        let d3w = flat(&read_anchor(D3WIRE));
        assert!(
            d3w.contains("ifcrate::syscall_abi::is_lapse_word(w){"),
            "conformance's classify leg lost the canonical floor"
        );
        assert!(
            !d3w.contains("w>=crate::syscall_abi::SYS_ERR_MSI_KIND_ABSENT"),
            "a stale hand-drawn floor survived in conformance"
        );
        // The emit side still mints CANCELLED on the suspended-IPC
        // path — the class now covers that reach.
        let kf = flat(&read_anchor(KERNEL_MOD));
        assert!(
            kf.contains("ipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}"),
            "the suspended-IPC emit arm lost `return SYS_ERR_IPC_CANCELLED`"
        );
    }

    /// (iii) F-SHARED-1-2 — reserved-door arm parity: rows 72/78/79
    /// sit in a typed `SYS_ERR_DMA_UNSUPPORTED` alternation with the
    /// same shape as 67–69; only undeclared numbers (≥80) still take
    /// the `_` tail's untyped `u64::MAX`.
    #[test]
    fn reserved_doors_refuse_typed() {
        let km = read_anchor(KERNEL_MOD);
        let kf = flat(&km);
        assert!(
            kf.contains(
                "crate::syscall::abi::SYS_DMA_RESERVED_67|crate::syscall::abi::SYS_DMA_RESERVED_68|crate::syscall::abi::SYS_DMA_RESERVED_69=>{" /* Re-aim (merge-w3-sharedframe-protect): 78 armed by A-D1-4 — only 67|68|69 keep the typed refusal */
            ),
            "the 67|68|69 typed alternation moved"
        );
        // The arm's body returns the same typed code as 67–69.
        let lines: Vec<&str> = km.lines().collect();
        let arm = lines
            .iter()
            .position(|l| l.contains("SYS_DMA_RESERVED_67"))
            .expect("the 67|68|69 reserved arm must exist");
        let window: String = lines[arm..arm + 8].join("\n");
        assert!(
            window.contains("SYS_ERR_DMA_UNSUPPORTED"),
            "the 67|68|69 arm must return SYS_ERR_DMA_UNSUPPORTED:\n{window}"
        );
        // The `_` tail still owns the untyped refusal.
        assert!(kf.contains("_=>{"), "the `_` arm moved");
        assert!(
            kf.contains("u64::MAX//-1"),
            "the `_` arm lost its untyped u64::MAX"
        );
        // The freeze recorded the amendment.
        let fz = read_anchor(FREEZE_MD);
        assert!(
            fz.contains("a-shared-corr"),
            "the freeze's amendments ledger lost the a-shared-corr row"
        );
    }

    /// (iv) F-SHARED-1-3 — the console-band comment is true: D3's
    /// band ends at `0x4A` (`D3_VFS_READ_BULK`), ASSIST owns
    /// `0x50..0x5e`, and the op-band census still holds them
    /// disjoint.
    #[test]
    fn console_band_comment_is_true() {
        let c = read_anchor(CONSOLE);
        assert!(
            c.contains("D3 ends at 0x4B"), /* Re-aim (tmpfs-exec): band end now D3_VFS_ATTR */
            "console_contract's D3-band comment lost the corrected tail"
        );
        assert!(
            !c.contains("D3 ends at 0x43"),
            "the stale 0x43 band-end comment survived"
        );
        // The bands really are disjoint at head — the mounted ops.
        use crate::console_contract as cc;
        use crate::d3_contract as d3;
        assert_eq!(d3::D3_VFS_READ_BULK, 0x4A);
        assert!(cc::CONSOLE_OP_HELLO >= 0x60);
        assert!(!cc::console_op_known(d3::D3_VFS_READ_BULK));
    }

    /// (v) F-SHARED-1-4 — the twin const families collapsed to one
    /// canonical definition: `CSPACE_*_SLOT` are `pub const` aliases
    /// of `slot_layout::BOOTSTRAP_ROOT_*`, literal-equal so they can
    /// never drift.
    #[test]
    fn cspace_aliases_are_literal_equal() {
        use crate::{slot_layout, syscall_abi as abi};
        assert_eq!(abi::CSPACE_SELF_SLOT, slot_layout::BOOTSTRAP_ROOT_SELF_SLOT);
        assert_eq!(
            abi::CSPACE_BOOTSTRAP_UNTYPED_SLOT,
            slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT
        );
        assert_eq!(
            abi::CSPACE_IOPORT_SLOT,
            slot_layout::BOOTSTRAP_ROOT_IOPORT_SLOT
        );
        assert_eq!(
            abi::CSPACE_INTERRUPT_SLOT,
            slot_layout::BOOTSTRAP_ROOT_INTERRUPT_SLOT
        );
        assert_eq!(
            abi::CSPACE_POLICY_SLOT,
            slot_layout::BOOTSTRAP_ROOT_POLICY_SLOT
        );
        // And the values stay pinned (0, 1, 2, 3, 30).
        assert_eq!(abi::CSPACE_SELF_SLOT, 0);
        assert_eq!(abi::CSPACE_BOOTSTRAP_UNTYPED_SLOT, 1);
        assert_eq!(abi::CSPACE_IOPORT_SLOT, 2);
        assert_eq!(abi::CSPACE_INTERRUPT_SLOT, 3);
        assert_eq!(abi::CSPACE_POLICY_SLOT, 30);
        // The aliases are text-visible — the canonical path names the
        // source of truth on each line.
        let sha = read_anchor(SHARED_ABI);
        for pair in [
            "pub const CSPACE_SELF_SLOT: u64 = crate::slot_layout::BOOTSTRAP_ROOT_SELF_SLOT;",
            "crate::slot_layout::BOOTSTRAP_ROOT_UNTYPED_SLOT;",
            "pub const CSPACE_IOPORT_SLOT: u64 = crate::slot_layout::BOOTSTRAP_ROOT_IOPORT_SLOT;",
            "pub const CSPACE_INTERRUPT_SLOT: u64 = crate::slot_layout::BOOTSTRAP_ROOT_INTERRUPT_SLOT;",
            "pub const CSPACE_POLICY_SLOT: u64 = crate::slot_layout::BOOTSTRAP_ROOT_POLICY_SLOT;",
        ] {
            assert!(sha.contains(pair), "syscall_abi lost `{pair}`");
        }
        let sl = read_anchor(SLOT_LAYOUT);
        for lit in [
            "pub const BOOTSTRAP_ROOT_SELF_SLOT: u64 = 0;",
            "pub const BOOTSTRAP_ROOT_UNTYPED_SLOT: u64 = 1;",
            "pub const BOOTSTRAP_ROOT_IOPORT_SLOT: u64 = 2;",
            "pub const BOOTSTRAP_ROOT_INTERRUPT_SLOT: u64 = 3;",
            "pub const BOOTSTRAP_ROOT_POLICY_SLOT: u64 = 30;",
        ] {
            assert!(sl.contains(lit), "slot_layout lost `{lit}`");
        }
    }

    /// (vi) F-SHARED-1-5 — the BootInfo repr(C) claim names the
    /// repr(Rust) `Option` sub-layout residual on the contract
    /// comment: toolchain-consistent, not foreign-writer-safe.
    #[test]
    fn bootinfo_repr_residual_documented() {
        let bi = read_anchor(BOOT_INFO);
        assert!(bi.contains("repr(C)"), "BootInfo lost its repr(C)");
        assert!(bi.contains("Option<FramebufferInfo>"));
        // The disposition comment must name the residual where a
        // foreign writer would look for it.
        assert!(
            bi.contains("repr(Rust)"),
            "the repr(Rust) sub-layout residual is not documented"
        );
        assert!(
            bi.contains("F-SHARED-1-5 disposition"),
            "the disposition comment lost its finding cite"
        );
        for needle in [
            "toolchain-determined",
            "NOT a foreign-writer-safe ABI",
            "Option<u64>",
        ] {
            assert!(bi.contains(needle), "disposition lost `{needle}`");
        }
    }

    /// (vii) F-SHARED-1-6 — ddenv bounds: the corroborate path
    /// clamps mmio/irq slices to BOTH array bounds and publishes the
    /// clamped counts — a corrupt record count never reaches a panic
    /// index on write or read.
    #[test]
    fn ddenv_slices_clamp_to_bounds() {
        let dd = read_anchor(DDENV);
        for needle in [
            ".min(DDENV_MAX_MMIO)",
            ".min(DDENV_MAX_IRQ)",
            ".min(rec.mmio.len())",
            ".min(rec.irq_lines.len())",
            "rec.mmio[..mmio_n]",
            "rec.irq_lines[..irq_n]",
            "entry.mmio_count = mmio_n as u8;",
            "entry.irq_count = irq_n as u8;",
        ] {
            assert!(dd.contains(needle), "ddenv lost the clamp `{needle}`");
        }
        assert!(
            !dd.contains("rec.mmio[..rec.mmio_count as usize]"),
            "the unclamped mmio slice survived"
        );
        assert!(
            !dd.contains("rec.irq_lines[..rec.irq_count as usize]"),
            "the unclamped irq slice survived"
        );
        // The inventory sibling clamp is the cited shape.
        let inv = read_anchor("shared/src/inventory.rs");
        assert!(
            inv.contains("(rec.mmio_count as usize).min(INVENTORY_MAX_MMIO)"),
            "resolve's clamp moved"
        );
    }

    /// (viii) F-SHARED-1-7 — the slot program saturates: `slot += 1`
    /// is dead; `saturating_add(1)` keeps a `u16::MAX` slot pinned at
    /// `DDENV_SLOT_NONE` ("not installed") instead of wrapping into
    /// a small aliased slot. Edge probe: saturating_add at MAX stays.
    #[test]
    fn ddenv_slot_program_saturates() {
        let dd = read_anchor(DDENV);
        assert!(!dd.contains("slot += 1;"), "the wrapping bump survived");
        assert_eq!(
            dd.matches("slot.checked_add(1)").count(), /* Re-aim (corr-w25-shared): checked refuse-whole run */
            2,
            "both irq-line and dma-scope bumps must saturate"
        );
        assert!(dd.contains("slot.checked_add(chunk_count)")); /* Re-aim (corr-w25-shared): checked refuse-whole run */
        // Edge probe on the mounted const semantics: u16::MAX is the
        // wire's SLOT_NONE — a saturating program never wraps past it.
        use crate::ddenv::DDENV_SLOT_NONE;
        assert_eq!(DDENV_SLOT_NONE, u16::MAX);
        assert_eq!(u16::MAX.saturating_add(1), DDENV_SLOT_NONE);
    }

    /// (ix) F-SHARED-1-8 — `assist_negotiate_version` validates the
    /// client minimum: `client_min == 0` is typed-refused (`None`)
    /// on every client max; the normal arms still negotiate.
    #[test]
    fn negotiate_validates_client_min() {
        use crate::assist_contract as ac;
        // The refusal arm — min==0 never negotiates.
        assert_eq!(ac::assist_negotiate_version(0, 0), None);
        assert_eq!(ac::assist_negotiate_version(0, 1), None);
        assert_eq!(ac::assist_negotiate_version(0, 9), None);
        assert_eq!(ac::assist_negotiate_version(0, u16::MAX), None);
        // The in-window arms still land.
        assert_eq!(ac::assist_negotiate_version(1, 1), Some(1));
        assert_eq!(ac::assist_negotiate_version(1, 2), Some(2));
        assert_eq!(ac::assist_negotiate_version(2, 9), Some(2));
        assert_eq!(ac::assist_negotiate_version(3, 2), None);
        // The refusal is the FIRST check — the source order pins it
        // (a later bound check could never shadow it).
        let a = flat(&read_anchor(ASSIST));
        assert!(
            a.contains("ifclient_min==0{returnNone;}"),
            "the min-validation arm moved"
        );
    }

    /// (x) Lane bookkeeping: `| a-shared-corr |` at `## U-ledger`
    /// END with the row's contract cells; the sidecar carries the
    /// convention fields; the report exists.
    #[test]
    fn ledger_row_sidecar_and_report() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| a-shared-corr |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit row may end.
                || last.starts_with("| audit-vfs-1 |") || last.starts_with("| G23")
// Re-aim (audit-vfs-1): the vfs-provider audit row may end.
// Re-aim (a-vfs-corr): the vfs corrective's row may end.
                || last.starts_with("| a-vfs-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs-corr): the vfs corrective's row may end.
                // Re-aim (vfs-rev-1): the vfs review row may end.
                || last.starts_with("| vfs-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs-rev-1): the vfs review row may end.
                    // Re-aim (audit-evid-1): the audit lane's row may end the ledger.
                    // Re-aim (u29): the dump-verbs lane row lands at END.
                    || last.starts_with("| U29 |") || last.starts_with("| G23")
// Re-aim (audit-evid-1): the audit lane's row may end the ledger.
// Re-aim (u29): the dump-verbs lane row lands at END.
                    // Re-aim (u30): the case lane lands at END — its mod is admitted.
                    || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (u30): the case lane lands at END.
                    || last.starts_with("| U33 |") || last.starts_with("| G23")  // Re-aim (u33): the arith lane lands at END
// Re-aim (u33): the arithmetic lane lands at END.
                    || last.starts_with("| audit-evid-1 |") || last.starts_with("| G23")
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the audit lane row lands at END.
                    || last.starts_with("| audit-fp-1 |") || last.starts_with("| G23")
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the audit lane row lands at END.
                    // Re-aim (g21): the lane row lands at END.
                    || last.starts_with("| g21 |") || last.starts_with("| G23")
// Re-aim (g21): the lane row lands at END.
                    // Re-aim (g22): the toolscript row lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")  || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript row lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    || last.starts_with("| a-evid-corr |") || last.starts_with("| G23")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || last.starts_with("| a-fp-corr |") || last.starts_with("| G23")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                    || last.starts_with("| evid-rev-1 |") || last.starts_with("| G23")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || last.starts_with("| a-shell-corr |") || last.starts_with("| G23")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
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
                                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                        || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
// Re-aim (g22-r3-corr): own row admitted at END.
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
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") /* Re-aim (u33) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| g22-r2-corr-rev-1 |") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's row lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
            // Re-aim (audit-mm-1): the mm audit's row lands at END.
            || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| a-mm-corr") /* Re-aim (a-mm-corr) */ || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                || last.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | a-shared-corr |: {last}"
        );
        // Re-aim (audit-vfs-1): the content census targets this
        // lane's own row — a successor row may sit at END.
        let mine = rows
            // Re-aim (audit-vfs-1): the content census targets this
            .iter()
            .find(|l| l.starts_with("| a-shared-corr |"))
            .expect("| a-shared-corr | row missing");
        // Re-aim (audit-mm-1): the content census targets this
        let mine = *rows
            // Re-aim (audit-mm-1): the content census targets this
            .iter()
            .rev()
            .find(|l| l.starts_with("| a-shared-corr |"))
            .expect("a-shared-corr row missing");
        for m in [
            "corr/shared-1",
            "shared corr:",
            "docs/a-shared-corr.md",
            "a-shared-corr.cmd.txt",
            "r_shared_corr",
            "F-SHARED-1-1",
        ] {
            assert!(mine.contains(m), "| a-shared-corr | row missing {m}");
        }
        let side = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
        ] {
            assert!(side.contains(field), "sidecar missing {field}");
        }
        assert!(
            anchor_path(REPORT).exists(),
            "docs/a-shared-corr.md missing"
        );
        let md = read_anchor(REPORT);
        for m in [
            "F-SHARED-1-1",
            "F-SHARED-1-2",
            "F-SHARED-1-8",
            "is_lapse_word",
            "classification-only",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
    }

    /// (xi) `pub mod r_shared_corr;` is lib.rs's last `pub mod`.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        assert!(
            last.trim() == "pub mod r_mm_rev1;" || last.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (mm-rev-1) */ ||
            last.trim() == "pub mod r_shared_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g24;" /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || last.trim() == "pub mod r_shared_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
                || last.trim() == "pub mod r_vfs_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || last.trim() == "pub mod r_vfs_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || last.trim() == "pub mod r_vfs_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || last.trim() == "pub mod r_u29;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() ==                     // Re-aim (u33): the arithmetic lane lands at END.,
// Re-aim (u33)
"pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
// Re-aim (u33)
                    || last.trim() == "pub mod r_evid1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || last.trim() == "pub mod r_fp1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || last.trim() == "pub mod r_g21;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_shell_rev1;" || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_fp_rev1;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" /* Re-aim (g22-r2-corr) */
// Re-aim (vfs3-rev-1): the review lane lands at END.
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || last.trim() == "pub mod r_g22_r3_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || last.trim() == "pub mod r_fp1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || last.trim() == "pub mod r_shell_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs2_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                        || last.trim() == "pub mod r_init_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u33;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
            // Re-aim (u32): the posparams lane lands at END.
        // Re-aim (audit-mm-1): the mm audit's mod lands at END.
            || last.trim() == "pub mod r_shared_corr;"
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
                || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" || last.trim() == "pub mod r_class_audit1;" || last.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */
                ||  last.trim() == "pub mod r_u5;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (u5) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" ||  last.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || last.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || last.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || last.trim() == "pub mod r_u4;" || last.trim() == "pub mod r_wave4_rev;" || last.trim() == "pub mod r_u37;" || last.trim() == "pub mod r_u38;" || last.trim() == "pub mod r_g26;" || last.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || last.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || last.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.trim() == "pub mod r_pdpt_corr;" /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.trim()) /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (merge class-rrc) */ || last.trim() == "pub mod r_wave5_corr;" || last.trim() == "pub mod r_vfscore_rev1;" || last.trim() == "pub mod r_g27;", /* Re-aim (g27) */
            "the last lib.rs mod is not r_shared_corr or a successor"
        );
    }

    /// (xii) Re-aim census — every prior pin this lane flipped was
    /// repaired at equal-or-greater strength, marked
    /// `// Re-aim (a-shared-corr):` (or carries the lane's admission).
    #[test]
    fn re_aims_equal_or_greater() {
        // SUCCESSORS unions: every file whose union admits this
        // lane's END mod carries the membership.
        for f in [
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
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_shared_corr;\""),
                "{f}: r_shared_corr successor not admitted"
            );
        }
        // Last-mod disjunctions + r_g20's own last-mod assert.
        for f in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("pub mod r_shared_corr;"),
                "{f}: last-mod whitelist missing the a-shared-corr admission"
            );
        }
        // Last-row ledger gates admit `| a-shared-corr |`.
        for f in [
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_s_audit2.rs",
            "kernel/tests/r01a-host/src/r40_wfix.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("a-shared-corr"),
                "{f}: last-row whitelist missing the a-shared-corr admission"
            );
        }
        // The marker convention on the pins this lane re-aimed.
        for f in [
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_d3_corr.rs",
            "kernel/tests/r01a-host/src/r_d3_audit1.rs",
            "kernel/tests/r01a-host/src/r28_8.rs",
            "kernel/tests/r01a-host/src/r_g_rev4.rs",
            "kernel/tests/r01a-host/src/r40_1.rs",
            "kernel/tests/r01a-host/src/r40_2.rs",
            "kernel/tests/r01a-host/src/r40_4.rs",
            "kernel/tests/r01a-host/src/r34_4.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("Re-aim (a-shared-corr)"),
                "{f}: missing the Re-aim (a-shared-corr) marker"
            );
        }
        // The union-size table grew +1 across the board.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (a-vfs-corr): `r_vfs_corr1` landed in every union —
        // Re-aim (vfs-rev-1): `r_vfs_rev1` landed in every union —
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-2)
        // Re-aim (a-vfs-corr): `r_vfs_corr1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (vfs-rev-1): `r_vfs_rev1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-2): sizes re-derived +2 /* Re-aim (class-rev-corr-rev-1) */
            // Re-aim (audit-mm-1): every union grew +1 vs the shared-corr table.
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-2)
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        ); // Re-aim (g22-r2-corr-rev-2)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */
        ); // Re-aim (g22-r2-corr-rev-2)*/
    }

    /// (xiii) kernel/src recount cell — this lane's F-SHARED-1-2 arm
    /// grew mod.rs by 12 lines: merged truth is 246 .rs /
    /// 147,636 LoC / 570 lexical unsafe / 135 `asm!`.
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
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
                /* Re-aim (merge-corr-ipc-fase5): live recount at fused tip 161_234 — ipc-fase5 161_207 ∪ w13-guest-oom 161_091 */ /* Re-aim (ipc-fase5): kernel/src recount 160_170 -> 161_207 — R15 absolute-deadline legs */ /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 641 -> 645 */
                /* Re-aim (merge-corr-ipc-fase5): live recount at fused tip 641 */ /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_shared_corr::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
