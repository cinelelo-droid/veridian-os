//! Lane `rev-w16-nohz-broadcast`: the hostile independent review of
//! `w16-nohz-broadcast` (PR #214 -> `wave1/integration`; impl
//! `d4f26eda0`, merged at `7a6d7aa29` -- the wave tip this
//! branch bases on). Verdict: **REVISE** - 0 critical /
//! 1 major / 1 minor / 4 notes. Review doc
//! `docs/reviews/REVIEW_W16_NOHZ_BROADCAST.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! bound tail verbatim (`w15 wake vec=0x20 src=4 entry=1
//! polls=1` -> `reason=0x80000021` at `0xffffffff822b56cf` ->
//! `intst=0x1` image -> `w4 exit 15 p0=0x80000021` -> re-hlt
//! `reason=0xc` at `...56ce` -> `w15 park bound` -> `w15 done:
//! halt_entries=2 wake_deliveries=1 resumed_exits=1`), the
//! deliverability pre-check + deferred re-latch + per-entry
//! CPU_BASED bit-2 arm gated on `caps.int_window` (all
//! vmxrun/vmx verbatim, latch restored before any fallible
//! vmwrite), the post-fix tail verbatim (window exit
//! `reason=0x7` at `0xffffffff822b7249` -> `w16 irq-window exit
//! @exits=34057` -> three EPT exits at handler text -> re-hlt
//! -> `w16 done: window_exits=2`; zero `0x80000021`), the
//! producer-absence park (5 alternating `w8 msr w0x6e0` arms /
//! `w10 inject vec=0xec` deliveries, `lvtt=0x400ec pending=0`,
//! `pit2 ch0_armed=0`, `hpet_fired=0`, `rtc_fires=0`,
//! `ioapic_delivered=1`), both logs sha256-paired, the
//! exactly-one net-new red (`r41_1::interrupt_window_is_svm_
//! shaped`, sorted FAILED diff base `3aa31a2de` vs head
//! `7a6d7aa29`: 450 -> 451), and zero production bytes on this
//! lane's own delta.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr
//! lane lands the named fix (zero downstream edits):
//!
//! - `defect_m_w16nb_rev1_commit_clobbers_deferred` - both
//!   inject latches are unconditionally overwritten at the
//!   door (`pending_vector = Some(vector)` and
//!   `staged_inject = Some(vector)` with no occupancy test), so
//!   a `vm_inject_interrupt` commit while a deferred vector is
//!   latched silently destroys it -- the leg already debited
//!   its source. Correct state: a committed inject cannot
//!   silently destroy a latched/deferred one (visible refusal,
//!   queue, or a clobber-proof defer slot).
//! - `defect_m_w16nb_rev2_window_arm_ext_int_only` - the arm is
//!   keyed to ext-int readiness but applies to every deferred
//!   type; a deferred NMI under blocked-by-NMI loops
//!   zero-progress entries until the leg's park bound. Correct
//!   state: the arm carries the deferred event's type (or only
//!   ext-int defers arm the window).
//! - `defect_n_w16nb_rev3_vmread_defaults_fail_closed` - the two
//!   new `vmread_field(0x4824)`/`(0x4002)` reads `unwrap_or(0)`
//!   fail open: a failed intst read injects into a possibly
//!   blocked guest (the fixed defect's own shape); a failed
//!   proc read builds a controls write on a phantom zero.
//!   Correct state: propagate or fail closed.
//! - `defect_n_w16nb_rev4_sdm_cite_checks_section` - the docs
//!   and code comment pin the entry refusal to SDM 26.6.1, the
//!   interruptibility-semantics section; the check lives in
//!   26.3.1.5. Correct state: the checks section is cited.
//! - `defect_n_w16nb_rev5_mask_typed_or_scoped` -
//!   `intst & 0b0111 == 0` rejects every event type; the SDM
//!   exempts exceptions and needs bit 0 for neither NMI. Safe
//!   superset, but the comment's "reject every injected event"
//!   over-covers. Correct state: typed mask or stated superset.
//! - `defect_n_w16nb_rev6_boundary_instruction_wording` - the
//!   ADR's "it retires the boundary instruction the shadow
//!   covered" fuses the shadowed `hlt` (exited unretired -- why
//!   bit 0 persisted) with the boundary instruction the exit
//!   reports (unexecuted). Correct state: the sentence names
//!   them separately.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const BOUND_LOG: &str = "kernel/logs/w16-nohz-broadcast/carrier-bound-quiet-halt.log";
    const POSTFIX_LOG: &str = "kernel/logs/w16-nohz-broadcast/carrier-release.host-smp1-m768.log";
    const BOUND_CMD: &str = "kernel/logs/w16-nohz-broadcast/carrier-bound-quiet-halt.cmd.txt";
    const POSTFIX_CMD: &str =
        "kernel/logs/w16-nohz-broadcast/carrier-release.host-smp1-m768.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R41: &str = "kernel/tests/r01a-host/src/r41_1.rs";
    const LANE_DOC: &str = "docs/tracku/W16_NOHZ_BROADCAST.md";
    const ADR: &str = "docs/adr/W16_NOHZ_BROADCAST.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W16_NOHZ_BROADCAST.md";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w16_nohz_broadcast.rs";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w16-nohz-broadcast.cmd.txt";

    /// Slice `src` between two markers (start inclusive, end
    /// exclusive); used to read a function body or a code block
    /// region without quoting whole files.
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or(rest.len());
        &rest[..e]
    }

    // === A. bound + post-fix evidence re-derivations ===

    /// The bound tail verbatim, in the log's own order: the
    /// committed wake, the `0x80000021` entry-fail at the
    /// `...56cf` rip, the `intst=0x1` image, the flap through
    /// `w4 exit 15`, the re-hlt on `...56ce`, the park bound,
    /// and the w15 census pair.
    #[test]
    fn bound_tail_verbatim() {
        let log = read_anchor(BOUND_LOG);
        for needle in [
            "[vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1",
            "[HYP] VM-exit reason=0x80000021 qual=0x0 rip=0xffffffff822b56cf -> stop",
            "entry-fail image: efer=0xd01 entry=0x13fb intst=0x1 act=0x0",
            "[vmm_smoke] w4 exit 15 p0=0x80000021",
            "[HYP] VM-exit reason=0xc qual=0x0 rip=0xffffffff822b56ce -> stop",
            "[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1",
            "[vmm_smoke] w4 run done: exits=34060",
            "[vmm_smoke] w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1 park_polls=2049",
            "[vmm_smoke] w15 done: kernel_hi=1 user_exits=0 init_exits=0",
        ] {
            assert!(log.contains(needle), "bound log missing {needle}");
        }
        // Order: wake commit -> entry-fail -> image -> flap ->
        // re-hlt -> bound -> census.
        let wake = log.rfind("w15 wake vec=0x20").unwrap();
        let fail = log.rfind("reason=0x80000021").unwrap();
        let image = log.rfind("intst=0x1").unwrap();
        let flap = log.rfind("p0=0x80000021").unwrap();
        let rehlt = log
            .rfind("reason=0xc qual=0x0 rip=0xffffffff822b56ce")
            .unwrap();
        let bound = log.rfind("w15 park bound").unwrap();
        assert!(
            wake < fail && fail < image && image < flap && flap < rehlt && rehlt < bound,
            "bound tail order drifted"
        );
    }

    /// The post-fix tail verbatim: the same wake commit, the
    /// reason-0x7 window exit with `w16 irq-window exit`
    /// census line, three EPT exits at handler text, the
    /// re-hlt, the re-named park bound, and `window_exits=2` --
    /// and zero entry-fail markers anywhere in the log.
    #[test]
    fn postfix_tail_verbatim() {
        let log = read_anchor(POSTFIX_LOG);
        for needle in [
            "[vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1",
            "[HYP] VM-exit reason=0x7 qual=0x0 rip=0xffffffff822b7249 -> stop",
            "[vmm_smoke] w16 irq-window exit @exits=34057",
            "[HYP] VM-exit reason=0x30 qual=0x182 rip=0xffffffff812d885b -> stop",
            "[HYP] VM-exit reason=0x30 qual=0x182 rip=0xffffffff812d885e -> stop",
            "[HYP] VM-exit reason=0x30 qual=0x181 rip=0xffffffff812d888d -> stop",
            "[HYP] VM-exit reason=0xc qual=0x0 rip=0xffffffff822b56ce -> stop",
            "[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1",
            "[vmm_smoke] w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1 park_polls=2049",
            "[vmm_smoke] w16 done: window_exits=2",
        ] {
            assert!(log.contains(needle), "post-fix log missing {needle}");
        }
        assert!(
            !log.contains("0x80000021"),
            "post-fix log still carries an entry-fail"
        );
        // Both window exits are verbatim: @12951 during the
        // early vec=0x40 probe defers and @34057 at the park.
        for needle in [
            "[vmm_smoke] w16 irq-window exit @exits=12951",
            "[vmm_smoke] w16 irq-window exit @exits=34057",
        ] {
            assert!(log.contains(needle), "window exit missing {needle}");
        }
        // The deferred-wake marker budget is bounded at 8 --
        // all committed are vec=0x40 window=true probes.
        let defers = log.matches("w16 inject defer").count();
        assert_eq!(defers, 8, "defer marker census drifted");
        for line in log.lines().filter(|l| l.contains("w16 inject defer")) {
            assert!(
                line.contains("vec=0x40") && line.contains("window=true"),
                "defer marker shape: {line}"
            );
        }
        // Order: wake commit -> window exit -> EPT handler text
        // -> re-hlt -> park bound -> w16 census.
        let wake = log.rfind("w15 wake vec=0x20").unwrap();
        let win = log.rfind("reason=0x7 qual").unwrap();
        let ept = log.rfind("rip=0xffffffff812d885b").unwrap();
        let rehlt = log
            .rfind("reason=0xc qual=0x0 rip=0xffffffff822b56ce")
            .unwrap();
        let done = log.rfind("w16 done: window_exits=2").unwrap();
        assert!(
            wake < win && win < ept && ept < rehlt && rehlt < done,
            "post-fix tail order drifted"
        );
    }

    /// The producer-absence park re-derived: five TSCD arms
    /// (`w8 msr w0x6e0`) alternate 1:1 with five deliveries
    /// (`w10 inject vec=0xec ... ok=1`), the LAPIC latch reads
    /// `pending=0` in TSC-deadline mode (`lvtt=0x400ec`), and
    /// every other producer census is zero -- the bound is an
    /// honest "no pending deadline", not an unsourced claim.
    #[test]
    fn producer_absence_pairs() {
        let log = read_anchor(POSTFIX_LOG);
        let arms: Vec<usize> = log.match_indices("w8 msr w0x6e0").map(|(i, _)| i).collect();
        let delivers: Vec<usize> = log
            .match_indices("w10 inject vec=0xec")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(arms.len(), 5, "TSCD arm census drifted");
        assert_eq!(delivers.len(), 5, "TSCD delivery census drifted");
        for i in 0..5 {
            assert!(arms[i] < delivers[i], "arm {i} not before its delivery");
            if i + 1 < 5 {
                assert!(delivers[i] < arms[i + 1], "delivery {i} after next arm");
            }
        }
        for line in log.lines() {
            if line.contains("w10 inject vec=0xec") {
                assert!(line.contains("ok=1"), "TSCD delivery not ok: {line}");
            }
        }
        for needle in [
            "w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0",
            "w10 pit2 ch0_armed=0 ch0_count=0 irq0=0",
            "w11 done: mmio_logs=48 hpet_fired=0 ioapic_delivered=1",
            "rtc_fires=0",
            "pit_edges=0",
        ] {
            assert!(log.contains(needle), "producer census missing {needle}");
        }
    }

    /// Both canonical logs are committed, gitignore-negated,
    /// and sha256-paired to their run records; both records'
    /// marker censuses are clean.
    #[test]
    fn canonical_logs_integrity() {
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w16-nohz-broadcast/**/*.log"),
            "gitignore negation missing"
        );
        for (log_path, cmd_path) in [(BOUND_LOG, BOUND_CMD), (POSTFIX_LOG, POSTFIX_CMD)] {
            let log = read_anchor(log_path);
            assert_eq!(log.lines().count(), 182_432, "{log_path} line count");
            let cmd = read_anchor(cmd_path);
            let sha = cmd
                .lines()
                .find_map(|l| l.trim().strip_prefix("iter1_log_sha256="))
                .unwrap_or_else(|| panic!("{cmd_path} sha256 line"));
            let out = Command::new("sha256sum")
                .arg(anchor_path(log_path))
                .output()
                .expect("sha256sum runs");
            assert!(out.status.success());
            let got = String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .next()
                .unwrap()
                .to_string();
            assert_eq!(got, sha.trim(), "{log_path} sha256 pairs");
            assert!(cmd.contains("marker_misses=0"), "{cmd_path} marker census");
        }
    }

    // === B. mechanism re-derivations ===

    /// The inject block re-derived verbatim: the take pair,
    /// the type table, the deliverability check, the deferred
    /// latch + reported_exception restore BEFORE any fallible
    /// vmwrite, the bounded marker, and the per-entry RMW arm
    /// gated on the capability bit.
    #[test]
    fn inject_mechanism_rederived() {
        let src = read_anchor(VMXRUN);
        for needle in [
            "let staged = (*vcpu).staged_inject.take();",
            "let pending = (*vm).irq_injection.pending_vector.take();",
            "staged.or(pending)",
            "let ty = if vector == 2 { 2u64 } else if vector < 32 { 3 } else { 0 };",
            "vmx::vmread_field(0x4824)",
            "intst & 0b0111 == 0",
            "ty != 2 || intst & 0b1000 == 0",
            "ty != 0 || regs.rflags & 0x200 != 0",
            "deferred_vector = Some(vector);",
            "(*vcpu).staged_inject = deferred_vector;",
            "(*vcpu).reported_exception = exc;",
            "W16_DEFER_SEEN",
            "w16 inject defer vec=",
            "if caps.int_window {",
            "vmx::vmread_field(0x4002)",
            "vmx::vmwrite_field(0x4002, want)",
            "vmx::vmwrite_field(0x4016, intr_info)",
            "vmx::vmwrite_field(0x4018, exc_code)",
        ] {
            assert!(src.contains(needle), "vmxrun missing {needle}");
        }
        // Write ordering: the latch is restored before ANY of
        // the fallible vmwrites, so a failed arm/write leaves
        // the vector staged -- retry-safe.
        let relatch = src
            .find("(*vcpu).staged_inject = deferred_vector;")
            .unwrap();
        let arm = src.find("vmx::vmwrite_field(0x4002, want)").unwrap();
        let info = src.find("vmx::vmwrite_field(0x4016, intr_info)").unwrap();
        assert!(relatch < arm && arm < info, "re-latch/write order drifted");
        // The deferred entry carries no event: the defer branch
        // yields intr_info=0.
        assert!(
            src.contains("deferred_vector = Some(vector);\n                (0, 0)"),
            "defer branch must yield an empty entry event"
        );
    }

    /// The capability gate and the leg census re-derived: the
    /// const + the `int_window` field read off the proc
    /// allowed-1 mask; the leg's `p0 == 0x7` window-exit arm
    /// counted AFTER `exits += 1` and AFTER the flap guard on
    /// `0x8000_0021`; the bounded print and the `w16 done:
    /// window_exits=` tail.
    #[test]
    fn capability_gate_and_leg_census() {
        let vmx = read_anchor(VMX);
        for needle in ["CPU_BASED_INTERRUPT_WINDOW_EXITING", "pub int_window: bool"] {
            assert!(vmx.contains(needle), "vmx missing {needle}");
        }
        assert!(
            vmx.contains(
                "int_window: (proc_allowed_one & CPU_BASED_INTERRUPT_WINDOW_EXITING) != 0"
            ),
            "int_window must read off the proc allowed-1 mask"
        );
        let leg = read_anchor(LEG_RS);
        for needle in [
            "w16_window_exits",
            "exit == VCPU_RUN_EXIT_UNKNOWN && p0 == 0x7",
            "w16 irq-window exit @exits=",
            "w16 done: window_exits=",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        // Ordering: the window arm sits after the flap guard on
        // the entry-fail code, so a 0x80000021 can never recount
        // as a window exit.
        let flap = leg.find("p0 == 0x8000_0021").expect("flap guard");
        let window = leg.find("p0 == 0x7").expect("window check");
        assert!(flap < window, "window check must trail the flap guard");
    }

    /// The net-new red is genuinely the SVM-shaped pin and not
    /// collateral: `r41_1`'s absent set pins `INTERRUPT_WINDOW`
    /// out of the vmx surface, and the const now legitimately
    /// exists -- the flip is by design, integrator-owned.
    #[test]
    fn net_new_red_is_the_svm_pin() {
        let r41 = read_anchor(R41);
        assert!(
            r41.contains("interrupt_window_is_svm_shaped"),
            "r41_1 pin missing"
        );
        assert!(
            r41.contains("INTERRUPT_WINDOW"),
            "the absent set must name the const"
        );
        let vmx = read_anchor(VMX);
        assert!(
            vmx.contains("INTERRUPT_WINDOW"),
            "const present -> red by design"
        );
    }

    /// This lane's own delta carries zero production bytes:
    /// merge-base vs HEAD touches no `kernel/src/`, `shared/`,
    /// `tools/`, or `vmm_smoke/` file.
    #[test]
    fn zero_production_bytes() {
        let root = repo_root();
        let mb = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .output()
            .expect("git merge-base runs");
        assert!(mb.status.success(), "merge-base resolves");
        let mb = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", &format!("{mb}..HEAD")])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "diff runs");
        let names = String::from_utf8_lossy(&diff.stdout);
        for line in names.lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")),
                "production byte touched: {line}"
            );
        }
    }

    /// This lane's own anchors: the review doc names all six
    /// findings and is US-ASCII; TRACK-U's last row is this
    /// lane's (or a successor's via the hatch); lib.rs END
    /// carries `pub mod r_rev_w16_nohz_broadcast;` and the
    /// sorted MODS/ROWS admits; the sidecar exists; this file
    /// is US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=6 {
            assert!(
                doc.contains(&format!("F-W16NB-REV-{n}")),
                "review doc missing finding {n}"
            );
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger rows");
        assert!(
            last_row.starts_with("| w16-nohz-broadcast-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w16_nohz_broadcast;") || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(lib.contains("\"r_rev_w16_nohz_broadcast\""), "MODS admit");
        assert!(lib.contains("\"| w16-nohz-broadcast-rev |\""), "ROWS admit");
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar");
        // Union admits the next lane's decl forms.
        assert!(successor_admits("pub mod r_rev_w16_nohz_broadcast;"));
        assert!(successor_admits("| w16-nohz-broadcast-rev |"));
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W16NB-REV-1 (M): every committed inject writes BOTH
    /// latches unconditionally -- `irq_injection.pending_vector
    /// = Some(vector)` (vm.rs) and `vcpu.staged_inject =
    /// Some(vector)` (the VMX/ModelOnly arm) with no occupancy
    /// test anywhere on the door path. A deferred vector lives
    /// in `staged_inject` across entries, so the next
    /// `vm_inject_interrupt` commit silently overwrites it --
    /// its producer was already debited behind the door's
    /// `is_ok()`: the eat-a-wake class recreated at the commit
    /// side. Correct state: a committed inject cannot silently
    /// destroy a latched/deferred one -- the door sees
    /// occupancy and refuses visibly, queues, or the defer
    /// holds a slot commits cannot clobber.
    #[test]
    fn defect_m_w16nb_rev1_commit_clobbers_deferred() {
        let vm = read_anchor(VM_RS);
        let space = read_anchor(SPACE_RS);
        let door = between(
            &space,
            "pub(crate) fn vm_inject_interrupt(",
            "pub(crate) fn vm_set_msr_intercept(",
        );
        let vm_inj = between(
            &vm,
            "pub fn inject_interrupt(",
            "pub fn inject_interrupt_vcpu(",
        );
        let vcpu_inj = between(
            &vm,
            "pub fn inject_interrupt_vcpu(",
            "pub fn set_msr_intercept(",
        );
        let all = format!("{door}{vm_inj}{vcpu_inj}");
        for token in [
            "is_some()",
            "is_none()",
            "queue",
            "Queue",
            "Occupied",
            "WouldBlock",
            "Busy",
        ] {
            if all.contains(token) {
                return;
            }
        }
        panic!(
            "F-W16NB-REV-1: the inject door still clobbers a latched \
             vector silently -- a commit while a deferred inject is \
             staged overwrites `staged_inject`/`pending_vector` with \
             no occupancy check; refuse visibly, queue, or hold the \
             defer in a slot the commit cannot reach"
        );
    }

    /// F-W16NB-REV-2 (m): the window arm fires on ext-int
    /// readiness (RFLAGS.IF + no STI/MOV-SS block) but is
    /// applied to every deferred type -- a deferred NMI under
    /// blocked-by-NMI (bit 3) exits at the boundary before the
    /// guest executes a single instruction, is still
    /// undeliverable, re-arms, and loops zero-progress until
    /// the leg's park bound. Correct state: the arm carries the
    /// deferred event's type (only `ty==0` defers arm the
    /// window), or non-ext-int defers hold the latch unarmed.
    #[test]
    fn defect_m_w16nb_rev2_window_arm_ext_int_only() {
        let src = read_anchor(VMXRUN);
        let arm = between(&src, "if caps.int_window {", "vmx::vmwrite_field(0x4016,");
        for token in ["ty", "external", "ext"] {
            if arm.contains(token) {
                return;
            }
        }
        panic!(
            "F-W16NB-REV-2: the CPU_BASED bit-2 arm still applies to \
             every deferred type -- it certifies only ext-int \
             readiness; a deferred NMI/exception can window-exit \
             without ever becoming deliverable"
        );
    }

    /// F-W16NB-REV-3 (n): both new `vmread_field` reads fail
    /// open on `unwrap_or(0)` -- a failed interruptibility read
    /// reports `intst=0` and injects into a possibly-blocked
    /// guest (the consumed vector dies at entry-fail, the
    /// defect's own shape); a failed proc read builds `want`
    /// on a phantom 0 and zeroes every other CPU_BASED bit on
    /// write. Correct state: propagate the error, or fail
    /// closed (defer / skip the arm).
    #[test]
    fn defect_n_w16nb_rev3_vmread_defaults_fail_closed() {
        let src = read_anchor(VMXRUN);
        for tok in [
            "vmx::vmread_field(0x4824) }.unwrap_or(0)",
            "vmx::vmread_field(0x4002) }.unwrap_or(0)",
        ] {
            assert!(
                !src.contains(tok),
                "F-W16NB-REV-3: {tok} fails open -- propagate the read \
                 error or fail closed (defer on intst; skip the arm \
                 on the controls read)"
            );
        }
    }

    /// F-W16NB-REV-4 (n): the lane doc, the ADR, and the code
    /// comment pin the entry refusal to SDM Vol.3C 26.6.1 --
    /// the interruptibility-state SEMANTICS section. The
    /// rejection is the guest non-register-state check at
    /// 26.3.1.5. Correct state: the checks section is cited
    /// wherever the refusal is named (26.6.1 may stay for the
    /// field semantics).
    #[test]
    fn defect_n_w16nb_rev4_sdm_cite_checks_section() {
        for file in [LANE_DOC, ADR, VMXRUN] {
            assert!(
                read_anchor(file).contains("26.3.1.5"),
                "F-W16NB-REV-4: {file} pins the entry refusal to the \
                 semantics section (26.6.1) -- cite the checks \
                 section 26.3.1.5 for the rejection"
            );
        }
    }

    /// F-W16NB-REV-5 (n): `intst & 0b0111 == 0` is required of
    /// every event type and the comment claims the three bits
    /// "reject every injected event" -- per the checks table an
    /// external interrupt needs bits[1:0] (+IF), an NMI needs
    /// bits 1 and 3, and a hardware exception needs none. The
    /// over-block is safe-direction (a defer delays delivery,
    /// never loses it) but the comment states a rule the SDM
    /// does not. Correct state: the mask typed per the table,
    /// or the comment scoped to the intentional superset.
    #[test]
    fn defect_n_w16nb_rev5_mask_typed_or_scoped() {
        let src = read_anchor(VMXRUN);
        assert!(
            !src.contains("reject every injected event"),
            "F-W16NB-REV-5: the blanket mask over-covers the SDM \
             checks -- type the mask per event kind or state the \
             intentional superset"
        );
    }

    /// F-W16NB-REV-6 (n): the ADR says the window exit
    /// "retires the boundary instruction the shadow covered" --
    /// two instructions fused: the shadowed `hlt` EXITED
    /// unretired (which is why bit 0 survived into the
    /// `intst=0x1` entry-fail), and the boundary instruction
    /// the exit reports at has NOT executed (the exit lands AT
    /// the boundary). What cleared the block is the retirement
    /// of the intervening `jmp` -- the next sentence's account.
    /// Correct state: the two instructions named separately.
    #[test]
    fn defect_n_w16nb_rev6_boundary_instruction_wording() {
        let adr = read_anchor(ADR);
        assert!(
            !adr.contains("it retires the boundary instruction"),
            "F-W16NB-REV-6: the window exit does not retire the \
             shadowed instruction (the hlt exited unretired); the \
             boundary instruction it reports at is unexecuted -- \
             name them separately"
        );
    }
}
