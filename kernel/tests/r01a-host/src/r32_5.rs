//! Phase 32.5 (p32/5-krec): the guest-observation milestone record —
//! doc-only plus structural pins (the r30_6/r31_9 pattern).
//! `kernel/logs/r32-k/NOTES.md` is created: the r31-k legs
//! (K-1..K-5 + 31-K1..31-K6 + the A-29-1 traversal + §9.5 pin + the
//! F-22-9 table) carried verbatim with per-leg deltas, the Phase-32
//! guest legs 32-K1..32-K5 recorded run-ready, the
//! `run-qemu-linux-kvm.sh`-shaped K-runner + the pt delta (q35 +
//! intel-iommu + e1000e + pt initramfs) verbatim, and the two K-phase
//! open items named. Read files, assert structure — no behaviour
//! execution.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// The K record exists and names every parked leg — the r31-k
    /// carries plus the Phase-32 ids — and every leg keeps the
    /// K-pending label (a leg without it would read as live evidence).
    #[test]
    fn r32_k_notes_names_every_parked_leg_and_labels_each_pending() {
        let notes = read_anchor("kernel/logs/r32-k/NOTES.md");
        for needle in [
            "this file is evidence",
            "K-pending",
            // the DQ-29-1 bound + KVM runner shape carried verbatim
            "MissingCapability(\"nrips\")",
            "-accel kvm",
            "+nrip-save",
            "run-qemu-linux-kvm.sh",
            "run-r30-6-tcg.sh",
            // the A-29-1 full traversal + F-29-06 gate
            "Cpuid→Io→Msr→Msr→Npf→Halt",
            "guest exit matrix observed",
            "guest exits all-UNKNOWN",
            // the F-22-9 discharge row stays current
            "**yes — landed at 30.6**",
            // the Phase-31 carries' own markers stay pinned
            "console=hvc0",
            "[VMM][hvc0]",
            "0xCF8",
            "0xCFC",
            "MAX_IO_INTERCEPTS=64",
            "VB_VSOCK_HOST_CID",
        ] {
            assert!(notes.contains(needle), "r32-k/NOTES.md missing `{needle}`");
        }

        // Every leg id exists AND its own section carries the pending
        // label.
        for leg in [
            "### K-1", "### K-2", "### K-3", "### K-4", "### K-5", "### 31-K1",
            "### 31-K2", "### 31-K3", "### 31-K4", "### 31-K5", "### 31-K6",
            "### 32-K1", "### 32-K2", "### 32-K3", "### 32-K4", "### 32-K5",
        ] {
            let at = notes
                .find(leg)
                .unwrap_or_else(|| panic!("r32-k/NOTES.md missing leg `{leg}`"));
            let section = notes[at..]
                .split("\n### ")
                .next()
                .unwrap_or_else(|| panic!("leg `{leg}` section truncated"));
            assert!(
                section.contains("K-pending"),
                "leg `{leg}` lost the K-pending label"
            );
        }
    }

    /// The r31-k record stays intact upstream of the carry — verbatim
    /// means the source is still there to diff against.
    #[test]
    fn r31_k_record_stays_intact_for_the_carry_diff() {
        let notes = read_anchor("kernel/logs/r31-k/NOTES.md");
        for needle in ["### K-1", "### K-5", "### 31-K1", "### 31-K6", "K-pending"] {
            assert!(
                notes.contains(needle),
                "r31-k/NOTES.md lost `{needle}` — the carry must diff verbatim"
            );
        }
    }

    /// The 32-K legs carry executable-shaped invocations — real build
    /// lines + a literal launch block, self-labeled not-evidence — and
    /// pin the plan-row content: guest STATUS read, INTx chain,
    /// attach refusal + §6.5 question, UC-leaf read-back, live-guest
    /// teardown/re-claim.
    #[test]
    fn r32_k_legs_carry_executable_shaped_invocations_and_plan_row_content() {
        let notes = read_anchor("kernel/logs/r32-k/NOTES.md");
        for needle in [
            // self-labeled, executable shape
            "executable-shaped",
            "cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release",
            "qemu-system-x86_64",
            "kernel/logs/r32-k/r32-k-kvm.log",
            // 32-K1: bare payload reads e1000 STATUS at guest-chosen GPA
            "Phase-29 bare",
            "STATUS",
            "BarProgram",
            "0x10d3",
            // 32-K2: INTx chain end-to-end
            "VM_INJECT_INTERRUPT",
            "IRQ_ACK",
            "0xFEC0_0000",
            "INTERRUPT_BIND",
            "0x80B",
            // 32-K3: attach under K + §6.5 status question
            "SYS_DMA_ATTACH_DEVICE",
            "VirtioDevice entry not found",
            "DownstreamPortNoP2pTranslation",
            "DQ-32-5",
            // 32-K4: UC-leaf read-back — PWT|PCD on the NPT leaf
            "PWT|PCD",
            "perms=0x800000000000001f",
            // 32-K5: teardown/re-claim under a live guest
            "pt gen2 caps live",
            "RevokeIndeterminate",
        ] {
            assert!(notes.contains(needle), "r32-k/NOTES.md missing `{needle}`");
        }
    }

    /// The K-runner delta is recorded verbatim: stock
    /// `run-qemu-linux-kvm.sh` defaults `pc` (no DMAR) — the r32-k
    /// invocation adds `-machine q35` + `intel-iommu,intremap=…` +
    /// the e1000e at addr 2.0 + the pt initramfs/init-feature pieces.
    #[test]
    fn r32_k_runner_delta_is_verbatim() {
        let notes = read_anchor("kernel/logs/r32-k/NOTES.md");
        for needle in [
            "-machine q35",
            "intel-iommu,intremap",
            "dma-translation",
            "-netdev user,id=n0 -device e1000e,netdev=n0,addr=2.0",
            "e1000_claim_stub.elf",
            "--features pt",
            "r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm",
            "(IR-absent)",
            "(IR-on)",
        ] {
            assert!(
                notes.contains(needle),
                "r32-k/NOTES.md missing runner-delta `{needle}`"
            );
        }
    }

    /// The ledger row landed at the plan-table END (P32-R10) and names
    /// the record + the K-pending class.
    #[test]
    fn plan_ledger_row_32_5_landed() {
        let plan = read_anchor("PLAN-PHASE32.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE32.md missing the ledger section");
        for needle in ["| 32.5 |", "r32-k/NOTES.md", "32-K1"] {
            assert!(
                ledger.contains(needle),
                "PLAN-PHASE32.md ledger missing `{needle}`"
            );
        }
    }

    /// The two K-phase open items are named: the IOAPIC access-shape
    /// question (flat register file vs literal select/window —
    /// unexpressible without write-value delivery) and the R-LDD-5
    /// order clarification (P32-R5's DMA_UNMAP→GMEM_UNMAP binding order
    /// governs; AD-3's prose is descriptive).
    #[test]
    fn r32_k_names_the_recorded_open_items() {
        let notes = read_anchor("kernel/logs/r32-k/NOTES.md");
        for needle in [
            "IOAPIC access-shape",
            "select+window",
            "instruction",
            "authored-route",
            "R-LDD-5",
            "DMA_UNMAP",
            "GMEM_UNMAP",
        ] {
            assert!(
                notes.contains(needle),
                "r32-k/NOTES.md missing open-item `{needle}`"
            );
        }
    }
}
