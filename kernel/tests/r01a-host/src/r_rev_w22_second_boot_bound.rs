//! Lane `rev-w22-second-boot-bound`: the hostile independent review
//! of `w22-second-boot-bound` (impl tip `b36072ba1`, landed on
//! `wave1/integration` first-parent before `5a0f1f77f`). Verdict:
//! **REVISE** -- 0 critical / 0 major / 2 minor / 2 notes.
//! Review doc
//! `kernel/logs/rev-w22-second-boot-bound/REVIEW-W22-SECOND-BOOT-BOUND.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! upstream bound's pre-fix bounce verbatim in both attempt logs
//! (`w21 efer wrmsr #GP val=0x0 rip=0x9a039` -> 4,096-exit same-rip
//! loop, `qual=0x1b7d98` the dead push fault, `w17r done: reqs=0
//! commit=0` no door) and the clean log's post-fix escalation chain
//! (`dlvry v=0xd -> triple` -> `reset req triple @exits=20581` ->
//! `commit n=1 gen=1`); the `w22_push_dead` CPL0-only gate that
//! really does refuse ring-3 (`(ar>>5)&3==0` -> skip -> Inject);
//! the page-0 cptr hole's fix at every mirror site
//! (`DOMAIN_PAYLOAD_WINDOW_BASE=1` in payload.rs, loader slot/first
//! bases + 4096-BASE bound, consumer `PAYLOAD_WINDOW_DATA_BASE`)
//! with the `pages-1..` carve-out really gone from `snap_restore`
//! (page 0 IS in the span: `member restored=2560p`); the honest
//! falsification (`w22 page0 dirty=0b` at commit) and the verified
//! real-byte probe (`ripb@0x100264=0x480xcb`); and the guest-side
//! residual (mid-instruction retfq #GP on a guest-authored
//! `[0x102066, cs=0x1]` frame inside the rambo-wiped span under a
//! guest-built all-zero runtime GDT + empty IDT -- the lea
//! arithmetic rbx=0x2c37000 -> 0x36c4340 != observed rsp=0x3a0eff0
//! proving a divergent second pass; silicon takes the same fault).
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the lane files:
//!
//! - `defect_m_w22sbb_rev1_carrier_record_pairs_log` -- the
//!   committed `.cmd.txt` records `iter1_log_sha256=63cd77ab...`
//!   but the committed `.log` sha256s `86019bb1b228...`; zero-
//!   duration timestamps, `/tmp/w22-run2` vs the sidecar's
//!   `/tmp/w22-run`, `terminal_marker=observed,exit_status=0` while
//!   the log ends mid `w9 g[7]` with no `w17r done`. The record
//!   does not verify the artifact it accompanies (class:
//!   F-W21AR-REV-1). FIXED: the recorded sha equals the committed
//!   log's sha256.
//! - `defect_m_w22sbb_rev2_push_dead_binds_push_site` -- the probe
//!   binds current rsp only: IST'd gates (vec 8 takes the LMA
//!   branch before the DF stage; Linux's DF is IST'd) push on the
//!   TSS's IST stack -- dead current rsp + live IST wrongly
//!   Triples a deliverable fault; `.unwrap_or(true)` arms the probe
//!   on a failed CS_AR read (fail-open toward escalation); the
//!   5-qword window misses the error-code slot at rsp-0x30 for
//!   code-carrying vectors (incl. the #GP class it was built for).
//!   FIXED: push-site discrimination present, frame-size-aware
//!   window, no probe arming on failed state read.
//! - `defect_n_w22sbb_rev3_exit_census_is_exits` -- "4,106 same-rip
//!   exits" is a string-count (all lines naming the rip); real
//!   `reason=0x0` exits at 0x100264 = 4,097 and the bound machinery
//!   censused `4096 exits`. Committed in doc, TRACK-U row, commit
//!   message. FIXED: the 4,106-as-exits figure is gone.
//! - `defect_n_w22sbb_rev4_row_census_matches_pins` -- the TRACK-U
//!   row carries `x7` in its title cell but "6 tests" in its tail;
//!   the pin file has 7 tests, all green. FIXED: the row stops
//!   asserting 6 tests while 7 exist.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER: &str = "init/src/loader.rs";
    const CONSUMER: &str = "vmm_smoke/src/boot/consumer.rs";
    const PAYLOAD: &str = "libveridian/src/payload.rs";
    const CARRIER_LOG: &str =
        "kernel/logs/w22-second-boot-bound/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str =
        "kernel/logs/w22-second-boot-bound/carrier-release.host-smp1-m768.cmd.txt";
    const ATTEMPT1_LOG: &str =
        "kernel/logs/w22-second-boot-bound/carrier-release.host-smp1-m768.attempt1.log";
    const ATTEMPT2_LOG: &str =
        "kernel/logs/w22-second-boot-bound/carrier-release.host-smp1-m768.attempt2.log";
    const LANE_DOC: &str = "docs/tracku/W22_SECOND_BOOT_BOUND.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w22-second-boot-bound.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w22_second_boot_bound.rs";
    const REVIEW_DOC: &str =
        "kernel/logs/rev-w22-second-boot-bound/REVIEW-W22-SECOND-BOOT-BOUND.md";
    const REV_DOC: &str = "docs/tracku/REV_W22_SECOND_BOOT_BOUND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w22-second-boot-bound.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// C-1: the pre-fix upstream bounce is verbatim in both attempt
    /// logs -- the wrmsr efer=0 #GP at rip=0x9a039 loops the
    /// delivery (qual=0x1b7d98 = the dead push fault 16 B below
    /// rsp=0x1b7da8) for 4,096 same-rip exits and the w17r census
    /// closes with `reqs=0 ... commit=0` -- no door. The clean
    /// log carries the fix's chain: dlvry v=0xd -> triple ->
    /// reset req -> commit n=1 gen=1.
    #[test]
    fn upstream_bounce_and_door_chain_verbatim() {
        for path in [ATTEMPT1_LOG, ATTEMPT2_LOG] {
            let log = read_anchor(path);
            for n in [
                "w21 efer wrmsr #GP val=0x0 rip=0x9a039",
                "w9 tight-loop bound: 4096 exits at rip=0x9a039 class=6",
                "w9 halt: rip=0x9a039 rsp=0x1b7da8 rflags=0x10046 if=0",
                "cr0=0x80050033 cr3=0x9c000 cr4=0x1126f0 efer=0xd01",
                "w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0",
            ] {
                assert!(log.contains(n), "{path} missing {n}");
            }
        }
        let a1 = read_anchor(ATTEMPT1_LOG);
        assert_eq!(
            count_lines(&a1, "rip=0x9a039 -> stop"),
            4097,
            "attempt1 same-rip exit census drifts"
        );
        let log = read_anchor(CARRIER_LOG);
        for n in [
            "w21 efer wrmsr #GP val=0x0 rip=0x9a039",
            "w19 dlvry v=0xd -> triple",
            "w17r reset req triple @exits=20581",
            "w17r reset commit n=1 @exits=20581 gen=1",
            "w19sb ram wiped=61488p",
        ] {
            assert!(log.contains(n), "carrier log missing {n}");
        }
    }

    /// C-2: `w22_push_dead` probes rsp-0x28..rsp-8 through the
    /// guest's own translation (`w19_walk3` with the live
    /// cr0/cr3/cr4/efer) and `Miss` -> `W19Dlvry::Triple` inside
    /// the LMA branch. The CPL0-only gate really refuses ring-3:
    /// `(ar>>5)&3==0` fails for dpl=3, the probe is skipped, and
    /// the branch returns `Inject(vec)` -- ring-3 deliveries push
    /// on TSS.rsp0, never the current rsp.
    #[test]
    fn push_dead_probe_and_cpl0_gate() {
        let leg = read_anchor(LEG);
        for n in [
            "fn w22_push_dead(gmap: &GpaMap, cr0: u64, cr3: u64, cr4: u64, efer: u64, rsp: u64) -> bool {",
            "for i in 1..=5u64 {",
            "rsp.wrapping_sub(i * 8)",
            "if efer & 0x400 != 0 {",
            "VCPU_SREG_CS_AR",
            "(ar >> 5) & 3 == 0",
            "w22_push_dead(gmap, cr0, cr3, cr4, efer, rsp)",
            "return W19Dlvry::Triple;",
            "return W19Dlvry::Inject(vec);",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        // The probe only returns Triple when cpl0 holds: the
        // `&&` binds the gate before the walk.
        let idx = leg
            .find("if cpl0 && w22_push_dead(gmap, cr0, cr3, cr4, efer, rsp)")
            .expect("the CPL0 gate no longer binds the probe");
        // The Triple arm lives inside the LMA branch: the call
        // site's window carries the CPL0 comment, `efer & 0x400`,
        // and `W19Dlvry::Triple` -> `Inject(vec)` below.
        let slice = &leg[idx - 1600..idx + 600];
        assert!(
            slice.contains("if efer & 0x400 != 0")
                && slice.contains("W19Dlvry::Triple")
                && slice.contains("W19Dlvry::Inject(vec)"),
            "LMA branch lost the push_dead -> Triple arm"
        );
    }

    /// C-3: the page-0 cptr hole fix is committed at every mirror
    /// site -- base 1 in payload.rs, loader slot/first bases plus
    /// the 4096-BASE bound, the consumer's PAYLOAD_WINDOW_DATA_BASE
    /// mirror with contiguity + initrd offset, the leg's commit
    /// passing `kernel_member.first_slot` as the window offset,
    /// and `snap_restore` spanning every snapshotted page (the
    /// `pages-1..` carve-out really removed -- page 0 IS in the
    /// span via the real flat alias).
    #[test]
    fn member_page0_hole_closed_all_mirrors() {
        let payload = read_anchor(PAYLOAD);
        assert!(
            payload.contains("pub const DOMAIN_PAYLOAD_WINDOW_BASE: u64 = 1;"),
            "payload.rs DOMAIN_PAYLOAD_WINDOW_BASE != 1"
        );
        let loader = read_anchor(LOADER);
        for n in [
            "let mut slot = libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE;",
            "let mut first = libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE;",
            "if total_pages > 4096 - libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE {",
        ] {
            assert!(loader.contains(n), "loader.rs missing {n}");
        }
        let consumer = read_anchor(CONSUMER);
        for n in [
            "pub const PAYLOAD_WINDOW_DATA_BASE: u64 = 1;",
            "let mut end_slot = PAYLOAD_WINDOW_DATA_BASE;",
            "initrd_first_slot: kernel_pages + PAYLOAD_WINDOW_DATA_BASE,",
        ] {
            assert!(consumer.contains(n), "consumer.rs missing {n}");
        }
        let leg = read_anchor(LEG);
        for n in [
            "kernel_member.first_slot,",
            "gmap.mem_base = KERNEL_GPA as u64;",
            "fn w19sb_snap_restore(snap_pages: u64)",
            "snap_pages as usize * 4096,",
            "fn w22_page0_dirty()",
            "w22 page0 dirty=",
        ] {
            assert!(leg.contains(n), "linux_leg.rs missing {n}");
        }
        // The carve-out is really gone: no `snap_pages - 1` /
        // `pages-1` span survives in the restore body.
        let idx = leg
            .find("fn w19sb_snap_restore(snap_pages: u64)")
            .expect("snap_restore gone");
        let body = &leg[idx..idx + 900];
        assert!(
            !body.contains("snap_pages - 1") && !body.contains("pages - 1"),
            "a pages-1 carve-out survives in snap_restore"
        );
    }

    /// C-4: the residual bound is guest-side and silicon-faithful.
    /// The census freezes a mid-instruction retfq #GP: page-0 probe
    /// reads real bytes (`ripb@0x100264=0x480xcb`), the frame is
    /// guest-authored inside the rambo-wiped span
    /// (`stk@0x3a0eff0` -> [0x102066, cs=0x1]) under a guest-built
    /// all-zero runtime GDT (`gdt@0x1da6010` all zero, `gdtr=
    /// 0x1da6010/0x2f`, `idtr=0x0/0x0`); the exit census is honest:
    /// 4,097 real `reason=0x0` exits at the faulting rip.
    #[test]
    fn residual_bound_guest_side_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        for n in [
            "w19sb member snap=2560p TRUNC",
            "w22 page0 dirty=0b",
            "w19sb member restored=2560p",
            "ripb@0x100264=0x480xcb",
            "gdt@0x1da6010>0x1da6010=0x00x00x00x00x00x00x00x0",
            "stk@0x3a0eff0>0x3a0eff0=0x660x20x100x00x00x00x00x0",
            "w19sb regs rax=0x100266 rbx=0x2c37000 rcx=0xc0000080 rdx=0x0 rfl=0x10002",
            "gdtr=0x1da6010/0x2f idtr=0x0/0x0",
            "w9 tight-loop bound: 4096 exits at rip=0x100264 class=6",
            "w9 halt: rip=0x100264 rsp=0x3a0eff0 rflags=0x10002 if=0",
            "w9 halt: cr0=0x80050033 cr3=0x3a2a000 cr4=0x2020 efer=0x500 idt=0x0+0x0 cs_ar=0xa09b",
        ] {
            assert!(log.contains(n), "carrier log missing {n}");
        }
        // Exit-count integrity: 4,097 real exits; 4,106 is every
        // line naming the rip (probes + bound + halt included).
        assert_eq!(
            count_lines(&log, "rip=0x100264 -> stop"),
            4097,
            "same-rip exit census drifts"
        );
        assert_eq!(
            count_lines(&log, "rip=0x100264"),
            4106,
            "rip-string census drifts"
        );
        // The falsification is honest: exactly one commit census
        // in the clean log, page-0 clean at commit.
        assert_eq!(count_lines(&log, "w22 page0 dirty"), 1);
        assert_eq!(count_lines(&log, "w17r reset commit"), 1);
    }

    /// C-5: rev-lane bookkeeping -- the report, evidence slices,
    /// REV doc, sidecar, TRACK-U END row, lib.rs MODS/ROWS/END
    /// admits, and .gitignore negation all exist and name this
    /// lane.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w22-second-boot-bound/evidence-slices.log",
            REV_DOC,
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_w22_second_boot_bound\""));
        assert!(lib.contains("| w22-second-boot-bound-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w22-second-boot-bound-rev |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w22-second-boot-bound/"),
            ".gitignore missing rev log negation"
        );
        // The impl pin file carries 7 tests.
        let pin = read_anchor(IMPL_PIN);
        assert!(pin.matches("fn ").count() >= 7, "impl pin count drifted");
    }

    /// F-W22SBB-REV-1 (m): the committed `.cmd.txt` does not
    /// describe the committed log -- `iter1_log_sha256` records
    /// `63cd77ab261b...` while the committed `.log` sha256s
    /// `86019bb1b228...`, timestamps claim zero duration, the
    /// command names `/tmp/w22-run2` where the sidecar names
    /// `/tmp/w22-run`, and `iter1_terminal_marker=observed` +
    /// `exit_status=0` while the log ends mid `w9 g[7]` with no
    /// `w17r done`. Same class as F-W21AR-REV-1. FIXED state: the
    /// recorded sha256 equals the committed log's sha256.
    #[test]
    fn defect_m_w22sbb_rev1_carrier_record_pairs_log() {
        let cmd = read_anchor(CARRIER_CMD);
        assert!(
            cmd.contains(
                "iter1_log_sha256=\
                 86019bb1b228c882271d4a712fad67d2dd7a5aef4bce9\
                 43ded2eddc8caff465f"
            ),
            "the committed .cmd.txt's iter1_log_sha256 does not \
             match sha256 of the committed .log (record names \
             w22-run2, committed log is a different run)"
        );
    }

    /// F-W22SBB-REV-2 (m): `w22_push_dead` binds the push site to
    /// the current rsp only -- the LMA branch runs before the
    /// vec==8 stage, so a reflected #DF probes the wrong stack
    /// when the guest's IDT gates it on IST (Linux does): dead
    /// current rsp + live IST stack -> wrongly Triples a
    /// deliverable fault. `.unwrap_or(true)` arms the probe on a
    /// failed CS_AR read (fail-open toward escalation). The
    /// 5-qword window misses the error-code slot at rsp-0x30 for
    /// code-carrying vectors. FIXED state: the LMA branch
    /// discriminates the delivery's push site (vec excluded or
    /// IST decoded), the window covers the code frame (6 qwords /
    /// 0x30 / vector-aware), and a failed CS_AR read does not arm
    /// the probe.
    #[test]
    fn defect_m_w22sbb_rev2_push_dead_binds_push_site() {
        let leg = read_anchor(LEG);
        let idx = leg
            .find("if cpl0 && w22_push_dead(gmap, cr0, cr3, cr4, efer, rsp)")
            .expect("the probe arm no longer binds the gate");
        let slice = &leg[idx - 1600..idx + 600];
        assert!(
            !slice.contains("unwrap_or(true)"),
            "the probe still arms on a failed CS_AR read \
             (fail-open toward Triple)"
        );
        assert!(
            slice.contains("vec != 8") || slice.contains("ist") || slice.contains("IST"),
            "the probe still binds current rsp for every LMA \
             delivery -- an IST'd gate (e.g. Linux's #DF) pushes \
             on the TSS's IST stack and must not be probed at rsp"
        );
        let fidx = leg.find("fn w22_push_dead").expect("w22_push_dead gone");
        let body = &leg[fidx..fidx + 1200];
        assert!(
            body.contains("1..=6") || body.contains("0x30") || body.contains("code_carry"),
            "the probe window still misses the error-code slot at \
             rsp-0x30 for code-carrying vectors (incl. #GP)"
        );
    }

    /// F-W22SBB-REV-3 (n): "4,106 same-rip exits" is a
    /// string-count -- 4,106 lines NAME rip=0x100264 but only
    /// 4,097 are `reason=0x0` exits (the bound machinery itself
    /// censused `4096 exits`). Committed in the impl doc, the
    /// TRACK-U row, and the commit message. FIXED state: the
    /// 4,106-as-exits figure is gone from both ledger surfaces.
    #[test]
    fn defect_n_w22sbb_rev3_exit_census_is_exits() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("4,106"),
            "impl doc still claims 4,106 same-rip exits (real: \
             4,097 exits; the string census is not the exit census)"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w22-second-boot-bound |"))
            .expect("no w22-second-boot-bound row");
        assert!(
            !row.contains("4,106"),
            "TRACK-U row still claims 4,106 same-rip exits"
        );
    }

    /// F-W22SBB-REV-4 (n): the TRACK-U row's title cell says
    /// `w22-second-boot-bound: x7` while its tail says "doc +
    /// bookkeeping; 6 tests" -- the pin file carries 7 tests, all
    /// green; the row's own census disagrees with itself. FIXED
    /// state: the row stops asserting 6 tests while 7 exist.
    #[test]
    fn defect_n_w22sbb_rev4_row_census_matches_pins() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w22-second-boot-bound |"))
            .expect("no w22-second-boot-bound row");
        assert!(
            !row.contains("6 tests"),
            "TRACK-U row still asserts '6 tests' while the pin \
             file carries 7 green tests (title cell itself says x7)"
        );
    }
}
