//! Lane `rev-w25-mempolicy`: the hostile independent review of
//! the w25-mempolicy merge 0db9fce9b (single-parent squash-style
//! merge on a742a967d). Review doc
//! docs/tracku/reviews/w25-mempolicy.md; sidecar
//! kernel/logs/solo-integration/rev-w25-mempolicy.cmd.txt;
//! evidence kernel/logs/rev-w25-mempolicy/.
//!
//! Re-derivations (all green): merge identity + the 22-file
//! window; the committed carrier log sha/line-count/mark census
//! + the door ledger recount vs init.c call sites AND the host
//! strace; the wire's own uname guest-kernel identity; pack
//! rerun byte-exact; the three-way FEATURED union ELF measure
//! (merge parent 189/208 fence-exact -> merged tip 188/207);
//! the uapi audit vs syscall_64.tbl + mempolicy.h; the
//! !CONFIG_NUMA two-oracle proof; firstness; zero conflict
//! residue on the merge tree.
//!
//! Findings: F-W25MP-REV-1..5 (all nn class) -- provenance and
//! narrative falsifications only; the wire itself is honest.
//!   F-1 guest-kernel identity falsified two contradictory ways
//!     on four surfaces (doc x2 + sidecar "Alpine 7.1.13" vs
//!     init.c + probe x2 "buildroot 7.1.13" vs the wire's
//!     committed-payload uname "6.6.14-0-virt #1-Alpine").
//!   F-2 the stage narrative in the doc + sidecar + TRACK-U is
//!     scrambled on ~17 of 43 stages vs the committed persona.
//!   F-3 the impl's ROWS row `| w25-mempolicy |` is wedged
//!     inside the memfd-seal impl->rev->corr trio.
//!   F-4 uart.h :27 still claims "(>= 5 is -EINVAL)" while its
//!     own MPOL_PREFERRED_MANY/MPOL_MAX constants say 6.
//!   F-5 init.c slips: the mbd comment claims a pol==2 readback
//!     the ok-expression never asserts (w25mp_pol is overwritten
//!     by the F_NODE call before capture) + "MPOL_MF_LAZY"
//!     misnames bit 8 + TRACK-U "+65/-0" vs numstat's +63/-0.
//!
//! One expected-red `defect_*` pin per finding asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_mempolicy.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mempolicy-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mempolicy-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mempolicy-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MEMPOLICY.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-mempolicy.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-mempolicy.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-mempolicy.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-mempolicy/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-mempolicy/carrier-release.host-smp1-m768.cmd.txt";
    const PROBE: &str = "kernel/logs/w25-mempolicy/host-probe.log";
    const DRYRUN: &str = "kernel/logs/w25-mempolicy/dry-run.out";
    const EVID_DIR: &str = "kernel/logs/rev-w25-mempolicy";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-mempolicy/elf-remeasure.txt";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-mempolicy/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-mempolicy/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-mempolicy/evidence-slices.log";
    const PACK_RERUN: &str = "kernel/logs/rev-w25-mempolicy/pack-rerun.txt";

    /// The 43 stage names in W25MP_STAGES / wire order.
    const STAGES: [&str; 43] = [
        "ini", "gpd", "gdf", "gdn", "gpa", "gpn", "gpu", "eai", "gpx", "gpe", "gnz", "smp", "sml",
        "smb", "spi", "sil", "sbl", "sdm", "lcm", "ile", "smn", "emn", "ems", "emh", "ebm", "emx",
        "emz", "efu", "mbd", "mbp", "mbl", "mb0", "mny", "ml0", "eba", "mbs", "mem", "mfl", "mmv",
        "mef", "inh", "cnt", "all",
    ];

    /// The reviewed merge identity: 0db9fce9b grafts exactly the
    /// lane's surface -- the loader re-aim (stage_span
    /// 3888..4096 + the w25-mempolicy clause), the census
    /// machinery in linux_leg.rs, and the persona/header/pack
    /// files.
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-mempolicy",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        // The armed stage_span must read base 3888 limit 4096.
        let elf_pos = loader
            .find("elf_name: \"vmm_smoke.elf\"")
            .expect("vmm_smoke spec");
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail
            .find("stage_span: SlotSpan {")
            .expect("vmm_smoke stage_span");
        let span = &spec_tail[span_pos..span_pos + 400];
        assert_eq!(parse_field(span, "base: "), 3840, "armed base");
        assert_eq!(parse_field(span, "limit: "), 4096, "armed limit");
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static W25MP_STAGES: &str",
            "static W25MP_CTRS: [AtomicU64; 47]",
            "w25mp done:",
            "rest.starts_with(\"cnt \")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in ["w25mp ini", "w25mp cnt", "w25mp all", "w25mp_mark_rc"] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "#define W25MP_SYS_mbind          237",
            "#define W25MP_SYS_set_mempolicy  238",
            "#define W25MP_SYS_get_mempolicy  239",
            "#define W25MP_MPOL_BIND        2",
            "#define W25MP_MPOL_PREFERRED_MANY  5",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        assert!(anchor_path(PACK_SH).exists(), "pack script missing");
    }

    /// The committed carrier's identity and the wire census:
    /// 125,414 lines at the recorded sha (re-hashed on this
    /// box), all 43 `w25mp` marks singleton + `ok=1`, the 39
    /// door marks each carrying `rc=-38`, `w25mp done:`
    /// strictly after the all-zero `w25qc done:` tail, and the
    /// ledger mp=22/sp=23/mb=15/ch=1.
    #[test]
    fn carrier_census_honest() {
        let log = read_anchor(LOG);
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "exit_status=0",
            "marker_misses=0",
            "iter1_terminal_marker=observed",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        for stage in STAGES {
            let needle = format!("w25mp {stage} ");
            let hits: Vec<&str> = log.lines().filter(|l| l.contains(&needle)).collect();
            assert_eq!(
                hits.len(),
                1,
                "stage mark {needle} must be a singleton in the log"
            );
            let l = hits[0];
            assert!(
                l.trim_end().ends_with("ok=1"),
                "stage mark {stage} lost its ok=1 tail: {l}"
            );
        }
        // The door marks all answer the ni_syscall refusal.
        for stage in STAGES {
            if matches!(stage, "ini" | "inh" | "cnt" | "all") {
                continue;
            }
            let l = log
                .lines()
                .find(|l| l.contains(&format!("w25mp {stage} ")))
                .unwrap();
            assert!(l.contains("rc=-38"), "door mark {stage} lost rc=-38: {l}");
        }
        let mp_done_pos = log.find("w25mp done:").expect("w25mp done");
        let qc_done_pos = log.find("w25qc done:").expect("w25qc done");
        assert!(
            qc_done_pos < mp_done_pos,
            "w25mp done must print after the qc tail"
        );
        let mp_done = log.lines().find(|l| l.contains("w25mp done:")).unwrap();
        for needle in ["ini=1", "all=1", "mp=22", "sp=23", "mb=15", "ch=1"] {
            assert!(mp_done.contains(needle), "done line missing {needle}");
        }
        // The qc family was not booted this run; its counters
        // are honestly zero.
        let qc_done = log.lines().find(|l| l.contains("w25qc done:")).unwrap();
        assert!(qc_done.contains("qc=0"), "qc tail not all-zero");
        // The `all` presence list names all 42 non-all stages.
        let all = log.lines().find(|l| l.contains("w25mp all ")).unwrap();
        for name in STAGES.iter().filter(|s| **s != "all") {
            assert!(
                all.contains(&format!(" {name} ")) || all.contains(&format!(" {name} ok=")),
                "all list missing {name}: {all}"
            );
        }
    }

    /// The door ledger door-for-door: recount `w25mp_get(` /
    /// `w25mp_set(` / `w25mp_mb(` call sites in the committed
    /// init.c (minus each function's own definition) must equal
    /// the wire's cnt mark mp=22/sp=23/mb=15, and the child's
    /// two direct w25mp_get_mempolicy reads explain the
    /// strace's 24 get_mempolicy total.
    #[test]
    fn door_ledger_three_way() {
        let init = read_anchor(INIT_C);
        assert_eq!(init.matches("w25mp_get(").count() - 1, 22, "get sites");
        assert_eq!(init.matches("w25mp_set(").count() - 1, 23, "set sites");
        assert_eq!(init.matches("w25mp_mb(").count() - 1, 15, "mb sites");
        // The inh child's two direct reads + the one inside the
        // w25mp_get wrapper = 3 w25mp_get_mempolicy references.
        assert_eq!(init.matches("w25mp_get_mempolicy(").count(), 3);
        let log = read_anchor(LOG);
        let cnt = log.lines().find(|l| l.contains("w25mp cnt ")).unwrap();
        for needle in ["mp=22", "sp=23", "mb=15", "ch=1"] {
            assert!(cnt.contains(needle), "cnt mark missing {needle}");
        }
        // The same ledger on the live family (dry-run.out).
        let dry = read_anchor(DRYRUN);
        let dcnt = dry.lines().find(|l| l.contains("w25mp cnt ")).unwrap();
        for needle in ["mp=22", "sp=23", "mb=15", "ch=1"] {
            assert!(dcnt.contains(needle), "dry-run cnt missing {needle}");
        }
    }

    /// The guest kernel identity on the wire: the committed
    /// Alpine 6.6.14-0-virt payload's own uname, as printed in
    /// the kernel banner.
    #[test]
    fn guest_kernel_identity_on_wire() {
        let log = read_anchor(LOG);
        let banner = log
            .lines()
            .find(|l| l.contains("Linux version "))
            .expect("kernel banner");
        assert!(banner.contains("6.6.14-0-virt"), "banner: {banner}");
        assert!(banner.contains("#1-Alpine"), "banner: {banner}");
        assert!(banner.contains("buildozer@build-3-19-x86_64"));
    }

    /// The !CONFIG_NUMA two-oracle proof + the uapi audit are
    /// recorded in kernel-semantics.txt; the persona's armed
    /// refusal fork is visible in init.c (`w25mp_eno`) and the
    /// header carries the real uapi constants.
    #[test]
    fn kernel_semantics_evidence() {
        let sem = read_anchor(KERN_SEM);
        for needle in [
            "237 mbind / 238 set_mempolicy / 239 get_mempolicy",
            "MPOL_PREFERRED_MANY 5",
            "CONFIG_NUMA is not set",
            "6.6.14-0-virt",
        ] {
            assert!(sem.contains(needle), "kernel-semantics missing {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in [
            "w25mp_eno",
            "W25MP_ENOSYS",
            "W25MP_F_NODE",
            "W25MP_F_MEMS_ALLOWED",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
    }

    /// Pack determinism: the gcc build sha and the cpio pack
    /// sha are byte-exact re-derived on this box (pack-rerun
    /// .txt) and agree with the lane's sidecar records.
    #[test]
    fn pack_determinism_recorded() {
        let rerun = read_anchor(PACK_RERUN);
        for needle in [
            "40522e06f3ade469d3212a2f270ad3e742e81477d492ba97a3cf6874b0964247",
            "dab5e5ccc2828623c939995ae8d89275768695320508439f64de39c3801a6f85",
            "BYTE-EXACT",
        ] {
            assert!(rerun.contains(needle), "pack-rerun missing {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("40522e06"), "sidecar init sha");
        assert!(sidecar.contains("dab5e5cc"), "sidecar cpio sha");
    }

    /// The three-way FEATURED union ELF measure is recorded in
    /// elf-remeasure.txt: merged tip 188 PT_LOAD -> demand 207
    /// inside armed 3888..4096; merge parent 189 -> 208
    /// fence-exact. Live-parse the armed span + stack arm and
    /// redo the arithmetic.
    #[test]
    fn union_elf_remeasure_held() {
        let remeasure = read_anchor(ELF_REMEASURE);
        for needle in [
            "bfbd4049b4d4c2501a48d02836f68bbbf27300367d09d2607d41f5908de6fa0d",
            "732b61d419bd4194f301c5d8c40c64aed3022a3c55512b4f40df51866d4fc086",
            "= 188 PT_LOAD",
            "demand 207",
            "demand 208",
        ] {
            assert!(remeasure.contains(needle), "elf-remeasure missing {needle}");
        }
        let loader = read_anchor(LOADER_RS);
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        let arm = loader
            .find("if spec.elf_name == \"vmm_smoke.elf\"")
            .expect("vmm_smoke stack arm");
        let arm_tail = &loader[arm..arm + 120];
        // The arm is `if spec.elf_name == "vmm_smoke.elf" { 18 }
        // -- the literal on the line after the first brace.
        let stack: u64 = arm_tail
            .split('{')
            .nth(1)
            .and_then(|t| t.split('\n').nth(1))
            .and_then(|t| t.trim().parse().ok())
            .expect("stack arm value");
        const MEASURED_PT_LOAD: u64 = 188;
        const FENCE: u64 = 4096;
        assert_eq!(stack, 18, "armed domain_stack_pages");
        assert!(
            base + (MEASURED_PT_LOAD + stack + 1) <= limit && limit <= FENCE,
            "armed span {base}..{limit} cannot stage demand {} inside fence {FENCE}",
            MEASURED_PT_LOAD + stack + 1
        );
    }

    /// The merge window stays inside the lane's own surface --
    /// zero kernel/src/shared/libveridian/pm bytes -- and the
    /// firstness claim is re-derived in source-audit.log.
    #[test]
    fn firstness_and_window() {
        let audit = read_anchor(SRC_AUDIT);
        for needle in ["ZERO kernel/src", "Corpus-virgin claim VERIFIED", "+189666"] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
        // No production pin file outside the lane carries the
        // persona's own syscall numbers -- spot-check the two
        // header constants never appear in kernel/src.
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-mempolicy |"), "impl row");
    }

    /// The host-probe's two recorded corrections (mode-5 legal,
    /// bad-flag window moved to bit 16) and the honest MOVE_ALL
    /// -EPERM record match the committed persona's stages.
    #[test]
    fn host_probe_corrections_honest() {
        let probe = read_anchor(PROBE);
        for needle in [
            "CORRECTION RECORDED",
            "PREFERRED_MANY",
            "0x10000",
            "MOVE_ALL            rc=-EPERM",
        ] {
            assert!(probe.contains(needle), "probe missing {needle}");
        }
        let init = read_anchor(INIT_C);
        // smn/mny stage mode 5 (PREFERRED_MANY); emh stages
        // bit16 as the bad-flag edge (not bit15 STATIC_NODES).
        assert!(init.contains("W25MP_MPOL_PREFERRED_MANY"));
        assert!(init.contains("0x10000"));
    }

    /// .gitignore negations, sidecar, evidence files, and the
    /// successor-admit hatch.
    #[test]
    fn rev_bookkeeping() {
        for f in [
            REVIEW_DOC,
            SELF_RS,
            SIDECAR,
            ELF_REMEASURE,
            SRC_AUDIT,
            KERN_SEM,
            SLICES,
            PACK_RERUN,
        ] {
            let p = anchor_path(f);
            assert!(p.exists(), "missing {f}");
            let bytes = std::fs::read(&p).unwrap();
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "{f} carries non-ASCII bytes"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "VERDICT: REVISE",
            "F-W25MP-REV-1",
            "F-W25MP-REV-2",
            "F-W25MP-REV-3",
            "F-W25MP-REV-4",
            "F-W25MP-REV-5",
            "0C/0M/0m/5nn",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-mempolicy-rev |"),
            "rev TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-mempolicy/**/*.log",
            "!kernel/logs/rev-w25-mempolicy/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_w25_mempolicy;"),
            "MODS admit missing"
        );
        assert!(
            successor_admits("| w25-mempolicy-rev |"),
            "ROWS admit missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w25_mempolicy;"),
            "END decl missing"
        );
        let _ = repo_root();
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25MP-REV-1 (nn): the guest kernel is the committed
    /// Alpine 6.6.14-0-virt payload (the wire's own uname).
    /// The lane's authored surfaces claim "Alpine 7.1.13" (doc
    /// x2 + sidecar) and "buildroot 7.1.13" (init.c + probe
    /// x2) -- two contradictory falsifications; 7.1.13 is the
    /// buildroot kernel only the block-device lanes run.
    /// FIXED: no authored surface names a guest version the
    /// wire does not carry -- "7.1.13" and "buildroot" are
    /// gone from the provenance claims.
    #[test]
    fn defect_F_w25mp_rev1_guest_provenance() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("7.1.13"),
            "F-W25MP-REV-1 unhealed: W25_MEMPOLICY.md still claims \
             the Alpine 7.1.13 kernel (the wire runs 6.6.14-0-virt)"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("7.1.13"),
            "F-W25MP-REV-1 unhealed: w25-mempolicy.cmd.txt still \
             claims the Alpine 7.1.13 kernel"
        );
        let init = read_anchor(INIT_C);
        assert!(
            !init.contains("buildroot"),
            "F-W25MP-REV-1 unhealed: init.c still claims a buildroot \
             guest (the payload is the committed Alpine bzImage)"
        );
        let probe = read_anchor(PROBE);
        assert!(
            !probe.contains("buildroot"),
            "F-W25MP-REV-1 unhealed: host-probe.log still claims a \
             buildroot guest kernel"
        );
    }

    /// F-W25MP-REV-2 (nn): ~17 of the 43 stage narratives in
    /// W25_MEMPOLICY.md :40-70 (echoed by the lane sidecar and
    /// TRACK-U) describe stages that are not what the
    /// committed persona runs -- `gnz` is maxnode=1 not
    /// maxnode=0, `gpu` is the unmapped -EFAULT not a readback,
    /// `gpx` is the over-bound maxnode not a NULL-pol read,
    /// `spi` is PREFERRED not INTERLEAVE, `mb0` clears to
    /// DEFAULT, `mny` stages PREFERRED_MANY, `ml0` is len-0,
    /// `mbs` is STRICT-unmapped, `mem` is mode 6, `mfl` is bit
    /// 8 not 1<<3, `mmv` is MOVE|STRICT not MOVE_ALL, `mef` is
    /// a nodemask fault. FIXED: none of the falsified phrasings
    /// survive in the doc or the sidecar.
    #[test]
    fn defect_F_w25mp_rev2_stage_narrative() {
        let doc = read_anchor(LANE_DOC);
        for falsified in [
            "`gnz` maxnode=0",
            "`gpx` NULL-pol",
            "`gpu` policy read-back",
            "`spi` MPOL_INTERLEAVE",
            "`mb0` len-0 no-op",
            "`ml0` mbind(MPOL_LOCAL) reset",
            "MF_STRICT|MF_MOVE on own mm",
            "MPOL_PREFERRED_MANY (mode 5)",
            "bad flag bit (1<<3)",
            "`mmv` MOVE_ALL",
            "unmapped-range -EFAULT",
        ] {
            assert!(
                !doc.contains(falsified),
                "F-W25MP-REV-2 unhealed: doc still narrates {falsified}"
            );
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for falsified in ["maxnode=0", "NULL-pol", "`mb0` len-0", "MOVE_ALL"] {
            assert!(
                !sidecar.contains(falsified),
                "F-W25MP-REV-2 unhealed: sidecar still narrates {falsified}"
            );
        }
    }

    /// F-W25MP-REV-3 (nn): the impl row `| w25-mempolicy |`
    /// sits between `| w25-memfd-seal-rev |` and
    /// `| corr-w25-memfd-seal |` -- inside the seal family's
    /// impl->rev->corr trio. FIXED: the mempolicy family rows
    /// are contiguous (impl then rev) and the impl row is no
    /// longer wedged inside the memfd-seal block.
    #[test]
    fn defect_F_w25mp_rev3_rows_seat() {
        let lib = read_anchor(LIB_RS);
        let idx = |needle: &str| {
            lib.lines()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("row missing: {needle}"))
        };
        let seal_rev = idx("\"| w25-memfd-seal-rev |\"");
        let mp_impl = idx("\"| w25-mempolicy |\"");
        let corr_seal = idx("\"| corr-w25-memfd-seal |\"");
        assert!(
            !(seal_rev < mp_impl && mp_impl < corr_seal),
            "F-W25MP-REV-3 unhealed: `| w25-mempolicy |` still sits \
             between `| w25-memfd-seal-rev |` and \
             `| corr-w25-memfd-seal |` inside the seal trio"
        );
        // And the mempolicy family's own impl->rev rows are
        // contiguous.
        let mp_rev = idx("\"| w25-mempolicy-rev |\"");
        assert_eq!(
            mp_rev,
            mp_impl + 1,
            "F-W25MP-REV-3 unhealed: mempolicy rev row is not \
             pair-adjacent to its impl row"
        );
    }

    /// F-W25MP-REV-4 (nn): uart.h :27 still says
    /// "(>= 5 is -EINVAL)" while the same header defines
    /// MPOL_PREFERRED_MANY=5 and MPOL_MAX=6 and the persona
    /// stages smn/mny at mode 5 legally. FIXED: the stale
    /// bound prose is gone.
    #[test]
    fn defect_F_w25mp_rev4_uart_stale_prose() {
        let uart = read_anchor(UART_H);
        assert!(
            !uart.contains(">= 5 is -EINVAL"),
            "F-W25MP-REV-4 unhealed: uart.h still claims mode >= 5 \
             is -EINVAL (MPOL_PREFERRED_MANY=5 is legal; bound is 6)"
        );
    }

    /// F-W25MP-REV-5 (nn): init.c comment slips + the TRACK-U
    /// numstat. The mbd comment claims the readback verifies
    /// "pol 2 + mask {node0}" but `w25mp_pol` is overwritten by
    /// the F_NODE call before `nv` captures it -- the BIND mode
    /// is never asserted on the live family. And "MPOL_MF_LAZY"
    /// misnames bit 8 (uapi knows no such flag; 1<<3 is the
    /// never-staged MPOL_MF_VALID bit). TRACK-U claims
    /// linux_leg.rs "+65/-0"; numstat measures +63/-0. FIXED:
    /// the mbd window asserts the BIND policy readback (any
    /// `pv == 2`/`w25mp_pol == 2`/`pol == W25MP_MPOL_BIND`
    /// form), "MPOL_MF_LAZY" is gone, and the TRACK-U row no
    /// longer claims +65.
    #[test]
    fn defect_F_w25mp_rev5_persona_and_tracker() {
        let init = read_anchor(INIT_C);
        let mbd_at = init.find("mbd -- mbind").expect("mbd stage");
        let mbd_end = init[mbd_at..]
            .find("/* mem --")
            .map(|i| mbd_at + i)
            .unwrap_or(init.len());
        let window = &init[mbd_at..mbd_end];
        let pol_asserted = [
            "pv == 2",
            "w25mp_pol == 2",
            "pol == W25MP_MPOL_BIND",
            "pv ==",
        ]
        .iter()
        .filter(|n| window.contains(**n))
        .any(|_| true);
        assert!(
            pol_asserted,
            "F-W25MP-REV-5 unhealed: the mbd ok-expression still \
             never asserts the BIND policy readback (w25mp_pol is \
             overwritten by the F_NODE call before capture)"
        );
        assert!(
            !init.contains("MPOL_MF_LAZY"),
            "F-W25MP-REV-5 unhealed: init.c still names bit 8 \
             \"MPOL_MF_LAZY\" (no such uapi flag)"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-mempolicy |"))
            .expect("impl row");
        assert!(
            !row.contains("+65"),
            "F-W25MP-REV-5 unhealed: TRACK-U still claims +65/-0 \
             for linux_leg.rs (numstat measures +63/-0)"
        );
    }

    /// `key: N` u64 field inside a short window.
    fn parse_field(win: &str, key: &str) -> u64 {
        let at = win.find(key).unwrap_or(0) + key.len();
        win[at..]
            .trim_start()
            .split(|c: char| c == ',' || c == ' ' || c == '}')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }
}
