//! Lane `rev-w15-syscall-delivery`: the hostile independent review of
//! `w15-syscall-delivery` (PR #200 -> `wave1/integration`; impl head
//! `80ec08cb8` reviewed at the fused head `5980b2600` = impl + wave
//! tip `892c9e006`, union-merge). Verdict: **REVISE** - 0 critical /
//! 0 major / 1 minor / 4 notes. Review doc
//! `docs/reviews/REVIEW_W15_SYSCALL_DELIVERY.md`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! fused tip: the per-VMCS MSR bitmap + load/store swap surface is
//! kernel-owned and authored in BOTH images (the recorded nested-KVM
//! lesson), armed inside `VMX_RUN_GATE` before the first entry with
//! the counts re-zeroed by the controls block ahead of it; the 8
//! `W15_SWAP_MSRS` indexes produce zero `w8 msr` exits across the
//! committed 182,445-line sha-paired carrier log while `unsupported_msrs`
//! goes 3 -> 0; the ring census reads one RIP per counted exit and
//! the `entries=1 returns=0 injected=0 efer_sce=1 esites=1 rsites=0`
//! closure is internally consistent (the one landing is the exit-19
//! long-mode kernel-text transition; the park's lone committed
//! inject never produced a crossing); the park narrative, the
//! nested-KVM fix honesty, the owner-ruling scope (zero new
//! `VCPU_SREG_*` rows, zero `shared/` bytes), and the bookkeeping
//! all re-derive verbatim.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! lands the named fix (zero downstream edits):
//!
//! - `defect_m_w15sd_rev1_rip_read_error_skips_census` - the lane's
//!   own new census read uses
//!   `vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(0)` at
//!   linux_leg.rs:3398 - the exact literal `corr-w15-init-runs`
//!   eliminated file-wide (F-W15IR-REV-4). The union merge preserved
//!   all nine corr rewrites; this one new site is the file's only
//!   hit at the fused tip, flipping the frozen whole-file pin
//!   `r_rev_w15_init_runs::defect_n_w15ir_rev4` red. A failed read
//!   synthesizes rip=0 -> low arm -> fabricated `returns` + site 0.
//!   Correct state: the read error skips the census arms.
//! - `defect_n_w15sd_rev2_landing_not_sysret_evidence` - the docs and
//!   leg comment name the high->low record "the 'RIP after sysret'
//!   evidence" / "sysret-landing" - the census observes ANY
//!   kernel->user landing (sysret, iret, anything); no SYSRET
//!   emulation exists and returns=0 means none was labeled at all.
//!   Correct state: the recorded site is named the kernel->user
//!   landing it is.
//! - `defect_n_w15sd_rev3_site_overflow_counted` - the site tables
//!   cap at 8 with silent overflow: a ninth distinct site is dropped
//!   uncounted and `esites`/`rsites` under-report with no signal.
//!   Correct state: an overflow counter surfaced on the close line
//!   (or the cap named in the docs).
//! - `defect_n_w15sd_rev4_reflect_debit_gated_on_commit` - the
//!   fault-reflect site does `let _ = vm_inject_interrupt(.., vec8);`
//!   then sets `w15_inj_in_flight` unconditionally - the other five
//!   commit sites gate the flag on `is_ok()`; a rejected reflect
//!   debits the next kernel landing as injected. Correct state: the
//!   flag is set only behind a committed inject, like its siblings.
//! - `defect_n_w15sd_rev5_lstar_counterfactual_scoped` - the ADR's
//!   "any userspace `syscall` would have vectored to `LSTAR=0`" is
//!   physically wrong: the swallowed wrmsr left the PHYSICAL LSTAR
//!   holding the host's own `syscall_entry` (programmed per-core in
//!   `syscall::init_core`) - the pre-lane hazard was a confused host
//!   entry in guest context, not dispatch to 0. Correct state: name
//!   the host-LSTAR dispatch the bitmap+swap removed.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const ADR: &str = "docs/adr/W15_SYSCALL_DELIVERY.md";
    const LANE_DOC: &str = "docs/tracku/W15_SYSCALL_DELIVERY.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W15_SYSCALL_DELIVERY.md";
    const KLOG: &str = "kernel/logs/w15-syscall-delivery/carrier-release.host-smp1-m768.log";
    const RUN_RECORD: &str =
        "kernel/logs/w15-syscall-delivery/carrier-release.host-smp1-m768.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w15-syscall-delivery.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w15-syscall-delivery.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The eight swap indexes the leg's log pins enumerate.
    const SWAP_INDEXES: [&str; 8] = [
        "0x174",
        "0x175",
        "0x176",
        "0xc0000081",
        "0xc0000082",
        "0xc0000083",
        "0xc0000084",
        "0xc0000102",
    ];

    /// A fn body: decl to its col-0 close.
    fn fn_body<'a>(src: &'a str, decl: &str) -> &'a str {
        let s = src.find(decl).unwrap_or_else(|| panic!("{decl}"));
        let close = src[s..].find("\n}\n").expect("a col-0 close ends the fn");
        &src[s..s + close + 1]
    }

    /// The ring-census block: from the census decls through the
    /// per-exit arm's flag clear (the first clear AFTER the census
    /// RIP read, not the flag's own `= false` decl).
    fn census_arm(leg: &str) -> &str {
        let s = leg.find("let mut w15_prev_kernel").expect("census decls");
        let read = leg[s..]
            .find("let w15_rip")
            .map(|r| s + r)
            .expect("the census RIP read");
        let e = leg[read..]
            .find("w15_inj_in_flight = false;")
            .expect("flag clear ends the arm");
        let end = read + e + "w15_inj_in_flight = false;".len();
        &leg[s..end]
    }

    /// The kernel-owned swap surface: `W15_SWAP_MSRS` is the 8
    /// syscall-MSR indexes verbatim (SYSENTER_CS/ESP/EIP, STAR,
    /// LSTAR, CSTAR, SFMASK, KERNEL_GS_BASE -- CSTAR keeps the
    /// compat-mode SYSCALL target inside the same mechanism, no
    /// 64-bit-only elision), `Vmcs` owns `msr_bitmap` + `msr_area`
    /// as `VmxRegion`s, and `w15_msr_bitmap_pass` clears the read
    /// bit at `band+(lo>>3)` and the write bit at `+0x800` over an
    /// all-ones fill -- every other index still exits.
    #[test]
    fn swap_surface_and_bitmap_layout_rederived() {
        let vmx = read_anchor(VMX_RS);
        assert!(
            vmx.contains("W15_SWAP_MSRS: [u32; 8]"),
            "swap list is not the pinned 8"
        );
        let list = {
            let s = vmx.find("const W15_SWAP_MSRS").expect("swap list");
            let e = vmx[s..].find("];").expect("list close");
            &vmx[s..s + e]
        };
        for name in [
            "IA32_SYSENTER_CS",
            "IA32_SYSENTER_ESP",
            "IA32_SYSENTER_EIP",
            "IA32_STAR",
            "IA32_LSTAR",
            "IA32_CSTAR",
            "IA32_SFMASK",
            "IA32_KERNEL_GS_BASE",
        ] {
            assert!(list.contains(name), "swap list missing {name}");
        }
        for needle in [
            "msr_bitmap: VmxRegion",
            "msr_area: VmxRegion",
            "fn w15_msr_bitmap_pass",
            "write_bytes(bitmap.virt as *mut u8, 0xff",
        ] {
            assert!(vmx.contains(needle), "vmx.rs missing {needle}");
        }
        let pass = fn_body(&vmx, "fn w15_msr_bitmap_pass");
        for needle in [
            "index >= 0xc000_0000",
            "0x400",
            "lo >> 3",
            "read_off + 0x800",
            "&= !(1u8 << (lo & 7))",
        ] {
            assert!(pass.contains(needle), "pass arithmetic missing {needle}");
        }
    }

    /// The VMCS wiring: the field encodings are the SDM values, the
    /// guest image at +0 is shared between exit-store and
    /// entry-load with the host image at `+0x800` for exit-load,
    /// the three counts go to 8, and - the nested-KVM lesson made
    /// code - the index fields are authored in BOTH images with
    /// host values re-read live every arm.
    #[test]
    fn vmcs_wiring_counts_and_both_image_indexes() {
        let vmx = read_anchor(VMX_RS);
        for needle in [
            "VMCS_CTRL_MSR_BITMAP: u64 = 0x2004",
            "VMCS_EXIT_MSR_STORE_ADDR: u64 = 0x2006",
            "VMCS_EXIT_MSR_LOAD_ADDR: u64 = 0x2008",
            "VMCS_ENTRY_MSR_LOAD_ADDR: u64 = 0x200a",
            "VMCS_CTRL_VM_EXIT_MSR_STORE_COUNT: u64 = 0x400e",
            "VMCS_CTRL_VM_EXIT_MSR_LOAD_COUNT: u64 = 0x4010",
            "VMCS_CTRL_VM_ENTRY_MSR_LOAD_COUNT: u64 = 0x4014",
            "CPU_BASED_MSR_BITMAP_CTL: u32 = 1 << 28",
            "W15_HOST_MSR_IMAGE_OFF: usize = 0x800",
            "W15_MSR_ENTRY_LEN: usize = 16",
        ] {
            assert!(vmx.contains(needle), "encoding def missing: {needle}");
        }
        let body = fn_body(&vmx, "fn configure_vmcs_msr_swap");
        for needle in [
            "VMCS_CTRL_MSR_BITMAP",
            "VMCS_EXIT_MSR_STORE_ADDR",
            "VMCS_EXIT_MSR_LOAD_ADDR",
            "VMCS_ENTRY_MSR_LOAD_ADDR",
            "VMCS_CTRL_VM_EXIT_MSR_STORE_COUNT",
            "VMCS_CTRL_VM_EXIT_MSR_LOAD_COUNT",
            "VMCS_CTRL_VM_ENTRY_MSR_LOAD_COUNT",
            "W15_SWAP_MSRS.iter().enumerate()",
            "guest_entry",
            "host_entry",
            "read_msr(",
            "W15_HOST_MSR_IMAGE_OFF",
        ] {
            assert!(body.contains(needle), "swap arm missing {needle}");
        }
        // The guest image's data qword is left alone (authoring only
        // the index) while the host image gets index + live value.
        assert!(
            body.contains("*guest_entry = index as u64"),
            "guest index not authored"
        );
        assert!(
            body.contains("*host_entry = index as u64")
                && body.contains("*host_entry.add(1) = read_msr(index)"),
            "host image not index+value authored"
        );
    }

    /// Arm ordering: `configure_vmcs_msr_swap` runs inside
    /// `VMX_RUN_GATE`, after `configure_vmcs_execution_controls`
    /// (which re-zeroes the three counts every resume, so arming
    /// after it leaves them at 8), and before the `first_entry`
    /// block that prints the arm marker -- the bitmap is armed
    /// before the first entry, not lazily.
    #[test]
    fn arm_ordering_inside_run_gate_before_first_entry() {
        let run = read_anchor(VMXRUN_RS);
        let gate = run.find("VMX_RUN_GATE.lock()").expect("run gate");
        let ctl = run
            .find("vmx::configure_vmcs_execution_controls")
            .expect("controls call");
        let arm = run
            .find("vmx::configure_vmcs_msr_swap")
            .expect("swap arm call");
        let first = run.find("let first_entry").expect("first-entry decl");
        let marker = run
            .find("[HYP] VMCS msr swap ok: n=8 armed")
            .expect("arm marker");
        assert!(
            gate < ctl && ctl < arm && arm < first && first < marker,
            "gate -> controls -> arm -> first-entry -> marker order broken"
        );
        let vmx = read_anchor(VMX_RS);
        let controls = fn_body(&vmx, "fn configure_vmcs_execution_controls");
        for needle in [
            "VMCS_CTRL_VM_EXIT_MSR_STORE_COUNT, 0",
            "VMCS_CTRL_VM_EXIT_MSR_LOAD_COUNT, 0",
            "VMCS_CTRL_VM_ENTRY_MSR_LOAD_COUNT, 0",
            "CPU_BASED_MSR_BITMAP_CTL",
        ] {
            assert!(controls.contains(needle), "controls missing {needle}");
        }
    }

    /// Teardown + boundary: the swap pages are `VmxRegion`s owned by
    /// `Vmcs` (its Drop frees them with the vCPU -- parity with
    /// `region`, no new leak class, nothing to unmap by hand), and
    /// the guest-visible door surface never reaches the swap state -
    /// the leg and consumer carry zero references to it; indexes can
    /// only be authored kernel-side.
    #[test]
    fn teardown_parity_and_kernel_only_authorship() {
        let vmx = read_anchor(VMX_RS);
        for needle in ["pub struct VmxRegion", "impl Drop for VmxRegion"] {
            assert!(vmx.contains(needle), "VmxRegion Drop parity absent");
        }
        for surface in [LEG_RS, CONSUMER_RS] {
            let src = read_anchor(surface);
            for needle in [
                "msr_area",
                "msr_bitmap",
                "W15_SWAP_MSRS",
                "configure_vmcs_msr_swap",
            ] {
                assert!(
                    !src.contains(needle),
                    "{surface} reaches the kernel-owned swap surface: {needle}"
                );
            }
        }
    }

    /// The observable door change, verbatim from the committed log:
    /// none of the 8 swap indexes produced a `w8 msr` read or write
    /// exit across the whole run while the door-managed EFER/GS/FS
    /// indexes still do, and `unsupported_msrs` reads 0 (the w15
    /// init-runs frontier read 3). The read needle drops the impl
    /// pin's trailing `\n` -- the carrier log is CRLF, so a `\n`
    /// needle could never fire; the bare index needle is strictly
    /// stronger (every one of the 29 read exits in the log was
    /// enumerated: none is a swap index).
    #[test]
    fn swap_index_exit_absence_and_unsupported_zero() {
        let log = read_anchor(KLOG);
        for index in SWAP_INDEXES {
            assert!(
                !log.contains(&format!("w8 msr w{index}")),
                "swap index {index} still writes through the door"
            );
            assert!(
                !log.contains(&format!("w8 msr r{index}")),
                "swap index {index} still reads through the door"
            );
        }
        for needle in [
            "w8 msr w0xc0000080",
            "w8 msr w0xc0000101",
            "w4 run done: exits=33951 guest_bytes=16307 unsupported_msrs=0",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
    }

    /// The carrier log is committed, gitignore-negated, and paired to
    /// the run record: 182,445 lines re-counted live, sha256
    /// re-derived and matched to `iter1_log_sha256`, terminal marker
    /// observed with zero misses, exit_status=0.
    #[test]
    fn carrier_log_and_run_record_paired() {
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w15-syscall-delivery/**/*.log"),
            ".gitignore lacks the w15-syscall-delivery negation"
        );
        let logp = anchor_path(KLOG);
        assert!(logp.exists(), "carrier log not committed");
        let log = read_anchor(KLOG);
        assert_eq!(
            log.lines().count(),
            182_445,
            "carrier log line count drifted"
        );
        let out = Command::new("sha256sum")
            .arg(&logp)
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&out.stdout);
        let sha = sha.split_whitespace().next().expect("a sha field");
        let record = read_anchor(RUN_RECORD);
        assert!(
            record.contains(&format!("iter1_log_sha256={sha}")),
            "run record sha256 does not pair the committed log"
        );
        for needle in ["marker_misses=0", "exit_status=0"] {
            assert!(record.contains(needle), "run record missing {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in ["TIMESTAMP:", "RUNNER:", "BASE:", "BRANCH:", "VERDICT:"] {
            assert!(sidecar.contains(needle), "lane sidecar missing {needle}");
        }
    }

    /// The ring census re-derives verbatim: one RIP read per counted
    /// exit, kernel-hi latch, low->high entries / high->low returns,
    /// committed injects debit the next landing, and the close line
    /// is exactly `entries=1 returns=0 injected=0 efer_sce=1
    /// esites=1 rsites=0` - the one landing is the exit-19 long-mode
    /// kernel-text transition (site print verbatim), the EFER.SCE
    /// flag fired on the `=0x901` write at exit 22, and the zero
    /// returns is consistent with userspace never running.
    #[test]
    fn ring_census_verbatim_and_consistent() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w15_prev_kernel",
            "let mut w15_kernel_seen",
            "let mut w15_inj_in_flight",
            "let mut w15_sys_entries",
            "let mut w15_sys_returns",
            "0xffff_8000_0000_0000",
            "w15 sys done: entries=",
        ] {
            assert!(leg.contains(needle), "census surface missing {needle}");
        }
        let arm = census_arm(&leg);
        assert!(arm.contains("w15_sys_entries += 1"), "entry arm missing");
        assert!(arm.contains("w15_sys_returns += 1"), "return arm missing");
        assert!(arm.contains("w15_inj_entries += 1"), "inj arm missing");
        assert!(
            arm.ends_with("w15_inj_in_flight = false;"),
            "debit flag clears per counted exit"
        );
        let log = read_anchor(KLOG);
        for needle in [
            "[vmm_smoke] w15 efer sce armed exits=22",
            "[vmm_smoke] w15 sys entry rip=0xffffffff812a051a exits=19",
            "w8 msr w0xc0000080=0x901",
            "[vmm_smoke] w15 sys done: entries=1 returns=0 injected=0 efer_sce=1 esites=1 rsites=0",
        ] {
            assert!(log.contains(needle), "census verbatim missing {needle}");
        }
        // Arithmetic: esites counts distinct recorded entry sites -
        // the log carries exactly one `w15 sys entry` print and zero
        // `w15 sys ret` prints.
        assert_eq!(
            log.matches("w15 sys entry rip=").count(),
            1,
            "esites disagrees with the site prints"
        );
        assert_eq!(
            log.matches("w15 sys ret rip=").count(),
            0,
            "rsites disagrees with the site prints"
        );
    }

    /// The parked items re-derive verbatim: the boot reaches the
    /// Serial-8250 region, the halt arm shows IF=1 with no modeled
    /// source armed (`lvtt=0x0`, `ch0_armed=0`), the one committed
    /// wake (`vec=0x20 src=4 entry=1 polls=1`) bounced the injected
    /// entry once on invalid-guest-state blocked-by-STI
    /// (`0x80000021` intst=0x1), the retry re-halted (`reason=0xc`),
    /// and the bound printed `2048 polls` at `if=1` with
    /// `park_polls=2049` on the close.
    #[test]
    fn park_narrative_verbatim() {
        let log = read_anchor(KLOG);
        for needle in [
            "Serial: 8250/16550 driver",
            "pit2 ch0_armed=0",
            "lvtt=0x0",
            "[vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1",
            "reason=0x80000021",
            "intst=0x1",
            "reason=0xc",
            "[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1",
            "[vmm_smoke] w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1 park_polls=2049",
        ] {
            assert!(log.contains(needle), "park narrative missing {needle}");
        }
    }

    /// The nested-KVM lesson is honestly recorded and the owner
    /// ruling holds: the docs name the both-images index authoring +
    /// the `0x80000022`/`qual=0x1` failure shape, and the impl diff
    /// carries zero `shared/` bytes, zero new `VCPU_SREG_*` rows, and
    /// only `vmx.rs`/`vmxrun.rs` under `kernel/src`.
    #[test]
    fn nested_kvm_lesson_and_owner_ruling_scope() {
        let adr = read_anchor(ADR);
        for needle in [
            "0x80000022",
            "qual",
            "nested",
            "kernel-owned",
            "W15_SWAP_MSRS",
            "unsupported_msrs",
        ] {
            assert!(adr.contains(needle), "ADR missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "kernel-owned",
            "w15 sys done",
            "unsupported_msrs",
            "park bound",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        // Owner ruling, diff-verified against the impl's merge-base:
        // zero shared/ bytes, zero new VCPU_SREG_* rows, kernel/src
        // confined to the two VMX files.
        let out = Command::new("git")
            .args([
                "diff",
                "--name-only",
                "8ae09eb31..80ec08cb8",
                "--",
                "shared/",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let names = String::from_utf8_lossy(&out.stdout);
        assert!(names.trim().is_empty(), "impl touched shared/: {names}");
        let out = Command::new("git")
            .args([
                "diff",
                "--name-only",
                "8ae09eb31..80ec08cb8",
                "--",
                "kernel/src",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let names = String::from_utf8_lossy(&out.stdout);
        for name in names.lines().filter(|l| !l.trim().is_empty()) {
            assert!(
                name.ends_with("vmx.rs") || name.ends_with("vmxrun.rs"),
                "impl kernel/src bytes outside the vmx surface: {name}"
            );
        }
        let out = Command::new("git")
            .args([
                "diff",
                "8ae09eb31..80ec08cb8",
                "-S",
                "VCPU_SREG_",
                "--",
                "shared/",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff -S runs");
        assert!(
            out.stdout.is_empty(),
            "impl added VCPU_SREG_* rows under the owner ruling"
        );
    }

    /// Inject-debit coverage: the flag is initialized, consumed
    /// before the entry/return arms, and cleared at exit end; six
    /// commit sites each set it -- five inside `is_ok()` arms (the
    /// fault-reflect site's ungated set is F-W15SD-REV-4).
    #[test]
    fn inject_debit_sites_gated_and_cleared() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("let mut w15_inj_in_flight = false;"),
            "flag init"
        );
        assert!(leg.contains("if w15_inj_in_flight"), "flag consume");
        let sites = leg.matches("vm_inject_interrupt(vm_cptr").count();
        let sets = leg.matches("w15_inj_in_flight = true;").count();
        assert_eq!(sites, 6, "inject commit sites: {sites}");
        assert_eq!(sets, 6, "debit sets under-covered: {sets}");
        // Five of the six debit behind a committed inject: three
        // `is_ok()` arms (vector/vec/W9_IRQ_VECTOR) + two
        // `is_err()-or-break` guards (the pic/irq0 drains). The
        // sixth -- the `let _ =` fault reflect -- is F-W15SD-REV-4.
        let gated = leg
            .matches("vm_inject_interrupt(vm_cptr, vector).is_ok()")
            .count()
            + leg
                .matches("vm_inject_interrupt(vm_cptr, vec).is_ok()")
                .count()
            + leg
                .matches("vm_inject_interrupt(vm_cptr, vec).is_err()")
                .count()
            + leg
                .matches("vm_inject_interrupt(vm_cptr, W9_IRQ_VECTOR as u8)")
                .count();
        assert_eq!(gated, 5, "commit-gated inject arms: {gated}");
    }

    /// The census arithmetic and its own site prints stay mutually
    /// consistent with the narrative line counts: one committed wake,
    /// zero scored returns, zero injected landings - the wake's
    /// landing bounced before any crossing could score - and the
    /// print order pins the narrative (entry site at exit 19, EFER
    /// arm at 22, wake, park bound, both census closes).
    #[test]
    fn census_arithmetic_closes() {
        let log = read_anchor(KLOG);
        assert_eq!(
            log.matches("w15 wake vec=").count(),
            1,
            "one committed wake"
        );
        assert_eq!(
            log.matches("w15 sys ret rip=").count(),
            0,
            "no return sites"
        );
        assert!(
            log.contains("entries=1 returns=0 injected=0"),
            "close arithmetic"
        );
        let mut pos = 0usize;
        for needle in [
            "w15 sys entry rip=",
            "w15 efer sce armed",
            "w15 wake vec=",
            "w15 park bound:",
            "w15 done:",
            "w15 sys done:",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
    }

    /// Review bookkeeping: the doc carries the verdict, TRACK-U's END
    /// row is this lane's (or a successor admits over it), lib.rs
    /// admits the mod sorted plus the END decl, the review sidecar
    /// exists, and the impl's own bookkeeping needles resolve.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("REVIEW: W15-SYSCALL-DELIVERY"));
        assert!(doc.contains("Verdict: REVISE"));
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("a tail row");
        assert!(
            last_row.starts_with("| w15-syscall-delivery-rev |") || successor_admits(last_row),
            "TRACK-U END row is the review's (or a successor admits over it)"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w15_syscall_delivery\"",
            "\"| w15-syscall-delivery-rev |\"",
            "pub mod r_rev_w15_syscall_delivery;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(REV_SIDECAR);
        for needle in ["RESULT:", "GATES:", "VERDICT:", "FINDINGS"] {
            assert!(sidecar.contains(needle), "review sidecar missing {needle}");
        }
        assert!(successor_admits("pub mod r_w15_syscall_delivery;"));
        assert!(successor_admits("| w15-syscall-delivery |"));
    }

    /// F-W15SD-REV-1 (m): the lane's own new census read uses
    /// `vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(0)` - the
    /// literal `corr-w15-init-runs` eliminated file-wide
    /// (F-W15IR-REV-4). The union merge preserved all nine corr
    /// rewrites; this new site is the file's only hit at the fused
    /// tip and flips the frozen whole-file pin
    /// `r_rev_w15_init_runs::defect_n_w15ir_rev4` red. Correct state:
    /// a failed read skips the census arms; rip=0 is never
    /// synthesized.
    #[test]
    fn defect_m_w15sd_rev1_rip_read_error_skips_census() {
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(0)"),
            "F-W15SD-REV-1: a failed RIP read must skip the census \
             arms, not fabricate rip=0 into the return bucket"
        );
    }

    /// F-W15SD-REV-2 (n): the high->low record is named "the 'RIP
    /// after sysret' evidence" / "sysret-landing" - the census
    /// observes ANY kernel->user landing; no SYSRET emulation exists
    /// and returns=0 means none was labeled. Correct state: the
    /// recorded site is named the kernel->user landing it is.
    #[test]
    fn defect_n_w15sd_rev2_landing_not_sysret_evidence() {
        let adr = read_anchor(ADR);
        let doc = read_anchor(LANE_DOC);
        let leg = read_anchor(LEG_RS);
        assert!(
            !adr.contains("RIP after sysret")
                && !doc.contains("RIP after sysret")
                && !leg.contains("sysret-landing"),
            "F-W15SD-REV-2: name the recorded site the kernel->user \
             landing it is, not a SYSRET observation"
        );
    }

    /// F-W15SD-REV-3 (n): the entry/return site tables cap at 8 with
    /// silent overflow - a ninth distinct site is dropped uncounted
    /// and `esites`/`rsites` under-report with no signal. Correct
    /// state: an overflow counter on the close line (or the cap
    /// named in the docs).
    #[test]
    fn defect_n_w15sd_rev3_site_overflow_counted() {
        let leg = read_anchor(LEG_RS);
        let docs_named = [ADR, LANE_DOC].iter().any(|p| {
            let s = read_anchor(p);
            s.contains("cap of 8") || s.contains("site cap")
        });
        assert!(
            leg.contains("site_ovf") || leg.contains("sites_ovf") || docs_named,
            "F-W15SD-REV-3: surface the site-table overflow (counter \
             or named cap), don't drop silently"
        );
    }

    /// F-W15SD-REV-4 (n): the fault-reflect site sets
    /// `w15_inj_in_flight` unconditionally after a `let _ =` result
    /// - the other five commit sites gate the flag on `is_ok()`; a
    /// rejected reflect debits the next kernel landing as injected.
    /// Correct state: the flag is set only behind a committed
    /// inject, like its siblings.
    #[test]
    fn defect_n_w15sd_rev4_reflect_debit_gated_on_commit() {
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains(
                "let _ = vm_inject_interrupt(vm_cptr, vec8);\n                        w15_inj_in_flight = true;"
            ),
            "F-W15SD-REV-4: the reflect debit must sit behind a \
             committed inject, not an ignored result"
        );
    }

    /// F-W15SD-REV-5 (n): the ADR's "vectored to `LSTAR=0`"
    /// counterfactual is physically wrong - the swallowed wrmsr left
    /// the PHYSICAL LSTAR holding the host's `syscall_entry`
    /// (programmed per-core in `syscall::init_core`); the pre-lane
    /// hazard was a confused host entry in guest context, not
    /// dispatch to 0. Correct state: name the host-LSTAR dispatch
    /// the swap removed.
    #[test]
    fn defect_n_w15sd_rev5_lstar_counterfactual_scoped() {
        let adr = read_anchor(ADR);
        assert!(
            !adr.contains("LSTAR=0"),
            "F-W15SD-REV-5: the pre-lane hazard was the host's own \
             LSTAR (syscall_entry) dispatching in guest context, not 0"
        );
    }
}
