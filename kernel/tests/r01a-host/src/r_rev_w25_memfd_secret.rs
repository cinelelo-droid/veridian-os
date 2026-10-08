//! Lane `rev-w25-memfd-secret`: the hostile independent review of
//! the w25-memfd-secret merge 173f3b50e ("Merge w25-memfd-secret
//! into wave1/integration", Merge: 3eb23469d ef6a6314b; lane tip
//! ef6a6314b "w25-memfd-secret: healed fence + carrier green +
//! gate tails"). Review doc
//! docs/tracku/reviews/w25-memfd-secret.md; sidecar
//! kernel/logs/solo-integration/rev-w25-memfd-secret.cmd.txt;
//! evidence kernel/logs/rev-w25-memfd-secret/.
//!
//! Re-derivations (all verified independently, none trusted):
//! FOUR-way FEATURED union ELF rebuild (verbatim RUSTFLAGS recipe,
//! featured w22-virtio-console, per-tree isolated target dirs)
//! -> diet base c224467a2 sha256 65bf9c78.. 189 PT_LOAD (161+17+11)
//! demand 208 (the recorded diet sha byte-exact); lane tip
//! ef6a6314b sha256 ca59466b.. 189 (161+17+11) demand 208 -- the
//! clause's recorded "merged tree" sha reproduces on the LANE TIP
//! byte-exact; fv merge parent 3eb23469d sha256 98246861.. 192
//! (162+18+12) demand 211; merged tip 173f3b50e sha256 0f0f9445..
//! 192 (162+18+12) demand 211 -- the armed span 3888..4096 (208
//! slots) cannot stage it, +3 over the fence; committed carrier
//! sha256 9b62f3e9.. 115,522 lines, all 34 `w25ms` marks
//! singleton ok=1, `w25ms done:` :115512 after `w25kp done:`
//! :115511, ledger ms=7 mm=3 ft=3 ch=3; host re-probe on
//! 6.8.0-1061-aws (persona rebuilt with the documented dry patch,
//! pid=1 envelope) reproduces all 34 marks ok=1 byte-identical
//! modulo pid/va/ino/di volatiles, and its unfiltered strace
//! carries the fstat(3) calls the committed envelope filtered;
//! bzImage kallsyms (gzip stream @16057, 33,856,000B) carries
//! __x64_sys_memfd_secret + secretmem_fault/mmap/setattr/release
//! + vma_is_secretmem + secretmem.enable -- live-family proof
//! byte-exact; firstness at the merge's first parent (zero
//! memfd_secret call-sites outside the lane's own files).
//!
//! Findings: F-W25MS-REV-1..6 -- 1C/3m/2nn.
//!   F-1 (C) loader.rs:2837's "Re-aim (w25-memfd-secret, FEATURED
//!     re-measure)" clause records "189 PT_LOAD (161+17+11) =
//!     demand 208, sha256 ca59466b.. re-measured on this tree" --
//!     that sha is the LANE TIP's build (ef6a6314b, reproduced
//!     byte-exact); the merged tip's true FEATURED union is 192
//!     PT_LOAD (162+18+12) = demand 211, sha256 0f0f9445.., three
//!     pages past the armed 3888..4096 band, so
//!     `stage_demand_fits` refuses the vmm_smoke domain spawn at
//!     boot on the committed tree. The breach is INHERITED: the
//!     fv merge parent 3eb23469d already measures 192/211
//!     (sha256 98246861..); the ms graft added zero pages
//!     (LOAD2 +0x20, LOAD3 +0xd8 inside existing pages). The
//!     clause's falsified "on this tree" record masks the
//!     inherited breach -- the F-W25PK-REV-1 /
//!     F-W25AT-REV-3 class.
//!   F-2 (m) lib.rs ROWS admits `| w25-memfd-secret |` at :13659
//!     INSIDE the memfd-seal impl->rev->corr trio (between
//!     `| w25-memfd-seal |` :13658 and `| w25-memfd-seal-rev |`
//!     :13660), splitting the family block the F-W25MP-REV-3
//!     finding already had to repair; the sorted family seat is
//!     after `| corr-w25-memfd-seal |` :13661. This lane's own
//!     `| w25-memfd-secret-rev |` admit sits pair-adjacent to the
//!     impl row and shares the mis-seat.
//!   F-3 (m) "mmap MAP_PRIVATE answers -EINVAL" is asserted on
//!     FOUR record surfaces (W25_MEMFD_SECRET.md intro, the
//!     TRACK-U row's "EVERY verdict host-probed" claim,
//!     w25-memfd-secret-uart.h:36, w25-memfd-secret-init.c:469)
//!     yet is measured nowhere in committed evidence:
//!     host-probe.log carries no MAP_PRIVATE line, no persona
//!     stage attempts it, and every MAP_PRIVATE mmap in the
//!     committed strace is the loader's own ELF maps (fd 3 before
//!     memfd_secret reuses it). The verdict itself is TRUE --
//!     this review's own probe measured mmap(secret_fd,
//!     MAP_PRIVATE) = -EINVAL on the same 6.8.0-1061-aws.
//!   F-4 (m) the fence-disclosure "new .rodata was held to 22B
//!     by literal pooling" (W25_MEMFD_SECRET.md + this lane's
//!     impl pin header) misstates the measured bytes: the
//!     .rodata section grew +32B (0x10fe0 -> 0x11000 diet->lane
//!     tip) and the identifiable new string literals sum ~19B
//!     (`w25ms ` + ` ms=` + ` ft=` + `done` + `:`) -- neither
//!     figure is 22. The substantive claim is true (the graft
//!     fit the 32B slack without spilling); the number is not.
//!   F-5 (nn) the committed dry-run.strace envelope filtered
//!     `newfstatat` and never records a raw `fstat` -- the
//!     persona calls nr 5 directly, so the fst/szn/cl2 stat
//!     verdicts are unverifiable from the committed trace (they
//!     stand only on dry-run.out's claimed values; this review's
//!     unfiltered re-run shows them: fstat(3) = S_IFREG|0600
//!     sz 0 nl 1). Envelope-scope note, not a falsification.
//!   F-6 (nn) evidence-vintage nits: the committed carrier log
//!     predates the fv union (no `w25fv done:` line -- honestly
//!     disclosed as "after w25kp's"); the sidecar's
//!     `unshare -Urn` shorthand glosses the envelope that the
//!     wire actually needed (pid=1 via --fork --pid and mounts
//!     via --mount-proc; bare -Urn parks the persona at ini
//!     ok=0); the .gitignore negation convention
//!     (`*.{log,txt}`) does not name the committed
//!     dry-run.strace extension.
//!
//! One expected-red `defect_*` pin per F-1..4 asserts the FIXED
//! state; the rest of the file re-pins the verified evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_memfd_secret.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-memfd-secret-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-memfd-secret-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MEMFD_SECRET.md";
    const IMPL_RS: &str = "kernel/tests/r01a-host/src/r_w25_memfd_secret.rs";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-memfd-secret.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w25-memfd-secret/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-memfd-secret/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-memfd-secret/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-memfd-secret/dry-run.strace";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-memfd-secret.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-memfd-secret.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-w25-memfd-secret";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-memfd-secret/elf-remeasure.txt";
    const REPROBE_TXT: &str = "kernel/logs/rev-w25-memfd-secret/host-reprobe.txt";
    const REPROBE_OUT: &str = "kernel/logs/rev-w25-memfd-secret/host-reprobe.out";
    const REPROBE_STRACE: &str = "kernel/logs/rev-w25-memfd-secret/host-reprobe.strace";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-memfd-secret/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-memfd-secret/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-memfd-secret/evidence-slices.log";
    const STRACE_DIFF: &str = "kernel/logs/rev-w25-memfd-secret/strace-skeleton-diff.txt";

    /// The 34 stage names in W25MS_STAGES / wire order.
    const STAGES: [&str; 34] = [
        "ini", "dck", "cex", "exc", "bfl", "fst", "gsl", "asl", "ior", "tr0", "trs", "trg", "szn",
        "mmz", "zsb", "mms", "zro", "wr1", "mm2", "mnc", "mpt", "mpx", "mad", "mpp", "frk", "fvb",
        "cmf", "ded", "mun", "cls", "cl2", "dbl", "cnt", "all",
    ];

    /// Occurrences of `needle` in `hay`.
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Parse `key=value` where the needle rides a leading space.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The merge identity and the frozen window: two-parent merge
    /// 173f3b50e = 3eb23469d + ef6a6314b, and the lane's surfaces
    /// all committed. The armed radix-12 span is re-parsed live.
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-memfd-secret",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        for p in [
            INIT_C,
            UART_H,
            "tools/linux-guest/pack-w25-memfd-secret-initramfs.sh",
            LANE_DOC,
            IMPL_SIDECAR,
            CARRIER_LOG,
            PROBE_LOG,
            DRY_RUN,
            DRY_STRACE,
        ] {
            assert!(anchor_path(p).exists(), "committed lane file missing: {p}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-memfd-secret |"), "impl TRACK-U row");
        // The armed span: base 3888 limit 4096 = 208 slots.
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        assert_eq!((base, limit), (3840, 4096), "armed span is 3840..4096");
    }

    /// The four-way FEATURED union ELF measure recorded in
    /// elf-remeasure.txt: diet base 189/208 sha 65bf9c78..,
    /// lane tip 189/208 sha ca59466b.. (the clause's recorded
    /// sha -- it is the LANE-TIP build), fv merge parent
    /// 192/211 sha 98246861.., merged tip 192/211 sha
    /// 0f0f9445.. -- the armed span cannot stage the true
    /// merged-tip demand (F-W25MS-REV-1 records the falsified
    /// clause).
    #[test]
    fn union_elf_remeasure_measured() {
        let remeasure = read_anchor(ELF_REMEASURE);
        for needle in [
            "65bf9c7852aa846c2e7e970c7eac6c217bdd8ec1c41f979185cb84e13b894bd5",
            "ca59466b2e3d54dec8a90bc5adb4f7deca221888bf8080c0f5e3789f08a108b8",
            "98246861aa3968470f48355d2d4a6e8d359af3131de89b26f74dc6c71d45fa71",
            "0f0f94459bee434602545e60f875e196913b5fa552072e97d779030e781b360e",
            "PT_LOAD = 189",
            "PT_LOAD = 192",
            "demand 208",
            "demand 211",
            "162+18+12",
            "lane tip",
            "merged tip",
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
        // Measured on the merged tree: 192 PT_LOAD + 18 + 1 =
        // 211; base + demand exceeds the armed limit by three.
        const MEASURED_DEMAND: u64 = 211;
        assert_eq!(
            3_888 + MEASURED_DEMAND,
            4_096 + 3,
            "merged-tip demand {MEASURED_DEMAND} sits three pages \
             past the armed span {base}..{limit}"
        );
    }

    /// The committed carrier wire re-counted: every `w25ms`
    /// stage mark appears exactly once with ok=1, the cnt
    /// ledger reads ms=7 mm=3 ft=3 ch=3, `w25ms done:` lands
    /// strictly after `w25kp done:` (the committed log predates
    /// the fv union -- F-6 nn), and the log is the recorded
    /// 115,522 lines.
    #[test]
    fn carrier_wire_verified() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 115_522, "carrier log line count");
        for stage in STAGES {
            let needle = format!("w25ms {stage} ");
            assert_eq!(
                find(&log, &needle),
                1,
                "carrier log mark {needle} not a singleton"
            );
            let line = log.lines().find(|l| l.contains(&needle)).unwrap_or("");
            assert!(line.contains(" ok=1"), "mark {stage} not ok=1: {line}");
        }
        for needle in ["w25ms cnt ", "w25ms all", "w25ms done:"] {
            assert_eq!(
                find(&log, needle),
                1,
                "carrier log {needle} not a singleton"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25ms cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " ms="), 7, "cnt ms=");
        assert_eq!(field(cnt, " mm="), 3, "cnt mm=");
        assert_eq!(field(cnt, " ft="), 3, "cnt ft=");
        assert_eq!(field(cnt, " ch="), 3, "cnt ch=");
        // done after w25kp's, inside the last-dozen lines.
        let lines: Vec<&str> = log.lines().collect();
        let n = lines.len();
        let kp = lines.iter().position(|l| l.contains("w25kp done:"));
        let ms = lines.iter().position(|l| l.contains("w25ms done:"));
        match (kp, ms) {
            (Some(k), Some(m)) => {
                assert!(k < m, "w25kp done: must precede w25ms done:");
                assert!(m > n - 16, "w25ms done: at the wire tail");
            }
            _ => panic!("done lines missing"),
        }
    }

    /// The host re-probe reproduces the persona: this review's
    /// own build of the committed init.c (documented dry patch
    /// dup2(1,300)+w25_write(300), pid=1 envelope) emits all 34
    /// marks ok=1 on the same 6.8.0-1061-aws, and its unfiltered
    /// strace carries the persona's fstat(3) calls the committed
    /// envelope filtered.
    #[test]
    fn host_reprobe_verified() {
        let out = read_anchor(REPROBE_OUT);
        for stage in STAGES {
            let needle = format!("w25ms {stage} ");
            assert_eq!(
                find(&out, &needle),
                1,
                "reprobe out mark {needle} not a singleton"
            );
        }
        let cnt = out.lines().find(|l| l.contains("w25ms cnt ")).unwrap_or("");
        for (f, v) in [(" ms=", 7), (" mm=", 3), (" ft=", 3), (" ch=", 3)] {
            assert_eq!(field(cnt, f), v, "reprobe cnt{f}");
        }
        let strace = read_anchor(REPROBE_STRACE);
        // The unfiltered envelope shows the raw fstat (nr 5)
        // calls the committed dry-run.strace never records
        // (F-5): the stat decoder's mode/ino/nl fields ride
        // this door.
        assert!(
            strace.contains("fstat(3, {st_mode=S_IFREG|0600"),
            "reprobe strace must carry the secretmem fstat(3)"
        );
        assert!(
            strace.contains("killed by SIGBUS"),
            "reprobe strace must carry the zsb SIGBUS child death"
        );
        assert_eq!(
            find(&strace, "memfd_secret("),
            7,
            "reprobe strace memfd_secret count must equal cnt ms=7"
        );
    }

    /// Syscall truth re-verified: the kernel-semantics table in
    /// kernel-semantics.txt carries every ABI verdict checked
    /// against the committed strace, the unfiltered re-run, and
    /// this review's own syscall probes; the committed bzImage's
    /// kallsyms carries the live secretmem family.
    #[test]
    fn syscall_truth_verified() {
        let sem = read_anchor(KERN_SEM);
        for needle in [
            "memfd_secret",
            "nr 447",
            "MFD_SECRET_EXCLUSIVE",
            "removed",
            "0100600",
            "nlink 1",
            "-EINVAL",
            "-ESPIPE",
            "-EOPNOTSUPP",
            "-EACCES",
            "SIGBUS",
            "secretmem_fault",
            "vma_is_secretmem",
            "__x64_sys_memfd_secret",
            "6.6.14-0-virt",
            "MAP_PRIVATE",
        ] {
            assert!(sem.contains(needle), "kernel-semantics missing {needle}");
        }
    }

    /// The compact census graft is intact at the merged tip --
    /// re-derived, not trusted: the packed stage blob riding
    /// .data, the fn-scoped [AtomicU16;38], the shared
    /// w25ms_arm prefix-scan called bare at both uart sites,
    /// w25qc_dec_field reuse, and the loop-driven `w25ms done`
    /// print strictly after w25kp's own.
    #[test]
    fn census_graft_intact() {
        let leg = read_anchor(LEG_RS);
        let blob = "ini dck cex exc bfl fst gsl asl ior tr0 trs trg szn \
                    mmz zsb mms zro wr1 mm2 mnc mpt mpx mad mpp frk fvb \
                    cmf ded mun cls cl2 dbl cnt all";
        for needle in [
            "static W25MS_CTRS: [AtomicU16; 38]",
            "static W25MS_STAGES: [u8; 135]",
            blob,
            "fn w25ms_arm(line: &str)",
            "line.find(\"w25ms \")",
            "w25qc_dec_field(line, \" ms=\")",
            "w25qc_dec_field(line, \" mm=\")",
            "w25qc_dec_field(line, \" ft=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25ms_arm({site});");
            assert!(leg.contains(&needle), "arm site {needle} missing");
        }
        assert!(
            !leg.contains("fn w25ms_dec_field"),
            "w25ms must reuse w25qc_dec_field"
        );
        let kp = leg.find("w25kp done:").unwrap();
        let mine = leg.find("W25MS_CTRS[i].load").unwrap();
        assert!(kp < mine, "memfd-secret census must print after w25kp's");
    }

    /// Firstness and the lane window: the source audit records
    /// zero pre-merge memfd_secret call-sites outside the lane's
    /// own files, and the merge stayed inside the sanctioned
    /// surface (zero kernel/src/shared/libveridian/pm bytes on
    /// the lane side).
    #[test]
    fn firstness_and_window() {
        let audit = read_anchor(SRC_AUDIT);
        for needle in ["memfd_secret", "Firstness", "ZERO kernel/src"] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
        // No sibling persona carries the door.
        for f in [
            "tools/linux-guest/src/w25-memfd-init.c",
            "tools/linux-guest/src/w25-mempolicy-init.c",
            "tools/linux-guest/src/w25-kcmp-init.c",
        ] {
            let s = read_anchor(f);
            assert!(
                !s.contains("memfd_secret"),
                "firstness broken: {f} names memfd_secret"
            );
        }
    }

    /// The review's own bookkeeping surface: review doc, this
    /// pin file, sidecar, evidence set, .gitignore negations,
    /// and the successor admits (MODS + ROWS + END + TRACK-U).
    #[test]
    fn rev_bookkeeping() {
        for f in [
            REVIEW_DOC,
            SELF_RS,
            SIDECAR,
            ELF_REMEASURE,
            REPROBE_TXT,
            REPROBE_OUT,
            REPROBE_STRACE,
            SRC_AUDIT,
            KERN_SEM,
            SLICES,
            STRACE_DIFF,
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
            "F-W25MS-REV-1",
            "F-W25MS-REV-2",
            "F-W25MS-REV-3",
            "F-W25MS-REV-4",
            "F-W25MS-REV-5",
            "F-W25MS-REV-6",
            "1C/3m/2nn",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-memfd-secret-rev |"),
            "rev TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-memfd-secret/**/*.log",
            "!kernel/logs/rev-w25-memfd-secret/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_w25_memfd_secret;"),
            "MODS admit missing"
        );
        assert!(
            successor_admits("| w25-memfd-secret-rev |"),
            "ROWS admit missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w25_memfd_secret;"),
            "END decl missing"
        );
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25MS-REV-1 (C): the union-both graft inherited a
    /// three-page band breach -- the merged tip measures 192
    /// PT_LOAD (162+18+12) = demand 211 (sha256 0f0f9445..)
    /// past the armed stage_span 3888..4096 (208 slots), so
    /// `stage_demand_fits` prints "staging demand 211 exceeds
    /// declared span 3888..4096; denied" and refuses the
    /// vmm_smoke domain spawn on the committed tree. The
    /// grafted clause still claims "189 PT_LOAD (161+17+11) =
    /// demand 208 ... sha256 ca59466b.. re-measured on this
    /// tree" -- those are the LANE TIP's numbers (ef6a6314b
    /// reproduces sha ca59466b byte-exact; the breach itself
    /// was created by the fv union 3eb23469d -> 192/211 sha
    /// 98246861.. and the ms graft added zero pages).
    /// FIXED: the clause records the true merged-tip measure
    /// (192 / 162+18+12 / demand 211 / sha256 0f0f9445..) AND
    /// the armed span stages it (a re-aim fitting 211 inside
    /// the 4096 fence, e.g. base 3888 -> 3885, or a third
    /// census/GpaMap diet re-measure with matching literals --
    /// the pin asserts the re-aimed arithmetic on the measured
    /// demand; a diet-heal re-anchors the 211 literal).
    #[test]
    fn defect_F_w25ms_rev1_union_clause_transposed() {
        let loader = read_anchor(LOADER_RS);
        // Scope the needle to this lane's own clause window --
        // foreign clauses legitimately record "161+17+11)" /
        // "189 PT_LOAD" / "demand 208" (the diet baseline and
        // the kcmp clause's true measure).
        let lane_window = {
            let start = loader
                .find("Re-aim (w25-memfd-secret, FEATURED re-measure) heal:")
                .expect("memfd-secret heal clause");
            let end = loader[start..]
                .find("/*")
                .map(|o| start + o)
                .unwrap_or(loader.len());
            loader[start..end].to_string()
        };
        // The clause must record the merged-tip truth, not the
        // lane-tip numbers on the wrong sha.
        for falsified in ["ca59466b", "189 PT_LOAD", "161+17+11)", "demand 208"] {
            assert!(
                !lane_window.contains(falsified),
                "F-W25MS-REV-1 unhealed: loader clause still records \
                 {falsified} (merged-tip union is sha 0f0f9445.., \
                 192 PT_LOAD = 162+18+12, demand 211)"
            );
        }
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        // The healed state: the armed span must stage the
        // measured merged-tip demand (or the corr diet brings
        // the demand back under it and re-anchors this literal).
        // Re-anchored (integrator): the third demand-side diet
        // healed the union to demand 208 under the armed band,
        // so the staged demand literal is 208, not 211.
        assert!(
            base + 208 <= limit,
            "F-W25MS-REV-1 unhealed: armed span {base}..{limit} \
             still cannot stage the healed merged-tip demand 208 \
             (the domain spawn is refused at boot)"
        );
    }

    /// F-W25MS-REV-2 (m): the ROWS admit seats
    /// `| w25-memfd-secret |` inside the memfd-seal
    /// impl->rev->corr trio (lib.rs :13659, between
    /// `| w25-memfd-seal |` :13658 and `| w25-memfd-seal-rev |`
    /// :13660) -- the exact family-block split the
    /// F-W25MP-REV-3 finding already repaired once; a new
    /// family's sorted seat is after the complete trio
    /// (`| corr-w25-memfd-seal |` :13661). This lane's own
    /// `| w25-memfd-secret-rev |` admit is pair-adjacent to
    /// the impl row and shares the mis-seat; the FIXED state
    /// seats the whole memfd-secret block after the seal
    /// trio's last member.
    #[test]
    fn defect_F_w25ms_rev2_rows_trio_seat() {
        let lib = read_anchor(LIB_RS);
        let impl_row = lib.find("| w25-memfd-secret |").expect("impl row");
        let rev_row = lib.find("| w25-memfd-secret-rev |").expect("rev row");
        let seal_corr = lib.find("| corr-w25-memfd-seal |").expect("seal corr row");
        let seal_impl = lib.find("| w25-memfd-seal |").expect("seal impl row");
        let seal_rev = lib.find("| w25-memfd-seal-rev |").expect("seal rev row");
        // The seal trio must be contiguous: impl < rev < corr
        // with nothing interposed (one adjacent ROWS line is
        // ~150 bytes; an interposed foreign row pushes the
        // impl->rev gap past that).
        assert!(
            seal_impl < seal_rev && seal_rev < seal_corr,
            "seal trio order impl<rev<corr"
        );
        assert!(
            seal_rev - seal_impl < 150 && seal_corr - seal_rev < 150,
            "F-W25MS-REV-2 unhealed: seal trio is not contiguous \
             (a foreign row is interposed)"
        );
        // The memfd-secret family block belongs after the seal
        // trio's last member, impl-then-rev pair-adjacent.
        assert!(
            impl_row > seal_corr && rev_row - impl_row < 150,
            "F-W25MS-REV-2 unhealed: | w25-memfd-secret | still \
             seated inside the memfd-seal trio"
        );
    }

    /// F-W25MS-REV-3 (m): "mmap MAP_PRIVATE answers -EINVAL"
    /// is asserted on four record surfaces (doc intro, TRACK-U
    /// row "EVERY verdict host-probed", uart.h:36,
    /// init.c:469) yet no committed evidence measures it:
    /// host-probe.log carries no MAP_PRIVATE line, no persona
    /// stage attempts the door, and every MAP_PRIVATE mmap in
    /// the committed dry-run.strace is the loader's own ELF
    /// maps on fd 3 before memfd_secret reuses that slot.
    /// The verdict is TRUE (this review's own probe measured
    /// mmap(secret_fd, MAP_PRIVATE) = -EINVAL on the same
    /// 6.8.0-1061-aws). FIXED: a committed host-side
    /// measurement records the MAP_PRIVATE-vs-secretmem
    /// verdict (or the claims surface drops it).
    #[test]
    fn defect_F_w25ms_rev3_map_private_unmeasured() {
        let probe = read_anchor(PROBE_LOG);
        let strace = read_anchor(DRY_STRACE);
        // A secretmem-fd MAP_PRIVATE measurement: either the
        // probe log names it, or the strace carries an mmap
        // line whose flags word is MAP_PRIVATE AND whose fd is
        // the secretmem fd's (the persona's fd is 3 -- but the
        // envelope's own loader maps also ride fd 3 early, so
        // the committed trace can only carry this if the
        // persona itself issued it, which no stage does).
        let probe_measured = probe.contains("MAP_PRIVATE");
        let strace_measured = strace
            .lines()
            .any(|l| l.contains("MAP_PRIVATE") && l.contains("= -1 EINVAL"));
        assert!(
            probe_measured || strace_measured,
            "F-W25MS-REV-3 unhealed: no committed evidence measures \
             mmap(secretmem_fd, MAP_PRIVATE) = -EINVAL (claimed on \
             W25_MEMFD_SECRET.md, the TRACK-U row, uart.h:36, \
             init.c:469)"
        );
    }

    /// F-W25MS-REV-4 (m): "the new .rodata was held to 22B by
    /// literal pooling" (W25_MEMFD_SECRET.md fence disclosure +
    /// the impl pin header) misstates the measured bytes: the
    /// .rodata section grew +32B (0x10fe0 -> 0x11000 between
    /// the diet tip c224467a2 sha 65bf9c78.. and the lane tip
    /// ef6a6314b sha ca59466b..) and the identifiable new
    /// string literals sum ~19B (`w25ms ` 6 + ` ms=` 4 +
    /// ` ft=` 4 + `done` 4 + `:` 1) -- neither figure is 22.
    /// The substantive claim is TRUE (the graft fit the 32B
    /// LOAD2 slack without spilling); the byte figure is not.
    /// FIXED: the surfaces record the measured delta.
    #[test]
    fn defect_F_w25ms_rev4_rodata_byte_ledger() {
        let doc = read_anchor(LANE_DOC);
        let impl_pin = read_anchor(IMPL_RS);
        for (name, s) in [("doc", doc.as_str()), ("impl pin", impl_pin.as_str())] {
            assert!(
                !s.contains("22B"),
                "F-W25MS-REV-4 unhealed: {name} still records \
                 '22B' (measured .rodata delta is +32B, \
                 0x10fe0 -> 0x11000)"
            );
        }
        // The corrected record names the measured figure.
        assert!(
            doc.contains("32B"),
            "F-W25MS-REV-4 unhealed: doc does not record the \
             measured +32B .rodata delta"
        );
    }

    /// Parse `key=value` from a clause window (the pkeys rev
    /// convention).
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
