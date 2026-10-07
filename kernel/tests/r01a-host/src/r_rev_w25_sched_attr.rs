//! Lane `rev-w25-sched-attr`: the hostile independent review of
//! the w25-sched-attr merge 0cc1cbb1d (a real two-parent merge:
//! parents 8c36d0a9b + 5fbd5874a, `# Conflicts:` recorded in
//! .gitignore/TRACK-U/loader.rs/lib.rs/linux_leg.rs). Review doc
//! docs/tracku/reviews/w25-sched-attr.md; sidecar
//! kernel/logs/solo-integration/rev-w25-sched-attr.cmd.txt;
//! evidence kernel/logs/rev-w25-sched-attr/.
//!
//! Contract recovery: the dispatch's brief file and its named
//! rev-w25-close-range sibling are both absent; the contract was
//! reconstructed from the merged rev-w25-mempolicy sibling.
//!
//! Re-derivations (all green): merge identity + the 17-file
//! window; the committed carrier log sha/line-count/mark census
//! + the door ledger recount vs init.c call sites AND the host
//! strace door-for-door; the wire's own uname guest-kernel
//! identity (6.6.14-0-virt #1-Alpine -- the F-W25MP-REV-1 class
//! does NOT apply); pack rerun byte-exact; the FOUR-way FEATURED
//! union ELF measure (merged tip 189/208 -- NOT the recorded
//! 188/207, which is the lane tip's sha 4d2c06e0 byte-exact);
//! the union-both graft (W25AT + W25CR statics both intact);
//! the uapi audit vs sched.h + unistd_64.h; the E2BIG-vs-EINVAL
//! undersize asymmetry + RESET_ON_FORK/KEEP_PARAMS semantics;
//! kallsyms real-doors proof; firstness (never called);
//! .gitignore negations function; ROWS seat + END decl.
//!
//! Findings: F-W25AT-REV-1..4 (all nn class) -- residue and
//! narrative/provenance falsifications only; the wire itself is
//! honest.
//!   F-1 committed .gitignore diff3 conflict residue
//!     (<<<<<<< HEAD / ||||||| 7db54d663 / ======= /
//!     >>>>>>> 5fbd5874a.. at :2072-2096 to EOF).
//!   F-2 stage narrative scrambled on ~12 points across the
//!     doc + init.c header chain + sidecar + impl pin header
//!     + the cnt comment decomposition.
//!   F-3 union-ELF fence provenance falsified -- the recorded
//!     sha/demand/baseline are transposed (lane-tip measure
//!     recorded as the union's; mempolicy's parent baseline
//!     substituted for this merge's real parent). True union:
//!     189 PT_LOAD demand 208, fence-exact held at the limit.
//!   F-4 "grep-verified zero hits" falsified -- the door names
//!     DO appear pre-merge (w25-sched-uart.h:61, W25_SCHED.md);
//!     the substance (never called) holds.
//!
//! One expected-red `defect_*` pin per finding asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_sched_attr.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sched-attr-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sched-attr-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sched-attr-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SCHED_ATTR.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-sched-attr.cmd.txt";
    const IMPL_PINS: &str = "kernel/tests/r01a-host/src/r_w25_sched_attr.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-sched-attr.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-sched-attr.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-sched-attr/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-sched-attr/carrier-release.host-smp1-m768.cmd.txt";
    const PROBE: &str = "kernel/logs/w25-sched-attr/host-probe.log";
    const DRYRUN: &str = "kernel/logs/w25-sched-attr/dry-run.out";
    const STRACE: &str = "kernel/logs/w25-sched-attr/dry-run.strace";
    const EVID_DIR: &str = "kernel/logs/rev-w25-sched-attr";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-sched-attr/elf-remeasure.txt";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-sched-attr/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-sched-attr/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-sched-attr/evidence-slices.log";
    const PACK_RERUN: &str = "kernel/logs/rev-w25-sched-attr/pack-rerun.txt";

    /// The 66 stage names in W25AT_STAGES / wire order (the
    /// census counts `all` as the 66th stage; `all+` is the
    /// uncounted presence-list continuation).
    const STAGES: [&str; 66] = [
        "ini", "gdf", "gpz", "gsz", "gsn", "gs4", "gsg", "gsb", "gfl", "gfk", "gft", "gpd", "gpn",
        "sot", "sni", "snr", "sne", "snl", "sbt", "sid", "sim", "sor", "sfr", "srr", "sro", "sfz",
        "sfx", "sfo", "sip", "sp4", "sp7", "spn", "dlf", "dlr", "dlz", "dli", "dlp", "dpo", "drn",
        "rof", "inh", "xpg", "xps", "xpr", "esr", "spd", "efl", "ekp", "ekm", "ekb", "erc", "edo",
        "ucf", "ucr", "uc0", "uci", "esz", "es1", "esb", "ebt", "ebz", "eft", "sfa", "cls", "cnt",
        "all",
    ];

    /// The reviewed merge identity: 0cc1cbb1d grafts exactly the
    /// lane's surface -- the loader re-aim (stage_span
    /// 3888..4096 + the w25-sched-attr clause), the census
    /// machinery in linux_leg.rs unioned onto the close-range
    /// graft, and the persona/header/pack files. The armed
    /// stage_span reads base 3888 limit 4096 (live-parsed).
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-sched-attr",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        let elf_pos = loader
            .find("elf_name: \"vmm_smoke.elf\"")
            .expect("vmm_smoke spec");
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail
            .find("stage_span: SlotSpan {")
            .expect("vmm_smoke stage_span");
        let span = &spec_tail[span_pos..span_pos + 400];
        assert_eq!(parse_field(span, "base: "), 3888, "armed base");
        assert_eq!(parse_field(span, "limit: "), 4096, "armed limit");
        let init = read_anchor(INIT_C);
        for needle in [
            "veridian-ldd guest: w25at ",
            "w25at_emit",
            "w25at_fail",
            "w25at_all",
            "w25at_n_sa",
            "w25at_n_ch",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every staged name literal is present.
        for name in STAGES {
            let lit = format!("\"{name}\"");
            assert!(init.contains(&lit), "init.c missing stage {lit}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25AT_SYS_sched_setattr  314",
            "W25AT_SYS_sched_getattr  315",
            "W25AT_FL_RESET_ON_FORK",
            "W25AT_FL_KEEP_PARAMS",
            "W25AT_EOPNOTSUPP",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        assert!(anchor_path(PACK_SH).exists(), "pack script missing");
    }

    /// The union-both graft kept the w25-close-range census
    /// machinery AND added the sched-attr census: both statics
    /// pairs, both arm pairs, both done prints coexist.
    #[test]
    fn union_graft_keeps_both_families() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static W25AT_STAGES: &str",
            "static W25AT_CTRS: [AtomicU64; 70]",
            "static W25CR_STAGES: &str",
            "static W25CR_CTRS: [AtomicU64; 26]",
            "w25at done:",
            "w25cr done:",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The packed blob is the 66 names in wire order.
        let blob_at = leg.find("static W25AT_STAGES: &str = \"").unwrap()
            + "static W25AT_STAGES: &str = \"".len();
        let blob_end = leg[blob_at..].find('"').unwrap() + blob_at;
        let blob_names: Vec<&str> = leg[blob_at..blob_end].split(' ').collect();
        assert_eq!(
            blob_names,
            STAGES.to_vec(),
            "W25AT_STAGES blob != the 66-name wire order"
        );
        // w25at done prints strictly after w25cr/w25mp done.
        let at_done = leg.find("w25at done:").expect("w25at done");
        let cr_done = leg.find("w25cr done:").expect("w25cr done");
        assert!(cr_done < at_done, "w25at done must print after w25cr");
        // The 2-site arm uses the shared prefix-scan helper.
        assert!(leg.contains("w25qc_dec_field"), "dec_field reuse gone");
    }

    /// The committed carrier's identity and the wire census:
    /// 155,060 lines at the recorded sha (re-hashed on this
    /// box), all 66 `w25at` marks singleton + `ok=1`, the
    /// ledger sa=45/ga=35/fx=12/ch=1, `w25at done:` strictly
    /// after the all-zero `w25qc`/`w25mp` tails, the presence
    /// list splits 38/27.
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
            let needle = format!("w25at {stage} ");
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
        // Census tail ordering: w25qc then w25mp then w25at.
        let at_pos = log.find("w25at done:").expect("w25at done");
        let mp_pos = log.find("w25mp done:").expect("w25mp done");
        let qc_pos = log.find("w25qc done:").expect("w25qc done");
        assert!(qc_pos < mp_pos && mp_pos < at_pos, "done ordering wrong");
        let at_done = log.lines().find(|l| l.contains("w25at done:")).unwrap();
        for needle in ["ini=1", "all=1", "sa=45", "ga=35", "fx=12", "ch=1"] {
            assert!(at_done.contains(needle), "done line missing {needle}");
        }
        // The presence list: `all` carries 38 names, `all+`
        // carries 27 (the aggregate excludes itself = 65
        // enumerated stage names).
        let all = log.lines().find(|l| l.contains("w25at all ")).unwrap();
        let allp = log.lines().find(|l| l.contains("w25at all+ ")).unwrap();
        let all_names = all.split("w25at all ").nth(1).unwrap().replace(" ok=1", "");
        let allp_names = allp
            .split("w25at all+ ")
            .nth(1)
            .unwrap()
            .replace(" ok=1", "");
        assert_eq!(all_names.split(' ').count(), 38, "all name count");
        assert_eq!(allp_names.split(' ').count(), 27, "all+ name count");
        // all+ never aliases the census: the done line has
        // all=1 and no all+= field.
        assert!(!at_done.contains("all+="), "all+ leaked into census");
    }

    /// The door ledger door-for-door: the host strace carries
    /// sched_setattr x45 + sched_getattr x35 from the parent
    /// plus the `inh` child's own getattr -- exactly the wire's
    /// `cnt sa=45 ga=35 fx=12 ch=1`; the child's call is the
    /// ch=1 child report, excluded from the parent tallies.
    /// The same ledger lands on the dry-run persona run.
    #[test]
    fn door_ledger_three_way() {
        let strace = read_anchor(STRACE);
        let sa = strace.matches("sched_setattr(").count();
        let ga = strace.matches("sched_getattr(").count();
        assert_eq!(sa, 45, "strace setattr calls");
        // 35 parent getattr calls + the inh child's own
        // getattr (one unfinished line; its `<... resumed>`
        // half carries no paren) = 36 textual hits.
        assert_eq!(ga, 36, "strace getattr lines (35 + child)");
        let log = read_anchor(LOG);
        let cnt = log.lines().find(|l| l.contains("w25at cnt ")).unwrap();
        for needle in ["sa=45", "ga=35", "fx=12", "ch=1"] {
            assert!(cnt.contains(needle), "cnt mark missing {needle}");
        }
        let dry = read_anchor(DRYRUN);
        let dcnt = dry.lines().find(|l| l.contains("w25at cnt ")).unwrap();
        for needle in ["sa=45", "ga=35", "fx=12", "ch=1"] {
            assert!(dcnt.contains(needle), "dry-run cnt missing {needle}");
        }
    }

    /// The guest kernel identity on the wire: the committed
    /// Alpine 6.6.14-0-virt payload's own uname, as printed in
    /// the kernel banner -- and NO authored surface claims a
    /// different guest (the F-W25MP-REV-1 class is absent here).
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
        for f in [LANE_DOC, LANE_SIDECAR, INIT_C, PROBE] {
            let s = read_anchor(f);
            assert!(
                !s.contains("7.1.13") && !s.contains("buildroot"),
                "{f} carries a falsified guest provenance"
            );
        }
        // The lane's own TRACK-U row: no 7.1.13/buildroot
        // provenance (other lanes' rows name it ambiently).
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-sched-attr |"))
            .expect("impl row");
        assert!(
            !row.contains("7.1.13") && !row.contains("buildroot"),
            "impl TRACK-U row carries a falsified guest provenance"
        );
    }

    /// The door-semantics evidence: the uapi audit, the eleven
    /// probe corrections, and the E2BIG-vs-EINVAL asymmetry are
    /// recorded in kernel-semantics.txt; the armed branches are
    /// visible in init.c and the header carries real uapi
    /// constants.
    #[test]
    fn kernel_semantics_evidence() {
        let sem = read_anchor(KERN_SEM);
        for needle in [
            "sched_setattr 314 / sched_getattr 315",
            "-E2BIG",
            "KEEP_PARAMS keeps the POLICY too",
            "RESET_ON_FORK reverts only PRIVILEGED params",
            "6.6.14-0-virt",
        ] {
            assert!(sem.contains(needle), "kernel-semantics missing {needle}");
        }
        // The wire's own asymmetry: set undersize -E2BIG vs
        // get undersize -EINVAL.
        let log = read_anchor(LOG);
        let es1 = log.lines().find(|l| l.contains("w25at es1 ")).unwrap();
        let gsz = log.lines().find(|l| l.contains("w25at gsz ")).unwrap();
        assert!(es1.contains("rc=-7"), "es1 lost -E2BIG: {es1}");
        assert!(gsz.contains("rc=-22"), "gsz lost -EINVAL: {gsz}");
        // The ROF/inh + uclamp forks on the wire.
        let inh = log.lines().find(|l| l.contains("w25at inh ")).unwrap();
        assert!(
            inh.contains("cpol=0") && inh.contains("cnic=0"),
            "inh: {inh}"
        );
        let ucf = log.lines().find(|l| l.contains("w25at ucf ")).unwrap();
        assert!(ucf.contains("rc=-95"), "ucf lost -EOPNOTSUPP: {ucf}");
    }

    /// Pack determinism: the gcc build sha and the cpio pack
    /// sha are byte-exact re-derived on this box (pack-rerun
    /// .txt) and agree with the lane's sidecar records; the
    /// bzImage kallsyms proof is recorded there too.
    #[test]
    fn pack_determinism_recorded() {
        let rerun = read_anchor(PACK_RERUN);
        for needle in [
            "d1c4298cb6f7b2edf203caad332b40ff0626c9defddb5ad42e791d3186bfffc3",
            "a2aaf552cef9d9e5bf4c41be7e57b9fddcc98680a3e75a1373eea7ae6ead534e",
            "BYTE-EXACT",
            "__x64_sys_sched_setattr",
            "init_dl_bw",
        ] {
            assert!(rerun.contains(needle), "pack-rerun missing {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("d1c4298c"), "sidecar init sha");
        assert!(sidecar.contains("a2aaf552"), "sidecar cpio sha");
    }

    /// The FOUR-way FEATURED union ELF measure is recorded in
    /// elf-remeasure.txt: the TRUE merged-tip union is 189
    /// PT_LOAD -> demand 208, which still fits the armed
    /// 3888..4096 band fence-exact (zero headroom). Live-parse
    /// the armed span + stack arm and redo the arithmetic with
    /// the real numbers.
    #[test]
    fn union_elf_remeasure_held() {
        let remeasure = read_anchor(ELF_REMEASURE);
        for needle in [
            "542c439317f6bd837add5e5b900f611e682efe09e295570bf5417e804ff13261",
            "4d2c06e0ac3fdece7e4cf672a815bc0a053dcd76832b45e5a0766834c86d6047",
            "= 189 PT_LOAD",
            "demand 208",
            "demand 207",
            "F-W25AT-REV-3",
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
        let stack: u64 = arm_tail
            .split('{')
            .nth(1)
            .and_then(|t| t.split('\n').nth(1))
            .and_then(|t| t.trim().parse().ok())
            .expect("stack arm value");
        const MEASURED_PT_LOAD: u64 = 189; // the TRUE merged-tip measure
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
    /// firstness substance is re-derived in source-audit.log:
    /// the door was never CALLED pre-merge.
    #[test]
    fn firstness_and_window() {
        let audit = read_anchor(SRC_AUDIT);
        for needle in ["ZERO kernel/src", "never CALLED", "+292522", "17 files"] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-sched-attr |"), "impl row");
    }

    /// The host-probe's eleven recorded corrections and both
    /// probe envelopes match the committed persona's stages.
    #[test]
    fn host_probe_corrections_honest() {
        let probe = read_anchor(PROBE);
        for needle in ["CORRECTION RECORDED", "PROBE1", "PROBE2", "-E2BIG"] {
            assert!(probe.contains(needle), "probe missing {needle}");
        }
        let init = read_anchor(INIT_C);
        // The armed branches: the nice-clamp edges, the E2BIG
        // set-door edges, the ROF arm on nice=-5, the uclamp
        // detector fork.
        for needle in [
            "W25AT_FL_RESET_ON_FORK",
            "W25AT_EOPNOTSUPP",
            "sched_nice = -5",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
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
            "F-W25AT-REV-1",
            "F-W25AT-REV-2",
            "F-W25AT-REV-3",
            "F-W25AT-REV-4",
            "0C/0M/0m/4nn",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-sched-attr-rev |"),
            "rev TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-sched-attr/**/*.log",
            "!kernel/logs/rev-w25-sched-attr/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_w25_sched_attr;"),
            "MODS admit missing"
        );
        assert!(
            successor_admits("| w25-sched-attr-rev |"),
            "ROWS admit missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w25_sched_attr;"),
            "END decl missing"
        );
        // The evidence dir itself exists and is populated.
        assert!(anchor_path(EVID_DIR).is_dir(), "evidence dir missing");
        let _ = repo_root();
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25AT-REV-1 (nn): the merge's `.gitignore` conflict
    /// was resolved by committing the diff3 markers
    /// themselves -- `<<<<<<< HEAD` :2072, `||||||| 7db54d663`
    /// :2089, `=======` :2090, `>>>>>>> 5fbd5874a..` :2096
    /// (to EOF). F-W25EF-REV-1 class residue. FIXED: no
    /// conflict-marker lines remain in .gitignore.
    #[test]
    fn defect_F_w25at_rev1_gitignore_residue() {
        let gi = read_anchor(GITIGNORE);
        let bad: Vec<&str> = gi
            .lines()
            .filter(|l| {
                l.starts_with("<<<<<<<")
                    || l.starts_with(">>>>>>>")
                    || l.starts_with("|||||||")
                    || l.trim() == "======="
            })
            .collect();
        assert!(
            bad.is_empty(),
            "F-W25AT-REV-1 unhealed: .gitignore still carries \
             committed diff3 conflict markers: {bad:?}"
        );
    }

    /// F-W25AT-REV-2 (nn): the stage narrative is scrambled on
    /// ~12 points across five authored surfaces while the code
    /// and wire are honest -- the doc's EINVAL family narrates
    /// stages the persona does not run, the init.c header chain
    /// claims nice=5 where the code arms -5 and "policy applied"
    /// where KEEP_PARAMS keeps the policy, the sidecar narrates
    /// 20ms deadline/period (code: 30/30) and a 40/26 presence
    /// split (wire: 38/27), the impl pin header names "prio
    /// 99/128/130 on OTHER" stages that do not exist, and the
    /// cnt comment's decomposition cannot sum to 45. FIXED:
    /// none of the falsified phrasings survive.
    #[test]
    fn defect_F_w25at_rev2_stage_narrative() {
        let doc = read_anchor(LANE_DOC);
        for falsified in [
            "prio=99",
            "prio=128",
            "prio=-4",
            "nice=40",
            "policy=4 (SCHED_ISO, reserved)",
            "unused-field counter",
        ] {
            assert!(
                !doc.contains(falsified),
                "F-W25AT-REV-2 unhealed: doc still narrates {falsified}"
            );
        }
        let init = read_anchor(INIT_C);
        for falsified in ["rof   set OTHER nice=5", "policy applied (readback pol 3)"] {
            assert!(
                !init.contains(falsified),
                "F-W25AT-REV-2 unhealed: init.c header still narrates {falsified}"
            );
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for falsified in ["20ms deadline", "<40 names>", "<26 names>"] {
            assert!(
                !sidecar.contains(falsified),
                "F-W25AT-REV-2 unhealed: sidecar still narrates {falsified}"
            );
        }
        let pins = read_anchor(IMPL_PINS);
        assert!(
            !pins.contains("prio 99/128/130"),
            "F-W25AT-REV-2 unhealed: impl pin header still narrates \
             prio 99/128/130 on OTHER"
        );
    }

    /// F-W25AT-REV-3 (nn): the recorded union-ELF fence
    /// provenance is transposed -- "188 PT_LOAD demand 207 vs
    /// baseline 189/208 delta -1" with union sha 4d2c06e0 is
    /// the LANE TIP's measure attributed to the merged tree;
    /// the true merged-tip union is 189 PT_LOAD demand 208
    /// (sha 542c4393), +1 over the real parent's 188/207.
    /// FIXED: the loader clause names the real union measure
    /// (or carries the supersession disclaimer the other
    /// clauses use) and the lane surfaces no longer record
    /// the transposed pair.
    #[test]
    fn defect_F_w25at_rev3_union_elf_provenance() {
        let loader = read_anchor(LOADER_RS);
        let clause_at = loader.find("Re-aim (w25-sched-attr").expect("clause");
        let clause_end = loader[clause_at..]
            .find("*/")
            .map(|i| clause_at + i)
            .unwrap_or(clause_at + 4000);
        let clause = &loader[clause_at..clause_end];
        let honest = clause.contains("542c4393")
            || clause.contains("189 PT_LOAD")
            || clause.contains("supersession")
            || clause.contains("lane measure recorded verbatim");
        assert!(
            honest,
            "F-W25AT-REV-3 unhealed: the loader's sched-attr clause \
             still records the lane-tip measure (188 PT_LOAD demand \
             207 sha 4d2c06e0) as the merged union's -- the real \
             union is 189 PT_LOAD demand 208 sha 542c4393"
        );
        for f in [LANE_DOC, LANE_SIDECAR] {
            let s = read_anchor(f);
            assert!(
                !s.contains("189/208"),
                "F-W25AT-REV-3 unhealed: {f} still pairs the union \
                 with a 189/208 baseline (the parent was 188/207; \
                 the UNION is the 189/208 side)"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-sched-attr |"))
            .expect("impl row");
        assert!(
            !row.contains("189/208"),
            "F-W25AT-REV-3 unhealed: TRACK-U still records the \
             transposed pair"
        );
    }

    /// F-W25AT-REV-4 (nn): the "grep-verified zero hits"
    /// firstness phrasing is falsified -- the door names DO
    /// appear in the claimed-zero dirs
    /// (tools/linux-guest/src/w25-sched-uart.h:61, which the
    /// sidecar itself cites six lines later;
    /// docs/tracku/W25_SCHED.md :202/:204/:232). The substance
    /// (never CALLED) holds. FIXED: the zero-hits phrasing is
    /// replaced with the honest never-called claim.
    #[test]
    fn defect_F_w25at_rev4_firstness_phrasing() {
        for f in [LANE_DOC, LANE_SIDECAR] {
            let s = read_anchor(f);
            assert!(
                !s.contains("zero hits"),
                "F-W25AT-REV-4 unhealed: {f} still claims \
                 grep-verified zero hits for the sched_attr door \
                 names (w25-sched-uart.h:61 + W25_SCHED.md carry \
                 them pre-merge; the door was never CALLED)"
            );
        }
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
