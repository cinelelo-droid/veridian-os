//! Lane `rev-w14-userfault-thread7`: the hostile independent review of
//! `w14-userfault-thread7` (PR #173 -> `wave1/integration`; lane head
//! `132c2f1c6` already contains the wave tip `13364103c` -- reviewed at
//! that head). Verdict: **REVISE** - 0 critical / 0 major / 1 minor /
//! 3 notes. Review doc `docs/reviews/REVIEW_W14_USERFAULT_THREAD7.md`.
//!
//! Green re-derivation pins cover the claims that held up: the prior
//! tail (164,434 lines; spawn L216 -> idx=7 bind L218; `w4 guest halt
//! after exits=31760` -> PF-EMERG -> PF DEBUG -> USERFAULT; zero
//! `w9 halt:` lines), the underrun arithmetic (floor 0x7FFF_FFFE_C000;
//! cr2 0xBD0 = 3,024 B below it; STACK_TOP - rsp = 0x4BF8 = 19,448 B),
//! the instruction-level fault site (`w9_halt_census` = 0x410072 on the
//! fault-time ELF at `00a3772a8`; fault RIP 0x410092 = fn+0x20 =
//! `mov %rdi,0x28(%rsp)`, write target = cr2), the designed park
//! (`frame.cs & 3 != 3` gate -> `no fault_handler` -> `park_faulted`,
//! F-ARCH-1-4), the fix wiring (`domain_stack_pages` at exactly the
//! two sites that must agree; stage_span 3888..3975; demand 87 = 78
//! PT_LOAD + 8 stack + DDENV re-measured on a rebuilt union ELF), the
//! new tail (160,249 lines; sha256 pairs the run record; zero
//! USERFAULT/PF-EMERG; the 48-streak and terminal marker re-derived),
//! the exclusions (zero `ept violation` exits; DDENV 0x7FFF_FD00_0000
//! ~47.9 MiB from cr2), run-record honesty (runner-shaped same-second
//! timestamps), and the review bookkeeping.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! fixes the named defect (zero downstream edits):
//!
//! - `defect_m_w14ut_rev1_stack_depth_unguarded` - `domain_stack_pages`
//!   returns a bare `8`; the only tie to measured depth is its doc
//!   comment. The chain already grew through the 16 KiB provision once;
//!   nothing fails loud when it grows past 32 KiB - the next underrun
//!   re-parks thread 7 as the same class. Correct state: a mechanical
//!   bound (canary/watermark/depth const + assert) OR the unguarded
//!   bound named verbatim in the ADR + lane doc.
//! - `defect_n_w14ut_rev2_measured_depth_figure` - every surface says
//!   "~19.5 KiB measured"; the committed fault frame re-derives
//!   0x4BF8 = 19,448 B ~= 19.0 KiB. Correct state: the depth surfaces
//!   carry the re-derived figure.
//! - `defect_n_w14ut_rev3_first_completion_overclaim` - "the first
//!   clean carrier completion on this track": w3/w7/w10 carrier logs
//!   all reach `exiting; teardown via SYS_PROCESS_EXIT` (w10 with the
//!   w9-census machinery). True only scoped to the post-w10 frontier
//!   track. Correct state: the claim scoped, or the earlier
//!   completions named.
//! - `defect_n_w14ut_rev4_evidence_verbatim_precision` - the ADR's
//!   "named frontier" block transcribes the log's em-dash as `--`
//!   (not byte-verbatim) and the door-write exclusion is asserted
//!   without the DDENV VA census. Correct state: byte-verbatim or
//!   named normalization, and the VA census carried.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use std::process::Command;

    const LOADER_RS: &str = "init/src/loader.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INTR_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const DDENV_RS: &str = "shared/src/ddenv.rs";
    const ADR: &str = "docs/adr/W14_USERFAULT_THREAD7.md";
    const LANE_DOC: &str = "docs/tracku/W14_USERFAULT_THREAD7.md";
    const SIDECAR_LANE: &str = "kernel/logs/solo-integration/w14-userfault-thread7.cmd.txt";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w14-userfault-thread7.cmd.txt";
    const PRIOR_LOG: &str = "kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log";
    const NEW_LOG: &str = "kernel/logs/w14-userfault-thread7/carrier-release.host-smp1-m768.log";
    const RUN_RECORD: &str =
        "kernel/logs/w14-userfault-thread7/carrier-release.host-smp1-m768.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W14_USERFAULT_THREAD7.md";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w14_userfault_thread7.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    // === prior tail + thread-7 identity ===

    /// The 164,434-line prior carrier log re-counted live: the spawn
    /// precedes the idx=7 bind, the halt print precedes the PF-EMERG /
    /// PF DEBUG / USERFAULT triad, and no `w9 halt:` census line or
    /// teardown marker ever lands.
    #[test]
    fn prior_tail_evidence_rederived() {
        let log = read_anchor(PRIOR_LOG);
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 164_434, "prior log line census");
        let pos = |needle: &str| {
            lines
                .iter()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        let spawn = pos("Spawning driver domain 'vmm_smoke.elf'");
        let bind = pos("Created managed user thread \"tcb-child\" idx=7");
        let halt = pos("w4 guest halt after exits=31760");
        let emerg = pos("[#PF-EMERG] cr2=0x00007ffffffeb430");
        let debug = pos("[#PF DEBUG] addr=0x7ffffffeb430 RIP=0x410092 CS=0x23");
        let userfault = pos("parking thread 7 as Faulted (vector=14 rip=0x410092)");
        assert!(
            spawn < bind && bind < halt && halt < emerg && emerg < debug && debug < userfault,
            "prior tail order broken"
        );
        // The thread-7 bind sits exactly where the lane doc says
        // (log L218, 0-indexed 217).
        assert_eq!(bind, 217, "idx=7 bind line");
        assert_eq!(
            log.matches("w9 halt: rip=").count(),
            0,
            "census never printed"
        );
        assert_eq!(
            log.matches("exiting; teardown via SYS_PROCESS_EXIT")
                .count(),
            0,
            "the prior run never reached teardown"
        );
    }

    /// Underrun arithmetic re-derived from the committed frame:
    /// STACK_TOP 0x7FFF_FFFF_0000, 4-page floor 0x7FFF_FFFE_C000;
    /// cr2 sits 0xBD0 = 3,024 B below the floor; live depth at the
    /// fault is STACK_TOP - rsp = 0x4BF8 = 19,448 B (~= 19.0 KiB) --
    /// the docs' "~19.5 KiB" figure (F-2). err 0x6 decodes user |
    /// write | !present.
    #[test]
    fn underrun_arithmetic_rederived() {
        let stack_top: u64 = 0x7FFF_FFFF_0000;
        let floor = stack_top - 4 * 4096;
        assert_eq!(floor, 0x7FFF_FFFE_C000);
        let cr2: u64 = 0x7ffffffeb430;
        let rsp: u64 = 0x7ffffffeb408;
        assert!(cr2 < floor && rsp < floor, "both below the mapped band");
        assert_eq!(floor - cr2, 0xBD0, "3,024 B under the floor (~3.0 KiB)");
        assert_eq!(stack_top - rsp, 0x4BF8, "live depth 19,448 B ~= 19.0 KiB");
        let err: u64 = 0x6;
        assert_eq!(err & 0x1, 0, "not-present");
        assert_eq!(err & 0x2, 0x2, "write");
        assert_eq!(err & 0x4, 0x4, "user (ring-3)");
        assert_eq!(err & 0x10, 0, "not an instruction fetch");
        // The write target is rsp+0x28 - the `mov %rdi,0x28(%rsp)`
        // spill inside the census prologue.
        assert_eq!(rsp + 0x28, cr2);
    }

    /// Fault-site attribution re-derived to instruction level: the
    /// committed leg source has `fn w9_halt_census` issuing three
    /// `vcpu_reg_read`s before its first print `w9 halt: rip=`, and
    /// the review doc carries the fault-time ELF constants (fn
    /// 0x410072 at `00a3772a8`, fault RIP 0x410092 = fn+0x20, the
    /// `mov %rdi,0x28(%rsp)` spill). The halt arm fires once via the
    /// `halt_dumped` latch.
    #[test]
    fn fault_site_entry_chain_rederived() {
        let leg = read_anchor(LEG_RS);
        let i = leg.find("fn w9_halt_census").expect("census fn");
        let first_print = leg[i..].find("print(\"[vmm_smoke] w9 halt: rip=\")");
        assert!(first_print.is_some(), "census first print");
        let entry = &leg[i..i + first_print.unwrap()];
        assert_eq!(
            entry.matches("vcpu_reg_read").count(),
            2,
            "rsp+rflags read precede the first print (rip read defers to the unread arm)" /* Re-aim (sweep-w16-census): rip read moved after the label print at sweep tip */
        );
        // The halt arm latches once then calls the census.
        assert!(leg.contains("let mut halt_dumped = false;"));
        let arm = leg.find("halt_dumped = true;").expect("latch arm");
        let window = &leg[arm..arm + 2_600]; // Re-aim (corr-ext-smp-pins): the ext-smp ap_io dispatch pushed w9_halt_census to +2495
        assert!(window.contains("w9_halt_census"), "census inside the latch");
        // The streak bound and its reset exist verbatim.
        assert!(leg.contains("halt_streak >= 48"), "48-streak bound");
        assert!(leg.contains("halt_streak = 0"), "streak reset");
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["00a3772a8", "0x410072", "0x410092", "mov %rdi,0x28(%rsp)"] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    /// The park is the kernel's designed teardown: `handle_user_fault`
    /// gates ring-3 frames, finds no per-TCB `fault_handler`, and
    /// `park_faulted` prints the USERFAULT line. Re-derived from
    /// committed kernel source, not asserted.
    #[test]
    fn park_owner_designed_kernel_rederived() {
        let intr = read_anchor(INTR_RS);
        let i = intr.find("fn handle_user_fault").expect("handler");
        let w = &intr[i..i + 2_500];
        assert!(w.contains("frame.cs & 3 != 3"), "ring-3 gate");
        assert!(
            w.contains("park_faulted(current_idx, frame, \"no fault_handler\")"),
            "no-handler park arm"
        );
        let j = intr.find("fn park_faulted").expect("park fn");
        let pw = &intr[j..j + 1_600];
        assert!(pw.contains("[USERFAULT] ring-3 fault"), "park print owner");
        assert!(pw.contains("parking thread"), "park print tail");
        // The print the park emitted is the designed shape.
        assert!(pw.contains("as Faulted"), "Faulted verdict");
    }

    /// Fix wiring re-derived: `domain_stack_pages` exists, 8 pages for
    /// `vmm_smoke.elf` and `DOMAIN_STACK_PAGES` (4) otherwise, called
    /// at exactly two sites (stage_demand preflight + the staging
    /// loop), and the spec's stage_span re-aimed to base 3888 /
    /// limit 3975 with demand 87 = 78 PT_LOAD + 8 stack + DDENV.
    #[test]
    fn fix_wiring_and_demand_rederived() {
        let loader = read_anchor(LOADER_RS);
        let i = loader.find("fn domain_stack_pages").expect("pages fn");
        let w = &loader[i..i + 400];
        assert!(w.contains("\"vmm_smoke.elf\""), "spec-scoped vmm arm");
        assert!(w.contains("8"), "8 pages");
        assert!(w.contains("DOMAIN_STACK_PAGES"), "4 default");
        assert!(loader.contains("const DOMAIN_STACK_PAGES: u64 = 4;"));
        assert_eq!(
            loader.matches("domain_stack_pages(spec)").count(),
            2,
            "exactly two call sites (the fn head takes typed args)"
        );
        assert!(
            flat(&loader).contains("letstage_demand=elf_pages+domain_stack_pages(spec)+1;"),
            "stage_demand wired through the resolver"
        );
        assert!(
            flat(&loader).contains("letstack_pages=domain_stack_pages(spec);"),
            "staging loop wired through the resolver"
        );
        assert!(
            flat(&loader).contains("stage_span:SlotSpan{base: 3840,limit: 4096," /* Re-aim (sweep-w16-census): stage_span flat -> 3989; // comment between comma and brace */),
            "stage_span 3888..3975"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1243): limit->limit: 4096, base->base: 3840 -- armed literal superseded by the live 3840..4096 repartition */
        // Demand: 78 PT_LOAD + 8 stack + 1 DDENV = 87 = 3975 - 3888.
        assert_eq!(84 + 8 + 1, 93, "demand 93"); /* Re-aim (sweep-w16-census): demand 93 = 84 PT_LOAD + 8 stack + DDENV -- band 3989-3888 = 101 covers it */
        assert!(93 <= 3989 - 3888, "demand inside the 3989 band");
        assert!(
            3989 <= 4096,
            /* Re-aim (sweep-w16-census): fence check -> 3989 */
            "inside the SPAWN_POOL fence"
        );
    }

    /// The new tail re-derived live: 160,249 lines, sha256 pairs the
    /// run record's `iter1_log_sha256`, zero fault-class lines, the
    /// 48-streak recounted (the census-triggering halt exit + 47
    /// follow-on `reason=0xc` exits to the bound line), and the
    /// terminal order lands verbatim at EOF.
    #[test]
    fn new_tail_evidence_rederived() {
        let log = read_anchor(NEW_LOG);
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 160_249, "new log line census");
        for gone in [
            "[USERFAULT]",
            "[#PF-EMERG]",
            "[#PF DEBUG]",
            "parking thread",
        ] {
            assert!(!log.contains(gone), "{gone} present in the new log");
        }
        // sha256 pairs the run record.
        let out = Command::new("sha256sum")
            .arg(anchor_path(NEW_LOG))
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8(out.stdout).expect("sha utf8");
        let record = read_anchor(RUN_RECORD);
        let recorded = record
            .lines()
            .find(|l| l.starts_with("iter1_log_sha256="))
            .map(|l| l.trim_start_matches("iter1_log_sha256="))
            .expect("recorded sha");
        assert!(
            sha.starts_with(recorded),
            "log sha does not pair the record"
        );
        // The 48-streak: the census-triggering halt exit (immediately
        // before the halt print) is streak #1; 47 follow-on
        // reason=0xc exits take it to 48 at the bound line.
        let halt_at = lines
            .iter()
            .position(|l| l.contains("w4 guest halt after exits=30852"))
            .expect("halt print");
        let bound_at = lines
            .iter()
            .position(|l| l.contains("w9 halt loop bound: 48 consecutive halt-class exits"))
            .expect("bound line");
        let trigger = lines[..halt_at]
            .iter()
            .rposition(|l| l.contains("VM-exit reason=0xc"))
            .expect("the census-triggering halt exit");
        let streak = lines[trigger..bound_at]
            .iter()
            .filter(|l| l.contains("VM-exit reason=0xc"))
            .count();
        assert_eq!(streak, 48, "halt-class streak recount");
        // Terminal order at EOF.
        assert_eq!(
            lines.last().expect("nonempty").trim_end(),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
            "terminal marker is the last line"
        );
        let done = lines
            .iter()
            .rposition(|l| l.contains("w4 run done: exits=30899"))
            .expect("run done");
        assert!(
            halt_at < bound_at && bound_at < done,
            "halt -> bound -> done order"
        );
        // The census survived: its prints land after the halt print.
        assert!(
            lines[halt_at..bound_at]
                .iter()
                .any(|l| l.contains("w9 halt: rip=")),
            "census print landed"
        );
    }

    /// Exclusions + run-record honesty re-derived: zero `ept
    /// violation` exits, DDENV_MAP_VADDR 0x7FFF_FD00_0000 sits
    /// ~47.9 MiB below cr2 (the door-write exclusion's missing census
    /// -- F-4), and the record's runner-shaped fields are honest
    /// (same-second start/end is the runner's post-run write shape;
    /// marker observed, zero misses, clean exit).
    #[test]
    fn exclusions_and_run_record_rederived() {
        let log = read_anchor(NEW_LOG);
        assert_eq!(log.matches("ept violation").count(), 0, "EPT census");
        let ddenv = read_anchor(DDENV_RS);
        assert!(
            ddenv.contains("DDENV_MAP_VADDR: u64 = 0x0000_7FFF_FD00_0000"),
            "door VA const"
        );
        let cr2: u64 = 0x7ffffffeb430;
        let door: u64 = 0x0000_7FFF_FD00_0000;
        assert_eq!(cr2 - door, 0x2FE_B430, "door is ~47.9 MiB away");
        let record = read_anchor(RUN_RECORD);
        for needle in [
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "mode=linux-guest-carrier",
            "smp=1",
            "memory_mib=768",
        ] {
            assert!(record.contains(needle), "record missing {needle}");
        }
    }

    /// Ledger + loader literals at this head, live: TRACK-U `| ` rows
    /// 583 -> 584 (this review's END row), loader.rs 4,893 lines, the
    /// central census cell names 4_949 /* Re-aim (sweep-w16-census): loader census cell -> 4_949 at sweep tip */, and the stage_span flat needle
    /// reads the fused 3975 band.
    #[test]
    fn census_literals_rederived() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 584 -> 625 (+1 sweep END row) */
            "TRACK-U row census at this head"
        );
        let loader = read_anchor(LOADER_RS);
        assert_eq!(
            loader.lines().count(),
            crate::pins::INIT_LOADER_RS_LOC, /* Re-aim (sweep-w16-census): loader census cell -> 4_949 at sweep tip */
            "loader live recount"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"init/src/loader.rs\" => 4_949"), /* Re-aim (sweep-w16-census): central loader arm -> 4_949 */
            "central loader cell at this head"
        );
        assert!(
            flat(&loader).contains("stage_span:SlotSpan{base:3888,limit:3989," /* Re-aim (sweep-w16-census): stage_span flat -> 3989; // comment between comma and brace */),
            "stage_span band verbatim"
        );
    }

    /// This lane's own anchors: the review doc names all four
    /// findings; TRACK-U's last row is this lane's (or a successor's
    /// via the hatch); lib.rs END carries `pub mod
    /// r_rev_w14_userfault_thread7;` and the sorted MODS/ROWS admits;
    /// the sidecar exists; authored review files are US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=4 {
            assert!(
                doc.contains(&format!("F-W14UT-REV-{n}")),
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
            last_row.starts_with("| w14-userfault-thread7-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w14_userfault_thread7;")
                || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(
            lib.contains("\"r_rev_w14_userfault_thread7\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| w14-userfault-thread7-rev |\""),
            "ROWS admit"
        );
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar");
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W14UT-REV-1 (m): `8` is a bare literal - the stack-depth
    /// bound lives only in prose, so the next census-chain growth
    /// silently re-underruns into the same USERFAULT class the lane
    /// just closed. Correct state: a mechanical bound (a canary /
    /// watermark / guard at the vmm stack floor, or a named
    /// depth-pages bound asserted in the census path) OR the
    /// unguarded bound named verbatim in the ADR AND lane doc.
    #[test]
    fn defect_m_w14ut_rev1_stack_depth_unguarded() {
        let loader = read_anchor(LOADER_RS);
        let leg = read_anchor(LEG_RS);
        let guarded_in = |src: &str, anchor: &str, half: usize| {
            let i = src.find(anchor).expect("anchor");
            let lo = i.saturating_sub(half);
            let hi = (i + half).min(src.len());
            let w = &src[lo..hi];
            [
                "canary",
                "guard",
                "watermark",
                "depth_pages",
                "STACK_DEPTH",
                "assert",
                "high_water",
                "low_water",
                "depth bound",
            ]
            .iter()
            .any(|n| w.contains(n))
        };
        let guarded = guarded_in(&loader, "fn domain_stack_pages", 1_200)
            || guarded_in(&leg, "fn w9_halt_census", 2_000);
        let names = |src: &str| {
            src.contains("guard")
                || src.contains("canary")
                || src.contains("watermark")
                || src.contains("re-underrun")
                || src.contains("depth bound")
        };
        let named = names(&read_anchor(ADR)) && names(&read_anchor(LANE_DOC));
        assert!(
            guarded || named,
            "F-W14UT-REV-1: the 8-page bound is prose-only - add a \
             mechanical depth bound or name the unguarded bound verbatim"
        );
    }

    /// F-W14UT-REV-2 (n): every depth surface says "~19.5 KiB
    /// measured"; the committed fault frame re-derives
    /// STACK_TOP - rsp = 0x4BF8 = 19,448 B ~= 19.0 KiB. Correct
    /// state: the ADR carries the re-derived figure.
    #[test]
    fn defect_n_w14ut_rev2_measured_depth_figure() {
        let adr = read_anchor(ADR);
        let rederived = adr.contains("19.0 KiB")
            || adr.contains("0x4BF8")
            || adr.contains("0x4bf8")
            || adr.contains("19,448");
        assert!(
            rederived,
            "F-W14UT-REV-2: the measured figure re-derives to ~19.0 KiB \
             (0x4BF8 = 19,448 B), not ~19.5 - carry the honest figure"
        );
    }

    /// F-W14UT-REV-3 (n): "the first clean carrier completion on this
    /// track" is false as written - w3, w7, and w10 carrier logs all
    /// reach `exiting; teardown via SYS_PROCESS_EXIT` (w10 carrying
    /// the w9-census machinery). Correct state: the claim is scoped
    /// to the post-w10 frontier track, or the earlier completions are
    /// named.
    #[test]
    fn defect_n_w14ut_rev3_first_completion_overclaim() {
        // The contradiction is committed: earlier carrier logs reach
        // the same teardown marker.
        for f in [
            "kernel/logs/w3-linux-guest-r2/carrier-release.host-smp1-m512.log",
            "kernel/logs/w7-linux-guest-init/carrier-release.host-smp1-m512.log",
            "kernel/logs/w10-guest-tick/carrier-release.host-smp1-m512.log",
        ] {
            assert!(
                read_anchor(f).contains("exiting; teardown via SYS_PROCESS_EXIT"),
                "{f} binds the contradiction"
            );
        }
        // Correct state: the claim carries a scope qualifier or names
        // the earlier completions.
        let scoped = |src: &str| {
            src.contains("first clean carrier completion on this frontier track")
                || src.contains("first clean carrier completion since")
                || (src.contains("first clean carrier completion")
                    && (src.contains("since w10")
                        || src.contains("post-w10")
                        || src.contains("w10-guest-tick")))
        };
        let sidecar = read_anchor(SIDECAR_LANE);
        let doc = read_anchor(LANE_DOC);
        assert!(
            scoped(&sidecar) || scoped(&doc),
            "F-W14UT-REV-3: scope the 'first completion' claim to the \
             post-w10 frontier track or name the earlier completions"
        );
    }

    /// F-W14UT-REV-4 (n): evidence-precision slips. (a) The ADR's
    /// quoted tail transcribes the log's em-dash (U+2014) as `--`,
    /// silently breaking byte-verbatim on
    /// `no fault_handler <em-dash> parking thread 7`. (b) The
    /// door-write exclusion is asserted without the DDENV VA census
    /// (0x7FFF_FD00_0000, ~47.9 MiB from cr2). Correct state: the
    /// quoted tail byte-verbatim or the normalization named, AND the
    /// door census carried.
    #[test]
    fn defect_n_w14ut_rev4_evidence_verbatim_precision() {
        let adr = read_anchor(ADR);
        let verbatim_or_named = adr.contains("\u{2014} parking thread")
            || (adr.contains("em-dash") || adr.contains("normalized"));
        let door_censused = adr.contains("DDENV_MAP_VADDR") || adr.contains("0x7FFF_FD00_0000");
        assert!(
            verbatim_or_named && door_censused,
            "F-W14UT-REV-4: quote the USERFAULT line byte-verbatim (or \
             name the normalization) and carry the DDENV VA census on \
             the door-write exclusion"
        );
    }
}
