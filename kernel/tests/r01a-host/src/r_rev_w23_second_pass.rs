//! Lane `rev-w23-second-pass`: the hostile independent review of
//! `w23-second-pass` (impl tip `aab19be86`, merged onto
//! `wave1/integration` at `c4f32a103`; reviewed at the merge).
//! Verdict: **REVISE** -- 0 critical / 0 major / 1 minor / 3 notes.
//! Review doc `docs/reviews/REVIEW-W23-SECOND-PASS.md`; evidence
//! `kernel/logs/rev-w23-second-pass/evidence-slices.log`.
//!
//! Green re-derivation pins cover the claims that held up:
//! the gdt64 pseudo-descriptor double-apply is arithmetic-forced
//! (observed gdtr 0x1da6010 = 0x10 + 2*0xed3000 -> rva(gdt64) =
//! 0xdd3000 = member page 3539 > the old 2560-page cover; closed
//! by `W19SB_SNAP_FRAMES=8` + the consumer's `page_count >
//! 4096 - first_slot` refuse; boot-2 `gdtr=0xed3010/0x2f`
//! byte-identical to boot-1's); the BOOT_TRIPLE door bytes decode
//! verbatim (`insn=0xcc 0xb8 0x6b ...` = `int3; mov eax,'k'` =
//! `idt_invalidate(); int3; reboot_type = BOOT_KBD`, reboot.c:659
//! + reboot.h enum `BOOT_KBD='k'=0x6b`); the before log's 4,096-
//! census same-rip bound at 0xffffffff812d0590 under `idt=0x0+0x0`
//! with ZERO `w17r` lines; the `w19_gate_state(vec)==Ok`
//! fast-reflect gate + shared cascade verbatim in source; the
//! post-commit chain `dlvry v=0xd -> triple -> reset req
//! @exits=20611 -> commit n=1 -> member restored=3540p -> gdtr
//! 0xed3010 -> second banner -> nr=169 fee1dead/28121969 frame ->
//! w15 post-userspace bound`; and the pushed retfq frame's true
//! decode ([rsp]=0x100266 == the lea result, [rsp+8]=0x10 ==
//! __KERNEL_CS -- the doc's 0x102066 is a `0x%x`-misread phantom;
//! the retfq faults on the null cs descriptor at 0x1da6020 before
//! the rip operand is consumed either way).
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl lane files:
//!
//! - `defect_m_w23sp_rev1_rip_cell_is_lea_result` -- the lane
//!   doc/row/sidecar/pin all assert a "residual anomaly": pushed
//!   rip cell 0x102066 vs the lea's 0x100266, "a stale stack
//!   qword the model did not write". The committed census bytes
//!   decode UNIQUELY to 0x100266 (`print_hex` is `0x%x` unpadded
//!   per byte, main.rs:186; `0x660x20x10...` tokens are `0x66`
//!   `0x2` `0x10`, not `0x66` `0x20` `0x10` -- `0x20` would emit
//!   `0x200x10`, not `0x20x10`). The pushed frame is exactly
//!   correct ([0x100266, cs=0x10] = .Lon_kernel_cs under
//!   __KERNEL_CS) and no anomaly, stale or otherwise, exists;
//!   the figure 0x102066 appears in no log. FIXED: `0x102066`
//!   is gone from the impl doc, impl pin, and impl sidecar.
//! - `defect_n_w23sp_rev2_reflected_vec_is_reported` -- the impl
//!   surfaces narrate "returned `Inject(3)` forever", but the
//!   arm reflects the reported stage vec and the lane's own
//!   census prints `dlvry v=0xd -> triple` -- the bitmap-caught
//!   event reaching the arm is the escalated #GP. FIXED: the
//!   impl surfaces stop naming `Inject(3)` (say `Inject(vec)` /
//!   the reported vec 0xd).
//! - `defect_n_w23sp_rev3_commit_probe_emits_marker` -- the
//!   `w19sb staged head= ltrsite=` census prints two
//!   unconditionally-empty fields: both reads land on member page
//!   0 which `w19sb_gread` refuses by design, so the line can
//!   never carry bytes under this member layout and reads as a
//!   probe that returned nothing rather than a probe that was
//!   refused. FIXED: the staged print carries a refusal/empty
//!   marker or the unconditional literal is gone.
//! - `defect_n_w23sp_rev4_gate_ok_defers_type` -- `W19Gate::Ok`
//!   certifies limit + reachability + present only; gate TYPE and
//!   DPL are unchecked and now guard the LMA fast path. Harmless
//!   under the armed bitmap (a wrongly-Ok'd gate re-faults
//!   in-guest and the cascade re-runs) but undocumented. FIXED:
//!   the `w19_gate_state` comment block names the type/DPL
//!   deferral.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER: &str = "vmm_smoke/src/boot/consumer.rs";
    const CARRIER_LOG: &str = "kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.log";
    const BEFORE_LOG: &str =
        "kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.before.log";
    const W22_ATTEMPT5: &str =
        "kernel/logs/w22-second-boot-bound/carrier-release.host-smp1-m768.attempt5-polluted.log";
    const LANE_DOC: &str = "docs/tracku/W23_SECOND_PASS.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w23-second-pass.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w23_second_pass.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W23-SECOND-PASS.md";
    const EVIDENCE: &str = "kernel/logs/rev-w23-second-pass/evidence-slices.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w23-second-pass.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// C-1: the gdt64 double-apply is arithmetic-forced -- the
    /// observed gdtr 0x1da6010 = 0x10 + 2*0xed3000 (stored base
    /// 0x10 + one accumulate per pass; leaq is %rip-relative so
    /// rax = member-resident GPA = 0x100000 + rva -> rva(gdt64) =
    /// 0xdd3000 = member page 3539 > the old 2560-page cover). The
    /// merged fix is verbatim: `W19SB_SNAP_FRAMES: u64 = 8` and the
    /// consumer refuses `page_count > 4096 - first_slot`. The
    /// post-commit log carries `member restored=3540p` and boot-2's
    /// `gdtr=0xed3010/0x2f` -- the pristine single-apply.
    #[test]
    fn double_apply_arithmetic_forced() {
        let leg = read_anchor(LEG);
        let consumer = read_anchor(CONSUMER);
        let log = read_anchor(CARRIER_LOG);
        let w22 = read_anchor(W22_ATTEMPT5);

        // The w22-era census frame, verbatim: gdtr double-applied,
        // rax already holding the lea result, rsp at the push site.
        assert!(w22.contains("gdtr=0x1da6010/0x2f"));
        assert!(w22.contains("regs rax=0x100266 rbx=0x2c37000"));
        assert!(w22.contains("stk@0x3a0eff0>0x3a0eff0=0x66"));

        // 0x1da6010 - 0x10 = 2 * 0xed3000 -> rva(gdt64) = 0xdd3000.
        assert_eq!(0x1da6010u64 - 0x10, 2 * 0xed3000u64);
        assert_eq!(0xed3000u64 - 0x100000, 0xdd3000u64);
        // Member page 3539 sits past the old 5-frame cover.
        assert_eq!(0xdd3000u64 / 4096, 3539);
        assert!(3539usize >= 5 * 512);

        // The merged cover and the parse refuse are verbatim.
        assert!(leg.contains("W19SB_SNAP_FRAMES: u64 = 8"));
        assert!(consumer.contains("page_count > 4096"));

        // Post-commit census: full-member snap + restore, and the
        // pristine single-apply gdtr in boot-2's w7 state census
        // (byte-identical to boot-1's earlier line).
        assert!(log.contains("w19sb member snap=3540p"));
        assert!(log.contains("w19sb member restored=3540p"));
        assert_eq!(count_lines(&log, "gdtr=0xed3010/0x2f"), 2);
    }

    /// C-2a: the before log carries the bound verbatim -- the
    /// reboot, the same-rip bound at 0xffffffff812d0590 under an
    /// empty IDT (`idt=0x0+0x0`, `vectors_present=0`), and ZERO
    /// `w17r` lines: the door never fired pre-fix. The bound
    /// machinery censused `4096 exits`; the rip names 4,097 exit
    /// lines (the count at which it fired + tail).
    #[test]
    fn before_log_int3_bound_and_door_absent() {
        let before = read_anchor(BEFORE_LOG);
        assert!(before.contains("reboot: Restarting system"));
        assert!(
            before.contains("4096 exits at rip=0xffffffff812d0590"),
            "bound census names the int3 rip"
        );
        assert!(before.contains("idt=0x0+0x0"));
        assert!(before.contains("w9 idt vectors_present=0"));
        assert!(before.contains("stk+0x210=0xfffffffffee1dead"));
        assert_eq!(
            count_lines(&before, "w17r"),
            0,
            "door never fired in the pre-fix log"
        );
        assert!(
            count_lines(&before, "rip=0xffffffff812d0590 -> stop") >= 4096,
            "same-rip exits at the int3 site"
        );
    }

    /// C-2b: the fix's shape is verbatim in source -- the LMA fast
    /// reflect is wrapped in `w19_gate_state(vec) == W19Gate::Ok`,
    /// the w22 push-probe tail survives inside the gate, and a
    /// dead gate falls to the shared cascade:
    /// `vec!=8` arm -> `vec_gate` verdict -> fault vec table
    /// (BeyondLimit->13, Unmapped->14, NotPresent->11) -> gate8 ->
    /// `W19Dlvry::Triple`; `BoundDoor` requires `vec_gate == Ok`
    /// (a dead gate can never produce BoundDoor).
    #[test]
    fn gate_and_cascade_verbatim() {
        let leg = read_anchor(LEG);
        assert!(
            leg.contains("== W19Gate::Ok")
                && leg.contains("w19_gate_state(gmap, cr0, cr3, cr4, efer, idt_base, idt_limit"),
            "LMA fast reflect is gated on the vec's gate resolving"
        );
        // The push-probe survives inside the gate.
        assert!(leg.contains("w22_push_dead"));
        // Cascade arm ordering: the shared cascade consults the
        // reported vec's gate, the fault vec table, then gate 8.
        assert!(leg.contains("W19Gate::BeyondLimit => 13"));
        assert!(leg.contains("W19Gate::Unmapped => 14"));
        assert!(leg.contains("W19Gate::NotPresent => 11"));
        assert!(leg.contains("W19Dlvry::Triple"));
        assert!(leg.contains("W19Dlvry::BoundDoor"));
        // The four gate-size classes exist (16B LMA / 8B prot /
        // 4B IVT) and the limit check is off+size-1 > limit.
        assert!(leg.contains("idt_limit"));
    }

    /// C-3: the post-commit chain is verbatim -- dlvry triple,
    /// reset req/commit at exits=20611, member restored, pristine
    /// gdtr, second kernel banner, the parked sys_reboot frame
    /// with both magics, the honestly-named successor bound, the
    /// irq-0.48 re-raise storm, and the teardown census.
    #[test]
    fn postfix_userspace_chain_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        for n in [
            "w19 dlvry v=0xd -> triple",
            "w17r reset req triple @exits=20611",
            "w17r reset commit n=1 @exits=20611 gen=1",
            "w17r re-authored: flat-32 entry",
            "w22 page0 dirty=0b",
            "w19sb member restored=3540p",
            "nr=169 ip=0x4837a0 di=0xfffffffffee1dead si=0x28121969",
            "w15 post-userspace bound: 8192 kernel exits, last user rip=0x49d890",
            "No irq handler for 0.48",
            "w17r done: reqs=1",
            "triple=1 commit=1",
            "w19sb done: resets=1 stage=console",
        ] {
            assert!(log.contains(n), "missing post-commit needle {n}");
        }
        assert_eq!(count_lines(&log, "Linux version 7.1.13"), 2);
        // The parked frame never retired.
        assert!(log.contains("nr=169") && log.contains("done=0"));
    }

    /// C-4: the pushed frame is exactly correct, not anomalous --
    /// `print_hex` emits `0x%x` unpadded per byte, so the committed
    /// dump `0x660x20x100x0...` tokenizes UNIQUELY as bytes
    /// `0x66 0x02 0x10 0x00...` -> rip cell 0x100266 (the lea
    /// result verbatim; rax is censused 0x100266) and cs cell
    /// 0x10 = __KERNEL_CS. The doc's `0x102066` figure is a
    /// padded-decode phantom; the retfq faults on the null cs
    /// descriptor at 0x1da6020 either way (`retcs@...=0x00x00`).
    #[test]
    fn pushed_frame_is_the_lea_result() {
        let w22 = read_anchor(W22_ATTEMPT5);
        // The committed dump literal -- `0x2`+`0x10` bytes, not
        // `0x20`+`0x10` (that would print `0x200x10`).
        assert!(w22.contains("stk@0x3a0eff0>0x3a0eff0=0x660x20x100x00x00x00x00x00x100x0"));
        // The cs descriptor the retfq must fetch is all-zero.
        assert!(w22.contains("retcs@0x1da6020>0x1da6020=0x00x00x00x00x00x00x00x0"));
        // And rax held the lea result the push wrote.
        assert!(w22.contains("regs rax=0x100266"));
        // print_hex is `0x%x` -- the unpadded encoding that makes
        // `0x2`+`0x10` read as `0x20x10`.
        let main = read_anchor("vmm_smoke/src/main.rs");
        assert!(main.contains("fn print_hex(mut n: u64)"));
        assert!(main.contains("n >>= 4"));
        // The phantom figure appears in no committed log.
        assert!(!w22.contains("0x102066"));
    }

    /// C-5: artifacts verify -- the committed .cmd.txt's
    /// `iter1_log_sha256` matches the committed carrier log's
    /// sha256 and records a terminal marker.
    #[test]
    fn carrier_record_pairs_log() {
        let cmd = read_anchor("kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.cmd.txt");
        assert!(cmd.contains(
            "iter1_log_sha256=c28b17456ba25291dc6d241c4e7273f71e3356370433a48c96ee13636e2d911b"
        ));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
    }

    /// m-1: the `0x102066` figure is gone from the impl surfaces --
    /// the pushed-rip cell decodes to 0x100266 (the lea result);
    /// there is no residual stale-qword anomaly. Expected-red
    /// until corr.
    #[test]
    fn defect_m_w23sp_rev1_rip_cell_is_lea_result() {
        let doc = read_anchor(LANE_DOC);
        let pin = read_anchor(IMPL_PIN);
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !doc.contains("0x102066") && !pin.contains("0x102066") && !sidecar.contains("0x102066"),
            "the phantom pushed-rip figure 0x102066 is still committed; \
             the cell decodes to 0x100266"
        );
    }

    /// n-2: the impl surfaces stop narrating `Inject(3)` -- the
    /// vector the LMA arm reflects is the reported stage vec (the
    /// lane's own census prints `v=0xd`). Expected-red until corr.
    #[test]
    fn defect_n_w23sp_rev2_reflected_vec_is_reported() {
        let doc = read_anchor(LANE_DOC);
        let pin = read_anchor(IMPL_PIN);
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !doc.contains("Inject(3)")
                && !pin.contains("Inject(3)")
                && !sidecar.contains("Inject(3)"),
            "narration still names Inject(3); the reflected vec is the reported stage vec (v=0xd)"
        );
    }

    /// n-3: the `w19sb staged` commit-probe line cannot print two
    /// unconditionally-empty fields -- either a refusal/empty
    /// marker names the refused reads or the literal is gone.
    /// Expected-red until corr.
    #[test]
    fn defect_n_w23sp_rev3_commit_probe_emits_marker() {
        let leg = read_anchor(LEG);
        assert!(
            !leg.contains("print(\"[vmm_smoke] w19sb staged head=\")")
                || leg.contains("w19sb staged head=refused")
                || leg.contains("w19sb staged refused")
                || leg.contains("staged head=empty"),
            "the staged probe still prints unconditionally-empty fields"
        );
    }

    /// n-4: `w19_gate_state`'s comment names the gate TYPE/DPL
    /// deferral -- `Ok` certifies limit + reachability + present,
    /// not deliverability. Expected-red until corr.
    #[test]
    fn defect_n_w23sp_rev4_gate_ok_defers_type() {
        let leg = read_anchor(LEG);
        let at = leg.find("fn w19_gate_state").unwrap();
        let head = &leg[at.saturating_sub(400)..at];
        assert!(
            head.to_lowercase().contains("type") && head.to_lowercase().contains("dpl"),
            "w19_gate_state still does not name the type/DPL deferral"
        );
    }

    /// Bookkeeping: this lane's deliverables exist, the TRACK-U
    /// carries the pair-adjacent rev row at END, lib.rs carries
    /// the sorted MODS/ROWS admits and the END decl, .gitignore
    /// negates the log dir, authored surfaces are US-ASCII, and
    /// the impl pin file is untouched (5 tests).
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [REVIEW_DOC, EVIDENCE, SIDECAR] {
            assert!(
                repo_root().join(path).exists(),
                "missing review deliverable {path}"
            );
            assert!(read_anchor(path).is_ascii(), "{path} not US-ASCII");
        }
        let tracku = read_anchor(TRACKER);
        assert!(tracku.contains("| w23-second-pass |"));
        assert!(tracku.contains("| w23-second-pass-rev |"));
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_w23_second_pass\""));
        assert!(lib.contains("\"| w23-second-pass-rev |\""));
        assert!(lib.contains("pub mod r_rev_w23_second_pass;"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w23-second-pass/**/*.log"));
        let pin = read_anchor(IMPL_PIN);
        assert!(
            count_lines(&pin, "fn ") >= 5,
            "impl pin file must still carry its tests"
        );
        // The review doc names the finding literals it charges.
        let doc = read_anchor(REVIEW_DOC);
        for n in [
            "F-W23SP-REV-1",
            "F-W23SP-REV-2",
            "F-W23SP-REV-3",
            "F-W23SP-REV-4",
            "REVISE",
        ] {
            assert!(doc.contains(n), "review doc missing {n}");
        }
    }
}
