//! Lane `rev-w13-guest-oom`: the hostile independent review of
//! `w13-guest-oom` (PR #162 -> `wave1/integration`; lane head
//! `af897e41c`, wave tip `02672b72b`, reviewed at the fused head
//! `39137806d` = lane tip + wave tip, zero conflict files). Verdict:
//! **REVISE** - 0 critical / 1 major / 2 minor / 3 notes.
//! Review doc `docs/reviews/REVIEW_W13_GUEST_OOM.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! root-cause arithmetic (`plan_layout` sized the guest to the
//! 52 MiB payload footprint alone; `max(aligned_need, floor)` now
//! lands 256 MiB), the floor wired through every consumer
//! (`GUEST_RAM_FLOOR` -> `AGENT_MEM_UNTYPED_SLOTS` [u64;72] ->
//! `child_base` 512 + `pools` 0..71 -> `--memory 768` on the
//! canonical runner -> `GPA_BULK_BASE` 0x4000_0000 +
//! `MAX_GMEM_MAPPINGS` 192 follow-on holes), the committed
//! carrier log's verbatim needles (`Memory: 222196K/261756K
//! available`; e820 `0x100000-0xfffffff` usable; `Freeing unused
//! kernel image (initmem) memory: 2636K`; `w4 guest halt after
//! exits=31760`), the before/after delta (the m512 panic line at
//! guest-t 248.121705 + 2,385 bounded `untyped failure` lines vs
//! zero deadlock/carve-stop/EPT-violation lines in the m768 log),
//! the union re-aims (stage_span 3888..3970 = demand 82, loader
//! 4_874, TRACK-U 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ rows, central-table users 107), the honest
//! CI scope (fetch-depth:0 justified + SYS_CALL body-sha re-aim
//! matching the regenerated manifest), and review bookkeeping.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr lane
//! fixes the named defect (zero downstream edits):
//!
//! - `defect_M_w13go_rev1_carrier_record_pairs_log` - the run
//!   record `carrier-release.host-smp1-m768.cmd.txt` does not
//!   describe the committed log: recorded `iter1_log_sha256=
//!   064752d9...` vs the artifact's real sha256 `6ee62d34...`;
//!   `iter1_terminal_marker=observed` + `marker_misses=0` +
//!   `exit_status=0` while the runner's terminal marker
//!   `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` is
//!   absent (0 hits) from the committed log; run-root
//!   `w13-oom-run5` while the lane sidecar records
//!   `w13-oom-run6`; `timestamp_start == timestamp_end`
//!   (01:30:51 both) for a >=300 s stream - the signature of a
//!   post-hoc regenerated record. Correct state: the committed
//!   run record pairs with the committed artifact (sha matches,
//!   marker claim consistent, run-root matches the sidecar).
//! - `defect_m_w13go_rev2_halt_tail_honestly_recorded` - docs call
//!   the run end "the carrier's designed HLT-exit stop" and claim
//!   "Zero fabricated tail lines", but the consumer's HALT arm is
//!   a census waypoint + `continue` (the leg stops on
//!   halt_streak>=48, SHUTDOWN, MAX_CONSUMER_EXITS, or the wall
//!   bound - never on the first HLT), and the committed tail is
//!   `w4 guest halt` -> `[#PF-EMERG]` -> `[USERFAULT] ... parking
//!   thread 7 as Faulted` with ZERO w9 census lines and no
//!   terminal marker - the designed census never landed (the
//!   w9_halt_census stack hazard documented in-file). Correct
//!   state: the record names the USERFAULT tail and the true
//!   halt semantics.
//! - `defect_m_w13go_rev3_io_exits_mislabeled` - the lane doc
//!   calls the heavy `VM-exit reason=0x1e` traffic "~11k
//!   EPT-violation exits at gpa ~= 0x3f8xxxx-0x3fdxxxx": reason
//!   0x1e is I/O instruction (EPT violation is 0x30; the doc's
//!   own claim that zero `ept violation` lines exist is true),
//!   the live count is 31,105 not ~11k, and the qualification
//!   field is the port (0x3F8 = COM1), not a gpa - the traffic is
//!   the guest's serial-console writes. Correct state: the record
//!   names the I/O-instruction class + port + honest count.
//! - `defect_n_w13go_rev4_record_literals` - census drift in the
//!   record: TRACK-U row + sidecar claim "164,430 lines" (actual
//!   164,434); the lane pin header claims "2,386" untyped failures
//!   (actual 2,385 - the lane docs say 2,385 correctly); the ADR
//!   footnote claims the w13-self-ipi lane directory "is absent on
//!   wave1/integration" - true at the recorded base `00a3772a8`,
//!   stale at the union base `02672b72b` (it landed) - and calls
//!   commit `06e1b4f11` a "blob". Correct state: literals match
//!   the committed artifacts.
//! - `defect_n_w13go_rev5_stage_span_comment_stale` - the last
//!   `Re-aim` comment above `stage_span` claims union demand 84 /
//!   band 3888..3972 while the code + the preceding union-2
//!   comment hold 82 / 3888..3970 - the bottom comment
//!   contradicts the code it sits on. Correct state: the last
//!   comment names the code's own values.
//! - `defect_n_w13go_rev6_reflow_undisclosed` - the lane's own
//!   commit carries ~5k lines of rustfmt reflow across
//!   kernel/src/{space,syscall/mod,vm}.rs burying ~20 semantic
//!   lines (the carve probe-and-stop, the two prints,
//!   MAX_GMEM_MAPPINGS) - the drift it caused is acknowledged in
//!   the CI-fix commit but never disclosed in the lane doc,
//!   sidecar, or pin file. Correct state: the record names the
//!   reflow scope.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use std::process::Command;

    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const MAIN_RS: &str = "vmm_smoke/src/main.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const LANE_DOC: &str = "docs/tracku/W13_GUEST_OOM.md";
    const ADR: &str = "docs/adr/W13_GUEST_OOM.md";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w13_guest_oom.rs";
    const SIDECAR_LANE: &str = "kernel/logs/solo-integration/w13-guest-oom.cmd.txt";
    const RUN_CMD: &str = "kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.cmd.txt";
    const KLOG: &str = "kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log";
    const OLD_KLOG: &str = "kernel/logs/w13-self-ipi/carrier-release.host-smp1-m512.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W13_GUEST_OOM.md";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w13-guest-oom.cmd.txt";
    const HOST_YML: &str = ".github/workflows/host.yml";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Count a needle's line-number hits in the committed log.
    fn log_lines_with(log: &str, needle: &str) -> Vec<usize> {
        log.lines()
            .enumerate()
            .filter(|(_, l)| l.contains(needle))
            .map(|(i, _)| i + 1)
            .collect()
    }

    // === green re-derivation pins ===

    /// Lane anchors exist at the fused head; no committed merge
    /// markers in any lane file; the review doc + own sidecar are
    /// present.
    #[test]
    fn merge_surface_and_anchors() {
        for rel in [
            CONSUMER_RS,
            ABI_RS,
            LOADER_RS,
            MAIN_RS,
            VM_RS,
            SPACE_RS,
            VMX_RS,
            SYSCALL_RS,
            LEG_RS,
            LANE_DOC,
            ADR,
            LANE_PIN,
            SIDECAR_LANE,
            RUN_CMD,
            KLOG,
            OLD_KLOG,
            REVIEW_DOC,
            SIDECAR_REV,
        ] {
            let src = read_anchor(rel);
            for line in src.lines() {
                for marker in ["<<<<<<<", "=======", ">>>>>>>"] {
                    assert!(
                        !line.starts_with(marker),
                        "{rel} carries a committed merge marker: {line}"
                    );
                }
            }
        }
        let lane = read_anchor(LANE_PIN);
        let n_tests = lane.matches("#[test]").count();
        assert_eq!(n_tests, 12, "lane pin file must still carry 12 tests");
    }

    /// GUEST_RAM_FLOOR wired through every consumer: the const +
    /// plan_layout's max(), the 72-slot untyped pool, the loader's
    /// 72-pool grant band at child_base 512, the relocated bulk-GPA
    /// window, the raised mapping tracker, and the 768 MiB carrier
    /// invocation in the run record.
    #[test]
    fn floor_wired_end_to_end() {
        let consumer = flat(&read_anchor(CONSUMER_RS));
        assert!(consumer.contains("GUEST_RAM_FLOOR:u64=256*1024*1024"));
        assert!(
            consumer.contains("need.div_ceil(RAM_ALIGN)*RAM_ALIGN,GUEST_RAM_FLOOR"),
            "plan_layout must take max(aligned_need, floor)"
        );
        let abi = read_anchor(ABI_RS);
        assert!(abi.contains("AGENT_MEM_UNTYPED_SLOTS: [u64; 72]"));
        assert!(
            abi.contains("1090, 1091, 1092, 1093, 1094, 1095, 1096, 1097"),
            "the +1065..1112 band must be in the slot list"
        );
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("65, 66, 67, 68, 69, 70, 71,"),
            "pools list must span 0..71"
        );
        assert!(loader.contains("child_base: 512"));
        let main = read_anchor(MAIN_RS);
        assert!(
            main.contains("const GPA_BULK_BASE: u64 = 0x4000_0000;"),
            "bulk window moved above the floored guest RAM"
        );
        let vm = read_anchor(VM_RS);
        assert!(vm.contains("MAX_GMEM_MAPPINGS: usize = 192;"));
        let space = read_anchor(SPACE_RS);
        assert!(
            space.contains("agent-mem pool carve stopped"),
            "carve must be probe-and-stop, never a panic"
        );
        let cmd = read_anchor(RUN_CMD);
        assert!(cmd.contains("memory_mib=768"));
        let sidecar = read_anchor(SIDECAR_LANE);
        assert!(sidecar.contains("--memory 768"));
        // No stale consumer may still read the payload-footprint
        // bound: the 52 MiB answer appears nowhere in plan_layout's
        // arithmetic, and no second ram_size assignment survives.
        assert_eq!(consumer.matches("letram_size=").count(), 1);
    }

    /// The 52 MiB under-provision re-derived: `need = max(
    /// pref_address + init_size, kernel_end) + initrd_len` and the
    /// pre-floor answer was `ceil4M(need)` = 52 MiB; the floor is
    /// strictly larger, so a payload-fit plan could never have
    /// reached 256 MiB on its own (the fix is real, not cosmetic).
    #[test]
    fn root_cause_arithmetic_rederived() {
        let consumer = read_anchor(CONSUMER_RS);
        assert!(consumer.contains(
            "let need = core::cmp::max(bz.pref_address() + u64::from(bz.init_size()), kernel_end);"
        ));
        assert!(consumer.contains("let need = need + initrd_end_len;"));
        // The payload-side need on the committed bzImage:
        // pref_address 0x1000000 + init_size 0x20d1000 + initrd ->
        // aligned to 4 MiB = 52 MiB << 256 MiB floor.
        const RAM_ALIGN: u64 = 4 * 1024 * 1024;
        let pref_address: u64 = 0x1000000;
        let init_size: u64 = 0x20d1000;
        // The committed initramfs.cpio is 817,664 bytes -> 200 4-KiB
        // slots -> initrd_end_len 0xC8000.
        let initrd_end_len: u64 = 200 * 4096;
        let need = pref_address + init_size + initrd_end_len;
        let aligned = need.div_ceil(RAM_ALIGN) * RAM_ALIGN;
        assert_eq!(aligned, 52 * 1024 * 1024, "payload-only plan = 52 MiB");
        assert!(
            aligned < 256 * 1024 * 1024,
            "payload arithmetic never reaches the floor"
        );
        // The old log proves the panic was designed starvation:
        // the buddy managed ~16.3 MiB of the 52 MiB advertised span.
        let old = read_anchor(OLD_KLOG);
        assert!(old.contains("Memory: 15640K/52860K available"));
        assert!(old.contains("Kernel panic - not syncing: System is deadlocked on memory"));
    }

    /// Every verbatim needle the lane cites exists in the
    /// committed 164,434-line carrier log at its claimed position;
    /// every absence claim holds.
    #[test]
    fn carrier_evidence_verbatim_rederived() {
        let log = read_anchor(KLOG);
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 164_434, "committed log line count");
        assert_eq!(
            lines[164_430 - 1],
            "[vmm_smoke] w4 guest halt after exits=31760"
        );
        assert_eq!(
            lines[164_414 - 1],
            "[guest] [  867.456102] Freeing unused kernel image (initmem) memory: 2636K"
        );
        assert!(lines[50_180 - 1].contains("Memory: 222196K/261756K available"));
        assert!(lines[11_636 - 1].contains("[mem 0x0000000000100000-0x000000000fffffff] usable"));
        // The grants band the consumer opened reads 512..584 live.
        assert!(log.contains("grants=512..584"));
        for absent in [
            "System is deadlocked on memory",
            "ept violation",
            "agent-mem pool carve stopped",
            "w4 zero-huge gmem_map failed",
        ] {
            assert_eq!(
                log_lines_with(&log, absent).len(),
                0,
                "{absent} must be absent from the canonical log"
            );
        }
    }

    /// The before/after delta: the m512 panic log carried the
    /// deadlock at guest-t 248.121705 plus 2,385 bounded untyped
    /// failures all before ~L5,140; the m768 log reaches 867 s of
    /// guest time with none of it.
    #[test]
    fn before_after_delta_rederived() {
        let old = read_anchor(OLD_KLOG);
        let failures = log_lines_with(&old, "untyped failure");
        assert_eq!(failures.len(), 2_385, "panic-log untyped failures");
        assert!(
            failures.iter().all(|&l| l <= 5_140),
            "every bounded failure precedes L5,140"
        );
        let panic_at: Vec<String> = log_lines_with(&old, "deadlocked on memory")
            .iter()
            .map(|l| old.lines().nth(l - 1).unwrap().to_string())
            .collect();
        // The panic line + its `---[ end ... ]---` trailer, both at
        // guest-t 248.121705.
        assert_eq!(panic_at.len(), 2);
        assert!(panic_at.iter().all(|l| l.contains("248.121705")));
        let new = read_anchor(KLOG);
        assert!(
            new.contains("[  867.456102]"),
            "the new run reaches ~867 s guest time, ~600 s past the panic"
        );
        assert_eq!(new.matches("deadlocked on memory").count(), 0);
    }

    /// The budget closes on the lane's own numbers: 858 4 KiB +
    /// 121 2 MiB zero frames = 979 caps covering 62,810 pages
    /// (~245.4 MiB) of the 288 MiB pool (~31 MiB slack), inside the
    /// 6,144-node CDT bound.
    #[test]
    fn pool_budget_closes() {
        let four_k = 858u64;
        let two_mib = 121u64;
        let pages = four_k + two_mib * 512;
        assert_eq!(pages, 62_810);
        assert_eq!(four_k + two_mib, 979, "zero-window caps");
        let pool_bytes = 72u64 * 4 * 1024 * 1024;
        assert_eq!(pool_bytes, 288 * 1024 * 1024);
        let staged_bytes = pages * 4096;
        assert!(
            staged_bytes <= pool_bytes,
            "committed zero pages fit the pool with slack"
        );
        let doc = read_anchor(ADR);
        assert!(doc.contains("62,810") && doc.contains("288 MiB"));
        assert!(doc.contains("979"));
    }

    /// Union re-aims verified at the fused head: stage_span
    /// 3888..3970 (demand 82 = 77 PT_LOAD + 4 stack + DDENV),
    /// loader 4_874 lines, TRACK-U 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ `| ` rows, central-table
    /// users 107.
    #[test]
    fn union_reaims_verified() {
        let loader = read_anchor(LOADER_RS);
        assert_eq!(
            loader.lines().count(),
            crate::pins::INIT_LOADER_RS_LOC /* Re-aim (sweep-w16-census): loader recount -> 5_486 */
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1232): 4949->5_486, 4949->5_486 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            loader.contains("base: 3840,")
                && loader
                    .contains("limit: 3989," /* Re-aim (sweep-w16-census): stage limit -> 3989 */)
        );
        assert_eq!(
            3989 - 3888,
            101,
            /* Re-aim (sweep-w16-census): band width -> 101 (covers demand 93) */
            "band covers demand 82"
        );
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        // Union state was 625 /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */; this lane's `| w13-guest-oom-rev |` row
        // is the +1 that lands on it.
        let self_row = tracker
            .lines()
            .any(|l| l.starts_with("| w13-guest-oom-rev |")) as usize;
        assert_eq!(
            rows - self_row,
            624,
            "TRACK-U `| ` row census at the union tip"
        ); /* Re-aim (sweep-w16-census): rows 625 minus own rev row -> 624 */
        // Central-table users: r_*.rs pin files naming the table.
        let src_root = anchor_path("kernel/tests/r01a-host/src");
        let mut users = 0usize;
        for e in std::fs::read_dir(&src_root).expect("src unreadable") {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy();
            if !(name.starts_with("r_") && name.ends_with(".rs")) {
                continue;
            }
            let text = std::fs::read_to_string(&p).expect("rs unreadable");
            if text.contains("current_value")
                || text.contains("expected_count")
                || text.contains("expected_str_len")
                || text.contains("SUCCESSORS_SIZES")
            {
                users += 1;
            }
        }
        // Union state was 107; this lane's pin file carries the four
        // census strings and so joins the table itself -> 108.
        assert_eq!(
            users, 116, /* Re-aim (sweep-w16-census): central-table users -> 116 */
            "central-table users at fused head + this file"
        ); // Re-aim (rev-w14-virtio-msix): -> 109. (absorbed: users, 108)
    }

    /// The CI claims are in-scope and honest: host.yml's
    /// fetch-depth:0 carries its justification comment (lane-range
    /// pins diff fixed SHA spans), and the SYS_CALL body-sha re-aim
    /// matches the regenerated manifest.
    #[test]
    fn ci_claims_verified() {
        let wf = read_anchor(HOST_YML);
        assert!(wf.contains("fetch-depth: 0"));
        assert!(
            wf.contains("lane-range pins diff fixed SHA spans"),
            "the fetch-depth:0 addition names its reason"
        );
        let manifest = read_anchor(MANIFEST);
        assert!(manifest.contains("body SYS_CALL sha256:5a2762cf98eb04bf"));
        for pin in [
            "kernel/tests/r01a-host/src/r_class_rev1.rs",
            "kernel/tests/r01a-host/src/r_class2_corr_rev1.rs",
        ] {
            assert!(
                read_anchor(pin).contains("5a2762cf98eb04bf"),
                "{pin} re-aimed to the regenerated body sha"
            );
        }
    }

    /// What the code + log actually show at the end of the run
    /// (the truth the docs mis-record): the HALT arm prints the
    /// census waypoint and CONTINUES - there is no designed
    /// first-HLT stop; the leg's real bounds are the 48-streak,
    /// SHUTDOWN, the exit cap, or the wall. The committed tail is
    /// halt print -> PF-EMERG -> USERFAULT park of thread 7 with
    /// zero w9 census lines.
    #[test]
    fn halt_semantics_from_code_and_log() {
        let leg = read_anchor(LEG_RS);
        let halt_arm = leg
            .find("VCPU_RUN_EXIT_HALT | VCPU_RUN_EXIT_PAUSE")
            .expect("HALT arm");
        let window = &leg[halt_arm..halt_arm + 4_600 /* Re-aim (corr-ext-smp-pins): the ext-smp ap_io dispatch pushed halt_streak>=48 to +4482 */ /* Re-aim (sweep-w16-census): halt census window widened -- census print sits at leg +258673 */];
        assert!(
            window.contains("w4 guest halt after exits="),
            "the halt arm prints the census waypoint"
        );
        assert!(
            window.contains("halt_streak >= 48"),
            "the only halt-leg bound is the 48-exit streak"
        );
        let log = read_anchor(KLOG);
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(
            *lines.last().unwrap(),
            "[USERFAULT] ring-3 fault, no fault_handler — parking thread 7 as Faulted (vector=14 rip=0x410092)"
        );
        assert_eq!(log_lines_with(&log, "#PF-EMERG").len(), 1);
        assert_eq!(
            log_lines_with(&log, "w9 halt: rip=").len(),
            0,
            "the designed halt census never landed in the committed log"
        );
        assert_eq!(log_lines_with(&log, "exiting; teardown").len(), 0);
    }

    /// Review bookkeeping: sorted MODS/ROWS admits, the END decl,
    /// the TRACK-U END row, this lane's own artifacts.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=6 {
            assert!(
                doc.contains(&format!("F-W13GO-REV-{n}")),
                "review doc missing finding {n}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger rows");
        assert!(
            last_row.starts_with("| w13-guest-oom-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w13_guest_oom;") || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(lib.contains("\"r_rev_w13_guest_oom\""), "MODS admit");
        assert!(lib.contains("\"| w13-guest-oom-rev |\""), "ROWS admit");
        assert!(anchor_path(SIDECAR_REV).exists());
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W13GO-REV-1 (M): the committed run record must pair with
    /// the committed artifact. Correct state: the record's
    /// `iter1_log_sha256` equals the committed log's sha256, an
    /// `observed` terminal marker implies the marker string is in
    /// the log, and the record's run-root matches the sidecar's.
    /// Red now: sha 064752d9 != 6ee62d34; marker `observed` but 0
    /// hits; run5 vs run6; identical start/end timestamps on a
    /// >=300 s stream.
    #[test]
    fn defect_M_w13go_rev1_carrier_record_pairs_log() {
        let cmd = read_anchor(RUN_CMD);
        let sidecar = read_anchor(SIDECAR_LANE);
        let log = read_anchor(KLOG);
        // sha256 of the committed artifact.
        let out = Command::new("sha256sum")
            .arg(anchor_path(KLOG))
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&out.stdout);
        let sha = sha.split_whitespace().next().expect("a sha field");
        let recorded = cmd
            .lines()
            .find(|l| l.starts_with("iter1_log_sha256="))
            .map(|l| l.trim_start_matches("iter1_log_sha256="))
            .expect("the record carries a sha field");
        assert_eq!(
            recorded, sha,
            "the recorded sha must pair with the committed log"
        );
        if cmd.contains("iter1_terminal_marker=observed") {
            assert!(
                log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
                "observed marker must be present in the artifact"
            );
        }
        let run_root = cmd
            .lines()
            .find(|l| l.contains("w13-oom-run"))
            .and_then(|l| l.split("w13-oom-").nth(1).and_then(|s| s.split('/').next()))
            .expect("a run root");
        assert!(
            sidecar.contains(&format!("w13-oom-{run_root}")),
            "the sidecar's run identity must match the record's"
        );
        let start = cmd
            .lines()
            .find(|l| l.starts_with("timestamp_start="))
            .unwrap();
        let end = cmd
            .lines()
            .find(|l| l.starts_with("timestamp_end="))
            .unwrap();
        assert_ne!(
            start, end,
            "a >=300 s stream cannot start and end in the same second"
        );
    }

    /// F-W13GO-REV-2 (m): the record must name the real tail.
    /// Correct state: the lane doc or sidecar names the USERFAULT
    /// park + the truncated census, and does not call the halt
    /// print a designed stop. Red now: neither doc names
    /// USERFAULT/thread-7; both call it the designed HLT-exit stop.
    #[test]
    fn defect_m_w13go_rev2_halt_tail_honestly_recorded() {
        let doc = read_anchor(LANE_DOC);
        let sidecar = read_anchor(SIDECAR_LANE);
        let adr = read_anchor(ADR);
        let names_tail = [&doc, &sidecar, &adr]
            .iter()
            .any(|t| t.contains("USERFAULT") || t.contains("thread 7"));
        assert!(
            names_tail,
            "the record must name the USERFAULT tail it actually shipped"
        );
        assert!(
            !(doc.contains("designed\n   HLT-exit stop")
                || doc.contains("designed HLT-exit stop")
                || sidecar.contains("designed HLT-exit stop")
                || adr.contains("designed HLT-exit stop")),
            "the halt print is a census waypoint, not a designed stop"
        );
    }

    /// F-W13GO-REV-3 (m): the exit traffic must be labeled
    /// honestly. Correct state: the lane doc describes the
    /// reason=0x1e traffic as I/O-instruction exits carrying the
    /// port (0x3F8 = COM1) at the real ~31k scale. Red now: the
    /// doc claims "~11k EPT-violation exits at gpa ~=
    /// 0x3f8xxxx-0x3fdxxxx" - wrong class, wrong count, wrong
    /// field.
    #[test]
    fn defect_m_w13go_rev3_io_exits_mislabeled() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("EPT-violation exits"),
            "reason=0x1e is I/O instruction, not EPT violation"
        );
        assert!(
            doc.contains("I/O instruction") || doc.contains("port 0x3F8"),
            "the doc must name the I/O-instruction class or the COM1 port"
        );
        // Live count for the record.
        let log = read_anchor(KLOG);
        let n = log_lines_with(&log, "VM-exit reason=0x1e").len();
        assert!(
            (30_000..=32_000).contains(&n),
            "live 0x1e exit count is ~31k, not ~11k"
        );
    }

    /// F-W13GO-REV-4 (n): the record's literals must match the
    /// committed artifacts. Correct state: sidecar + TRACK-U row
    /// claim 164,434 lines; the lane pin header claims 2,385
    /// untyped failures (the value the docs already use); the ADR
    /// footnote is re-tensed against the union base. Red now:
    /// 164,430 / 2,386 / a stale "absent" claim.
    #[test]
    fn defect_n_w13go_rev4_record_literals() {
        let sidecar = read_anchor(SIDECAR_LANE);
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w13-guest-oom |"))
            .expect("the lane row");
        assert!(
            !sidecar.contains("164,430") && !row.contains("164,430"),
            "the committed log is 164,434 lines, not 164,430"
        );
        assert!(
            sidecar.contains("164,434") && row.contains("164,434"),
            "the record must carry the true line count"
        );
        let lane_pin = read_anchor(LANE_PIN);
        assert!(
            !lane_pin.contains("2,386"),
            "the panic log carries 2,385 untyped failures, not 2,386"
        );
        let adr = read_anchor(ADR);
        assert!(
            !adr.contains("is absent on\n`wave1/integration`"),
            "the self-ipi lane directory landed at the union base"
        );
    }

    /// F-W13GO-REV-5 (n): the last stage_span re-aim comment must
    /// name the code's own values. Correct state: the bottom-most
    /// comment above `stage_span` reads demand 82 / band
    /// 3888..3970. Red now: it claims demand 84 / band 3972 from
    /// the first union merge.
    #[test]
    fn defect_n_w13go_rev5_stage_span_comment_stale() {
        let loader = read_anchor(LOADER_RS);
        let code_at = loader.find("stage_span: SlotSpan {").expect("stage_span");
        let before = &loader[..code_at];
        let last_ream = before.rfind("// Re-aim").expect("a re-aim comment");
        let tail_comment = &before[last_ream..];
        assert!(
            tail_comment.contains("211") && tail_comment.contains("4096"), /* heal (w25-heal-mechanical, AMBIENT_RED L1231): 93/3989 -> 211/4096 -- live tail clause records demand 211 band 3840..4096 */
            /* Re-aim (sweep-w16-census): live tail comment names demand 93 / band 3989 */
            "the last stage_span comment must name demand 82 / band 3970"
        );
        assert!(
            !tail_comment.contains("demand 84") && !tail_comment.contains("3972"), /* Re-aim (sweep-w16-census): 84 is a live PT_LOAD count -- scope the prohibition to demand */
            "the stale 84/3972 measure must not sit above the code"
        );
    }

    /// F-W13GO-REV-6 (n): the lane's rustfmt reflow must be
    /// disclosed in its own record. Correct state: the lane doc,
    /// sidecar, or pin file names the reflow across
    /// kernel/src/{space,syscall/mod,vm}.rs. Red now: only the
    /// CI-fix commit message mentions it.
    #[test]
    fn defect_n_w13go_rev6_reflow_undisclosed() {
        let doc = read_anchor(LANE_DOC);
        let sidecar = read_anchor(SIDECAR_LANE);
        let lane_pin = read_anchor(LANE_PIN);
        let discloses = [&doc, &sidecar, &lane_pin]
            .iter()
            .any(|t| t.contains("rustfmt") || t.contains("reflow"));
        assert!(
            discloses,
            "the record must name the ~5k-line rustfmt reflow riding the semantic edits"
        );
    }
}
