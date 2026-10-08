//! Lane `rev-w25-mount-setattr`: the hostile independent
//! review of the w25-mount-setattr merge `00cd0e573`
//! ("merge feat/w25-mount-setattr into wave1/integration
//! (chronological union; verbatim graft concat)", parents
//! `63e8ef7ba` + `4b529c9a8`, merge-base `b88e66b1c`).
//! Review doc docs/tracku/reviews/w25-mount-setattr.md;
//! sidecar kernel/logs/solo-integration/rev-w25-mount-setattr.cmd.txt;
//! evidence kernel/logs/rev-w25-mount-setattr/.
//!
//! Re-derivations (all verified independently, none trusted):
//! merge identity + parents + merge-base; impl pin file 8/8
//! GREEN at the merged tip; committed carrier re-counted
//! (125,929 lines, 38 `w25sb` stage marks singleton ok=1,
//! `w25sb cnt` ledger sa=63 st=33 rf=30 mt=16 ch=2 with
//! sa==st+rf exact, `w25sb done:` :125918 strictly after
//! `w25cs done:` :125917, zero `w25sb fail`, `all`/`all+`
//! marks); FEATURED ELF re-measure on FOUR trees byte-exact
//! where recorded (lane merge-base b88e66b1c sha256
//! `1ed43aca..` == recorded baseline byte-exact; lane tip
//! `4b529c9a8` sha256 `41daf4ca..` 191->192 pages; merged
//! tip `00cd0e573` sha256 `7e520db4..` 192 pages; the
//! recorded grafted sha `88178f6e..` reproduces on NO
//! committed tree -- F-2); independent host re-probe (this
//! lane's own raw-syscall-442 program, not the lane's)
//! reproduces every required verdict on 6.8.0-1061-aws
//! under `sudo -n unshare -mpf --mount-proc` (nop-before-
//! lookup rc=0 on bad fd, EBADF door, flag/size grammar,
//! set+clr-same-bit net SET, atime enum, propagation enum,
//! detached arm, IDMAP grammar incl second-EPERM and
//! init-userns EPERM, recursive vs top-only, priv -EPERM);
//! census graft recounted ([AtomicU8;43] + exactly-150B
//! 38-name blob + w25sb_arm bare-called x2 + w25qc_dec_field
//! ledger reuse + all+ dodge + done order); committed
//! bzImage kallsyms exact-symbol counts; firstness virgin
//! at merge-base; zero kernel/src/shared/libveridian/pm
//! bytes; armed span 3840..4096 re-parsed live (demand 211
//! <= 256); mt=16 decomposed source-verified.
//!
//! Findings: F-W25SB-REV-1..2 -- 0C/0M/2m/0nn.
//!   F-1 (m) sidecar CARRIER PROOF "guest iterates twice ->
//!     each appears 2x" -- falsified: every `w25sb` mark is
//!     a singleton (one boot; carrier cmd.txt `iteration=1
//!     of 1`; census dump fields all =1). Same class as
//!     sibling F-W25CS-REV-3.
//!   F-2 (m) grafted sha256 `88178f6e..` stale/fabricated on
//!     three surfaces (impl sidecar :112, TRACK-U row,
//!     loader.rs clause "re-measured on this tree") -- the
//!     committed lane tip builds `41daf4ca..`, the merged
//!     tip builds `7e520db4..`; the sha reproduces on no
//!     committed tree. The load-bearing claim (PT_LOAD
//!     delta +1 = 192 pages over LOAD3's 32B tail slack)
//!     DOES reproduce on both candidate grafted trees.
//!
//! One expected-red `defect_*` pin per F-1..2 asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_mount_setattr.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mount-setattr-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mount-setattr-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mount-setattr-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MOUNT_SETATTR.md";
    const IMPL_RS: &str = "kernel/tests/r01a-host/src/r_w25_mount_setattr.rs";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-mount-setattr.cmd.txt";
    const CARRIER_LOG: &str = "kernel/logs/w25-mount-setattr/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-mount-setattr/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-mount-setattr/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-mount-setattr/dry-run.strace";
    const GITIGNORE: &str = ".gitignore";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-mount-setattr.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-mount-setattr.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-w25-mount-setattr";
    const MERGE_ID: &str = "kernel/logs/rev-w25-mount-setattr/merge-id.txt";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-mount-setattr/elf-remeasure.txt";
    const REPROBE_C: &str = "kernel/logs/rev-w25-mount-setattr/host-reprobe.c";
    const REPROBE_OUT: &str = "kernel/logs/rev-w25-mount-setattr/host-reprobe.out";
    const REPROBE_ENV: &str = "kernel/logs/rev-w25-mount-setattr/host-reprobe-envelope.txt";
    const CARRIER_RECOUNT: &str = "kernel/logs/rev-w25-mount-setattr/carrier-recount.txt";
    const CENSUS_RECOUNT: &str = "kernel/logs/rev-w25-mount-setattr/census-recount.txt";
    const KALLSYMS: &str = "kernel/logs/rev-w25-mount-setattr/kallsyms.txt";
    const DRY_RECOUNT: &str = "kernel/logs/rev-w25-mount-setattr/dry-run-recount.txt";
    const SCOPE_TXT: &str = "kernel/logs/rev-w25-mount-setattr/scope.txt";
    const BOOKKEEPING: &str = "kernel/logs/rev-w25-mount-setattr/bookkeeping.txt";
    const IMPL_PINS: &str = "kernel/logs/rev-w25-mount-setattr/impl-pins.txt";
    const FINDINGS_TXT: &str = "kernel/logs/rev-w25-mount-setattr/findings.txt";

    /// The 38 stage names in wire order (== the packed blob).
    const STAGES: [&str; 38] = [
        "ini", "uns", "dir", "dck", "mnt", "att", "rw", "sro", "cro", "sfl", "cfl", "sxo", "atm",
        "atx", "suk", "idc", "prp", "prx", "pxc", "flg", "lnk", "siz", "pth", "dfd", "otr", "det",
        "urn", "idm", "id2", "idx", "sny", "sub", "rec", "nrc", "upr", "um2", "cnt", "all",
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

    /// Parse `key: value` inside a clause window.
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

    /// The armed vmm_smoke stage_span, re-parsed live from the
    /// loader's mega-line (the integrator-frozen fence window).
    fn armed_span(loader: &str) -> (u64, u64) {
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        (parse_field(span, "base: "), parse_field(span, "limit: "))
    }

    /// Merge identity + the frozen window: two-parent merge
    /// `00cd0e573` = `63e8ef7ba` + `4b529c9a8` over base
    /// `b88e66b1c`, the lane's surfaces all committed, the
    /// armed radix-12 span re-parsed live (3840..4096 = 256
    /// slots), domain_stack_pages = 18.
    #[test]
    fn merge_identity_and_window() {
        let mid = read_anchor(MERGE_ID);
        for needle in [
            "00cd0e57398fcbdd6badf9759f555fba51f81b47",
            "63e8ef7ba0ce113610d0385399af6de710dda94a",
            "4b529c9a8b2aa4b09596c3459e258013d3de6d47",
            "b88e66b1cf7537656e75eeee64dd4364fca90597",
        ] {
            assert!(mid.contains(needle), "merge-id.txt missing {needle}");
        }
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "\"vmm_smoke.elf\"",
            "Re-aim (w25-mount-setattr",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        assert_eq!(armed_span(&loader), (3840, 4096), "armed span");
        // domain_stack_pages arm returns 18 for vmm_smoke.elf.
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
        for p in [
            INIT_C,
            UART_H,
            PACK_SH,
            LANE_DOC,
            IMPL_RS,
            IMPL_SIDECAR,
            CARRIER_LOG,
            PROBE_LOG,
            DRY_RUN,
            DRY_STRACE,
        ] {
            assert!(anchor_path(p).exists(), "committed lane file missing: {p}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-mount-setattr |"),
            "impl TRACK-U row missing"
        );
    }

    /// FEATURED union ELF re-measure, rebuilt independently in
    /// isolated target dirs on FOUR trees: lane merge-base
    /// `b88e66b1c` sha256 `1ed43aca..` == recorded baseline
    /// byte-exact; lane tip `4b529c9a8` sha256 `41daf4ca..`
    /// 192 pages; merged tip `00cd0e573` sha256 `7e520db4..`
    /// 192 pages; merge^1 `63e8ef7ba` sha256 `8f7cfa44..` 191
    /// pages. The recorded grafted sha `88178f6e..` reproduces
    /// on no committed tree (F-2). PT_LOAD delta +1 TRUE on
    /// both grafted candidates (LOAD3's 32B tail-slack cross:
    /// 0xafe0 -> 0xb010 lane-tip / 0xb318 merged). Demand 211
    /// <= 256 inside the armed band.
    #[test]
    fn elf_remeasure_verified() {
        let remeasure = read_anchor(ELF_REMEASURE);
        for needle in [
            "1ed43acae26629301e65b779af61e5b978400a71ae330fdd768465a0a1c0598f",
            "8f7cfa44d605aaf7dbf13d5a0d94d462290bfbdb23d49d9719d5bbf646f8b2ac",
            "41daf4ca36e21bcfb8e44f5c43c0f8ca9232b7dd62b1f134514c943efb44529e",
            "7e520db465205976deab322bcb9ee0d951d00915d190ea944ad8227daab2e83e",
            "162+18+11",
            "162+18+12",
            "0xb010",
            "0xb318",
            "211",
            "3840",
            "4096",
        ] {
            assert!(remeasure.contains(needle), "elf-remeasure missing {needle}");
        }
        let loader = read_anchor(LOADER_RS);
        let (base, limit) = armed_span(&loader);
        const MEASURED_DEMAND: u64 = 211;
        assert!(
            base + MEASURED_DEMAND <= limit,
            "armed span {base}..{limit} must stage demand {MEASURED_DEMAND}"
        );
    }

    /// The committed carrier wire re-counted verbatim: 125,929
    /// lines; every `w25sb <stage>` mark a singleton with ok=1;
    /// `w25sb cnt` ledger sa=63 st=33 rf=30 mt=16 ch=2 with
    /// sa == st + rf; `w25sb done:` strictly after `w25cs done:`
    /// at the tail with all =1 stage fields and the same
    /// ledger; `all`/`all+` marks; zero `w25sb fail`.
    #[test]
    fn carrier_wire_verified() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 125_929, "carrier log line count");
        for stage in STAGES {
            let needle = format!("w25sb {stage} ");
            assert_eq!(
                find(&log, &needle),
                1,
                "carrier log mark {needle} not a singleton"
            );
            let line = log.lines().find(|l| l.contains(&needle)).unwrap_or("");
            assert!(line.contains(" ok=1"), "mark {stage} not ok=1: {line}");
        }
        for needle in ["w25sb cnt ", "w25sb all ", "w25sb done:"] {
            assert_eq!(find(&log, needle), 1, "carrier log {needle} count");
        }
        assert_eq!(find(&log, "w25sb all+"), 1, "all+ continuation count");
        let cnt = log.lines().find(|l| l.contains("w25sb cnt ")).unwrap_or("");
        let (sa, st, rf, mt, ch) = (
            field(cnt, " sa="),
            field(cnt, " st="),
            field(cnt, " rf="),
            field(cnt, " mt="),
            field(cnt, " ch="),
        );
        assert_eq!((sa, st, rf, mt, ch), (63, 33, 30, 16, 2), "cnt ledger");
        assert_eq!(sa, st + rf, "door ledger sa == st + rf");
        let lines: Vec<&str> = log.lines().collect();
        let cs = lines.iter().position(|l| l.contains("w25cs done:"));
        let sb = lines.iter().position(|l| l.contains("w25sb done:"));
        match (cs, sb) {
            (Some(c), Some(s)) => {
                assert!(c < s, "w25cs done: must precede w25sb done:");
                assert_eq!(s - c, 1, "done lines adjacent");
            }
            _ => panic!("done lines missing"),
        }
        let done = lines
            .iter()
            .find(|l| l.contains("w25sb done:"))
            .map_or("", |v| v);
        for needle in ["sa=63", "st=33", "rf=30", "mt=16", "ch=2"] {
            assert!(done.contains(needle), "done census missing {needle}");
        }
        for stage in STAGES {
            let kv = format!("{stage}=1");
            assert!(done.contains(&kv), "done census stage {kv} missing");
        }
        assert_eq!(find(&log, "w25sb fail"), 0, "no w25sb fail lines");
    }

    /// The independent host re-probe (this review's own
    /// program, not the lane's) reproduces every required 6.8
    /// verdict under `sudo -n unshare -mpf --mount-proc`: the
    /// all-zero nop returns 0 BEFORE fd/path lookup; the real
    /// door is -EBADF on a bad fd; flags/size grammar; the
    /// set+clr same-bit nets SET; the _ATIME 0x70 enum; the
    /// propagation enum; detached arm; the IDMAP grammar;
    /// recursive vs top-only; priv -EPERM.
    #[test]
    fn host_reprobe_verified() {
        let out = read_anchor(REPROBE_OUT);
        for needle in [
            "msb nop badfd rc=0",
            "msb nop enoent rc=0",
            "msb door badfd rc=-1 errno=9",
            "msb flags unknown rc=-1 errno=22",
            "msb flags noautomount rc=0",
            "msb flags allfour rc=0",
            "msb size0 rc=-1 errno=22",
            "msb size8 rc=-1 errno=22",
            "msb size31 rc=-1 errno=22",
            "msb size32 rc=0",
            "msb size64 ztail rc=0",
            "msb size64 nztail rc=-1 errno=7",
            "msb size page+ rc=-1 errno=7",
            "msb size badptr rc=-1 errno=14",
            "msb badfd emptypath rc=-1 errno=9",
            "msb enoent rc=-1 errno=2",
            "msb empty noflag rc=-1 errno=2",
            "msb null path rc=-1 errno=14",
            "msb non-mountpoint rc=-1 errno=22",
            "msb regfile rc=-1 errno=22",
            "msb dfd badfd abspath rc=0",
            "msb dirfd empty rc=0",
            "msb symlink follow rc=0",
            "msb symlink nofollow rc=-1 errno=22",
            "msb rdonly set rc=0",
            "msb rdonly write rc=-30",
            "msb rdonly clr rc=0",
            "msb rdonly-clr write rc=1",
            "msb set+clr same rc=0",
            "msb atime bare rc=-1 errno=22",
            "msb atime partial rc=-1 errno=22",
            "msb atime two rc=-1 errno=22",
            "msb atime noatime rc=0",
            "msb atime strict rc=0",
            "msb atime relatime rc=0",
            "msb attrset unk rc=-1 errno=22",
            "msb attrclr unk rc=-1 errno=22",
            "msb idmap in clr rc=-1 errno=22",
            "msb nosymfollow rc=0",
            "msb prop priv rc=0",
            "msb prop shared rc=0",
            "msb prop slave rc=0",
            "msb prop unbind rc=0",
            "msb prop bind rc=-1 errno=22",
            "msb prop remount rc=-1 errno=22",
            "msb prop two rc=-1 errno=22",
            "msb prop+attr rc=0",
            "msb detached rdonly rc=0",
            "msb detached prop rc=0",
            "msb idmap >intmax rc=-1 errno=22",
            "msb idmap badfd rc=-1 errno=9",
            "msb idmap nonuserns rc=-1 errno=22",
            "msb idmap detached rc=0",
            "msb idmap second rc=-1 errno=1",
            "msb idmap inituserns detached rc=-1 errno=1",
            "msb recursive rc=0",
            "msb rec topfl=3020 subfl=3020",
            "msb nonrec top rc=0",
            "msb nrec topfl=3028 subfl=3020",
            "msb priv child exit=1",
            "msb done rc=0",
        ] {
            assert!(out.contains(needle), "re-probe output missing {needle}");
        }
        let env = read_anchor(REPROBE_ENV);
        assert!(
            env.contains("unshare -mpf --mount-proc"),
            "envelope note missing"
        );
        // bzImage kallsyms re-derived: exact-symbol counts.
        let ks = read_anchor(KALLSYMS);
        for needle in [
            "__x64_sys_mount_setattr x1",
            "sys_enter_mount_setattr x1",
            "sys_exit_mount_setattr x1",
            "do_mount_setattr x0",
            "33856000",
        ] {
            assert!(ks.contains(needle), "kallsyms.txt missing {needle}");
        }
    }

    /// The census graft recounted: [AtomicU8;43], the packed
    /// stage blob re-measured to exactly 150 bytes over the 38
    /// wire names (38x3 - 1 for the 2-char `rw` + 37 spaces),
    /// `w25sb_arm` bare-called at exactly the two uart sites,
    /// the ledger decoded via the shared `w25qc_dec_field`,
    /// and the done print seated strictly after `w25cs done:`.
    #[test]
    fn census_graft_verified() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("static W25SB_CTRS: [AtomicU8; 43]"),
            "W25SB_CTRS decl missing"
        );
        let blob = "ini uns dir dck mnt att rw sro cro sfl cfl sxo atm atx suk idc prp prx pxc \
                    flg lnk siz pth dfd otr det urn idm id2 idx sny sub rec nrc upr um2 cnt all";
        let blob_flat: String = blob.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(blob_flat.len(), 150, "stage blob byte count");
        assert_eq!(blob_flat.split(' ').count(), 38, "stage name count");
        assert!(
            leg.contains("static W25SB_STAGES_B: [u8; 150]"),
            "blob decl missing"
        );
        assert!(leg.contains(&blob_flat), "stage blob literal missing");
        assert_eq!(
            find(&leg, "w25sb_arm(uart.line"),
            2,
            "w25sb_arm bare-called at exactly 2 uart sites"
        );
        for needle in [
            "w25qc_dec_field(line, \" sa=\")",
            "w25qc_dec_field(line, \" st=\")",
            "w25qc_dec_field(line, \" rf=\")",
            "w25qc_dec_field(line, \" mt=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "ledger reuse missing {needle}");
        }
        let cs_done = leg.find("print(\"w25cs done:\")").expect("w25cs done");
        let sb_done = leg.find("print(\"w25sb done:\")").expect("w25sb done");
        assert!(cs_done < sb_done, "w25sb done: print after w25cs done:");
        // The `all+` continuation cannot alias the `all` slot:
        // the arm requires a trailing space after the name.
        assert!(
            leg.contains("rest.get(name.len()) == Some(&b' ')"),
            "all+ alias dodge missing"
        );
        let census = read_anchor(CENSUS_RECOUNT);
        for needle in ["150", "43", "w25qc_dec_field", "15370"] {
            assert!(census.contains(needle), "census-recount missing {needle}");
        }
    }

    /// Scope + firstness: the merge touches zero
    /// kernel/src/shared/libveridian/pm bytes vs merge^1, and
    /// `mount_setattr` was a virgin surface at merge-base (the
    /// only mount_setattr-bearing sources are the lane's own
    /// files plus this review's pins).
    #[test]
    fn scope_and_firstness() {
        let scope = read_anchor(SCOPE_TXT);
        assert!(
            scope.contains("production-subtree bytes: ZERO"),
            "scope.txt production-zero claim missing"
        );
        assert!(
            scope.contains("ZERO hits") || scope.contains("zero hits"),
            "scope.txt firstness claim missing"
        );
        // Live firstness recount on this tree: the only
        // mount_setattr-bearing files under tools/vmm_smoke are
        // the lane's own; under this crate, the impl pin + this
        // review pin + the lib.rs admit.
        for (dir, expect) in [
            ("tools/linux-guest/src", 2usize), // init.c + uart.h
            ("vmm_smoke/src", 0usize),         // census arm names no syscall
        ] {
            let mut hits = 0usize;
            for e in std::fs::read_dir(anchor_path(dir)).unwrap() {
                let p = e.unwrap().path();
                if p.is_file() {
                    if let Ok(t) = std::fs::read_to_string(&p) {
                        if t.contains("mount_setattr") {
                            hits += 1;
                        }
                    }
                }
            }
            assert_eq!(hits, expect, "mount_setattr-bearing files in {dir}");
        }
    }

    /// Impl bookkeeping lands: TRACK-U row, sorted MODS +
    /// sorted ROWS + END decl admits, .gitignore negations,
    /// sidecar + doc + evidence dir present, impl pins 8/8
    /// green at the merged tip.
    #[test]
    fn bookkeeping_landed() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-mount-setattr |"), "impl row");
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_w25_mount_setattr;"),
            "impl MODS admit missing"
        );
        assert!(
            successor_admits("| w25-mount-setattr |"),
            "impl ROWS admit missing"
        );
        assert!(
            lib.contains("pub mod r_w25_mount_setattr;"),
            "impl END decl"
        );
        // END decl order: r_rev_w25_cachestat decl then
        // r_w25_mount_setattr decl, both at file END.
        let rev = lib.find("pub mod r_rev_w25_cachestat;");
        let imp = lib.find("pub mod r_w25_mount_setattr;");
        match (rev, imp) {
            (Some(r), Some(i)) => {
                assert!(r < i, "END decl order: rev-cachestat before mount-setattr");
            }
            _ => panic!("END decls missing"),
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-mount-setattr/**/*.log",
            "!kernel/logs/w25-mount-setattr/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // impl pins green at the merged tip (run tail recorded).
        let pins = read_anchor(IMPL_PINS);
        assert!(pins.contains("8 passed; 0 failed"), "impl pins 8/8 green");
    }

    /// This lane's own bookkeeping: review doc, pin file,
    /// sidecar, evidence dir (all US-ASCII), TRACK-U rev row,
    /// .gitignore +2 negations, sorted MODS + pair-adjacent
    /// ROWS + END decl admits.
    #[test]
    fn rev_bookkeeping() {
        for f in [
            SELF_RS,
            REVIEW_DOC,
            SIDECAR,
            MERGE_ID,
            ELF_REMEASURE,
            REPROBE_C,
            REPROBE_OUT,
            REPROBE_ENV,
            CARRIER_RECOUNT,
            CENSUS_RECOUNT,
            KALLSYMS,
            DRY_RECOUNT,
            SCOPE_TXT,
            BOOKKEEPING,
            IMPL_PINS,
            FINDINGS_TXT,
        ] {
            let p = anchor_path(f);
            assert!(p.exists(), "missing {f}");
            let bytes = std::fs::read(&p).unwrap();
            assert!(bytes.iter().all(|b| *b < 0x80), "non-ASCII byte in {f}");
        }
        assert!(anchor_path(EVID_DIR).exists(), "evidence dir missing");
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "00cd0e57398fcbdd6badf9759f555fba51f81b47",
            "VERDICT",
            "F-W25SB-REV-1",
            "F-W25SB-REV-2",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-mount-setattr-rev |"),
            "rev TRACK-U row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-mount-setattr/**/*.log",
            "!kernel/logs/rev-w25-mount-setattr/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(
            successor_admits("pub mod r_rev_w25_mount_setattr;"),
            "MODS admit missing"
        );
        assert!(
            successor_admits("| w25-mount-setattr-rev |"),
            "ROWS admit missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_rev_w25_mount_setattr;"),
            "END decl missing"
        );
        // END decl order: impl decl then this rev decl.
        let imp = lib.find("pub mod r_w25_mount_setattr;");
        let rev = lib.find("pub mod r_rev_w25_mount_setattr;");
        match (imp, rev) {
            (Some(i), Some(r)) => {
                assert!(i < r, "END decl order: impl before rev");
            }
            _ => panic!("END decls missing"),
        }
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25SB-REV-1 (m): sidecar CARRIER PROOF claims "guest
    /// iterates twice -> each appears 2x" -- falsified: every
    /// `w25sb` mark is a singleton on the single-boot wire
    /// (carrier cmd.txt `iteration=1 of 1`; census dump fields
    /// all =1). Same class as sibling F-W25CS-REV-3.
    /// FIXED: the sidecar no longer claims a 2x/iterates-twice
    /// wire multiplicity.
    #[test]
    fn defect_F_w25sb_rev1_mark_multiplicity_2x() {
        let sc = read_anchor(IMPL_SIDECAR);
        for falsified in ["appears 2x", "iterates twice"] {
            assert!(
                !sc.contains(falsified),
                "F-W25SB-REV-1 unhealed: sidecar still claims \
                 '{falsified}'"
            );
        }
    }

    /// F-W25SB-REV-2 (m): the recorded grafted sha256
    /// `88178f6e..` is stale/fabricated on three surfaces --
    /// impl sidecar :112, the TRACK-U impl row, and the
    /// loader.rs clause ("re-measured on this tree") -- it
    /// reproduces on NO committed tree (lane tip builds
    /// `41daf4ca..`; merged tip builds `7e520db4..`; the
    /// page-delta claim itself is true on both).
    /// FIXED: no impl surface records `88178f6e` as the
    /// grafted sha256 (the true grafted-on-base sha is
    /// `41daf4ca..`; the true merged-tip sha is `7e520db4..`).
    #[test]
    fn defect_F_w25sb_rev2_grafted_sha_stale() {
        let stale = "88178f6ee093803f897c5c471eb0a14bdbb140275e5e23e4f17d43cd5331358a";
        let sc = read_anchor(IMPL_SIDECAR);
        assert!(
            !sc.contains(stale),
            "F-W25SB-REV-2 unhealed: impl sidecar still records \
             the stale grafted sha"
        );
        // TRACK-U: window-scoped to the impl row only (the rev
        // row quotes the stale sha as falsified evidence).
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-mount-setattr |"))
            .unwrap_or("");
        assert!(
            !row.contains("88178f6e"),
            "F-W25SB-REV-2 unhealed: impl TRACK-U row still \
             records the stale grafted sha"
        );
        // loader clause: the w25-mount-setattr provenance
        // window must not record the stale sha.
        let loader = read_anchor(LOADER_RS);
        let at = loader
            .find("Re-aim (w25-mount-setattr")
            .expect("w25-mount-setattr loader clause");
        let win = &loader[at..(at + 1400).min(loader.len())];
        assert!(
            !win.contains("88178f6e"),
            "F-W25SB-REV-2 unhealed: loader clause still \
             records the stale grafted sha"
        );
    }
}
