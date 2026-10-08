//! Lane `rev-w25-madvise`: the hostile independent review of
//! `feat/w25-madvise` (merged at `7c14079c5` onto
//! `wave1/integration`; merge parents `91283b8ca` integration /
//! `52cb25d89` lane tip; lane-authored window
//! `91283b8ca..52cb25d89` (two lane commits `30235aace` +
//! `52cb25d89`); doc `docs/tracku/W25_MADVISE.md`; carrier
//! `kernel/logs/w25-madvise/carrier-release.host-smp1-m768.log`).
//!
//! Review-only: this file, the lib.rs sorted MODS insert + the
//! pair-adjacent ROWS insert + the END decl, the TRACK-U END row,
//! `docs/tracku/reviews/w25-madvise.md`, the
//! `kernel/logs/rev-w25-madvise/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-madvise.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins read
//! them, never write them.
//!
//! **REVISE -- 0C/0M/0m/3nn** (see
//! `docs/tracku/reviews/w25-madvise.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `7c14079c5` is the w25-madvise merge
//!   (parents `91283b8ca` + `52cb25d89`); the lane-authored
//!   window `91283b8ca..52cb25d89` touches zero
//!   kernel/src/shared/libveridian bytes; the merge-side window
//!   `91283b8ca..7c14079c5` adds exactly the twenty sanctioned
//!   files (17 lane-authored + 3 integrator-healed sibling pins
//!   carrying the `limit: 4069` re-aim);
//! - carrier identity byte-exact: the committed log is 100,330
//!   lines, sha256
//!   `d58b0e95cae437557b87fd6cd7481ffcebf05f39678c2505bcc999f0ff1e6a44`,
//!   identical to the `.cmd.txt`'s own `iter1_log_sha256`;
//!   terminal marker is the last line (:100330);
//!   `marker_misses=0`, `exit_status=0`;
//! - all nineteen sidecar needle offsets reproduce byte-exact
//!   (:33073 ini -> :54847 all -> `w25mad done:` :100322), the
//!   three uncounted `w25rz` hush marks verbatim, every mark a
//!   singleton, zero `w25mad fail ` occurrences;
//! - every field decode in the sidecar's wire read-out is the
//!   kernel's own verdict verbatim (ini pid=1 ppid=0; map ptr;
//!   fil/rfi FNV checksums `9dd1080e82d90383`/`b9eb167590f38383`
//!   recomputed from the documented `i*0x9e+0x3d ^ salt`
//!   formula; dnt/dn2 rc=0 z=1; wil/rnd/seq/nrm rc=0 pv=1; fre
//!   rc=0 zp=0 unasserted post-state; shm fd=3 w=8192 fs=0 b=1;
//!   sdn rc=0 z=0 mb=1 fb=0; eib/eiu rc=-22; enm rc=-12; unm
//!   u=2; cnt mv=11 mm=2 um=2; all-ones aggregate);
//! - census machinery: `w25mad_dec_field` :11129, 22 counter
//!   decls :13863-13886, 19 unguarded arms at BOTH the THR-line
//!   drain :18777-18834 AND the tail-flush pending-line mirror
//!   :24801-24858 (38 arm sites), mv/mm/um dec_field parses at
//!   both sites, `w25mad done:` print :27629 after `w25mr
//!   done:` :27568 in source order;
//! - persona wiring: 11 madvise doors (dnt, dn2, wil, rnd, seq,
//!   nrm, fre, sdn, eib, eiu, enm), 2 mmap, 2 munmap ==
//!   mv=11/mm=2/um=2 ledger; emit-after-check everywhere; `fail`
//!   parks before HALT and cannot alias a counted mark;
//! - uapi constants: madvise=28 mmap=9 munmap=11 fsync=74;
//!   MADV_NORMAL/RANDOM/SEQUENTIAL/WILLNEED/DONTNEED/FREE =
//!   0/1/2/3/4/8; EINVAL=22 ENOMEM=12; UNMAPPED_VA=
//!   0x700000000000;
//! - stage_span chain: armed cell `base: 3840, limit: 4069`,
//!   the lane clause verbatim (164 PT_LOAD = demand 181, band
//!   3888..4069, limit 4068->4069, sha `86cafc0b...`) --
//!   re-derived byte-exact by independent rebuild on this
//!   session's VM;
//! - pack script: git index mode 100755; verbatim re-run on
//!   this tree reproduces BOTH recorded shas byte-exact (init
//!   `48251ed2...`, cpio `6f3a5072...`);
//! - host-kernel probe (this box, real Linux 6.8): unaligned
//!   `map+1` -> EINVAL, unmapped `0x700000000000` -> ENOMEM,
//!   advice=99 -> EINVAL, private-anon DONTNEED zeroes,
//!   shared-file DONTNEED keeps dirty map-writes -- every
//!   semantic claim is real-kernel-true;
//! - foreign census state on the run's own wire: `w25ma`/`w25mr`
//!   all-zero (the sidecar's named examples honest), `w25rtc`
//!   device-ambient nonzero, `w25mf` u64::MAX sentinels --
//!   the universal "zeroed" claim is the finding (F-2);
//! - bookkeeping: TRACK-U row `| w25-madvise |` at file END,
//!   lib.rs MODS sorted + END decl + sidecar present +
//!   .gitignore +2 negations + all authored files ASCII.
//!
//! Findings (expected-red `defect_*` pins until a corr lane
//! heals them):
//! - F-W25MAD-REV-1 (nn): the sidecar's eiu gloss names
//!   `madvise(map+0x123, ...)` but the committed persona calls
//!   `w25mad_madvise(map + 1, 8192, ...)` -- a fabricated
//!   literal in a record-honesty surface.
//! - F-W25MAD-REV-2 (nn): the sidecar's foreign-census sweep
//!   claims "the `[vmm_smoke] w25** done:` lines zeroed" --
//!   falsified by `w25rtc`'s device-ambient nonzero counters
//!   (`idx=32 drd=30 dwr=2 uip=6 bcd=19 sts=5`) and `w25mf`'s
//!   u64::MAX never-staged sentinels on the same run
//!   (F-W25SR-REV-3 class: named examples honest, the universal
//!   claim not).
//! - F-W25MAD-REV-3 (nn): the `| w25-madvise |` ROWS admit sits
//!   pair-adjacent after `| w25-mremap |` instead of its sorted
//!   slot before `| w25-memfd-seal |` -- the only impl row off
//!   the sorted convention every sibling impl row follows
//!   (F-W15ED-REV-6 class; the MODS admit `r_w25_madvise` IS
//!   sorted, so the two admits disagree).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-madvise/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-madvise/carrier-release.host-smp1-m768.cmd.txt";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-madvise-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-madvise-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-madvise-initramfs.sh";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MADVISE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-madvise.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-madvise.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-madvise.cmd.txt";
    const GITIGNORE: &str = ".gitignore";

    /// Recorded carrier-log sha256 (the `.cmd.txt`'s own
    /// `iter1_log_sha256`, reproduced byte-exact by hashing the
    /// committed blob on this tree).
    const LOG_SHA: &str = "d58b0e95cae437557b87fd6cd7481ffcebf05f39678c2505bcc999f0ff1e6a44";
    /// Sidecar-recorded init ELF sha256 (reproduced byte-exact).
    const RECORDED_INIT_SHA: &str =
        "48251ed2edbfd0965a43d4d3b4a97aa6a9e5ba8ed5719bdd73cdf7a98ae29ded";
    /// Sidecar-recorded cpio sha256 (reproduced byte-exact).
    const RECORDED_CPIO_SHA: &str =
        "6f3a5072161757e347885af32fbd0367122e42068dd0a02ef0c0717372717968";
    /// Armed-cell clause's union ELF sha256 (reproduced
    /// byte-exact by independent rebuild).
    const UNION_SHA: &str = "86cafc0bb167b0c53e96ebc4beaece1aef02047fb90167535b91bcc79b1426ec";

    /// The merge under review and its verbatim lineage.
    const MERGE: &str = "7c14079c5008b36828f8616fffd78bfad32f74ed";
    const PARENT: &str = "91283b8ca";
    const LANE_TIP: &str = "52cb25d89";
    /// The lane's own base == PARENT (a tip merge; the lane
    /// authored two commits on it).
    const LANE_BASE: &str = "91283b8ca";

    /// Occurrences of `needle` in `hay`.
    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Run a git command in the repo root; return stdout.
    fn git_out(args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(anchor_path("."))
            .output()
            .expect("git spawn failed");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// `git diff --name-only <a>..<b> -- <dirs>` (committed
    /// windows only -- no working-tree reads).
    fn diff_names_at(a: &str, b: &str, dirs: &[&str]) -> Vec<String> {
        let mut args = vec![
            "diff".to_string(),
            "--name-only".to_string(),
            format!("{a}..{b}"),
        ];
        args.push("--".to_string());
        for d in dirs {
            args.push((*d).to_string());
        }
        let out = std::process::Command::new("git")
            .args(&args)
            .current_dir(anchor_path("."))
            .output()
            .expect("git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    }

    /// The 1-based line number of the line containing `needle`.
    fn line_no(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or(0)
    }

    /// Merge identity + scope: the merge's subject/parents, the
    /// lane-authored window's zero production bytes, and the
    /// merge-side window's exact twenty-file set.
    #[test]
    fn merge_identity_verbatim() {
        let parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = parents.split_whitespace();
        assert!(it.next().unwrap().starts_with(MERGE));
        assert!(it.next().unwrap().starts_with(PARENT));
        assert!(it.next().unwrap().starts_with(LANE_TIP));
        let subject = git_out(&["show", "-s", "--format=%s", MERGE]);
        assert!(
            subject.contains("w25-madvise"),
            "merge subject wrong: {subject}"
        );
        for dir in ["kernel/src", "shared", "libveridian"] {
            let names = diff_names_at(LANE_BASE, LANE_TIP, &[dir]);
            assert!(
                names.is_empty(),
                "lane-authored window touched {dir}: {names:?}"
            );
            let m_names = diff_names_at(PARENT, MERGE, &[dir]);
            assert!(
                m_names.is_empty(),
                "merge window touched {dir}: {m_names:?}"
            );
        }
        assert_eq!(
            diff_names_at(PARENT, MERGE, &["."]),
            [
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/W25_MADVISE.md",
                "init/src/loader.rs",
                "kernel/logs/solo-integration/w25-madvise.cmd.txt",
                "kernel/logs/w25-madvise/carrier-release.host-smp1-m768.cmd.txt",
                "kernel/logs/w25-madvise/carrier-release.host-smp1-m768.log",
                "kernel/logs/w25-madvise/comm-head-only.txt",
                "kernel/logs/w25-madvise/comm-healed.txt",
                "kernel/logs/w25-madvise/suite-base-5594-failed.txt",
                "kernel/logs/w25-madvise/suite-head-failed.txt",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_rev_w25_scm_rights.rs",
                "kernel/tests/r01a-host/src/r_w25_madvise.rs",
                "kernel/tests/r01a-host/src/r_w25_mremap.rs",
                "kernel/tests/r01a-host/src/r_w25_scm_rights.rs",
                "tools/linux-guest/pack-w25-madvise-initramfs.sh",
                "tools/linux-guest/src/w25-madvise-init.c",
                "tools/linux-guest/src/w25-madvise-uart.h",
                "vmm_smoke/src/linux_leg.rs",
            ],
            "merge file set drifted"
        );
        // The lane's only init/src edit is the armed-cell
        // clause: the mega-line's `limit:` literal plus comment
        // text; the integrator heal on the three sibling pins is
        // the merge's own resolution (the `heal (integrator)`
        // clause the merge message declares).
        let loader_diff = git_out(&[
            "diff",
            &format!("{LANE_BASE}..{LANE_TIP}"),
            "--",
            "init/src/loader.rs",
        ]);
        for line in loader_diff.lines() {
            if line.starts_with('+') || line.starts_with('-') {
                if line.starts_with("+++") || line.starts_with("---") {
                    continue;
                }
                let body = &line[1..];
                assert!(
                    body.trim_start().starts_with("//")
                        || body.contains("limit:")
                        || body.contains("base:")
                        || body.trim_start().starts_with('*'),
                    "non-comment loader edit: {line}"
                );
            }
        }
    }

    /// Carrier identity: the committed log's sha256 is
    /// byte-exact the `.cmd.txt`'s recorded `iter1_log_sha256`;
    /// terminal marker is the last line.
    #[test]
    fn carrier_identity_verbatim() {
        let data = std::fs::read(anchor_path(LOG)).expect("carrier log");
        let tmp = std::env::temp_dir().join("w25mad-rev-log.bin");
        std::fs::write(&tmp, &data).expect("tmp write");
        let out = std::process::Command::new("sha256sum")
            .arg(&tmp)
            .output()
            .expect("sha256sum failed");
        let sha = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string();
        assert_eq!(sha, LOG_SHA, "carrier log sha drifted");
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(&format!("iter1_log_sha256={LOG_SHA}")));
        assert!(cmd.contains("marker_misses=0"));
        let text = String::from_utf8_lossy(&data);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 100_330, "carrier log line count");
        assert!(
            lines.last().unwrap().contains("exiting; teardown"),
            "terminal marker missing: {}",
            lines.last().unwrap()
        );
    }

    /// All nineteen mark offsets reproduce at their verbatim
    /// line numbers; every mark is a singleton; the three
    /// `w25rz` hush marks are uncounted; zero `w25mad fail `.
    #[test]
    fn mark_offsets_verbatim() {
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        let want: &[(&str, usize)] = &[
            ("w25mad ini ", 33073),
            ("w25mad map ", 34329),
            ("w25mad fil ", 35582),
            ("w25mad dnt ", 36592),
            ("w25mad rfi ", 37844),
            ("w25mad dn2 ", 38854),
            ("w25mad wil ", 39885),
            ("w25mad rnd ", 40899),
            ("w25mad seq ", 41912),
            ("w25mad nrm ", 42926),
            ("w25mad fre ", 43940),
            ("w25mad shm ", 45704),
            ("w25mad sdn ", 46938),
            ("w25mad eib ", 47885),
            ("w25mad eiu ", 48833),
            ("w25mad enm ", 49781),
            ("w25mad unm ", 50662),
            ("w25mad cnt ", 51808),
            ("w25mad all ", 54847),
        ];
        for (needle, at) in want {
            assert!(
                lines[at - 1].contains(needle),
                "mark {needle} not at line {at}: {}",
                lines[at - 1]
            );
            assert_eq!(count(&text, needle), 1, "mark {needle} not a singleton");
        }
        assert_eq!(count(&text, "guest: w25mad "), 19, "extra w25mad marks");
        assert_eq!(count(&text, "w25mad fail "), 0, "fail mark fired");
        // The three uncounted hush marks, verbatim.
        for (needle, at) in [
            ("w25rz printk-mute", 30306),
            ("w25rz echo-off", 31222),
            ("w25rz mounts=4", 31993),
        ] {
            assert!(lines[at - 1].contains(needle), "hush {needle} drifted");
        }
        // Census + terminal.
        assert!(lines[100321].contains("[vmm_smoke] w25mad done:"));
    }

    /// Every field on every mark decodes to the value the
    /// sidecar quotes -- re-derived from the wire, not trusted.
    #[test]
    fn field_decodes_verbatim() {
        let text = read_anchor(LOG);
        for needle in [
            "w25mad ini pid=1 ppid=0 ok=1",
            "w25mad map ptr=00007f76f6b73000 ok=1",
            "w25mad fil ck=9dd1080e82d90383 ok=1",
            "w25mad dnt rc=0 z=1 ok=1",
            "w25mad rfi ck=b9eb167590f38383 ok=1",
            "w25mad dn2 rc=0 z=1 ok=1",
            "w25mad wil rc=0 pv=1 ok=1",
            "w25mad rnd rc=0 pv=1 ok=1",
            "w25mad seq rc=0 pv=1 ok=1",
            "w25mad nrm rc=0 pv=1 ok=1",
            "w25mad fre rc=0 zp=0 ok=1",
            "w25mad shm fd=3 w=8192 fs=0 ptr=00007f76f6b71000 b=1 ok=1",
            "w25mad sdn rc=0 z=0 mb=1 fb=0 ok=1",
            "w25mad eib rc=-22 ok=1",
            "w25mad eiu rc=-22 ok=1",
            "w25mad enm rc=-12 ok=1",
            "w25mad unm u=2 ok=1",
            "w25mad cnt mv=11 mm=2 um=2 ok=1",
            "w25mad all ini=1 map=1 fil=1 dnt=1 rfi=1 dn2=1 wil=1 \
             rnd=1 seq=1 nrm=1 fre=1 shm=1 sdn=1 eib=1 eiu=1 enm=1 \
             unm=1 ok=1",
            "[vmm_smoke] w25mad done: ini=1 map=1 fil=1 dnt=1 rfi=1 \
             dn2=1 wil=1 rnd=1 seq=1 nrm=1 fre=1 shm=1 sdn=1 eib=1 \
             eiu=1 enm=1 unm=1 cnt=1 all=1 mv=11 mm=2 um=2",
        ] {
            assert!(text.contains(needle), "field decode missing: {needle}");
        }
        // The two FNV-1a checksums re-computed from the
        // documented fill formula b[i] = (u8)(i*0x9e+0x3d) ^
        // salt (fil salt 0x00, rfi salt 0x5a).
        let fnv = |salt: u8| -> u64 {
            let mut h: u64 = 1469598103934665603;
            for i in 0u64..8192 {
                let b = ((i.wrapping_mul(0x9e).wrapping_add(0x3d)) as u8) ^ salt;
                h = (h ^ b as u64).wrapping_mul(1099511628211);
            }
            h
        };
        assert_eq!(format!("{:016x}", fnv(0x00)), "9dd1080e82d90383");
        assert_eq!(format!("{:016x}", fnv(0x5a)), "b9eb167590f38383");
        let init = read_anchor(INIT_C);
        for needle in [
            "1469598103934665603UL",
            "1099511628211UL",
            "i * 0x9e + 0x3d",
        ] {
            assert!(init.contains(needle), "persona fnv machinery: {needle}");
        }
    }

    /// Wire order is the documented stage chain.
    #[test]
    fn wire_order_verbatim() {
        let text = read_anchor(LOG);
        let mut prev = 0usize;
        for needle in [
            "w25mad ini ",
            "w25mad map ",
            "w25mad fil ",
            "w25mad dnt ",
            "w25mad rfi ",
            "w25mad dn2 ",
            "w25mad wil ",
            "w25mad rnd ",
            "w25mad seq ",
            "w25mad nrm ",
            "w25mad fre ",
            "w25mad shm ",
            "w25mad sdn ",
            "w25mad eib ",
            "w25mad eiu ",
            "w25mad enm ",
            "w25mad unm ",
            "w25mad cnt ",
            "w25mad all ",
        ] {
            let at = line_no(&text, needle);
            assert!(at > prev, "wire order broken at {needle} ({at} <= {prev})");
            prev = at;
        }
        // Census done strictly after the guest's all mark and
        // after w25mr's done print in source order.
        let leg = read_anchor(LEG);
        let mr_done = line_no(&leg, "w25mr done: ini=");
        let mad_done = line_no(&leg, "w25mad done: ini=");
        assert!(mad_done > mr_done, "w25mad done not after w25mr done");
    }

    /// Emit-after-check, line by line: every `w25mad <stage>`
    /// emit in the persona is preceded by that stage's verdict
    /// computation; `fail` parks and cannot emit a counted mark.
    #[test]
    fn emit_after_check() {
        let init = read_anchor(INIT_C);
        // fail() emits `w25mad fail ` and parks -- its string
        // never aliases a counted `w25mad <stage> ` prefix.
        assert!(init.contains("veridian-ldd guest: w25mad fail "));
        // Each stage emit appears AFTER its v_* computation in
        // source order.
        let order = [
            ("v_ini", "w25mad ini "),
            ("v_map", "w25mad map "),
            ("v_fil", "w25mad fil "),
            ("v_dnt", "w25mad dnt "),
            ("v_rfi", "w25mad rfi "),
            ("v_dn2", "w25mad dn2 "),
            ("v_wil", "w25mad wil "),
            ("v_rnd", "w25mad rnd "),
            ("v_seq", "w25mad seq "),
            ("v_nrm", "w25mad nrm "),
            ("v_fre", "w25mad fre "),
            ("v_shm", "w25mad shm "),
            ("v_sdn", "w25mad sdn "),
            ("v_eib", "w25mad eib "),
            ("v_eiu", "w25mad eiu "),
            ("v_enm", "w25mad enm "),
            ("v_unm", "w25mad unm "),
        ];
        let mut prev = 0usize;
        for (verdict, emit) in order {
            let v_at = init.find(verdict).unwrap_or(0);
            let e_at = init.find(emit).unwrap_or(0);
            assert!(
                v_at != 0 && e_at > v_at && e_at > prev,
                "emit not after verdict for {emit}"
            );
            prev = e_at;
        }
    }

    /// Census machinery: dec_field, 22 decls, 19 arms x2 sites,
    /// mv/mm/um parses x2, done print after w25mr's.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG);
        assert!(leg.contains("fn w25mad_dec_field("));
        for d in [
            "w25mad_ini",
            "w25mad_map",
            "w25mad_fil",
            "w25mad_dnt",
            "w25mad_rfi",
            "w25mad_dn2",
            "w25mad_wil",
            "w25mad_rnd",
            "w25mad_seq",
            "w25mad_nrm",
            "w25mad_fre",
            "w25mad_shm",
            "w25mad_sdn",
            "w25mad_eib",
            "w25mad_eiu",
            "w25mad_enm",
            "w25mad_unm",
            "w25mad_cnt",
            "w25mad_all",
            "w25mad_mv",
            "w25mad_mm",
            "w25mad_um",
        ] {
            assert!(
                leg.contains(&format!("let mut {d} = 0u64;")),
                "counter decl missing: {d}"
            );
        }
        for st in [
            "ini", "map", "fil", "dnt", "rfi", "dn2", "wil", "rnd", "seq", "nrm", "fre", "shm",
            "sdn", "eib", "eiu", "enm", "unm", "cnt", "all",
        ] {
            let arm = format!("contains(\"w25mad {st} \")");
            assert_eq!(count(&leg, &arm), 2, "arm {st} not at both census sites");
        }
        for f in ["mv=", "mm=", "um="] {
            let dec = format!("w25mad_dec_field(uart.line(");
            let _ = dec;
            assert_eq!(
                count(&leg, &format!("w25mad_dec_field(uart.line(n), \"{f}\")")),
                1,
                "THR-line dec_field {f} missing"
            );
            assert_eq!(
                count(
                    &leg,
                    &format!("w25mad_dec_field(uart.line(uart.pending()), \"{f}\")")
                ),
                1,
                "tail-flush dec_field {f} missing"
            );
        }
        let mr = line_no(&leg, "\"[vmm_smoke] w25mr done:");
        let mad = line_no(&leg, "\"[vmm_smoke] w25mad done:");
        assert!(mad > mr && mad != 0, "done print order");
    }

    /// Persona door ledger: 11 madvise call sites, 2 mmap, 2
    /// munmap -- the cnt mark's mv=11 mm=2 um=2 is real.
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "w25mad_madvise("), 11);
        assert_eq!(count(&init, "w25mad_mmap("), 2);
        assert_eq!(count(&init, "w25mad_munmap("), 2);
        assert_eq!(count(&init, "n_mv++;"), 11);
        assert_eq!(count(&init, "n_mm++;"), 2);
        assert_eq!(count(&init, "n_um++;"), 2);
        // The ledger asserts itself: cnt compares n_* to the
        // printed literals.
        assert!(init.contains("n_mv == 11 && n_mm == 2 &&"));
        assert!(init.contains("n_um == 2"));
    }

    /// uapi constants: the persona's ABI binds the real x86_64
    /// numbers.
    #[test]
    fn uapi_constants_verbatim() {
        let uart = read_anchor(UART_H);
        for needle in [
            "W25MAD_SYS_madvise 28",
            "W25MAD_SYS_fsync   74",
            "W25MAD_MADV_NORMAL     0",
            "W25MAD_MADV_RANDOM     1",
            "W25MAD_MADV_SEQUENTIAL 2",
            "W25MAD_MADV_WILLNEED   3",
            "W25MAD_MADV_DONTNEED   4",
            "W25MAD_MADV_FREE       8",
            "W25MAD_EINVAL 22",
            "W25MAD_ENOMEM 12",
            "W25MAD_UNMAPPED_VA 0x700000000000UL",
            // mmap nr 9 + munmap nr 11 inline in the wrappers.
            "w25mad_sc6(9, addr, len",
            "w25_sc2(11, addr, len)",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
    }

    /// Host-kernel truth probe (recorded evidence): on real
    /// Linux 6.8 the doors behave exactly as the marks claim --
    /// unaligned -> EINVAL, unmapped -> ENOMEM, advice=99 ->
    /// EINVAL, private DONTNEED zeroes, shared DONTNEED keeps
    /// dirty pages.
    #[test]
    fn host_probe_evidence_holds() {
        let probe = read_anchor("kernel/logs/rev-w25-madvise/host-probe.txt");
        for needle in [
            "unaligned(map+1): r=-1 errno=22",
            "unmapped(0x700000000000): r=-1 errno=12",
            "advice=99: r=-1 errno=22",
            "DONTNEED: r=0 errno=0 zeroed=1",
            "shared DONTNEED: r=0 errno=0 dirty_kept=1",
        ] {
            assert!(probe.contains(needle), "probe missing {needle}");
        }
    }

    /// Pack script: git index mode 0755; the verbatim re-run
    /// evidence file reproduces BOTH recorded shas byte-exact.
    #[test]
    fn pack_script_byte_exact() {
        let mode = git_out(&["ls-files", "-s", PACK_SH]);
        assert!(mode.contains("100755"), "pack mode drifted: {mode}");
        let rerun = read_anchor("kernel/logs/rev-w25-madvise/pack-rerun.txt");
        assert!(rerun.contains(RECORDED_INIT_SHA));
        assert!(rerun.contains(RECORDED_CPIO_SHA));
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains(RECORDED_INIT_SHA));
        assert!(sidecar.contains(RECORDED_CPIO_SHA));
    }

    /// stage_span chain: the armed cell + the lane's verbatim
    /// clause (164 PT_LOAD = demand 181, band 3888..4069, limit
    /// 4068 -> 4069, sha 86cafc0b) -- re-derived byte-exact by
    /// rebuild (evidence in stage-span-measure.txt).
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER);
        // heal (integrator): armed literals superseded by the
        // w25-fadvise then w25-fsync-dir union re-aims (4069 ->
        // 4071 -> 4073); the madvise clause (demand 181, UNION_SHA)
        // stays verbatim in-chain.
        for needle in [
            "base: 3840",
            "limit: 4096" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */ /* heal (integrator, radix-12 repartition @b1b2f4102): armed literal superseded 4088 -> 4096 -- band repartitioned 3888..4096 -> 3840..4096 (256 slots); later unions keep limit 4096 and grow only demand/headroom */,
            "164 PT_LOAD pages (137+16+11) = demand 181",
            "band 3888..4071",
            UNION_SHA,
        ] {
            assert!(loader.contains(needle), "loader missing {needle}");
        }
        let measure = read_anchor("kernel/logs/rev-w25-madvise/stage-span-measure.txt");
        assert!(measure.contains(UNION_SHA));
    }

    /// Foreign census state on the run's own wire -- the named
    /// examples honest-zero, w25rtc ambient-nonzero, w25mf
    /// sentinel-nonzero (see F-2 for the sweep's overclaim).
    #[test]
    fn foreign_census_state() {
        let text = read_anchor(LOG);
        for needle in [
            "[vmm_smoke] w25ma done: ini=0 dir=0 fso=0 fsb=0 cfg=0 \
             cre=0 seq=0 fsm=0 mov=0 rw=0 otr=0 cln=0 um2=0 cnt=0 \
             bnd=0 all=0 mounts=0 umounts=0 files=0",
            "[vmm_smoke] w25mr done: ini=0 rsv=0 map=0 fil=0 gip=0 \
             zfi=0 blk=0 enm=0 mov=0 old=0 shr=0 sht=0 dmm=0 \
             dtm=0 eif=0 eib=0 eiu=0 eid=0 eum=0 unm=0 cnt=0 \
             all=0 mr=0 mm=0 um=0 ef=0",
            "[vmm_smoke] w25rtc done: idx=32 ird=0 drd=30 dwr=2 \
             uip=6 bcd=19 sts=5 ram=0",
        ] {
            assert!(text.contains(needle), "foreign census line: {needle}");
        }
        let mf = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25mf done:"))
            .unwrap_or("");
        assert!(mf.contains("18446744073709551615"), "w25mf sentinels");
        assert!(mf.contains("marks=0"));
    }

    /// Lane bookkeeping: TRACK-U row, lib.rs x3 admits,
    /// sidecar, .gitignore negations, ASCII, successor_admits.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-madvise |"));
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w25_madvise\"",
            "\"| w25-madvise |\"",
            "pub mod r_w25_madvise;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-madvise/**/*.log",
            "!kernel/logs/w25-madvise/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            INIT_C,
            UART_H,
            PACK_SH,
            "kernel/tests/r01a-host/src/r_w25_madvise.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        assert!(successor_admits("pub mod r_w25_madvise;"));
        assert!(successor_admits("| w25-madvise |"));
    }

    /// The impl pin file is wired the way the lane claims:
    /// mark needles, census-honest assertions, wire order, and
    /// the stage_span re-aim pin's clause literals.
    #[test]
    fn impl_pin_holds_its_claims() {
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_madvise.rs");
        for needle in [
            "w25mad ini pid=",
            "w25mad dnt rc=",
            "w25mad cnt mv=",
            "w25mad all ini=",
            "w25mad done: ini=",
            "w25mad_madvise(",
            // heal (integrator): impl pin literal re-aimed
            // 4069 -> 4071 -> 4073 alongside the armed cell.
            "limit: 4096" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */ /* heal (integrator, radix-12 repartition @b1b2f4102): armed literal superseded 4088 -> 4096 -- band repartitioned 3888..4096 -> 3840..4096 (256 slots); later unions keep limit 4096 and grow only demand/headroom */,
            "base: 3840",
            "164 PT_LOAD pages (137+16+11) = demand 181",
        ] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
        }
    }

    /// This lane's own surfaces: review doc + rev sidecar +
    /// evidence dir exist; the doc holds the verdict + findings.
    #[test]
    fn review_surfaces_present() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25MAD-REV-1",
            "F-W25MAD-REV-2",
            "F-W25MAD-REV-3",
            "7c14079c5",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(anchor_path(REV_SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-madvise/**/*.log",
            "!kernel/logs/rev-w25-madvise/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        for ev in [
            "evidence-slices.log",
            "source-audit.log",
            "pack-rerun.txt",
            "host-probe.txt",
            "stage-span-measure.txt",
            "sidecar-literals.txt",
            "abi-freeze.txt",
        ] {
            let p = format!("kernel/logs/rev-w25-madvise/{ev}");
            assert!(anchor_path(&p).exists(), "evidence missing {p}");
        }
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane lands) ----

    /// F-W25MAD-REV-1 (nn): the sidecar's eiu gloss names
    /// `madvise(map+0x123, ...)`; the committed persona calls
    /// `w25mad_madvise(map + 1, 8192, ...)`. Both earn -EINVAL
    /// on a real kernel (the door is real; the literal is
    /// fabricated). FIXED state: the sidecar's eiu line names
    /// the committed `map + 1` door and no longer carries the
    /// invented offset.
    #[test]
    fn defect_1_w25mad_rev1_eiu_offset_fabricated() {
        let sidecar = read_anchor(SIDECAR);
        // FIXED: no invented offset, the real one named.
        assert!(
            !sidecar.contains("map+0x123"),
            "F-W25MAD-REV-1 unhealed: map+0x123 gloss present"
        );
        assert!(
            sidecar.contains("map + 1"),
            "F-W25MAD-REV-1 unhealed: map + 1 not named"
        );
        // Ground truth the claim contradicts.
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25mad_madvise(map + 1, 8192"));
        assert!(!init.contains("map + 0x123"));
    }

    /// F-W25MAD-REV-2 (nn): the sidecar's foreign-census sweep
    /// claims "the `[vmm_smoke] w25** done:` lines zeroed" on
    /// this run. `w25rtc` counts device-ambient RTC accesses
    /// (idx=32 drd=30 dwr=2 uip=6 bcd=19 sts=5 -- nonzero) and
    /// `w25mf` prints u64::MAX never-staged sentinels; neither
    /// is disclosed while the named examples w25ma/w25mr ARE
    /// honest zeros (F-W25SR-REV-3 class). FIXED state: the
    /// sweep acknowledges the w25rtc/w25mf exceptions.
    #[test]
    fn defect_2_w25mad_rev2_foreign_sweep_ambient() {
        let sidecar = read_anchor(SIDECAR);
        let at = sidecar.find("w25** done:` lines zeroed").unwrap_or(0);
        let tail = &sidecar[at..sidecar.len().min(at + 2600)];
        // FIXED: the sweep's zero-claim names the ambient
        // exception.
        assert!(
            tail.contains("w25rtc"),
            "F-W25MAD-REV-2 unhealed: w25rtc ambient counters undisclosed"
        );
        assert!(
            tail.contains("w25mf"),
            "F-W25MAD-REV-2 unhealed: w25mf sentinels undisclosed"
        );
    }

    /// F-W25MAD-REV-3 (nn): the `| w25-madvise |` ROWS admit
    /// sits pair-adjacent after `| w25-mremap |`; every other
    /// impl row is at its sorted position (`| w25-madvise |`
    /// sorts before `| w25-memfd-seal |`), and the lane's own
    /// MODS admit `r_w25_madvise` IS sorted -- the admits
    /// disagree (F-W15ED-REV-6 class). FIXED state: the row
    /// occupies its sorted slot.
    #[test]
    fn defect_3_w25mad_rev3_rows_unsorted() {
        let lib = read_anchor(LIB);
        let rows_at = lib.find("\"| w25-madvise |\"").unwrap_or(0);
        let memfd_at = lib.find("\"| w25-memfd-seal |\"").unwrap_or(0);
        let mremap_at = lib.find("\"| w25-mremap |\"").unwrap_or(0);
        assert!(rows_at != 0 && memfd_at != 0 && mremap_at != 0);
        // FIXED: sorted position (before memfd-seal), not
        // pair-adjacent after mremap.
        assert!(
            rows_at < memfd_at,
            "F-W25MAD-REV-3 unhealed: | w25-madvise | not at sorted position"
        );
    }
}
