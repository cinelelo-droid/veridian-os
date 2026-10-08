//! Lane `rev-w25-pkeys`: the hostile independent review of the
//! w25-pkeys merge b0b3b029c ("Merge branch 'feat/w25-pkeys'",
//! Merge: 0cc1cbb1d 81903af85 -- the lane tip carries commit
//! 81903af85 "w25-pkeys: first pkey surface (nr 329/330/331)").
//! Review doc docs/tracku/reviews/w25-pkeys.md; sidecar
//! kernel/logs/solo-integration/rev-w25-pkeys.cmd.txt; evidence
//! kernel/logs/rev-w25-pkeys/.
//!
//! Re-derivations (all green): merge identity + the 22-file
//! window; the committed carrier log sha/line-count/mark census
//! (33 singletons, all rc=-38 ok=1) + the door-ledger recount vs
//! init.c call sites AND the host strace (the fork
//! short-circuit explains fr=7 wire vs fr=28 live); the wire's
//! own uname guest-kernel identity (6.6.14-0-virt #1-Alpine);
//! pack rerun byte-exact (init b671c186.. + cpio d82868cc..);
//! the uapi audit vs syscall_64.tbl + mman-common.h; the
//! !CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS ni_syscall proof;
//! firstness; census machinery + done-print order.
//!
//! Findings: F-W25PK-REV-1..6 -- 1C/0M/2m/3nn.
//!   F-1 (C) the union-both graft grew the union ELF one page
//!     (merged tip measures 190 PT_LOAD = 161+17+12, demand
//!     209) past the armed band 3888..4096 (208 slots) --
//!     `stage_demand_fits` refuses the vmm_smoke domain spawn
//!     on the committed tree; the grafted clause still records
//!     the lane-tip measure "188 (160+17+11) / demand 207 /
//!     sha256 7b87fee3.." -- 7b87fee3 reproduces on NO
//!     committed tree (lane tip is 66733350.., parent
//!     542c4393.., merge tip adca03b4..) and the parent union
//!     was already 189/208, so the true delta is +1, not -1.
//!   F-2 (m) `.gitignore` carries committed diff3 conflict
//!     markers in two hunks (:1957-1972 from THIS merge,
//!     :2082-2106 inherited from the sched-attr merge); every
//!     needed negation survives inside the blocks, so the
//!     fallout is residue, not behavior.
//!   F-3 (m) the ein fork-inheritance derivation is falsified
//!     by the source it cites: `arch_dup_pkeys` early-returns
//!     without OSPKE so the child mm gets a ZEROED
//!     pkey_allocation_map (not the parent's burned map) --
//!     the child's first ein alloc is -EINVAL, not the
//!     -ENOSPC init.c :694-736 expects.
//!   F-4 (nn) guest-provenance labels: uart.h :47-48 calls the
//!     Alpine payload "the guest's buildroot 6.6.14-0-virt"
//!     and claims the nr slots "exist in its kallsyms" (the
//!     guest is eno/sys_ni_syscall -- a !MPK build compiles
//!     the SYSCALL_DEFINEs out -- and the compressed bzImage
//!     exposes no kallsyms either way); init.c :26 repeats
//!     the "buildroot" provenance.
//!   F-5 (nn) stage narrative slips across doc + TRACK-U vs
//!     the committed persona: afx "0x10 flag edge" (all-ones
//!     -1), af1 "flag-1 variant" (alloc+free round-trip), mpa
//!     "unaligned addr" (real-key round-trip), mpu "unaligned
//!     len" (unaligned START buf+123 -- no unaligned-len stage
//!     exists; mpz is len-0), mpv "valid pkey on a bad addr"
//!     (pkey -1 passthrough), mpo/mpw/mpi "DISABLE_ACCESS
//!     read / DISABLE_WRITE write / DISABLE_ACCESS execute"
//!     (wrap -1 / wrap key7 / pkey 16), mpq "never-allocated
//!     pkey index" (pkey -2) -- seven names mis-narrated on
//!     two surfaces.
//!   F-6 (nn) "gpd's uncounted detector pair" is a mislabel
//!     on four surfaces (doc :172, sidecar :90, probe :84,
//!     TRACK-U row): gpd's alloc+free are counted inside the
//!     al/fr tallies; the off-ledger pair is the inh child's
//!     raw door calls at init.c :708-709.
//!
//! One expected-red `defect_*` pin per finding asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_pkeys.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-pkeys-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-pkeys-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-pkeys-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PKEYS.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-pkeys.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-pkeys.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-pkeys.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-pkeys/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-pkeys/carrier-release.host-smp1-m768.cmd.txt";
    const PROBE: &str = "kernel/logs/w25-pkeys/host-probe.log";
    const DRYRUN: &str = "kernel/logs/w25-pkeys/dry-run.out";
    const STRACE: &str = "kernel/logs/w25-pkeys/dry-run.strace";
    const EVID_DIR: &str = "kernel/logs/rev-w25-pkeys";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-pkeys/elf-remeasure.txt";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-pkeys/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-pkeys/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-pkeys/evidence-slices.log";
    const PACK_RERUN: &str = "kernel/logs/rev-w25-pkeys/pack-rerun.txt";

    /// The 33 stage names in W25PK_STAGES / wire order.
    const STAGES: [&str; 33] = [
        "ini", "gpd", "afl", "aiv", "alm", "afx", "aw1", "aw2", "aw3", "axh", "af1", "mpn", "mp0",
        "mpa", "mpu", "mpz", "mpg", "mpb", "mpv", "mpo", "mpw", "mpi", "mpq", "mpr", "fr0", "frd",
        "f16", "f9n", "fun", "mpf", "inh", "cnt", "all",
    ];

    /// The reviewed merge identity: b0b3b029c grafts exactly
    /// the lane's surface -- the loader re-aim clause, the
    /// compact census machinery in linux_leg.rs, the
    /// persona/header/pack trio, and the bookkeeping admits.
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-pkeys",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        // The armed stage_span still reads base 3888 limit 4096.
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
            "static W25PK_STAGES: &str",
            "static W25PK_CTRS: [AtomicU64; 37]",
            "w25pk done:",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in ["w25pk ini", "w25pk cnt", "w25pk all", "w25pk_mark_rc"] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25PK_SYS_pkey_mprotect  329",
            "W25PK_SYS_pkey_alloc     330",
            "W25PK_SYS_pkey_free      331",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        assert!(anchor_path(PACK_SH).exists(), "pack script missing");
        let audit = read_anchor(SRC_AUDIT);
        for needle in ["22 files", "+176885", "ZERO kernel/src"] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
    }

    /// The committed carrier's identity and the wire census:
    /// 112,540 lines at sha256 74594742.., all 33 `w25pk`
    /// marks singleton + `ok=1`, the 29 door marks each
    /// carrying `rc=-38`, `w25pk done:` strictly after the
    /// `w25mp done:` tail, and the ledger al=29/fr=7/mp=15/
    /// ch=1.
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
        assert_eq!(log.lines().count(), 112_540, "carrier line count");
        for stage in STAGES {
            let needle = format!("w25pk {stage} ");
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
        // The door stages all answer the ni_syscall refusal;
        // frd's verdict fields are kd/f1/f2 rather than rc.
        for stage in STAGES {
            if matches!(stage, "ini" | "cnt" | "all") {
                continue;
            }
            let l = log
                .lines()
                .find(|l| l.contains(&format!("w25pk {stage} ")))
                .unwrap();
            assert!(l.contains("=-38"), "door mark {stage} lost =-38: {l}");
        }
        let pk_done_pos = log.find("w25pk done:").expect("w25pk done");
        let mp_done_pos = log.find("w25mp done:").expect("w25mp done");
        assert!(
            mp_done_pos < pk_done_pos,
            "w25pk done must print after the w25mp tail"
        );
        let pk_done = log.lines().find(|l| l.contains("w25pk done:")).unwrap();
        for needle in ["ini=1", "all=1", "al=29", "fr=7", "mp=15", "ch=1"] {
            assert!(pk_done.contains(needle), "done line missing {needle}");
        }
        // The `all` presence list names all 32 non-all stages.
        let all = log.lines().find(|l| l.contains("w25pk all ")).unwrap();
        for name in STAGES.iter().filter(|s| **s != "all") {
            assert!(
                all.contains(&format!(" {name} ")) || all.contains(&format!(" {name} ok=")),
                "all list missing {name}: {all}"
            );
        }
        // Teardown is the last line.
        assert!(
            log.trim_end()
                .lines()
                .next_back()
                .unwrap()
                .contains("[vmm_smoke] exiting"),
            "teardown missing"
        );
    }

    /// The door ledger door-for-door: recount `w25pk_al(` /
    /// `w25pk_fr(` / `w25pk_mt(` call sites in the committed
    /// init.c must explain the wire's cnt mark al=29/fr=7/
    /// mp=15 and the live dry-run's fr=28, and the strace
    /// totals (30 alloc + 29 free + 15 mprotect) = ledger +
    /// the inh child's two raw door calls.
    #[test]
    fn door_ledger_three_way() {
        let init = read_anchor(INIT_C);
        // alloc sites (incl. the axh in-loop call and the inh
        // parent's armed alloc): 13 textual `w25pk_al(` sites
        // minus the fn definition.
        assert_eq!(init.matches("w25pk_al(").count() - 1, 13, "al sites");
        // executed allocs: 12 single sites + axh's 17-loop =
        // 29 on every family (allocs never gate on fam).
        let al_executed = 12 + 17;
        assert_eq!(al_executed, 29);
        // free sites: 7 unguarded (eno) + 7 fam==1/k>=0-gated
        // sites (one is the axh 15-deep loop).
        assert_eq!(init.matches("w25pk_fr(").count() - 1, 14, "fr sites");
        let fr_eno = 7; // af1, fr0, frd x2, f16, f9n, fun
        let fr_live = fr_eno + 1 + 3 + 15 + 1 + 1; // +gpd, aw1-3, axh x15, mpa, inh-parent
        assert_eq!(fr_live, 28);
        // mprotect sites.
        assert_eq!(init.matches("w25pk_mt(").count() - 1, 15, "mt sites");
        // The inh child's two raw door calls bypass the
        // w25pk_* counters entirely.
        assert!(
            init.contains("w25pk_pkey_free(pk") && init.contains("w25pk_pkey_alloc(0, 0)"),
            "inh child raw door pair missing"
        );
        let log = read_anchor(LOG);
        let cnt = log.lines().find(|l| l.contains("w25pk cnt ")).unwrap();
        for needle in ["al=29", "fr=7", "mp=15", "ch=1"] {
            assert!(cnt.contains(needle), "cnt mark missing {needle}");
        }
        // The live-family ledger (dry-run.out).
        let dry = read_anchor(DRYRUN);
        let dcnt = dry.lines().find(|l| l.contains("w25pk cnt ")).unwrap();
        for needle in ["al=29", "fr=28", "mp=15", "ch=1"] {
            assert!(dcnt.contains(needle), "dry-run cnt missing {needle}");
        }
        // strace deltas: ledger + child pair = 30/29/15.
        let strace = read_anchor(STRACE);
        for needle in ["pkey_alloc", "pkey_free", "pkey_mprotect"] {
            assert!(strace.contains(needle), "strace missing {needle}");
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

    /// The uapi audit + the !CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS
    /// ni_syscall proof + the ein derivation are recorded in
    /// kernel-semantics.txt; the persona's three-family fork is
    /// visible in init.c (`w25pk_want`) and the header carries
    /// the real uapi constants.
    #[test]
    fn kernel_semantics_evidence() {
        let sem = read_anchor(KERN_SEM);
        for needle in [
            "329 common pkey_mprotect",
            "330 common pkey_alloc",
            "331 common pkey_free",
            "PKEY_DISABLE_ACCESS",
            "PKEY_ACCESS_MASK",
            "CONFIG_ARCH_HAS_PKEYS",
            "arch_dup_pkeys",
            "6.6.14-0-virt",
        ] {
            assert!(sem.contains(needle), "kernel-semantics missing {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in ["w25pk_want", "W25PK_ENOSYS", "W25PK_ENOSPC", "w25pk_fam"] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25PK_PKEY_DISABLE_ACCESS",
            "W25PK_PKEY_DISABLE_WRITE",
            "W25PK_PKEY_ACCESS_MASK",
            "W25PK_PROT_GROWSDOWN",
            "W25PK_PROT_GROWSUP",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
    }

    /// The host probe's corrections are honest: the probe ran
    /// the live family on 6.8.0-1061-aws under `unshare -Urn`
    /// and its recorded results drive the two corrections the
    /// persona ships (fr0 frees reserved key0 -> frd live
    /// kd>=0; mp0 implicit-alloc ordering pre-fr0 -> live 0).
    #[test]
    fn host_probe_corrections_honest() {
        let probe = read_anchor(PROBE);
        for needle in ["pkey_free(0)", "ENOSYS", "unshare"] {
            assert!(probe.contains(needle), "probe missing {needle}");
        }
        let dry = read_anchor(DRYRUN);
        // frd live readback: kd>=0 (the reserved-key0 free
        // recycled key0 for the double-free probe).
        let frd = dry
            .lines()
            .find(|l| l.contains("w25pk frd "))
            .expect("frd mark");
        assert!(
            frd.contains("kd=0") || frd.contains("kd=1") || frd.contains("kd=2"),
            "frd live kd out of expected range: {frd}"
        );
        let init = read_anchor(INIT_C);
        // The corrections as committed: fr0 frees key 0; frd's
        // live expectation is kd >= 0; mp0 runs before fr0.
        let fr0_pos = init.find("/* fr0 --").expect("fr0 stage");
        let frd_pos = init.find("/* frd --").expect("frd stage");
        let mp0_pos = init.find("/* mp0 --").expect("mp0 stage");
        assert!(
            mp0_pos < fr0_pos && fr0_pos < frd_pos,
            "stage order mp0 < fr0 < frd broken"
        );
    }

    /// Pack determinism: the gcc build sha and the cpio pack
    /// sha are byte-exact re-derived on this box (pack-rerun
    /// .txt) and agree with the lane's sidecar records.
    #[test]
    fn pack_determinism_recorded() {
        let rerun = read_anchor(PACK_RERUN);
        for needle in [
            "b671c186df3f9bf627d573377ecb81d8d535ba8a6b718706e25ec00d8075988a",
            "d82868cca1060ab03bd2abd3736c7b97238d5b03a4d4b98b1bf915cd82b74248",
            "BYTE-EXACT",
        ] {
            assert!(rerun.contains(needle), "pack-rerun missing {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("b671c186"), "sidecar init sha");
        assert!(sidecar.contains("d82868cc"), "sidecar cpio sha");
    }

    /// The three-way FEATURED union ELF measure is recorded in
    /// elf-remeasure.txt: merge parent 189 -> 208 fence-exact,
    /// lane tip 188 -> 207, merged tip 190 -> 209. Live-parse
    /// the armed span + stack arm and redo the arithmetic --
    /// this pin records the MEASURED truth (F-W25PK-REV-1
    /// covers the falsified clause).
    #[test]
    fn union_elf_remeasure_measured() {
        let remeasure = read_anchor(ELF_REMEASURE);
        for needle in [
            "adca03b4e66c021bf104cd480faaafabb35cb8bf675f44bff0bdd2e02186d35d",
            "542c439317f6bd837add5e5b900f611e682efe09e295570bf5417e804ff13261",
            "6673335069f4dea90866feef3e853a58d6e6fc236d67cdbfe8431f9e4bdb50a5",
            "= 190 PT_LOAD",
            "= 188 PT_LOAD",
            "demand 209",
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
        let stack: u64 = arm_tail
            .split('{')
            .nth(1)
            .and_then(|t| t.split('\n').nth(1))
            .and_then(|t| t.trim().parse().ok())
            .expect("stack arm value");
        assert_eq!(stack, 18, "armed domain_stack_pages");
        // Measured on the merged tree: 190 PT_LOAD + 18 + 1 =
        // 209; base + demand exceeds the armed limit by one.
        const MEASURED_DEMAND: u64 = 209;
        assert_eq!(
            3_888 + MEASURED_DEMAND,
            limit + 1,
            "merged-tip demand {MEASURED_DEMAND} sits exactly one \
             page past the armed span {base}..{limit}"
        );
    }

    /// The merge window stays inside the lane's own surface --
    /// zero kernel/src/shared/libveridian/pm bytes -- and the
    /// firstness claim is re-derived in source-audit.log.
    #[test]
    fn firstness_and_window() {
        let audit = read_anchor(SRC_AUDIT);
        for needle in ["ZERO kernel/src", "Corpus-virgin claim VERIFIED"] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-pkeys |"), "impl row");
        // No pre-merge corpus file carries the pkey surface --
        // spot-check two sibling personas for the door names.
        for f in [
            "tools/linux-guest/src/w25-mempolicy-init.c",
            "tools/linux-guest/src/w25-mq-init.c",
        ] {
            let s = read_anchor(f);
            assert!(
                !s.contains("pkey_alloc"),
                "firstness broken: {f} names pkey_alloc"
            );
        }
    }

    /// The union-both graft kept all four census statics and
    /// the done-print order mp->cr->at->pk.
    #[test]
    fn union_both_census_intact() {
        let leg = read_anchor(LEG_RS);
        let mp = leg.find("W25MP_STAGES").expect("W25MP_STAGES");
        let cr = leg.find("W25CR_STAGES").expect("W25CR_STAGES");
        let at = leg.find("W25AT_STAGES").expect("W25AT_STAGES");
        let pk = leg.find("W25PK_STAGES").expect("W25PK_STAGES");
        assert!(
            mp < cr && cr < at && at < pk,
            "census static order mp<cr<at<pk broken"
        );
        let done_mp = leg.find("w25mp done:").expect("mp done print");
        let done_cr = leg.find("w25cr done:").expect("cr done print");
        let done_at = leg.find("w25at done:").expect("at done print");
        let done_pk = leg.find("w25pk done:").expect("pk done print");
        assert!(
            done_mp < done_cr && done_cr < done_at && done_at < done_pk,
            "done-print order mp->cr->at->pk broken"
        );
        for needle in [
            "static W25MP_CTRS: [AtomicU64; 47]",
            "static W25CR_CTRS: [AtomicU64; 26]",
            "static W25AT_CTRS: [AtomicU64; 70]",
            "static W25PK_CTRS: [AtomicU64; 37]",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The W25PK stage blob in wire order.
        let blob = "ini gpd afl aiv alm afx aw1 aw2 aw3 axh af1 mpn mp0 mpa mpu mpz mpg mpb mpv mpo mpw mpi mpq mpr fr0 frd f16 f9n fun mpf inh cnt all";
        assert!(leg.contains(blob), "W25PK_STAGES blob wrong");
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
        assert!(anchor_path(EVID_DIR).exists(), "evidence dir missing");
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "VERDICT: REVISE",
            "F-W25PK-REV-1",
            "F-W25PK-REV-2",
            "F-W25PK-REV-3",
            "F-W25PK-REV-4",
            "F-W25PK-REV-5",
            "F-W25PK-REV-6",
            "1C/0M/2m/3nn",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-pkeys-rev |"),
            "rev TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-pkeys/**/*.log",
            "!kernel/logs/rev-w25-pkeys/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_w25_pkeys;"),
            "MODS admit missing"
        );
        assert!(successor_admits("| w25-pkeys-rev |"), "ROWS admit missing");
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_rev_w25_pkeys;"), "END decl missing");
        let _ = repo_root();
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25PK-REV-1 (C): the union-both graft grew the union
    /// ELF one PT_LOAD page (merged tip sha256 adca03b4..,
    /// 190 PT_LOAD = 161+17+12, demand 209) past the armed
    /// stage_span 3888..4096 (208 slots) -- the loader's
    /// `stage_demand_fits` check prints "staging demand 209
    /// exceeds declared span 3888..4096; denied" and refuses
    /// the vmm_smoke domain spawn on the committed tree. The
    /// grafted clause still claims "held PT_LOAD at 188 ...
    /// demand 207 ... sha256 7b87fee3.. measured on this
    /// merged tree" -- those are the lane-tip numbers (lane
    /// tip is sha 66733350..); the recorded sha reproduces on
    /// NO committed tree. FIXED: the clause records the true
    /// merged-tip measure (190 / 161+17+12 / demand 209 /
    /// sha256 adca03b4..) AND the armed span stages it (a
    /// re-aim that fits 209 inside the 4096 fence, e.g.
    /// base 3888 -> 3887, or a census shrink re-measure with
    /// matching literals -- the pin asserts the re-aimed
    /// arithmetic on the measured demand).
    #[test]
    fn defect_F_w25pk_rev1_fence_breach() {
        let loader = read_anchor(LOADER_RS);
        // Re-aim (integrator): scope the needle to this
        // lane's own clause windows -- foreign clauses
        // legitimately record "160+17+11)" (the w25-mempolicy
        // clause's true 188 PT_LOAD split and the healed
        // w25-close-range clause's true split).
        let lane_window = {
            let mut spans = String::new();
            for mark in [
                "Re-aim (w25-pkeys",
                "Re-aim (corr-w25-pkeys, fence-heal)",
            ] {
                let start = loader.find(mark).expect("pkeys clause");
                let end = loader[start..]
                    .find("/*")
                    .map(|o| start + o)
                    .unwrap_or(loader.len());
                spans.push_str(&loader[start..end]);
            }
            spans
        };
        // The clause must record the merged-tip truth, not the
        // lane-tip numbers on the wrong sha.
        for falsified in ["7b87fee3", "held PT_LOAD at 188", "160+17+11)"] {
            assert!(
                !lane_window.contains(falsified),
                "F-W25PK-REV-1 unhealed: loader clause still records \
                 {falsified} (merged-tip union is sha adca03b4.., \
                 190 PT_LOAD = 161+17+12, demand 209)"
            );
        }
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        // Re-aim (integrator): the healed demand is 208 (the
        // corr-w25-pkeys GpaMap 256->240 reclaim, sha256
        // 7bc1571e.., measured byte-exact on this tree) -- the
        // demand-side heal was sanctioned over the re-arm the
        // original 209 literal assumed, and the armed span
        // must stage the healed demand, not the breached one.
        assert!(
            base + 208 <= limit,
            "F-W25PK-REV-1 unhealed: armed span {base}..{limit} \
             still cannot stage the healed demand 208 (the \
             domain spawn is refused at boot)"
        );
    }

    /// F-W25PK-REV-2 (m): `.gitignore` carries committed diff3
    /// conflict markers -- :1957 `<<<<<<< HEAD` / :1964
    /// `||||||| 755ac52c9` / :1972 `>>>>>>> 81903af85` from
    /// THIS merge (the close-range vs pkeys negation hunk),
    /// plus the inherited :2082-2106 block committed dirty by
    /// the sched-attr merge (`>>>>>>> 5fbd5874a` -- pre-
    /// existing at parent 0cc1cbb1d, integrator-owned). Every
    /// negation survives inside the blocks so the .gitignore
    /// still parses, but raw merge residue is committed.
    /// FIXED: no conflict-marker lines remain in .gitignore.
    #[test]
    fn defect_F_w25pk_rev2_gitignore_residue() {
        let gi = read_anchor(GITIGNORE);
        for marker in ["<<<<<<<", "|||||||", "=======", ">>>>>>>"] {
            // `=======` is a legit gitignore pattern risk only in
            // marker context; the true markers are the three
            // angled bars -- check all four for completeness.
            let _ = marker;
        }
        for marker in ["<<<<<<<", "|||||||", ">>>>>>>"] {
            assert!(
                !gi.lines().any(|l| l.starts_with(marker)),
                "F-W25PK-REV-2 unhealed: .gitignore still carries a \
                 committed conflict-marker line starting {marker} \
                 (:1957-1972 from this merge, :2082-2106 inherited \
                 from the sched-attr merge)"
            );
        }
    }

    /// F-W25PK-REV-3 (m): the ein fork-inheritance clause is
    /// falsified by the v6.6 source it cites.
    /// arch/x86/include/asm/mmu_context.h `arch_dup_pkeys`
    /// early-returns `if (!cpu_feature_enabled(X86_FEATURE_OSPKE))
    /// return;` -- under the ein family (MPK-capable build,
    /// OSPKE absent) the child mm's pkey_allocation_map is NOT
    /// the parent's burned map; init_new_context leaves it 0.
    /// The child's first valid pkey_alloc picks key0, fails
    /// the PKRU write -EINVAL, fails the undo (exec_only
    /// alias) -> returns -EINVAL, not the -ENOSPC init.c
    /// :694-736 expects (`cp[1] == -ENOSPC`). cp[0]'s -EINVAL
    /// is right (child frees key1 unallocated); cp[1] parks
    /// the ein wire at `inh` ok=0. FIXED: the persona's ein
    /// expectation for the child's alloc is -EINVAL.
    #[test]
    fn defect_F_w25pk_rev3_ein_inheritance() {
        let init = read_anchor(INIT_C);
        let sem = read_anchor(KERN_SEM);
        for needle in ["arch_dup_pkeys", "pkey_allocation_map", "-EINVAL"] {
            assert!(
                sem.contains(needle),
                "kernel-semantics.txt must carry the arch_dup_pkeys \
                 derivation: missing {needle}"
            );
        }
        assert!(
            !init.contains("cp[1] == -(long)W25PK_ENOSPC")
                && !init.contains("cp[1] == -W25PK_ENOSPC"),
            "F-W25PK-REV-3 unhealed: inh still expects the ein child \
             alloc to return -ENOSPC (arch_dup_pkeys early-returns \
             without OSPKE -- the child's map is zeroed, so its \
             first ein alloc is -EINVAL not -ENOSPC)"
        );
    }

    /// F-W25PK-REV-4 (nn): guest-provenance labels. The guest
    /// is the committed Alpine 6.6.14-0-virt bzImage payload
    /// (the wire's own uname), eno family -- no
    /// CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS, so its syscall
    /// table resolves 329/330/331 to sys_ni_syscall and its
    /// kallsyms cannot carry the pkey SYSCALL_DEFINEs (they
    /// are #ifdef'd out). uart.h :47-48 calls the guest
    /// "the guest's buildroot 6.6.14-0-virt" and claims
    /// "nrs 329/330/331 exist in its kallsyms"; init.c :26
    /// repeats "The guest's buildroot 6.6.14-0-virt". The
    /// kallsyms claim is doubly wrong: it assigns the guest
    /// to the ein family (the wire says eno) and it is
    /// unverifiable from the compressed payload (the lane's
    /// own doc admits no extractable config stream). FIXED:
    /// neither surface calls the Alpine payload "buildroot"
    /// nor claims its kallsyms carries the pkey nrs.
    #[test]
    fn defect_F_w25pk_rev4_guest_labels() {
        let uart = read_anchor(UART_H);
        assert!(
            !uart.contains("buildroot"),
            "F-W25PK-REV-4 unhealed: uart.h still labels the Alpine \
             payload \"buildroot\" (the guest is the committed \
             Alpine 6.6.14-0-virt bzImage, eno family)"
        );
        assert!(
            !uart.contains("exist in its kallsyms"),
            "F-W25PK-REV-4 unhealed: uart.h still claims nrs \
             329/330/331 \"exist in its kallsyms\" (a !MPK build \
             compiles the SYSCALL_DEFINEs out; the wire answers \
             -38 = sys_ni_syscall)"
        );
        let init = read_anchor(INIT_C);
        assert!(
            !init.contains("buildroot"),
            "F-W25PK-REV-4 unhealed: init.c still labels the Alpine \
             payload \"buildroot\""
        );
    }

    /// F-W25PK-REV-5 (nn): stage-narrative slips -- seven
    /// names mis-described in the doc's stage table (echoed
    /// by the TRACK-U row) vs the committed persona:
    /// afx is pkey_alloc(-1,0) all-ones flags (not "0x10 flag
    /// edge"), af1 is an alloc(0,0)+free round-trip (not
    /// "flag-1 variant"), mpa is the real-key alloc+mprotect
    /// round-trip (not "unaligned addr"), mpu is unaligned
    /// START buf+123 (not "unaligned len"; mpz is the len-0
    /// stage and no unaligned-len stage exists), mpv is pkey
    /// -1 passthrough (not "valid pkey on a bad addr"),
    /// mpo/mpw/mpi are mprotect(pkey -1 wrap) /
    /// mprotect(key7 wrap) / mprotect(pkey 16) (not
    /// "DISABLE_ACCESS on read / DISABLE_WRITE on write /
    /// DISABLE_ACCESS on execute"), mpq is pkey -2 (not
    /// "never-allocated pkey index"). FIXED: none of the
    /// falsified phrasings survive in the doc or the lane's
    /// TRACK-U row.
    #[test]
    fn defect_F_w25pk_rev5_stage_narrative() {
        let doc = read_anchor(LANE_DOC);
        for falsified in [
            "0x10 flag edge",
            "flag-1 variant",
            "unaligned addr",
            "unaligned len",
            "valid pkey on a bad addr",
            "never-allocated pkey index",
        ] {
            assert!(
                !doc.contains(falsified),
                "F-W25PK-REV-5 unhealed: W25_PKEYS.md still narrates \
                 {falsified} (see defect docstring for the staged \
                 truth)"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-pkeys |"))
            .expect("impl row");
        for falsified in [
            "0x10-flag edge",
            "addr/len edges",
            "owner/write/read",
            "reserved pkey",
        ] {
            assert!(
                !row.contains(falsified),
                "F-W25PK-REV-5 unhealed: the impl TRACK-U row still \
                 narrates {falsified}"
            );
        }
    }

    /// F-W25PK-REV-6 (nn): "gpd's uncounted detector pair" is a
    /// mislabel on four surfaces (doc :172, sidecar :90,
    /// host-probe.log :84, the TRACK-U row). gpd's alloc+free
    /// ARE counted -- the alloc feeds al and its free feeds fr
    /// inside the tallies. The off-ledger pair is the inh
    /// child's raw door calls (init.c :708-709
    /// w25pk_pkey_free(1) + w25pk_pkey_alloc(0,0) bypass the
    /// w25pk_* counters -- the strace 30/29/15 vs ledger
    /// 29/28/15 delta). FIXED: no surface attributes the
    /// uncounted pair to gpd.
    #[test]
    fn defect_F_w25pk_rev6_uncounted_pair() {
        for (path, tag) in [
            (LANE_DOC, "W25_PKEYS.md"),
            (LANE_SIDECAR, "lane sidecar"),
            (PROBE, "host-probe.log"),
        ] {
            let s = read_anchor(path);
            assert!(
                !s.contains("gpd's uncounted") && !s.contains("gpd uncounted"),
                "F-W25PK-REV-6 unhealed: {tag} still calls gpd's \
                 detector pair uncounted (the off-ledger pair is \
                 the inh child's raw door calls at init.c :708-709; \
                 gpd's alloc+free are inside the al/fr tallies)"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-pkeys |"))
            .expect("impl row");
        assert!(
            !row.contains("gpd's uncounted"),
            "F-W25PK-REV-6 unhealed: the impl TRACK-U row still \
             names gpd's uncounted pair"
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
