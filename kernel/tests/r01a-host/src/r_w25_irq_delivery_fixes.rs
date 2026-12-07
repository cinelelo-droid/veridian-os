//! FIX leg -- lane `w25-irq-delivery-fixes` closing the
//! two open defects of `feat/ext-interrupt-correctness`
//! (merged `c57912473`; this lane branched off
//! `origin/wave1/integration` tip `353e7add7`). The
//! `defect_f_irq_6`/`defect_f_irq_7` pins in
//! `kernel/tests/r01a-host/src/r_ext_interrupt_correctness.rs`
//! carried shortest red witnesses at the base; this lane
//! makes the fixes and re-anchors those pins to the healed
//! closures (`Re-aim (corr-w25-irq-delivery-fixes)` tags).
//!
//! Findings + closures:
//!  F-IRQ-6 -- no EOI -> IOAPIC deassert bridge. The
//!      guest's `wrmsr(LAPIC_EOI)` retired the in-service
//!      vector inside the kernel's Local-APIC model but
//!      reported a plain `VmExit::Unknown`, so the VMM's
//!      IOAPIC model never cleared remote-IRR and a
//!      still-asserted level line could never retrigger.
//!      Base witness: 3 states; 3 transitions; 1 violation
//!      ("I2 still-asserted level did not retrigger at
//!      EOI"). CLOSED: `Local::eoi()` returns the retired
//!      vector, `observe()` reports it through the new
//!      `VmExit::Eoi { raw, vector }` (encoded onto the
//!      existing UNKNOWN exit's p1 -- wire-identical
//!      kind+p0, frozen-surface safe), and the leg feeds
//!      it to `IoApic::eoi`, whose in-model line state
//!      (`asserted` bitmask) retriggers or retires per
//!      pin. Healed closure: 4 states; 3 transitions; 0
//!      violations.
//!  F-IRQ-7 -- `vm_inject_interrupt` broadcast: the door
//!      latched one shared `pending_vector` every vCPU's
//!      consume could take, so a physical-destination
//!      inject the IOAPIC aimed at one vCPU leaked through
//!      sibling doors. Base witness: 1527 states; 1552
//!      transitions; 26 violations ("I4 IOAPIC physical
//!      destination leaks through broadcast VM door").
//!      The frozen ABI gives the door no destination arg,
//!      so the designation rides `vcpu_kick` (the only
//!      vCPU-addressed door): it stores the kicker's
//!      `table_slot` into `irq_injection.inject_dest`,
//!      `inject_interrupt` consumes it into
//!      `pending_dest`, the door skips staged commits not
//!      aimed at the runner, and every consume arm leaves
//!      the latch (and re-latches the designation on a
//!      tail-full restore) unless the running vCPU is the
//!      named destination. Undesignated commits keep
//!      broadcast semantics verbatim. Healed closure:
//!      1563 states; 1562 transitions; 0 violations over
//!      26 fired edges.
//!
//! kernel/src grant: ONLY the two defect sites --
//! vm.rs (`inject_dest`/`pending_dest` fields + encode
//! arm + consume + kick clear + epoch reset), vmxrun.rs
//! (consume gate + tail-full restore), cap/space.rs (the
//! `let dest` read + staged-commit skip + `vcpu_kick`
//! designation store), guest_apic.rs (`eoi() -> Option<u8>`),
//! vm/guest_apic_runtime.rs (the EOI-complete exit +
//! `sleeping` dest-gate). vmm_smoke carries the test-domain
//! models (`eoi_bus`, `asserted`, `IoApic::eoi`,
//! designate-kick calls); the extractor/preludes gain the
//! matching facades. Zero frozen-surface changes --
//! abi-freeze hashes pass at this head.
//!
//! Lane doc `docs/tracku/W25_IRQ_DELIVERY_FIXES.md`;
//! sidecar `kernel/logs/solo-integration/w25-irq-delivery-fixes.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_irq_delivery_fixes.rs";
    /// The lane's own content head -- pins diff the
    /// literal lane window `353e7add7..LANE_HEAD`, never a
    /// moving HEAD or a merge-base.
    const LANE_HEAD: &str = "4d45dd1ae";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const GAPIC_RS: &str = "kernel/src/guest_apic.rs";
    const GART_RS: &str = "kernel/src/vm/guest_apic_runtime.rs";
    const EXT_PIN: &str = "kernel/tests/r01a-host/src/r_ext_interrupt_correctness.rs";
    const DEEP_PIN: &str = "kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs";
    const PRODUCER: &str = "kernel/tests/r01a-host/src/interrupt_products.rs";
    const PROJECTION: &str = "docs/verification/interrupt_projection.py";
    const EXT_DOC: &str = "docs/tracku/EXT_INTERRUPT_CORRECTNESS.md";
    const LANE_DOC: &str = "docs/tracku/W25_IRQ_DELIVERY_FIXES.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-irq-delivery-fixes.cmd.txt";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const SMP_ENTRY_RS: &str = "vmm_smoke/src/linux_leg/smp_entry.rs";
    const BOOT_MOD_RS: &str = "vmm_smoke/src/boot/mod.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const IOAPIC_RS: &str = "vmm_smoke/src/boot/ioapic_guest.rs";
    const EOI_BUS_RS: &str = "vmm_smoke/src/boot/eoi_bus.rs";
    const WITNESSES_RS: &str = "kernel/tests/r01a-host/src/interrupt_witnesses.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MARK: &str = "w25-irq-delivery-fixes";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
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
        assert!(out.status.success(), "git {:?} failed", args);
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

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The production-executed projection output, re-executed
    /// on this tree (the ext pin's own invocation shape; a
    /// distinct `--out` dir keeps the derivations independent).
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = repo_root().join("target/w25-irq-delivery-fixes-host");
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(repo_root().join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(repo_root())
                .arg("--harness")
                .arg(repo_root())
                .arg("--out")
                .arg(&dir)
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .unwrap();
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(
                output.status.success(),
                "production projection failed: {stdout}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
            stdout
        })
    }

    // === F-IRQ-6 (kernel): the EOI-complete exit carries the
    //        retired vector from the Local-APIC model to the VMM.

    /// Re-derived from `kernel/src/guest_apic.rs` +
    /// `kernel/src/vm/guest_apic_runtime.rs` +
    /// `kernel/src/vm.rs`: `Local::eoi()` returns `Option<u8>`,
    /// the 0xb0 arm records `eoi_vector`/`eoi_seen`, a completed
    /// EOI returns `VmExit::Eoi { raw, vector }` (a plain arm
    /// still returns `VmExit::Unknown`), and the wire encode
    /// folds `Eoi` onto the existing UNKNOWN kind -- p0 is the
    /// raw exit reason verbatim, p1 now carries the vector the
    /// encode always zeroed.
    #[test]
    fn irq6_eoi_exit_bridge_wired() {
        let gapic = read_anchor(GAPIC_RS);
        assert!(
            gapic.contains("pub fn eoi(&mut self) -> Option<u8>"),
            "Local::eoi does not return the retired vector"
        );
        let gart = read_anchor(GART_RS);
        assert!(
            gart.contains("eoi_vector = bus.local[target].eoi();"),
            "0xb0 arm does not capture the retired vector"
        );
        assert!(
            gart.contains("eoi_seen = true;"),
            "0xb0 arm does not mark the EOI-complete"
        );
        assert!(
            gart.contains("Ok(VmExit::Eoi {"),
            "EOI-complete does not report VmExit::Eoi"
        );
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("Eoi { raw: u64, vector: u8 },"),
            "VmExit::Eoi variant missing"
        );
        assert!(
            vm.contains(
                "VmExit::Eoi { raw, vector } => (a::VCPU_RUN_EXIT_UNKNOWN, raw, vector as u64),"
            ),
            "Eoi does not encode onto the UNKNOWN wire"
        );
    }

    // === F-IRQ-6 (model + leg): the IOAPIC learns EOI through
    //        the dedicated bus and the in-model line state.

    /// Re-derived from vmm_smoke: `boot::eoi_bus` records the
    /// in-service stack and hands EOIs to the VMM-side IOAPIC;
    /// the `LAPIC_EOI` x2APIC arm retires + issues through it;
    /// every LAPIC take path enters service first; `IoApic`
    /// tracks `asserted` physical line state, `eoi(vector)`
    /// clears remote-IRR and retriggers still-asserted levels,
    /// and the leg drains both the wire-level `Eoi` exit and
    /// the MMIO-poll retire path.
    #[test]
    fn irq6_model_bridge_wired() {
        let boot_mod = read_anchor(BOOT_MOD_RS);
        assert!(boot_mod.contains("pub mod eoi_bus;"), "eoi_bus not mounted");
        let bus = read_anchor(EOI_BUS_RS);
        for needle in [
            "pub fn enter_service(vector: u8)",
            "pub fn retire() -> Option<u8>",
            "pub fn issue(vector: u8)",
            "pub fn take_eoi() -> Option<u8>",
            "pub fn reset()",
        ] {
            assert!(bus.contains(needle), "eoi_bus missing {needle}");
        }
        let consumer = read_anchor(CONSUMER_RS);
        assert!(
            consumer.contains("pub const LAPIC_EOI: u32 = 0x80b;"),
            "x2APIC EOI register const missing"
        );
        assert!(
            consumer.contains("super::eoi_bus::retire()")
                && consumer.contains("super::eoi_bus::issue(vector)"),
            "LAPIC_EOI arm does not drain the bus"
        );
        assert!(
            consumer.contains("super::eoi_bus::enter_service"),
            "LAPic take paths do not enter service"
        );
        let ioapic = read_anchor(IOAPIC_RS);
        for needle in [
            "asserted: u32",
            "self.asserted |= 1 << pin",
            "pub fn eoi(&mut self, vector: u8)",
            "pub fn apply_eoi(&mut self)",
            "pub fn deassert_line(&mut self, pin: u8)",
            "pub fn dest_of(&self, pin: u8) -> u8",
            "super::eoi_bus::enter_service(vector)",
            "super::eoi_bus::take_eoi()",
        ] {
            assert!(ioapic.contains(needle), "ioapic missing {needle}");
        }
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("ioapic.eoi(p1 as u8)"),
            "leg does not decode the Eoi exit"
        );
        assert!(
            leg.contains("crate::boot::eoi_bus::retire()"),
            "leg MMIO poll does not drain retire"
        );
        assert!(
            flat(&leg).contains("ioapic.eoi(vector);"),
            "leg does not bridge the retired vector"
        );
    }

    // === F-IRQ-7 (kernel): the destination designation rides
    //        the vcpu_kick door into the pending latch.

    /// Re-derived from `kernel/src/vm.rs` +
    /// `kernel/src/cap/space.rs` + `kernel/src/arch/x86_64/vmxrun.rs`:
    /// `IrqInjectionState` carries `inject_dest: AtomicU8` +
    /// `pending_dest: Option<usize>` beside `pending_vector`;
    /// `inject_interrupt` consumes the hint into the latch;
    /// the door reads the hint BEFORE injecting and skips
    /// staged commits not aimed at the runner; every consume
    /// arm leaves a sibling-designated latch alone (the VMX
    /// tail-full relatch restores the designation); and the
    /// `vcpu_kick` door epilogue stores the runner's
    /// `table_slot` as the designation.
    #[test]
    fn irq7_designation_channel_wired() {
        let vm = read_anchor(VM_RS);
        for needle in [
            "pub inject_dest: AtomicU8,",
            "pub pending_dest: Option<usize>,",
            "pub const INJECT_DEST_NONE: u8 = u8::MAX;",
            "pub fn inject_dest(&self) -> Option<usize>",
            "pub fn take_inject_dest(&mut self) -> Option<usize>",
            "self.irq_injection.pending_dest = self.take_inject_dest();",
        ] {
            assert!(vm.contains(needle), "vm.rs missing {needle}");
        }
        // Every kick-consume clears the hint: a stale
        // designation must not survive its door.
        assert!(
            vm.contains("crate::vm::INJECT_DEST_NONE"),
            "kick-consume does not clear inject_dest"
        );
        // The door: `let dest` is read BEFORE `inject_interrupt`
        // consumes it -- the ordering is load-bearing.
        let space = read_anchor(SPACE_RS);
        let door = space
            .find("fn vm_inject_interrupt")
            .map(|i| &space[i..])
            .and_then(|s| s.find("\n    pub(crate) fn ").map(|e| &s[..e]))
            .expect("vm_inject_interrupt door body");
        let read = door.find("let dest =").expect("dest hint read missing");
        let inject = door
            .find(".inject_interrupt(")
            .expect("inject_interrupt call missing");
        assert!(
            read < inject,
            "dest hint read must precede the consuming inject"
        );
        assert!(
            door.contains("matches!(dest, Some(d) if d != vcpu.table_slot)"),
            "staged commit skip missing"
        );
        // The kick door stores the designation.
        let kick = space
            .find("pub(crate) fn vcpu_kick")
            .map(|i| &space[i..])
            .and_then(|s| s.find("\n    pub(crate) fn ").map(|e| &s[..e]))
            .expect("vcpu_kick door body");
        assert!(
            kick.contains("irq_injection")
                && kick.contains("inject_dest")
                && kick.contains("store(table_slot as u8, Ordering::Release)"),
            "vcpu_kick does not store the designation"
        );
        // The run-arm consume gates on the destination (VMX +
        // ModelOnly + SVM arms all leave a sibling's latch).
        let vmxrun = read_anchor(VMXRUN_RS);
        assert!(
            flat(&vmxrun).contains("Some(d)ifd!=(*vcpu).table_slot"),
            "VMX consume does not gate on pending_dest"
        );
        assert!(
            vmxrun.contains("pending_dest_restore"),
            "VMX relatch does not restore the designation"
        );
        assert!(
            flat(&vm).contains("pending_dest,"),
            "ModelOnly consume does not read pending_dest"
        );
    }

    // === F-IRQ-7 (model + leg): the door user designates each
    //        destination before it injects.

    /// Re-derived from vmm_smoke: the IOAPIC drain designates
    /// the RTE's physical destination (`ioapic_dest_cptr`
    /// folds `decode_rte(pin).dest` through the BSP fallback),
    /// the LAPIC self-commits designate the local vCPU, and
    /// `SmpBootstrap::target()` exposes the vCPU cptr the
    /// designate-kick needs.
    #[test]
    fn irq7_leg_designates_destinations() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("fn ioapic_dest_cptr("),
            "dest->cptr fold missing"
        );
        assert!(
            flat(&leg).contains("vcpu_kick(ioapic_dest_cptr(ioapic.dest_of(pin)"),
            "IOAPIC drain does not designate its destination"
        );
        assert!(
            leg.contains("let _ = vcpu_kick(vcpu_cptr);"),
            "LAPIC commit does not designate the local vCPU"
        );
        let smp = read_anchor(SMP_ENTRY_RS);
        assert!(
            smp.contains("pub fn target(&self) -> u64"),
            "SmpBootstrap::target accessor missing"
        );
    }

    // === The products re-executed on this tree: both healed
    //        closures land with zero violations; every other
    //        suite's recorded count stands verbatim.

    /// The projection re-executes the byte-extracted
    /// production bodies against the updated models: F-IRQ-6
    /// closes at (4, 3, 0) -- the still-asserted level
    /// retriggers at EOI -- and F-IRQ-7 closes at
    /// (1563, 1562, 0) over 26 fired edges.
    #[test]
    fn irq_products_healed() {
        for needle in [
            "F-IRQ-6 missing level EOI bridge: 4 states; 3 transitions; 0 violations",
            "F-IRQ-7 legacy VM door destination: 1563 states; 1562 transitions; 0 violations",
        ] {
            assert!(products().contains(needle), "{needle} missing");
        }
    }

    /// The unchanged suites keep their recorded closures --
    /// the designation fields extend state only where the
    /// scenarios exercise the door.
    #[test]
    fn irq_products_unchanged_suites_stand() {
        for needle in [
            "IRQ IO edge composition: 37450 states; 37449 transitions; 0 violations",
            "IRQ timer composition: 55981 states; 55980 transitions; 0 violations",
            "F-IRQ-5 complete divide decode: 33 states; 32 transitions; 0 violations",
        ] {
            assert!(products().contains(needle), "{needle} missing");
        }
    }

    // === The defect pins re-anchored to the healed closures --
    //        both `#[ignore]`s are gone and the counts assert
    //        the zero-violation witnesses.

    /// Re-derived from `r_ext_interrupt_correctness.rs`: i2
    /// asserts (4, 3, 0) and i4 asserts (1563, 1562, 0), both
    /// under `Re-aim (corr-w25-irq-delivery-fixes)` tags, and
    /// neither `defect_f_irq_*` pin is `#[ignore]`d any more.
    #[test]
    fn irq_defect_pins_reanchored() {
        let ext = read_anchor(EXT_PIN);
        assert!(
            ext.contains("Re-aim (corr-w25-irq-delivery-fixes): F-IRQ-6 fixed"),
            "i2 re-aim tag missing"
        );
        assert!(
            ext.contains("Re-aim (corr-w25-irq-delivery-fixes): F-IRQ-7 fixed"),
            "i4 re-aim tag missing"
        );
        assert!(
            !ext.contains("EXPECTED-RED F-IRQ-6") && !ext.contains("EXPECTED-RED F-IRQ-7"),
            "a defect pin is still marked expected-red"
        );
        assert!(
            ext.contains("fn defect_f_irq_6_eoi_must_retrigger_asserted_level")
                && ext.contains("fn defect_f_irq_7_ioapic_must_not_inject_on_sibling"),
            "a defect pin was renamed"
        );
        // The proving lane's doc stands verbatim -- closures
        // record in this lane's own doc.
        assert!(
            diff_names("353e7add7", &[EXT_DOC]).is_empty()
                && diff_names("353e7add7", &[WITNESSES_RS]).is_empty(),
            "frozen evidence surface edited"
        );
    }

    // === Scope: the kernel/src delta is exactly the two
    //        defect sites (five files); every other authored
    //        byte sits on declared record/model surfaces;
    //        frozen surfaces are untouched.

    /// Literal-window scope guard over `353e7add7..LANE_HEAD`.
    #[test]
    fn irq_scope_defect_sites_only() {
        let base = "353e7add7";
        // kernel/src grant: ONLY the two defect sites.
        let mut ksrc = diff_names(&base, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![
                VMXRUN_RS.to_string(),
                SPACE_RS.to_string(),
                GAPIC_RS.to_string(),
                VM_RS.to_string(),
                GART_RS.to_string(),
            ],
            "kernel/src delta beyond the two defect sites: {ksrc:?}"
        );
        // Zero production bytes outside kernel/src + the
        // test-domain vmm_smoke models.
        for dir in ["shared", "libveridian", "init", "pm", "tools"] {
            let names = diff_names(&base, &[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        // The TRACKER delta adds only this lane's END row.
        for l in diff_text(&base, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| w25-irq-delivery-fixes |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // The lib.rs delta inside the window is exactly the
        // x3 admits (MODS + ROWS + the END decl's lane
        // comment block + decl line).
        for l in diff_text(&base, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    // Comment lines of the END-decl lane block admit
                    // with the decl they describe.
                    assert!(
                        b.trim_start().starts_with("//")
                            || b.contains("r_w25_irq_delivery_fixes")
                            || b.contains("w25-irq-delivery-fixes"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            VM_RS,
            VMXRUN_RS,
            SPACE_RS,
            GAPIC_RS,
            GART_RS,
            LEG_RS,
            SMP_ENTRY_RS,
            BOOT_MOD_RS,
            CONSUMER_RS,
            IOAPIC_RS,
            EOI_BUS_RS,
            PROJECTION,
            EXT_PIN,
            DEEP_PIN,
            PRODUCER,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, lane doc + sidecar exist, authored
    //        surfaces US-ASCII.

    #[test]
    fn irq_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-irq-delivery-fixes |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-irq-delivery-fixes");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_w25_irq_delivery_fixes;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_w25_irq_delivery_fixes;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_w25_irq_delivery_fixes\""), "MODS admit");
        assert!(lib.contains("\"| w25-irq-delivery-fixes |\""), "ROWS admit");
        // Sorted MODS seat: r_w25_ipv6 <
        // r_w25_irq_delivery_fixes < r_w25_itimer.
        let mine = line_idx(&lib, "\"r_w25_irq_delivery_fixes\"");
        let prev = line_idx(&lib, "\"r_w25_ipv6\"");
        let next = line_idx(&lib, "\"r_w25_itimer\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: | corr-w25-ipv6 | <
        // | w25-irq-delivery-fixes | < | w25-itimer |.
        let my_row = line_idx(&lib, "\"| w25-irq-delivery-fixes |\"");
        let prev_row = line_idx(&lib, "\"| corr-w25-ipv6 |\"");
        let next_row = line_idx(&lib, "\"| w25-itimer |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in ["F-IRQ-6", "F-IRQ-7", "1563", MARK] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level there).
        for path in [
            SELF_RS, LANE_DOC, SIDECAR, EXT_PIN, DEEP_PIN, PRODUCER, PROJECTION, EOI_BUS_RS,
        ] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_w25_irq_delivery_fixes") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
