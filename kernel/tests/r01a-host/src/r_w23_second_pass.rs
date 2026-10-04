//! Pins for lane `w23-second-pass` -- the e2e root-cause and close
//! of the successor bound w22-second-boot-bound named: after the
//! reset door commits, boot-2's `retfq` at member+0x264 popped a
//! far frame `[0x100266, cs=0x10]` under gdtr=0x1da6010 (an
//! all-zero runtime GDT page) -> #GP -> empty-IDT reflect ->
//! 4096-exit loop.
//!
//! THE NAMED BOUND (root-caused, ALREADY CLOSED at tip): the w22
//! doc's "divergent second pass" theory is FALSIFIED by the
//! register arithmetic on the real member (buildroot 7.1.13,
//! 3540 pages): the observed gdtr=0x1da6010 is EXACTLY the
//! self-relocating `lgdt gdt64_pd` double-apply -- startup_64's
//! `leaq gdt64(%rip)` lands rax=0xed3000, `addq %rax,2(%rax)`
//! mutates member bytes at rva 0xdd3002 (stored pd field 0x10 ->
//! 0xed3010 on boot-1), and boot-2's identical addq re-applies it
//! -> 0xed3010+0xed3000 = 0x1da6010 verbatim. Page ~3539 sat past
//! the old 5-frame/2560-page snapshot cover, so the reset-commit
//! restore never rewrote it. The observed rsp=0x3a0eff0 is
//! rbx=0x2c37000+0xdd8000-16 -- the NORMAL second-pass value, not
//! a divergent one, and the popped cs word is 0x10 (the real
//! __KERNEL_CS), not 0x1. Same pass, stale member byte. The fix
//! is the merged 8-frame cover (W19SB_SNAP_FRAMES=8 -> 4096 pages
//! >= the 3540-page member; member parse refuses page_count >
//! 4096 - first_slot, so 8 frames always covers). The residual
//! "anomaly" re-decodes (corr-w23-second-pass, F-W23SP-REV-1):
//! `print_hex` emits `0x%x` unpadded per byte, so the committed
//! `0x660x20x10...` tokens are bytes `0x66 0x02 0x10` -- [rsp] IS
//! the lea result 0x100266 verbatim, [rsp+8]=0x10, and no stale
//! stack cell exists; the pushed frame is exactly correct.
//!
//! THE UPSTREAM BOUND this lane's run exposed + closed: with
//! `reboot=t` on the cmdline (BOOT_TRIPLE), the guest's
//! `reboot -f` runs `native_machine_emergency_restart` ->
//! `idt_invalidate()` -> a deliberate `int3` at kernel rip
//! 0xffffffff812d0590 (vmlinux disasm verified: `cc` immediately
//! after `call idt_invalidate`). On silicon the #BP delivery
//! faults on the dead IDT, the generated #DF faults the same way,
//! and the CPU triple-faults into reset -- the door the guest
//! asked for. The leg's `w19_deliver_verdict` LMA branch assumed
//! LMA implies a live IDT: it probed the (live) kernel-stack push
//! window and returned `Inject(vec)` forever -- the arm
//! reflects the REPORTED stage vec (the escalated #GP 0xd; the
//! post-fix census prints `w19 dlvry v=0xd -> triple`), not the
//! literal int3 vec 3 -- the model reflected the undeliverable
//! vector, the guest re-faulted at the same rip, 4096 same-rip
//! reason-0 exits -> the w9 bound fired BEFORE the door could. Census: `w9 halt: rip=0xffffffff812d0590
//! rsp=0xffffc900001bfdb8 rflags=0x10046 if=0`, `idt=0x0+0x0`,
//! cr3=0x48d8000, zero `w17r reset req` lines in the entire log.
//!
//! THE FIX (leg-side, `vmm_smoke/src/linux_leg.rs` only): the LMA
//! fast reflect now holds only while vec's IDT gate resolves --
//! `w19_gate_state(vec) == W19Gate::Ok` keeps the prior
//! push-window probe + `Inject(vec)`; a dead gate falls through
//! to the shared delivery cascade the non-LMA path already runs
//! (BeyondLimit -> #GP stage -> gate 8 -> `W19Dlvry::Triple` ->
//! `w17r reset req triple` -> door -> commit). No kernel/src, ABI,
//! or reset-contract change -- the leg's deliverability model now
//! covers the guest's own triple door.
//!
//! CENSUS: the before-run log freezes the 4096-exit int3 loop;
//! the post-fix log carries `w17r reset req triple` -> `w17r reset
//! commit` -> boot-2 progression.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W23_SECOND_PASS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w23-second-pass.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.log";
    /// The pre-fix run under this lane -- committed beside the
    /// post-fix log; it freezes the int3-loop bound verbatim.
    const BEFORE_LOG: &str =
        "kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.before.log";

    /// The fix: inside `w19_deliver_verdict`'s LMA branch, the fast
    /// `Inject(vec)` reflect is gated on the vec's gate resolving
    /// (`w19_gate_state == Ok`); a dead gate falls through to the
    /// shared cascade that ends at `W19Dlvry::Triple`. The
    /// push-window probes and the CPL0 binding are unchanged.
    #[test]
    fn lma_reflect_gated_on_gate() {
        let leg = read_anchor(LEG);
        for needle in [
            "head arms no IDT proof",
            "fn w19_deliver_verdict(",
            "fn w19_gate_state(",
            "W19Dlvry::Triple",
            "return W19Dlvry::Inject(vec);",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
        // The gate consult sits inside the LMA branch ahead of the
        // push-window probe -- verbatim shape pin (whitespace
        // collapsed).
        let flat: String = leg.split_whitespace().collect();
        for needle in [
            "ifw19_gate_state(gmap,cr0,cr3,cr4,efer,idt_base,idt_limit,u64::from(vec))==W19Gate::Ok{ifletOk(rsp)=vcpu_reg_read(vcpu_cptr,VCPU_REG_RSP){",
        ] {
            assert!(flat.contains(needle), "linux_leg lost `{needle}`");
        }
    }

    /// The member-cover fix already merged upstream of this lane
    /// holds: 8 snap frames -> 4096-page cover, and the member
    /// parse refuses a member that would exceed it.
    #[test]
    fn snap_cover_is_full_member() {
        let leg = read_anchor(LEG);
        assert!(
            leg.contains("W19SB_SNAP_FRAMES: u64 = 8"),
            "linux_leg lost the 8-frame snap cover"
        );
    }

    /// The before/after evidence chain. BEFORE: the pre-fix run
    /// freezes the bound -- the guest asked for its triple door
    /// (`reboot: Restarting system` -> int3 under `idt=0x0+0x0`),
    /// the leg reflected the reported stage vec forever, and
    /// the w9 bound tripped
    /// at 0xffffffff812d0590 with zero `w17r reset req` lines.
    /// AFTER: the door fires (`w17r reset req triple`), the commit
    /// runs, and boot-2 progresses past the named retfq site.
    #[test]
    fn carrier_log_evidence() {
        let before = read_anchor(BEFORE_LOG);
        for needle in [
            "reboot: Restarting system",
            "w9 tight-loop bound: 4096 exits at rip=0xffffffff812d0590",
            "w9 halt: rip=0xffffffff812d0590",
            "idt=0x0+0x0",
            "snap=3540p",
        ] {
            assert!(before.contains(needle), "before log lost {needle}");
        }
        // The pre-fix run never armed the door: no reset request
        // may appear anywhere in it.
        assert!(
            !before.contains("w17r reset req"),
            "before log unexpectedly shows a reset request"
        );
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "reboot: Restarting system",
            "w19 dlvry v=0xd -> triple",
            "w17r reset req triple",
            "w17r reset commit",
        ] {
            assert!(log.contains(needle), "post-fix carrier log lost {needle}");
        }
        // Post-commit section: boot-2 runs end to end -- the member
        // restores in full (3540 pages), page 0 is pristine at
        // commit, the GDTR the retfq reads is the pristine
        // single-apply 0xed3010 (not the stale double-apply
        // 0x1da6010 of the pre-cover log), and boot-2 brings up
        // through the post-userspace bound window (the 8192-exit
        // streak freezes on boot-2's kernel-rip churn; the parked
        // nr=169 sys_reboot frame is boot-1's in-flight residue
        // off the stale slot table -- corrected under
        // F-W23PU-REV-3, never a boot-2 userspace crossing; the
        // virtio `No irq handler for 0.48` re-raise storm the
        // lane names honestly as the successor bound), and the
        // stage ledger + device drains close the run.
        let commit = log.find("w17r reset commit").expect("reset commit absent");
        let post = &log[commit..];
        for needle in [
            "w19sb member restored=3540p",
            "w22 page0 dirty=0b",
            "gdtr=0xed3010",
            "w15 post-userspace bound: 8192 kernel exits, last user rip=0x49d890",
            "No irq handler for 0.48",
            "w19sb done: resets=1 stage=console",
            "w14 done:",
            "w15net done:",
        ] {
            assert!(
                post.contains(needle),
                "post-commit section lost {needle} -- second-boot census incomplete"
            );
        }
    }

    /// Docs carry the root cause, the falsified-divergence verdict,
    /// and the fix.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w23-second-pass",
            "0x1da6010",
            "W19SB_SNAP_FRAMES",
            "idt_invalidate",
            "w19_gate_state",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w23-second-pass |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w23_second_pass\"",
            "\"| w23-second-pass |\"",
            "pub mod r_w23_second_pass;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w23-second-pass", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w23-second-pass/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w23_second_pass.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w23_second_pass;"));
        assert!(successor_admits("| w23-second-pass |"));
    }
}
