//! Lane `rev-w25-kcmp`: the hostile independent review of the
//! w25-kcmp merge 9493ffe59 ("Merge w25-kcmp into
//! wave1/integration", Merge: 758225bc2 aa6264cee, 22 files
//! +114530/-3). Review doc docs/tracku/reviews/w25-kcmp.md;
//! sidecar kernel/logs/solo-integration/rev-w25-kcmp.cmd.txt;
//! evidence kernel/logs/rev-w25-kcmp/.
//!
//! Re-derivations (all verified independently, not trusted):
//! FEATURED ELF rebuild (verbatim RUSTFLAGS recipe, featured
//! w22-virtio-console) -> sha256 7f6b463f.. byte-exact vs the
//! loader clause, 189 PT_LOAD (161+17+11) = demand 208 ==
//! armed 3888..4096 exactly; committed carrier sha256
//! cf8756a2.. == recorded iter1 sha, all 32 `w25kp` marks
//! singleton ok=1, `w25pk done:` -> `w25kp done:` strictly
//! after, ledger kc=37 ep=2 op=2 ch=2; host re-probe on
//! 6.8.0-1061-aws (persona rebuilt with the documented dry
//! patch, documented strace envelope) reproduces every stage
//! verdict and the 37/2/2/2 ledger; bzImage kallsyms carries
//! __x64_sys_kcmp + __x64_sys_epoll_create1 +
//! __x64_sys_epoll_ctl (gzip stream @16057, 33,856,000B);
//! firstness at base 758225bc2 (zero kcmp call-sites);
//! Alpine 6.6.14-0-virt provenance honest everywhere; census
//! graft shape (AtomicU16 + .data blob + w25kp_arm x2 +
//! w25qc_dec_field reuse + done order) verified.
//!
//! Findings: F-W25KP-REV-1..5 -- 0C/2M/3m/0nn.
//!   F-1 (M) `static W25KP_CTRS: [AtomicU64; 36]` falsified on
//!     docs/tracku/W25_KCMP.md:168 + the TRACK-U row; the code
//!     is `[AtomicU16; 36]` (linux_leg.rs:15073) and the byte
//!     budget that props up the fence claim only works at 72B,
//!     not 288B.
//!   F-2 (m) doc :98-99 claims `slf` sweeps "all eight types
//!     ... except EPOLL_TFD against a NULL slot pointer";
//!     slf is a 7-type loop (wire `t=0000000`) and the
//!     EPOLL_TFD/NULL -EFAULT case lives at `epz`.
//!   F-3 (m) host-probe.log :194-196 decomposes kc=37 as
//!     "slf battery 8 + ... ded 2 + ... EPOLL_TFD 8"; the
//!     strace itself shows dck 1 + slf 7 + fork 6 + clone 6 +
//!     fdl 3 + ded 1 + bty 2 + bix 2 + EPOLL 9 -- two cells
//!     falsified, total preserved only because they cancel.
//!   F-4 (M) dry-run.strace is a post-filtered artifact
//!     presented as the raw envelope output: every open(
//!     /write( persona line is stripped (incl. the
//!     open("/dev/null")=7 that recorded dup2(7,20) requires,
//!     and all 41 write(300,...) mark emits), while
//!     host-probe.log :198-202 narrates "/dev/null lines"
//!     that do not exist and attributes op=2 to "the fdl
//!     child's served open + the epe non-epoll door" (the
//!     child open is uncounted raw w25_open at init.c:399;
//!     no open exists in the epoll family; op=2 is init.c:384
//!     + :509).
//!   F-5 (m) TRACK-U row calls epc a "cross-pid epoll_ctl
//!     cooperation proof"; no epoll_ctl runs at epc (ep=2 is
//!     entirely eph) -- epc is a pure cross-pid
//!     kcmp EPOLL_TFD compare exploiting CLONE_FILES.
//!
//! One expected-red `defect_*` pin per finding asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_kcmp.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-kcmp-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-kcmp-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-kcmp-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_KCMP.md";
    const PROBE: &str = "kernel/logs/w25-kcmp/host-probe.log";
    const STRACE: &str = "kernel/logs/w25-kcmp/dry-run.strace";
    const LOG: &str = "kernel/logs/w25-kcmp/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-kcmp/carrier-release.host-smp1-m768.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-kcmp.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-kcmp.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const EVID_DIR: &str = "kernel/logs/rev-w25-kcmp";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-kcmp/elf-remeasure.txt";
    const REPROBE: &str = "kernel/logs/rev-w25-kcmp/host-reprobe.txt";
    const REPROBE_OUT: &str = "kernel/logs/rev-w25-kcmp/host-reprobe.out";
    const REPROBE_STRACE: &str = "kernel/logs/rev-w25-kcmp/host-reprobe.strace";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-kcmp/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-kcmp/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-kcmp/evidence-slices.log";
    const STRACE_DIFF: &str = "kernel/logs/rev-w25-kcmp/strace-skeleton-diff.txt";

    /// The 32 stage names in W25KP_STAGES / wire order.
    const STAGES: [&str; 32] = [
        "ini", "dck", "slf", "frk", "fvm", "fif", "ffs", "fsh", "fio", "fsv", "cln", "cvm", "cif",
        "cfs", "csh", "cio", "csv", "fdl", "ded", "bty", "bix", "eph", "epm", "ept", "epn", "epc",
        "epb", "epe", "epx", "epz", "cnt", "all",
    ];

    /// The reviewed merge identity and the frozen-window
    /// check: the armed radix-12 stage_span still reads
    /// base 3888 limit 4096 (208 slots), the loader clause
    /// records this lane's re-measure, and the lane surfaces
    /// are all present.
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-kcmp",
            "7f6b463f",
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
        assert_eq!(parse_field(span, "base: "), 3888, "armed base");
        assert_eq!(parse_field(span, "limit: "), 4096, "armed limit");
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static W25KP_STAGES: [u8; 127]",
            "static W25KP_CTRS: [AtomicU16; 36]",
            "fn w25kp_arm(",
            "w25qc_dec_field",
            "w25kp done:",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in [
            "w25kp ini",
            "w25kp cnt",
            "w25kp all",
            "w25kp_clone_vm",
            "w25kp_kc(",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25KP_SYS_kcmp          312",
            "W25KP_SYS_epoll_create1 291",
            "W25KP_SYS_epoll_ctl     233",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        assert!(anchor_path(PACK_SH).exists(), "pack script missing");
    }

    /// The FEATURED ELF re-measure: this lane rebuilt the
    /// union with the verbatim recipe and recorded sha256
    /// 7f6b463f.. -- the loader clause's 189/208/sha claims
    /// all verify byte-exact; the armed 3888..4096 band holds.
    #[test]
    fn elf_remeasure_byte_exact() {
        let rem = read_anchor(ELF_REMEASURE);
        for needle in [
            "7f6b463fc23a0ea2f7be973542f0a8df162ccc1600b4e7484119249f5d4402a4",
            "161 + 17 + 11 = 189",
            "demand = 189 + 18 domain_stack_pages + 1 DDENV = 208",
            "w22-virtio-console",
            "FENCE VERIFIED",
        ] {
            assert!(rem.contains(needle), "elf-remeasure missing {needle}");
        }
        // The loader clause's own literals.
        let loader = read_anchor(LOADER_RS);
        let clause_at = loader.find("Re-aim (w25-kcmp").expect("clause");
        let clause = &loader[clause_at..clause_at + 1500];
        for needle in ["189", "208", "7f6b463f"] {
            assert!(clause.contains(needle), "loader clause missing {needle}");
        }
    }

    /// The committed carrier's identity and the wire census:
    /// 109,833 lines, all 32 `w25kp` marks singleton + `ok=1`,
    /// `w25kp done:` strictly after `w25pk done:`, ledger
    /// kc=37 ep=2 op=2 ch=2.
    #[test]
    fn carrier_census_honest() {
        let log = read_anchor(LOG);
        let cmd = read_anchor(LOG_CMD);
        for needle in ["exit_status=0", "marker_misses=0"] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        assert_eq!(log.lines().count(), 109_833, "carrier line count");
        for stage in STAGES {
            let needle = format!("w25kp {stage} ");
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
        // No fail marks and no alias: `w25kp fail` never lands.
        assert_eq!(
            log.lines().filter(|l| l.contains("w25kp fail")).count(),
            0,
            "carrier carries a w25kp fail mark"
        );
        // Done-line ordering + census row.
        let pk_done = log
            .lines()
            .position(|l| l.contains("w25pk done:"))
            .expect("w25pk done");
        let kp_done = log
            .lines()
            .position(|l| l.contains("w25kp done:"))
            .expect("w25kp done");
        assert!(
            kp_done > pk_done,
            "w25kp done must print strictly after w25pk done"
        );
        let done = log.lines().nth(kp_done).unwrap();
        for needle in [
            "ini=1 dck=1 slf=1 frk=1",
            "epz=1 cnt=1 all=1",
            "kc=37 ep=2 op=2 ch=2",
        ] {
            assert!(done.contains(needle), "w25kp done missing {needle}");
        }
    }

    /// The independent host re-probe on 6.8.0-1061-aws: the
    /// rebuilt persona (documented dry patch, documented
    /// strace envelope) emits all 32 marks ok=1 and the
    /// 37/2/2/2 ledger; the strace carries 37 kcmp calls and
    /// the non-waitable sibling's wait4 ECHILD.
    #[test]
    fn host_reprobe_reproduces() {
        let out = read_anchor(REPROBE_OUT);
        for stage in STAGES {
            let needle = format!("w25kp {stage} ");
            let hits: Vec<&str> = out.lines().filter(|l| l.contains(&needle)).collect();
            assert_eq!(
                hits.len(),
                1,
                "re-run stage mark {needle} must be a singleton"
            );
            assert!(
                hits[0].trim_end().ends_with("ok=1"),
                "re-run stage {stage} lost ok=1: {}",
                hits[0]
            );
        }
        assert!(
            out.contains("w25kp cnt kc=37 ep=2 op=2 ch=2 ok=1"),
            "re-run ledger mismatch"
        );
        let st = read_anchor(REPROBE_STRACE);
        assert_eq!(
            st.lines().filter(|l| l.contains("kcmp(")).count(),
            37,
            "re-run strace kcmp count"
        );
        for needle in [
            "epoll_create1(0)",
            "EPOLL_CTL_ADD",
            "= -1 ECHILD",
            "dup2(7, 20)",
            "dup2(1, 300)",
            "CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_SYSVSEM|CLONE_IO",
        ] {
            assert!(st.contains(needle), "re-run strace missing {needle}");
        }
        let reprobe = read_anchor(REPROBE);
        for needle in ["6.8.0-1061-aws", "kc=37", "dup2(1,300)"] {
            assert!(reprobe.contains(needle), "host-reprobe missing {needle}");
        }
    }

    /// The committed strace's kcmp skeleton is genuine: it
    /// reproduces line-for-line under normalization (F-4 is
    /// about what was stripped around it, not the skeleton).
    #[test]
    fn committed_strace_skeleton_genuine() {
        let st = read_anchor(STRACE);
        assert_eq!(
            st.lines().filter(|l| l.contains("kcmp(")).count(),
            37,
            "committed strace kcmp count"
        );
        for needle in [
            "epoll_create1(0)                  = 4",
            "EPOLL_CTL_ADD",
            "u32=119",
            "wait4(3,",
            "= -1 ECHILD",
            "dup2(7, 20)                       = 20",
            "dup2(1, 300)                      = 300",
            "CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_SYSVSEM|CLONE_IO",
            "exit_group(0)",
        ] {
            assert!(st.contains(needle), "committed strace missing {needle}");
        }
    }

    /// Persona call-site audit: the tallied wrappers fire the
    /// claimed number of times at the claimed sites; slf is a
    /// seven-type loop; epc contains no epoll_ctl.
    #[test]
    fn source_audit_true_calls() {
        let init = read_anchor(INIT_C);
        // w25kp_open: one decl + exactly two call sites
        // (:384 frk d0, :509 fdl pf).
        assert_eq!(
            init.matches("w25kp_open(").count(),
            3,
            "w25kp_open decl+calls"
        );
        // w25kp_ectl + w25kp_e1: one decl + one call each
        // (both at eph) -- ep=2.
        assert_eq!(
            init.matches("w25kp_ectl(").count(),
            2,
            "w25kp_ectl decl+call"
        );
        assert_eq!(init.matches("w25kp_e1(").count(), 2, "w25kp_e1 decl+call");
        // slf sweeps seven types (0..6), not eight.
        assert!(
            init.contains("for (i = 0; i < 7; i++)"),
            "slf loop bound changed"
        );
        // The epc cross-pid door is a kcmp compare on the
        // sibling pid -- no ectl between the epc comment and
        // the next stage block.
        let epc_at = init.find("epc -- the cross-pid door").expect("epc comment");
        let window = &init[epc_at..epc_at + 2200];
        assert!(
            !window.contains("w25kp_ectl("),
            "epc unexpectedly calls epoll_ctl"
        );
        assert!(window.contains("w25kp_kc("), "epc lost its kcmp");
        // The ledger tallies themselves.
        for needle in ["w25kp_n_kc", "w25kp_n_ep", "w25kp_n_op", "w25kp_n_ch"] {
            assert!(init.contains(needle), "init.c missing tally {needle}");
        }
    }

    /// bzImage config-delta claim + kernel semantics table:
    /// verified byte-exact on the committed payload and
    /// re-derived live on 6.8.0-1061-aws.
    #[test]
    fn kernel_semantics_reverified() {
        let sem = read_anchor(KERN_SEM);
        for needle in [
            "__x64_sys_kcmp",
            "__x64_sys_epoll_create1",
            "__x64_sys_epoll_ctl",
            "16057",
            "33,856,000",
            "6.8.0-1061-aws",
            "ECHILD",
        ] {
            assert!(sem.contains(needle), "kernel-semantics missing {needle}");
        }
        assert!(
            anchor_path("kernel/payloads/linux/bzImage").exists(),
            "bzImage payload missing"
        );
    }

    /// Wire-tag divergence honestly disclosed: the wire rides
    /// `w25kp`/`W25KP_*` (not `w25kc` -- collides with merged
    /// w25-keyctl census); the disclosure is recorded.
    #[test]
    fn wire_tag_divergence_disclosed() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-kcmp |"))
            .expect("impl TRACK-U row");
        for needle in ["w25kc", "w25-keyctl", "w25kp"] {
            assert!(row.contains(needle), "impl row missing disclosure {needle}");
        }
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("W25KP_STAGES"), "census rides w25kp");
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25kp "), "persona emits w25kp");
        assert!(
            !init.contains("w25kc "),
            "persona must not emit the colliding w25kc tag"
        );
    }

    /// Review bookkeeping: sorted MODS + pair-adjacent ROWS +
    /// END decl after the impl decl + TRACK-U rev row
    /// pair-adjacent + .gitignore negations + review doc and
    /// sidecar committed.
    #[test]
    fn review_bookkeeping_landed() {
        let lib = read_anchor(LIB_RS);
        let lib_lines: Vec<&str> = lib.lines().collect();
        // MODS: "r_rev_w25_kcmp" sorted between
        // r_rev_w25_itimer and r_rev_w25_keyctl.
        let itimer = lib_lines
            .iter()
            .position(|l| l.contains("\"r_rev_w25_itimer\""))
            .expect("r_rev_w25_itimer");
        let kcmp_mod = lib_lines
            .iter()
            .position(|l| l.contains("\"r_rev_w25_kcmp\""))
            .expect("r_rev_w25_kcmp MODS admit");
        let keyctl = lib_lines
            .iter()
            .position(|l| l.contains("\"r_rev_w25_keyctl\""))
            .expect("r_rev_w25_keyctl");
        assert!(
            itimer < kcmp_mod && kcmp_mod < keyctl,
            "r_rev_w25_kcmp MODS admit not sorted"
        );
        // ROWS: "| w25-kcmp-rev |" pair-adjacent to
        // "| w25-kcmp |" (and before "| w25-keyctl |").
        let impl_row = lib_lines
            .iter()
            .position(|l| l.contains("\"| w25-kcmp |\""))
            .expect("impl ROWS admit");
        let rev_row = lib_lines
            .iter()
            .position(|l| l.contains("\"| w25-kcmp-rev |\""))
            .expect("rev ROWS admit");
        let keyctl_row = lib_lines
            .iter()
            .position(|l| l.contains("\"| w25-keyctl |\""))
            .expect("keyctl ROWS admit");
        assert!(
            impl_row < rev_row && rev_row < keyctl_row,
            "| w25-kcmp-rev | ROWS admit not pair-adjacent"
        );
        // END decl: `pub mod r_rev_w25_kcmp;` appended after
        // `pub mod r_w25_kcmp;` at file end.
        let impl_decl = lib.rfind("pub mod r_w25_kcmp;").expect("impl decl");
        let rev_decl = lib.rfind("pub mod r_rev_w25_kcmp;").expect("rev decl");
        assert!(
            rev_decl > impl_decl,
            "rev decl must follow the impl decl at lib.rs END"
        );
        // TRACK-U: the rev row exists pair-adjacent to the
        // impl row.
        let tracker = read_anchor(TRACKER);
        let tlines: Vec<&str> = tracker.lines().collect();
        let impl_pos = tlines
            .iter()
            .position(|l| l.starts_with("| w25-kcmp |"))
            .expect("impl row");
        let rev_pos = tlines
            .iter()
            .position(|l| l.starts_with("| w25-kcmp-rev |"))
            .expect("rev row");
        assert_eq!(
            rev_pos,
            impl_pos + 1,
            "| w25-kcmp-rev | must be the row right after | w25-kcmp |"
        );
        // .gitignore negations for this lane's evidence.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-kcmp/**/*.log",
            "!kernel/logs/rev-w25-kcmp/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // The admit cell: successor_admits scans the recorded
        // MODS/ROWS lists.
        assert!(successor_admits("pub mod r_rev_w25_kcmp;"), "MODS admit");
        assert!(successor_admits("| w25-kcmp-rev |"), "ROWS admit");
    }

    /// The review surfaces themselves: the doc carries the
    /// verdict + all five finding ids; the sidecar and the
    /// evidence files are committed.
    #[test]
    fn review_surfaces_landed() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "VERDICT: REVISE -- 0C/2M/3m/0nn",
            "F-W25KP-REV-1",
            "F-W25KP-REV-2",
            "F-W25KP-REV-3",
            "F-W25KP-REV-4",
            "F-W25KP-REV-5",
            "9493ffe59",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        for rel in [
            SIDECAR,
            ELF_REMEASURE,
            REPROBE,
            REPROBE_OUT,
            REPROBE_STRACE,
            SRC_AUDIT,
            KERN_SEM,
            SLICES,
            STRACE_DIFF,
        ] {
            assert!(anchor_path(rel).exists(), "missing {rel}");
        }
        assert!(anchor_path(EVID_DIR).is_dir(), "evidence dir missing");
    }

    /// US-ASCII hygiene on this lane's own committed text.
    #[test]
    fn ascii_and_no_residue() {
        for rel in [
            SELF_RS,
            REVIEW_DOC,
            SIDECAR,
            ELF_REMEASURE,
            REPROBE,
            SRC_AUDIT,
            KERN_SEM,
            SLICES,
            STRACE_DIFF,
        ] {
            let bytes = std::fs::read(anchor_path(rel)).unwrap();
            assert!(bytes.is_ascii(), "{rel} carries non-ASCII bytes");
        }
        // No diff3 conflict residue anywhere in the reviewed
        // merge's bookkeeping surfaces.
        for rel in [GITIGNORE, TRACKER, LIB_RS] {
            let f = read_anchor(rel);
            for marker in ["<<<<<<<", "|||||||", ">>>>>>>"] {
                assert!(
                    !f.lines().any(|l| l.starts_with(marker)),
                    "{rel} carries conflict residue {marker}"
                );
            }
        }
    }

    // ---- expected-red defect pins (corr leg's targets) ----

    /// F-W25KP-REV-1 (M): the census counter type is
    /// `[AtomicU16; 36]` (linux_leg.rs:15073) but both
    /// docs/tracku/W25_KCMP.md:168 and the TRACK-U row claim
    /// `[AtomicU64; 36]` -- a falsification that also breaks
    /// the lane's own byte-budget story (72B fits the 216B
    /// headroom; 288B would not). FIXED: both surfaces name
    /// the shipped type.
    #[test]
    fn defect_F_w25kp_rev1_ctrs_atomic_width() {
        let doc = read_anchor(LANE_DOC);
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-kcmp |"))
            .expect("impl row");
        for (surf, name) in [(doc.as_str(), "W25_KCMP.md"), (row, "TRACK-U row")] {
            assert!(
                !surf.contains("[AtomicU64; 36]"),
                "F-W25KP-REV-1 unhealed: {name} still claims \
                 [AtomicU64; 36] -- the merged code is \
                 [AtomicU16; 36]"
            );
            assert!(
                surf.contains("[AtomicU16; 36]"),
                "F-W25KP-REV-1 unhealed: {name} does not yet name \
                 the shipped [AtomicU16; 36] type"
            );
        }
    }

    /// F-W25KP-REV-2 (m): the doc claims `slf` sweeps "all
    /// eight types against itself ... except EPOLL_TFD against
    /// a NULL slot pointer, which is -EFAULT". The persona's
    /// slf loop is `for (i = 0; i < 7; i++)` (wire mark
    /// `slf t=0000000` -- seven zeros); the EPOLL_TFD/NULL
    /// -EFAULT case is stage `epz`, not `slf`. FIXED: the doc
    /// no longer attributes an eight-type sweep to slf.
    #[test]
    fn defect_F_w25kp_rev2_slf_eight_types() {
        let doc = squash(&read_anchor(LANE_DOC));
        assert!(
            !doc.contains("all eight types"),
            "F-W25KP-REV-2 unhealed: the doc still claims slf \
             sweeps all eight types (the persona sweeps seven; \
             the EPOLL_TFD/NULL -EFAULT case is epz)"
        );
    }

    /// F-W25KP-REV-3 (m): host-probe.log :194-196 decomposes
    /// the 37 kcmp calls as "slf battery 8 + fork family 6 +
    /// fdl 3 + clone family 6 + ded 2 + bty 2 + bix 2 +
    /// EPOLL_TFD 8 = 37". The committed strace (and this
    /// lane's re-run) shows dck 1 + slf 7 + fork 6 + clone 6 +
    /// fdl 3 + ded 1 + bty 2 + bix 2 + EPOLL_TFD 9 = 37.
    /// FIXED: the falsified cells are gone.
    #[test]
    fn defect_F_w25kp_rev3_strace_family_decomposition() {
        let probe = squash(&read_anchor(PROBE));
        for falsified in ["ded 2 +", "EPOLL_TFD 8 = 37"] {
            assert!(
                !probe.contains(falsified),
                "F-W25KP-REV-3 unhealed: host-probe.log still \
                 decomposes kc=37 with {falsified} (true: ded 1, \
                 EPOLL_TFD 9; slf 7 + dck 1)"
            );
        }
    }

    /// F-W25KP-REV-4 (M): the committed dry-run.strace is a
    /// post-filtered artifact presented as raw strace output
    /// of the recorded envelope (every open(/write( line
    /// stripped -- including the open("/dev/null")=7 its own
    /// dup2(7,20) presupposes and all 41 write(300,...) mark
    /// emits), and host-probe.log :198-202 narrates
    /// "/dev/null lines" that do not exist while attributing
    /// op=2 to "the fdl child's served open + the epe
    /// non-epoll door" (both components false: the child open
    /// is uncounted raw w25_open at :399 and no open exists
    /// in the epoll family; op=2 = w25kp_open at :384 + :509).
    /// FIXED: either the committed strace is the raw artifact
    /// (persona /dev/null + write lines present) or the
    /// filtering is disclosed, and the probe log's narration
    /// matches the file's actual content.
    #[test]
    fn defect_F_w25kp_rev4_strace_filtered_and_narrated() {
        let st = read_anchor(STRACE);
        let probe = squash(&read_anchor(PROBE));
        // The narration must not describe absent content.
        assert!(
            !probe.contains("/dev/null lines include"),
            "F-W25KP-REV-4 unhealed: probe still narrates \
             /dev/null strace lines that do not exist"
        );
        // The op=2 attribution must be the true one.
        assert!(
            !probe.contains("epe non-epoll door"),
            "F-W25KP-REV-4 unhealed: probe still attributes op=2 \
             to an epe door that makes no open call"
        );
        // Evidence integrity: either the committed strace is
        // raw (persona open lines present) or the filtering is
        // disclosed on the probe surface.
        let raw_or_disclosed = st.contains("/dev/null") || probe.contains("filter");
        assert!(
            raw_or_disclosed,
            "F-W25KP-REV-4 unhealed: dry-run.strace remains a \
             filtered artifact presented as the raw envelope \
             output (persona /dev/null opens absent, no \
             filtering disclosure)"
        );
    }

    /// F-W25KP-REV-5 (m): the TRACK-U row calls epc a
    /// "cross-pid epoll_ctl cooperation proof" -- but no
    /// epoll_ctl executes at epc (the ledger's ep=2 is
    /// entirely eph: epoll_create1 + epoll_ctl at init.c
    /// :629/:637). epc is a pure cross-pid
    /// kcmp(sp,self,EPOLL_TFD,tp[0],&sl) compare whose rc=0
    /// works because the clone sibling shares FILES. FIXED:
    /// the row stops attributing an epoll_ctl call to epc.
    #[test]
    fn defect_F_w25kp_rev5_epc_epoll_ctl_misnarration() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-kcmp |"))
            .expect("impl row");
        let row_sq = squash(row);
        assert!(
            !row_sq.contains("epoll_ctl cooperation"),
            "F-W25KP-REV-5 unhealed: the impl row still calls \
             epc an epoll_ctl cooperation proof (ep=2 lives \
             entirely at eph; epc is a kcmp compare)"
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

    /// Whitespace-squash so line-wrapped narration can be
    /// matched as a single string.
    fn squash(s: &str) -> String {
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}
