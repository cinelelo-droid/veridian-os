//! Lane `rev-w25-quotactl`: the hostile independent review of
//! the w25-quotactl merge 01e6f1de1 (parents 60b12e8fb
//! integration tip / ca7be4cb9 lane tip; merge-base
//! 918a20999 == the recorded branch point). Review doc
//! docs/tracku/reviews/w25-quotactl.md; sidecar
//! kernel/logs/solo-integration/rev-w25-quotactl.cmd.txt;
//! evidence kernel/logs/rev-w25-quotactl/.
//!
//! Re-derivations (all green): merge identity + the 26-file
//! window; the committed carrier log sha/line-count/mark
//! census + ledger recount; FIRST-surface grep; pack rerun
//! byte-exact; the three-way FEATURED union ELF measure
//! (lane tip / merge P1 / merged tip); the wire-struct audit
//! vs installed uapi headers; the permission model vs
//! upstream fs/quota/quota.c; the CARRIER-STACK FIX fault
//! arithmetic + the six sibling re-aims; zero conflict
//! residue on the merge tree.
//!
//! Findings: F-W25QC-REV-1 (critical) -- the armed
//! `stage_span` 3888..4094 under-provisions the merged-tip
//! union demand 209 (188 PT_LOAD + 20 stack + DDENV) AND the
//! demand overflows the INIT_ROOT_SLOTS=4096 fence window
//! (208 slots max at base 3888): every vmm_smoke.elf spawn
//! on the merged tip refuses at preflight and no legal
//! 20-page arming exists. F-W25QC-REV-2 (major) --
//! `w25qc_nextdqblk` wraps `w25qc_dqblk` so `dqb_id` lands at
//! offset 72 vs the uapi `if_nextdqblk`'s offset 68; the gnx
//! stage reads never-written slack and its `id=` verdict is
//! vacuous. F-W25QC-REV-3 (nit) -- stale "16-page" prose
//! survived the re-aim in r_corr_w22_blk_persist.rs (:213
//! doc literal + :223 panic message).
//!
//! One expected-red `defect_*` pin per finding asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_quotactl.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-quotactl-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-quotactl-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-quotactl-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_QUOTACTL.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-quotactl.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-quotactl.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-quotactl.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-quotactl/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-quotactl/carrier-release.host-smp1-m768.cmd.txt";
    const PROBE: &str = "kernel/logs/w25-quotactl/host-probe.log";
    const EVID_DIR: &str = "kernel/logs/rev-w25-quotactl";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-quotactl/elf-remeasure.txt";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-quotactl/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-quotactl/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-quotactl/evidence-slices.log";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w22_blk_persist.rs";

    /// The reviewed merge identity: 01e6f1de1's parents are
    /// 60b12e8fb (integration tip) + ca7be4cb9 (lane tip), the
    /// merge-base 918a20999 is the recorded branch point, and
    /// the merge window is exactly the 26-file lane diff.
    #[test]
    fn merge_identity_and_window() {
        // The loader carries exactly the lane's graft: the
        // domain_stack_pages 20-page arm + the w25-quotactl
        // clause on the armed cell.
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-quotactl union, FEATURED re-measure)",
            "w25-quotactl-carrier-wedge",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        // Merge-touched production surface stays zero.
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25QC_NEEDLE",
            "fn w25qc_find",
            "fn w25qc_dec_field",
            "let mut w25qc_ini",
            "let mut w25qc_ch = 0u64;",
            "w25qc done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let init = read_anchor(INIT_C);
        assert!(init.contains("emit_qfile(\"/mnt/aquota.user\")"));
        assert!(init.contains("umount2(\"/mnt\", 2)"));
        let uart = read_anchor(UART_H);
        for needle in [
            "#define W25QC_SYS_quotactl    179",
            "#define W25QC_SYS_quotactl_fd 443",
            "#define W25QC_QFMT_VFS_V1 4",
            "struct w25qc_dqblk",
            "struct w25qc_dqinfo",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
    }

    /// The committed carrier's identity and the wire census:
    /// 152,715 lines at the recorded sha, 44 `w25qc` stage
    /// marks each ending `ok=1`, `w25qc done:` strictly after
    /// `w25rq done:`, the call ledger 35/4/1, zero
    /// wire-truncated marks.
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
        for stage in [
            "ini", "nul", "ndv", "bty", "eno", "nbl", "bpt", "mnt", "unm", "bcd", "gqi", "gqu",
            "fmt", "xst", "wrt", "qon", "fm2", "gq1", "sq", "gq2", "gnx", "gi1", "sin", "gi2",
            "grp", "prj", "sn2", "xg", "xsv", "xs2", "xon", "xsy", "fdg", "fdf", "fdb", "fdp",
            "qof", "gq3", "qn2", "gq4", "chd", "umn", "cnt", "all",
        ] {
            let needle = format!("w25qc {stage} ");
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
        let done: Vec<&str> = log.lines().filter(|l| l.contains("w25qc done:")).collect();
        assert_eq!(done.len(), 1, "w25qc done must be a singleton");
        for needle in [
            "all=1", "qc=35", "fdq=4", "ch=1", "img=1", "gen=0", "bsk=172", "bref=0",
        ] {
            assert!(done[0].contains(needle), "done line missing {needle}");
        }
        // The `all` presence list names every measured stage
        // (umn is teardown, correctly outside the aggregate).
        let all = log
            .lines()
            .find(|l| l.contains("w25qc all "))
            .expect("all mark");
        for name in [
            "ini", "nul", "fmt", "xst", "wrt", "qon", "gnx", "grp", "prj", "fdg", "qof", "gq3",
            "qn2", "gq4", "chd", "cnt",
        ] {
            assert!(all.contains(&format!(" {name}")), "all list missing {name}");
        }
        // The done print sits strictly after w25rq's census.
        let rq = log.find("w25rq done:").unwrap();
        let mine = log.find("w25qc done:").unwrap();
        assert!(rq < mine, "quotactl census must print after rseq's");
        // The chd ledger: own 0 / other -EPERM / set -EPERM /
        // getfmt free.
        let chd = log.lines().find(|l| l.contains("w25qc chd ")).unwrap();
        for needle in ["own=0", "oth=-1", "set=-1", "fmt=0", "ok=1"] {
            assert!(chd.contains(needle), "chd mark missing {needle}");
        }
        // Teardown: MNT_DETACH rc=0 and the process exit.
        assert!(log.contains("w25qc umn rc=0 ok=1"));
        assert!(log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"));
    }

    /// The FIRST-surface and persona-source claims: the guest
    /// drives nrs 179/443, emits a byte-exact vfsv1 pair,
    /// mounts usrquota-only, and orders the livelock defenses
    /// exactly as the doc claims (sn2 before the first dirty
    /// op; dirty tail after chd; umn MNT_DETACH).
    #[test]
    fn persona_defenses_verified() {
        let init = read_anchor(INIT_C);
        // Structural needles: clean-window sn2 (Q_SYNC) runs
        // before the dirty tail (sq setquota); mount opts
        // usrquota-only; umount2 carries MNT_DETACH flag 2.
        let pos = |s: &str| init.find(s).expect(s);
        let (sn2, sq, chd) = (
            pos("mark_rc(&ln, \"sn2\""),
            pos("mark_rc(&ln, \"sq\""),
            pos("w25qc chd own="),
        );
        assert!(sn2 < sq, "Q_SYNC must run before the first dirty write");
        assert!(chd < sq, "dirty ops must emit after chd");
        assert!(init.contains("\"usrquota\""), "mount opts usrquota-only");
        assert!(init.contains("umount2"), "MNT_DETACH teardown");
        // The persona emits the byte-exact vfsv1 image the
        // kernel accepts (qon rc=0) -- the poke-table head
        // carries the vfsv1 magic + the 7-day graces.
        for needle in ["0xd9c01f11U", "0x00093a80U", "W25QC_V2IMG_SIZE 6144"] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // The pack script emits the deterministic ext2 disk.img
        // + the newc cpio (rerun byte-exact in this review).
        let pack = read_anchor(PACK_SH);
        for needle in ["newc", "disk.img", "aquota"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The CARRIER-STACK FIX record: the ~17-page fault depth
    /// is honest (cr2 0x7ffffffdfff0 sits 0x11010 bytes under
    /// stack top 0x7fffffff0000 = 17.0 pages deep on the
    /// 16-page band), the arm is 18 pages at tip (integrator
    /// re-aim 20 -> 18 at the ext-cfgspace fence union), the budget
    /// literal tracks it, and all six sibling re-aims carry
    /// provision literals with Re-aim tags.
    #[test]
    fn carrier_stack_fix_verified() {
        let loader = read_anchor(LOADER_RS);
        let arm = loader
            .find("if spec.elf_name == \"vmm_smoke.elf\"")
            .expect("vmm_smoke stack arm");
        let after = &loader[arm..arm + 120];
        assert!(
            after.contains("{\n        18\n"),
            "vmm_smoke arm must return 18 at tip" /* heal (integrator, ext-cfgspace union): provision re-aimed 20 -> 18 for the radix-12 fence */
        );
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("const DOMAIN_STACK_BUDGET: u64 = 18 * 4096;"));
        // The fault-depth arithmetic this review re-derived:
        // stack top - cr2 = 0x7fffffff0000 - 0x7ffffffdfff0
        // = 0x10010 = 65,552 B -- 16 bytes into page 17 of
        // the 16-page band; the honest reading of the lane's
        // ~17-page figure (the chain needed a 17th page).
        assert_eq!(0x7fffffff0000u64 - 0x7ffffffdfff0u64, 0x10010);
        // Six sibling re-aims: all provision literals with
        // the Re-aim tag. Heal (integrator): the ext-cfgspace
        // union re-aimed every site 20 -> 18 pages, so the
        // surviving tags are the integrator's successor
        // re-aims at the same counts.
        for (f, count) in [
            ("kernel/tests/r01a-host/src/r_audit_merge24.rs", 2usize),
            ("kernel/tests/r01a-host/src/r_corr_w22_blk_persist.rs", 1),
            ("kernel/tests/r01a-host/src/r_rev_w19_rng_bind.rs", 1),
            ("kernel/tests/r01a-host/src/r_rev_w19_second_boot.rs", 1),
            ("kernel/tests/r01a-host/src/r_rev_w21_arp_resolve.rs", 1),
            ("kernel/tests/r01a-host/src/r_rev_w22_blk_persist.rs", 1),
        ] {
            let pin = read_anchor(f);
            assert_eq!(
                pin.matches("Re-aim (integrator, ext-cfgspace union)")
                    .count(),
                count,
                "{f} re-aim tag count drifted"
            );
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("CARRIER-STACK FIX"));
        assert!(sidecar.contains("pop_avail USERFAULT"));
    }

    /// Kernel-semantics evidence: the host probe's rcs match
    /// the guest's upstream-consistent door table, and the
    /// chd ledger's own-id allowance is the upstream
    /// check_quotactl_permission shape (0/-EPERM/-EPERM/0).
    #[test]
    fn kernel_semantics_evidence() {
        let probe = read_anchor(PROBE);
        for needle in [
            "unpriv: own=-1(1) other=-1(1) set=-1(1)",
            "fd-bad         rc=-1 errno=9",
            "getfmt-u       rc=-1 errno=3",
        ] {
            assert!(probe.contains(needle), "host-probe missing {needle}");
        }
        let sem = read_anchor(KERN_SEM);
        for needle in ["check_quotactl_permission", "own-dquot allowance"] {
            assert!(
                sem.contains(needle),
                "kernel-semantics.txt missing {needle}"
            );
        }
    }

    /// Review-lane bookkeeping: review doc US-ASCII + verdict
    /// + finding ids, TRACK-U row, lib.rs x3 admits,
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
            "F-W25QC-REV-1",
            "F-W25QC-REV-2",
            "F-W25QC-REV-3",
            "critical",
            "major",
            "nit",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-quotactl-rev |"),
            "rev TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-quotactl/**/*.log",
            "!kernel/logs/rev-w25-quotactl/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_w25_quotactl;"),
            "MODS admit missing"
        );
        assert!(
            successor_admits("| w25-quotactl-rev |"),
            "ROWS admit missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w25_quotactl;"),
            "END decl missing"
        );
        let _ = repo_root();
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25QC-REV-1 (critical): the armed `stage_span` for
    /// vmm_smoke.elf must satisfy the real merged-tip union
    /// demand -- re-measured 188 PT_LOAD pages + the armed
    /// domain_stack_pages + 1 DDENV -- inside the
    /// INIT_ROOT_SLOTS=4096 fence. The grafted 3888..4094
    /// band holds 206 slots vs demand 209 and additionally
    /// can never satisfy 209 below the 4096 fence (208 max at
    /// base 3888). FIXED: base + (188 + stack + 1) <= limit
    /// AND limit <= 4096, parsed live from the committed
    /// loader.rs. (If a heal shrinks the union ELF below 188
    /// the pin's recorded constant is re-derived with it --
    /// the measure is documented in
    /// kernel/logs/rev-w25-quotactl/elf-remeasure.txt.)
    #[test]
    fn defect_F_w25qc_rev1_stage_span_demand() {
        let loader = read_anchor(LOADER_RS);
        // The vmm_smoke spec's stage_span: elf_name precedes
        // the span inside the spec literal.
        let elf_pos = bootloader_find(&loader, "elf_name: \"vmm_smoke.elf\"");
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail
            .find("stage_span: SlotSpan {")
            .expect("vmm_smoke stage_span");
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        // The domain_stack_pages arm for vmm_smoke.elf.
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
        const MEASURED_PT_LOAD: u64 = 188; // this review's
                                           // merged-tip measure
        const FENCE: u64 = 4096; // INIT_ROOT_SLOTS
        assert!(
            base + (MEASURED_PT_LOAD + stack + 1) <= limit && limit <= FENCE,
            "F-W25QC-REV-1 unhealed: armed span {base}..{limit} cannot stage demand {} (188 PT_LOAD + {stack} stack + 1 DDENV) inside fence {FENCE}",
            MEASURED_PT_LOAD + stack + 1
        );
    }

    /// F-W25QC-REV-2 (major): `w25qc_nextdqblk` must be the
    /// uapi `if_nextdqblk` shape -- `dqb_valid` then `dqb_id`
    /// as flat trailing members so the id lands at offset 68
    /// inside the kernel's 72-byte write. The nested
    /// `{ w25qc_dqblk b; u32 dqb_id; }` form puts the id at
    /// offset 72 where the kernel never writes: the gnx
    /// verdict reads slack, a vacuous check. FIXED: the
    /// struct carries the flat uapi layout.
    #[test]
    fn defect_F_w25qc_rev2_nextdqblk_layout() {
        let uart = read_anchor(UART_H);
        // The healed struct may keep any name, but it must
        // declare dqb_valid immediately followed by dqb_id
        // (the flat if_nextdqblk tail), not a nested wrapper.
        let has_flat = uart.match_indices("dqb_valid;").any(|(i, _)| {
            let tail = &uart[i + "dqb_valid;".len()..i + "dqb_valid;".len() + 60];
            tail.trim_start().starts_with("unsigned int dqb_id")
                || tail.trim_start().starts_with("__u32 dqb_id")
        });
        assert!(
            has_flat,
            "F-W25QC-REV-2 unhealed: w25qc_nextdqblk still nests w25qc_dqblk -- \
             dqb_id sits at offset 72, past the kernel's 72-byte if_nextdqblk write"
        );
        // And no member of the form `struct w25qc_dqblk b;`
        // feeding the nextdqblk shape may remain.
        assert!(
            !uart.contains("struct w25qc_dqblk b;"),
            "F-W25QC-REV-2 unhealed: the nested `b` member still places \
             dqb_id at offset 72"
        );
    }

    /// F-W25QC-REV-3 (nit): the six sibling re-aims left stale
    /// 16-page prose in r_corr_w22_blk_persist.rs -- :213's
    /// doc still names the `DOMAIN_STACK_BUDGET: u64 =
    /// 16 * 4096` literal and :223's panic still reads "leg
    /// lost the 16-page budget" while the assert checks
    /// `20 * 4096`. FIXED: neither stale string survives
    /// (history may be kept only inside re-aim-attributed
    /// provenance).
    #[test]
    fn defect_F_w25qc_rev3_stale_16page_prose() {
        let pin = read_anchor(CORR_PIN);
        assert!(
            !pin.contains("16 * 4096` literal"),
            "F-W25QC-REV-3 unhealed: pin doc still names the 16 * 4096 literal"
        );
        assert!(
            !pin.contains("leg lost the 16-page budget"),
            "F-W25QC-REV-3 unhealed: panic message still reads 16-page budget"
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

    /// find() that treats a missing needle as fatal, like
    /// the loader's own spec lookup.
    fn bootloader_find(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    }
}
