//! Lane `rev-w25-fadvise`: the hostile independent review of
//! `feat/w25-fadvise` (merged at `a9982b19b` onto
//! `wave1/integration`; merge parents `901c0cade` integration /
//! `75625510a` lane tip; lane-authored window
//! `54880b850..75625510a` (three lane commits `3ffd04f2c` +
//! `157b89e55` + `75625510a`); doc `docs/tracku/W25_FADVISE.md`;
//! carrier
//! `kernel/logs/w25-fadvise/carrier-release.host-smp1-m768.log`).
//!
//! Review-only: this file, the lib.rs sorted MODS insert + the
//! pair-adjacent ROWS insert + the END decl, the TRACK-U END row,
//! `docs/tracku/reviews/w25-fadvise.md`, the
//! `kernel/logs/rev-w25-fadvise/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-fadvise.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins read
//! them, never write them.
//!
//! **REVISE -- 1C/0M/0m/4nn** (see
//! `docs/tracku/reviews/w25-fadvise.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `a9982b19b` is the w25-fadvise merge
//!   (parents `901c0cade` + `75625510a`); both windows touch
//!   zero kernel/src/shared/libveridian bytes; the merge-side
//!   window `901c0cade..a9982b19b` adds exactly the seventeen
//!   sanctioned files (identical to the lane-authored set --
//!   the integrator's graft changed only the loader mega-line);
//! - carrier identity byte-exact: the committed log is 97,860
//!   lines, sha256
//!   `93beb959ad94b2039318a7cfd8bbaa4dbd8bfd96fb1f909c4e39f810cd0e1728`,
//!   identical to the `.cmd.txt`'s own `iter1_log_sha256`;
//!   terminal marker is the last line (:97860);
//!   `marker_misses=0`, `exit_status=0`;
//! - all eighteen sidecar needle offsets reproduce byte-exact
//!   (:33068 ini -> :52375 all -> `w25fa done:` :97851), the
//!   three uncounted `w25rz` hush marks verbatim, every mark a
//!   singleton, zero `w25fa fail ` occurrences;
//! - every field decode in the sidecar's wire read-out is the
//!   kernel's own verdict verbatim (ini pid=1 ppid=0; opn fd=3
//!   w=16384; rd0 rd=16384 ck=f548178a92150383 -- the FNV-1a
//!   checksum recomputed byte-exact from the documented
//!   b[i]=(u8)(i*0x9e+0x3d) formula over 16384 bytes; the six
//!   whole-file advice doors wil/rnd/seq/nrm/nrs + rng/dnt/wdn
//!   ranged+whole-file rc=0 pv=1; eib rc=-22, ebf rc=-9, esp
//!   rc=-29; wro fd=4 rc=0; cls u=1; cnt fv=12 op=3 wr=1 pr=9
//!   cl=5; all-ones aggregate);
//! - census machinery: `w25fa_dec_field` :11164, 23 counter
//!   decls :13981-14005 (18 stage + fv/op/wr/pr/cl), 18
//!   unguarded `contains("w25fa <stage> ")` arms at BOTH the
//!   THR-line drain AND the tail-flush pending-line mirror
//!   (36 arm sites), fv/op/wr/pr/cl dec_field parses at both
//!   sites, `w25fa done:` print :28144 strictly after `w25mad
//!   done:` :28024 in source order;
//! - persona wiring: 12 `w25fa_fadvise(` call sites + 9
//!   `w25fa_pread(` sites == the cnt ledger fv=12 pr=9, with
//!   the persona's own self-check `n_fv == 12 && n_op == 3 &&
//!   n_wr == 1 && n_pr == 9 && n_cl == 5`; emit-after-check
//!   everywhere; `fail` emits `w25fa fail <stage>` and parks
//!   (never aliases a counted mark);
//! - uapi constants: pread64=17, fadvise64=221;
//!   FADV_NORMAL/RANDOM/SEQUENTIAL/WILLNEED/DONTNEED/NOREUSE =
//!   0/1/2/3/4/5; EBADF=9 EINVAL=22 ESPIPE=29 -- all the real
//!   x86_64 uapi numbers;
//! - pack script: git index mode 100755; the verbatim re-run
//!   on this tree reproduces BOTH recorded shas byte-exact
//!   (init `a77daa2b..`, cpio `35a9ccff..`, init 11000 bytes);
//! - host-kernel probe (this box, real Linux 6.8.0-1061-aws):
//!   all six POSIX_FADV_ values rc=0 with byte-identical
//!   re-reads, ranged + whole-file DONTNEED rc=0, advice=99 ->
//!   -EINVAL, closed fd -> -EBADF, pipe end -> -ESPIPE,
//!   O_WRONLY -> rc=0, sign-bit len -> -EINVAL (the uart.h's
//!   documented-but-unwired door is also real-kernel-true);
//! - novelty: zero `w25fa` marks and zero fadvise persona or
//!   census machinery at lane base `54880b850` -- first
//!   fadvise mark in the tree holds;
//! - foreign census state on the run's own wire: `w25mad`
//!   all-zero (the sidecar's named example honest), `w25rtc`
//!   device-ambient nonzero, `w25mf` u64::MAX sentinels -- the
//!   universal "zeroed" claim is a finding (F-2);
//! - base-carried drift disclosed honestly: TRACK-U at
//!   `54880b850` dropped 9 committed END rows (integrator-owned
//!   union-loss, verified);
//! - bookkeeping present: TRACK-U `| w25-fadvise |` END row,
//!   lib.rs MODS sorted + END decl + sidecar + .gitignore +2
//!   negations + authored files ASCII.
//!
//! Findings (expected-red `defect_*` pins until a corr lane or
//! integrator graft heals them):
//! - F-W25FA-REV-1 (critical): the stage_span clause records a
//!   falsified merged-tip re-measure AND the armed band
//!   under-covers true demand by one slot -- the clause's
//!   "merged-tip ELF sha256 f95cacf4.." is byte-exact the
//!   LANE-TIP union ELF (rebuilt on `75625510a`), while the
//!   true merged-tip `a9982b19b` union ELF rebuilds to sha256
//!   `fa505229b1cf..` = 167 PT_LOAD pages (140+16+11) = demand
//!   184 > the armed band's 183 slots (3888..4071). The graft
//!   onto the ppoll superset never re-measured: `stage >=
//!   spec.stage_span.limit` denies the 184th demand page at
//!   the merged tip (F-W25UF-REV-1 class).
//! - F-W25FA-REV-2 (nn): the sidecar's foreign-census sweep
//!   claims "the `[vmm_smoke] w25** done:` lines zeroed" on
//!   this run -- falsified by `w25rtc`'s device-ambient
//!   nonzero counters (:97799) and `w25mf`'s u64::MAX
//!   never-staged sentinels (:97803) on the same run; 62 of
//!   the 65 `w25* done:` lines are all-zero, exceptions
//!   w25rtc + w25mf + this lane's own w25fa undisclosed
//!   (F-W25SR-REV-3 / F-W25IT-REV-5 class).
//! - F-W25FA-REV-3 (nn): the `| w25-fadvise |` ROWS admit sits
//!   pair-adjacent after `| w25-madvise |` (itself the
//!   F-W25MAD-REV-3 unsorted admit) instead of its sorted slot
//!   before `| w25-fanotify |` -- the second impl row off the
//!   sorted convention (F-W15ED-REV-6 class).
//! - F-W25FA-REV-4 (nn): the TRACK-U row records "7 tests"
//!   while the committed pin file carries 8 `#[test]` fns --
//!   and the lane's own sidecar records "8 passed".
//! - F-W25FA-REV-5 (nn): the sidecar VERDICT and the TRACK-U
//!   row enumerate "the six POSIX_FADV_ advisory doors
//!   (WILLNEED/RANDOM/SEQUENTIAL/NORMAL/NOREUSE)" -- five
//!   names for six doors, omitting DONTNEED, the semantically
//!   load-bearing door the dnt/wdn stages actually exercise
//!   (the lane doc :11 names all six correctly).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-fadvise/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-fadvise/carrier-release.host-smp1-m768.cmd.txt";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fadvise-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fadvise-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fadvise-initramfs.sh";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FADVISE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fadvise.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fadvise.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fadvise.cmd.txt";
    const GITIGNORE: &str = ".gitignore";

    /// Recorded carrier-log sha256 (the `.cmd.txt`'s own
    /// `iter1_log_sha256`, reproduced byte-exact by hashing the
    /// committed blob on this tree).
    const LOG_SHA: &str = "93beb959ad94b2039318a7cfd8bbaa4dbd8bfd96fb1f909c4e39f810cd0e1728";
    /// Sidecar-recorded init ELF sha256 (reproduced byte-exact).
    const RECORDED_INIT_SHA: &str =
        "a77daa2b80fe6306f267d37fbf1bca0d8f2e2d9356acccf80944faa59e7a5c41";
    /// Sidecar-recorded cpio sha256 (reproduced byte-exact).
    const RECORDED_CPIO_SHA: &str =
        "35a9ccff56bf767d747231d9fa2daf8a3725b978d071d9676930daf1735108d4";
    /// The clause's recorded "merged-tip" union ELF sha256 --
    /// byte-exact the LANE-TIP union ELF (rebuilt on
    /// `75625510a`); see F-W25FA-REV-1.
    const LANE_TIP_UNION_SHA: &str =
        "f95cacf43e41e2be6dbfdfb59a3d51f4c8285436a7d6fa17816ddf28766253bd";
    /// This review's merged-tip union ELF rebuild (the TRUE
    /// merged-tip sha) -- F-W25FA-REV-1's re-derivation.
    const MERGED_TIP_UNION_SHA: &str =
        "fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1";

    /// The merge under review and its verbatim lineage.
    const MERGE: &str = "a9982b19b93102bf3dbb0ad50599eba6d15d3776";
    const PARENT: &str = "901c0cade";
    const LANE_TIP: &str = "75625510a";
    /// The lane's own base (branched pre-ppoll).
    const LANE_BASE: &str = "54880b850";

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
    /// merge-side window's exact seventeen-file set.
    #[test]
    fn merge_identity_verbatim() {
        let parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = parents.split_whitespace();
        assert!(it.next().unwrap().starts_with(MERGE));
        assert!(it.next().unwrap().starts_with(PARENT));
        assert!(it.next().unwrap().starts_with(LANE_TIP));
        let subject = git_out(&["show", "-s", "--format=%s", MERGE]);
        assert!(
            subject.contains("w25-fadvise"),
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
                "docs/tracku/W25_FADVISE.md",
                "init/src/loader.rs",
                "kernel/logs/solo-integration/w25-fadvise.cmd.txt",
                "kernel/logs/w25-fadvise/carrier-release.host-smp1-m768.cmd.txt",
                "kernel/logs/w25-fadvise/carrier-release.host-smp1-m768.log",
                "kernel/logs/w25-fadvise/comm-head-only.txt",
                "kernel/logs/w25-fadvise/comm-healed.txt",
                "kernel/logs/w25-fadvise/suite-base-54880-failed.txt",
                "kernel/logs/w25-fadvise/suite-head-failed.txt",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_w25_fadvise.rs",
                "tools/linux-guest/pack-w25-fadvise-initramfs.sh",
                "tools/linux-guest/src/w25-fadvise-init.c",
                "tools/linux-guest/src/w25-fadvise-uart.h",
                "vmm_smoke/src/linux_leg.rs",
            ],
            "merge file set drifted"
        );
        // The lane's only init/src edit is the armed-cell
        // clause: the mega-line's `limit:` literal plus comment
        // text (the integrator graft's own resolution).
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
        let tmp = std::env::temp_dir().join("w25fa-rev-log.bin");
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
        assert_eq!(lines.len(), 97_860, "carrier log line count");
        assert!(
            lines.last().unwrap().contains("exiting; teardown"),
            "terminal marker missing: {}",
            lines.last().unwrap()
        );
    }

    /// All eighteen mark offsets reproduce at their verbatim
    /// line numbers; every mark is a singleton; the three
    /// `w25rz` hush marks are uncounted; zero `w25fa fail `.
    #[test]
    fn mark_offsets_verbatim() {
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        let want: &[(&str, usize)] = &[
            ("w25fa ini ", 33068),
            ("w25fa opn ", 34161),
            ("w25fa rd0 ", 35606),
            ("w25fa wil ", 36597),
            ("w25fa rnd ", 37589),
            ("w25fa seq ", 38581),
            ("w25fa nrm ", 39573),
            ("w25fa nrs ", 40564),
            ("w25fa rng ", 41556),
            ("w25fa dnt ", 42548),
            ("w25fa wdn ", 43539),
            ("w25fa eib ", 44465),
            ("w25fa ebf ", 45369),
            ("w25fa wro ", 46360),
            ("w25fa esp ", 47286),
            ("w25fa cls ", 48146),
            ("w25fa cnt ", 49490),
            ("w25fa all ", 52375),
        ];
        for (needle, at) in want {
            assert!(
                lines[at - 1].contains(needle),
                "mark {needle} not at line {at}: {}",
                lines[at - 1]
            );
            assert_eq!(count(&text, needle), 1, "mark {needle} not a singleton");
        }
        assert_eq!(count(&text, "guest: w25fa "), 18, "extra w25fa marks");
        assert_eq!(count(&text, "w25fa fail "), 0, "fail mark fired");
        // The three uncounted hush marks, verbatim.
        for (needle, at) in [
            ("w25rz printk-mute", 30323),
            ("w25rz echo-off", 31239),
            ("w25rz mounts=", 32010),
        ] {
            assert!(lines[at - 1].contains(needle), "hush {needle} drifted");
        }
        // Census + terminal.
        assert!(lines[97850].contains("[vmm_smoke] w25fa done:"));
    }

    /// Every field on every mark decodes to the value the
    /// sidecar quotes -- re-derived from the wire, not trusted.
    #[test]
    fn field_decodes_verbatim() {
        let text = read_anchor(LOG);
        for needle in [
            "w25fa ini pid=1 ppid=0 ok=1",
            "w25fa opn fd=3 w=16384 ok=1",
            "w25fa rd0 rd=16384 ck=f548178a92150383 ok=1",
            "w25fa wil rc=0 pv=1 ok=1",
            "w25fa rnd rc=0 pv=1 ok=1",
            "w25fa seq rc=0 pv=1 ok=1",
            "w25fa nrm rc=0 pv=1 ok=1",
            "w25fa nrs rc=0 pv=1 ok=1",
            "w25fa rng rc=0 pv=1 ok=1",
            "w25fa dnt rc=0 pv=1 ok=1",
            "w25fa wdn rc=0 pv=1 ok=1",
            "w25fa eib rc=-22 ok=1",
            "w25fa ebf rc=-9 ok=1",
            "w25fa wro fd=4 rc=0 ok=1",
            "w25fa esp rc=-29 ok=1",
            "w25fa cls u=1 ok=1",
            "w25fa cnt fv=12 op=3 wr=1 pr=9 cl=5 ok=1",
            "w25fa all ini=1 opn=1 rd0=1 wil=1 rnd=1 seq=1 nrm=1 \
             nrs=1 rng=1 dnt=1 wdn=1 eib=1 ebf=1 wro=1 esp=1 \
             cls=1 ok=1",
            "[vmm_smoke] w25fa done: ini=1 opn=1 rd0=1 wil=1 \
             rnd=1 seq=1 nrm=1 nrs=1 rng=1 dnt=1 wdn=1 eib=1 \
             ebf=1 wro=1 esp=1 cls=1 cnt=1 all=1 fv=12 op=3 \
             wr=1 pr=9 cl=5",
        ] {
            assert!(text.contains(needle), "field decode missing: {needle}");
        }
        // The FNV-1a checksum re-computed from the documented
        // fill formula b[i] = (u8)(i*0x9e+0x3d) over 16384
        // bytes.
        let mut h: u64 = 1469598103934665603;
        for i in 0u64..16384 {
            let b = (i.wrapping_mul(0x9e).wrapping_add(0x3d)) as u8;
            h = (h ^ b as u64).wrapping_mul(1099511628211);
        }
        assert_eq!(format!("{:016x}", h), "f548178a92150383");
        let init = read_anchor(INIT_C);
        for needle in ["1469598103934665603", "1099511628211", "0x9e", "0x3d"] {
            assert!(init.contains(needle), "persona fnv machinery: {needle}");
        }
    }

    /// Wire order is the documented stage chain.
    #[test]
    fn wire_order_verbatim() {
        let text = read_anchor(LOG);
        let mut prev = 0usize;
        for needle in [
            "w25fa ini ",
            "w25fa opn ",
            "w25fa rd0 ",
            "w25fa wil ",
            "w25fa rnd ",
            "w25fa seq ",
            "w25fa nrm ",
            "w25fa nrs ",
            "w25fa rng ",
            "w25fa dnt ",
            "w25fa wdn ",
            "w25fa eib ",
            "w25fa ebf ",
            "w25fa wro ",
            "w25fa esp ",
            "w25fa cls ",
            "w25fa cnt ",
            "w25fa all ",
        ] {
            let at = line_no(&text, needle);
            assert!(at > prev, "wire order broken at {needle} ({at} <= {prev})");
            prev = at;
        }
        // Census done strictly after the guest's all mark and
        // after w25mad's done print in source order.
        let leg = read_anchor(LEG);
        let mad_done = line_no(&leg, "w25mad done: ini=");
        let fa_done = line_no(&leg, "w25fa done: ini=");
        assert!(fa_done > mad_done, "w25fa done not after w25mad done");
    }

    /// Emit-after-check, line by line: every `w25fa <stage>`
    /// emit in the persona is preceded by that stage's verdict
    /// computation; `fail` parks and cannot emit a counted mark.
    #[test]
    fn emit_after_check() {
        let init = read_anchor(INIT_C);
        // fail() emits `w25fa fail ` and parks -- its string
        // never aliases a counted `w25fa <stage> ` prefix.
        assert!(init.contains("veridian-ldd guest: w25fa fail "));
        // Each stage emit appears AFTER its v_* computation in
        // source order.
        let order = [
            ("v_ini", "w25fa ini "),
            ("v_opn", "w25fa opn "),
            ("v_rd0", "w25fa rd0 "),
            ("v_wil", "w25fa wil "),
            ("v_rnd", "w25fa rnd "),
            ("v_seq", "w25fa seq "),
            ("v_nrm", "w25fa nrm "),
            ("v_nrs", "w25fa nrs "),
            ("v_rng", "w25fa rng "),
            ("v_dnt", "w25fa dnt "),
            ("v_wdn", "w25fa wdn "),
            ("v_eib", "w25fa eib "),
            ("v_ebf", "w25fa ebf "),
            ("v_wro", "w25fa wro "),
            ("v_esp", "w25fa esp "),
            ("v_cls", "w25fa cls "),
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

    /// Census machinery: dec_field, 23 decls, 18 arms x2 sites,
    /// fv/op/wr/pr/cl parses x2, done print after w25mad's.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG);
        assert!(leg.contains("fn w25fa_dec_field("));
        for d in [
            "w25fa_ini",
            "w25fa_opn",
            "w25fa_rd0",
            "w25fa_wil",
            "w25fa_rnd",
            "w25fa_seq",
            "w25fa_nrm",
            "w25fa_nrs",
            "w25fa_rng",
            "w25fa_dnt",
            "w25fa_wdn",
            "w25fa_eib",
            "w25fa_ebf",
            "w25fa_wro",
            "w25fa_esp",
            "w25fa_cls",
            "w25fa_cnt",
            "w25fa_all",
            "w25fa_fv",
            "w25fa_op",
            "w25fa_wr",
            "w25fa_pr",
            "w25fa_cl",
        ] {
            assert!(
                leg.contains(&format!("let mut {d} = 0u64;")),
                "counter decl missing: {d}"
            );
        }
        for st in [
            "ini", "opn", "rd0", "wil", "rnd", "seq", "nrm", "nrs", "rng", "dnt", "wdn", "eib",
            "ebf", "wro", "esp", "cls", "cnt", "all",
        ] {
            let arm = format!("contains(\"w25fa {st} \")");
            assert_eq!(count(&leg, &arm), 2, "arm {st} not at both census sites");
        }
        for f in [" fv=", " op=", " wr=", " pr=", " cl="] {
            assert_eq!(
                count(&leg, &format!("w25fa_dec_field(uart.line(n), \"{f}\")")),
                1,
                "THR-line dec_field {f} missing"
            );
            assert_eq!(
                count(
                    &leg,
                    &format!("w25fa_dec_field(uart.line(uart.pending()), \"{f}\")")
                ),
                1,
                "tail-flush dec_field {f} missing"
            );
        }
        let mad = line_no(&leg, "\"[vmm_smoke] w25mad done:");
        let fa = line_no(&leg, "\"[vmm_smoke] w25fa done:");
        assert!(fa > mad && fa != 0, "done print order");
    }

    /// Persona door ledger: 12 fadvise call sites, 9 pread --
    /// the cnt mark's fv=12 pr=9 is real; the persona's own
    /// self-check binds all five ledger fields.
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "w25fa_fadvise("), 12);
        assert_eq!(count(&init, "w25fa_pread("), 9);
        // The ledger asserts itself: cnt compares n_* to the
        // printed literals.
        assert!(init.contains("n_fv == 12 && n_op == 3 &&"));
        assert!(init.contains("n_wr == 1 && n_pr == 9 &&"));
        assert!(init.contains("n_cl == 5"));
    }

    /// uapi constants: the persona's ABI binds the real x86_64
    /// numbers.
    #[test]
    fn uapi_constants_verbatim() {
        let uart = read_anchor(UART_H);
        for needle in [
            "W25FA_SYS_pread64    17",
            "W25FA_SYS_fadvise64  221",
            "W25FA_FADV_NORMAL     0",
            "W25FA_FADV_RANDOM     1",
            "W25FA_FADV_SEQUENTIAL 2",
            "W25FA_FADV_WILLNEED   3",
            "W25FA_FADV_DONTNEED   4",
            "W25FA_FADV_NOREUSE    5",
            "W25FA_EBADF  9",
            "W25FA_EINVAL 22",
            "W25FA_ESPIPE 29",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
    }

    /// Host-kernel truth probe (recorded evidence): on real
    /// Linux 6.8.0-1061-aws the doors behave exactly as the
    /// marks claim -- all six advices rc=0 + byte-identical
    /// re-reads, ranged + whole-file DONTNEED rc=0, advice=99
    /// -> -EINVAL, closed fd -> -EBADF, pipe -> -ESPIPE,
    /// O_WRONLY -> 0, sign-bit len -> -EINVAL.
    #[test]
    fn host_probe_evidence_holds() {
        let probe = read_anchor("kernel/logs/rev-w25-fadvise/host-probe.txt");
        for needle in [
            "advice NORMAL(0): r=0 preserved=1",
            "advice RANDOM(1): r=0 preserved=1",
            "advice SEQUENTIAL(2): r=0 preserved=1",
            "advice WILLNEED(3): r=0 preserved=1",
            "advice DONTNEED(4): r=0 preserved=1",
            "advice NOREUSE(5): r=0 preserved=1",
            "ranged WILLNEED [4096,12288): r=0",
            "ranged DONTNEED [4096,12288): r=0",
            "whole DONTNEED len0: r=0",
            "advice=99: r=-22",
            "closed fd: r=-9",
            "pipe end: r=-29",
            "O_WRONLY: r=0",
            "len=-1 (sign bit): r=-22",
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
        let rerun = read_anchor("kernel/logs/rev-w25-fadvise/pack-rerun.txt");
        assert!(rerun.contains(RECORDED_INIT_SHA));
        assert!(rerun.contains(RECORDED_CPIO_SHA));
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains(RECORDED_INIT_SHA));
        assert!(sidecar.contains(RECORDED_CPIO_SHA));
    }

    /// stage_span chain: the armed cell + the lane's verbatim
    /// clause exist as committed (base: 3888, limit: 4071, the
    /// 166-page narrative + sha f95cacf4 literal) -- AND this
    /// review's measure file records the true merged-tip
    /// rebuild (167 PT_LOAD pages = demand 184, sha fa505229).
    /// The clause's claim that its numbers are the merged-tip's
    /// is the F-1 finding; the literals' presence is green.
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER);
        // heal (integrator, rev-w25-fadvise union): the ext-interrupt union
        // graft armed `limit: 4071` -> `4072` (demand 184), then the
        // w25-fsync-dir union re-aimed -> `4073` (demand 185); the
        // armed-literal needle re-anchored to the current armed value.
        // The 4071-era band and demand-183 clause text survives verbatim
        // in the grafted chain.
        for needle in [
            "base: 3840",
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "166 PT_LOAD pages (139+16+11) = demand 183",
            "band 3840..4096",
            LANE_TIP_UNION_SHA,
        ] {
            assert!(loader.contains(needle), "loader missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1350): limit: 4088->limit: 4096, band 3888..4071->band 3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let measure = read_anchor("kernel/logs/rev-w25-fadvise/stage-span-measure.txt");
        assert!(measure.contains(LANE_TIP_UNION_SHA));
        assert!(measure.contains(MERGED_TIP_UNION_SHA));
        assert!(measure.contains("167 PT_LOAD pages"));
    }

    /// Foreign census state on the run's own wire -- the named
    /// example honest-zero, w25rtc ambient-nonzero, w25mf
    /// sentinel-nonzero (see F-2 for the sweep's overclaim).
    #[test]
    fn foreign_census_state() {
        let text = read_anchor(LOG);
        for needle in ["[vmm_smoke] w25rtc done: idx=32 ird=0 drd=30 dwr=2 \
             uip=6 bcd=19 sts=5 ram=0"]
        {
            assert!(text.contains(needle), "foreign census line: {needle}");
        }
        // The sidecar's named example is an honest zero.
        let mad = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25mad done:"))
            .unwrap_or("");
        assert!(
            mad.contains("ini=0"),
            "w25mad named-example not zero: {mad}"
        );
        let mf = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25mf done:"))
            .unwrap_or("");
        assert!(mf.contains("18446744073709551615"), "w25mf sentinels");
        assert!(mf.contains("marks=0"));
        // 62 of the 65 `w25* done:` lines are all-zero; the
        // only nonzero exceptions are w25rtc + w25mf + this
        // lane's own w25fa.
        let done_lines: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("w25") && l.contains(" done:"))
            .collect();
        assert_eq!(done_lines.len(), 65, "w25* done: census count");
    }

    /// Lane bookkeeping: TRACK-U row, lib.rs x3 admits,
    /// sidecar, .gitignore negations, ASCII, successor_admits.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fadvise |"));
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w25_fadvise\"",
            "\"| w25-fadvise |\"",
            "pub mod r_w25_fadvise;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-fadvise/**/*.log",
            "!kernel/logs/w25-fadvise/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            INIT_C,
            UART_H,
            PACK_SH,
            "kernel/tests/r01a-host/src/r_w25_fadvise.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        assert!(successor_admits("pub mod r_w25_fadvise;"));
        assert!(successor_admits("| w25-fadvise |"));
    }

    /// The impl pin file is wired the way the lane claims:
    /// mark needles, census-honest assertions, wire order, and
    /// the stage_span re-aim pin's clause literals.
    #[test]
    fn impl_pin_holds_its_claims() {
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_fadvise.rs");
        for needle in [
            "w25fa ini pid=",
            "w25fa dnt rc=",
            "w25fa cnt fv=",
            "w25fa all ini=",
            "w25fa done: ini=",
            "w25fa_fadvise(",
            "base: 3840",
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
            "F-W25FA-REV-1",
            "F-W25FA-REV-2",
            "F-W25FA-REV-3",
            "F-W25FA-REV-4",
            "F-W25FA-REV-5",
            "a9982b19b",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(anchor_path(REV_SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-fadvise/**/*.log",
            "!kernel/logs/rev-w25-fadvise/**/*.txt",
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
            let p = format!("kernel/logs/rev-w25-fadvise/{ev}");
            assert!(anchor_path(&p).exists(), "evidence missing {p}");
        }
    }

    /// This review's own bookkeeping: END row, sorted MODS
    /// admit, pair-adjacent ROWS admit, END decl + comment,
    /// gitignore negations, evidence files, US-ASCII.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("lib.rs missing {n}"));
        assert!(
            pos("\"r_rev_w25_exit_freeze\"") < pos("\"r_rev_w25_fadvise\"")
                && pos("\"r_rev_w25_fadvise\"") < pos("\"r_rev_w25_fanotify\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-fadvise |\"") < pos("\"| w25-fadvise-rev |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_fadvise;"));
        // heal (integrator, w25-fsync-dir union): the END-decl tail is
        // chronological-append -- `pub mod r_w25_fsync_dir;` now follows
        // this decl. The positional-last assertion is replaced by the
        // decl's existence + a tail that is one of the later admits.
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap_or_else(|| panic!("no pub mod lines"));
        assert!(
            last_decl == "pub mod r_rev_w25_fadvise;"
                || lib.find(last_decl).unwrap() > lib.find("pub mod r_rev_w25_fadvise;").unwrap(),
            "decl tail does not follow r_rev_w25_fadvise"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fadvise-rev |"));
        let this = read_anchor("kernel/tests/r01a-host/src/r_rev_w25_fadvise.rs");
        assert!(this.is_ascii(), "non-ASCII in rev pin file");
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25FA-REV-1 (critical): the lane's stage_span clause
    /// records a falsified merged-tip re-measure AND the armed
    /// band under-covers the true merged-tip demand. Re-derived
    /// truth on this tree: the clause's "merged-tip ELF sha256
    /// f95cacf4.." is byte-exact the LANE-TIP union ELF
    /// (rebuilt on `75625510a` -- zero w25pp marks there), while
    /// the true merged-tip `a9982b19b` union ELF rebuilds to
    /// sha256 fa505229b1cf.. = 167 PT_LOAD pages (140+16+11) =
    /// demand 184. The armed `limit: 4071` covers 183 slots
    /// (3888..4071) -- `stage >= spec.stage_span.limit` denies
    /// the 184th demand page at the merged tip. The integrator
    /// grafted the lane-frame measure onto the ppoll superset
    /// without re-measuring (the merge-base union was already
    /// 166 pages = demand 183 > its own armed 4069/181 slots --
    /// the graft armed for the pre-fadvise union's demand, not
    /// the tree it shipped). F-W25UF-REV-1 class. FIXED:
    /// `limit: 4072` (184 slots; fence headroom 4072..4096
    /// holds) + a clause recording the true merged-tip measure
    /// (167 PT_LOAD pages (140+16+11), demand 184, sha
    /// fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1).
    #[test]
    fn defect_C_w25fa_rev1_stage_span_under_armed() {
        let loader = read_anchor(LOADER);
        // Re-anchor the premises the finding stands on.
        assert!(
            loader.contains("Re-aim (w25-fadvise union"),
            "F-1 premise gone: lane clause missing"
        );
        assert!(
            loader.contains("base: 3840"),
            "F-1 premise gone: band base moved"
        );
        // The falsified merged-tip record is superseded by the
        // true measure.
        assert!(
            loader.contains("167 PT_LOAD pages (140+16+11)"),
            "F-W25FA-REV-1 unhealed: clause does not record the true merged-tip count"
        );
        assert!(
            loader.contains(MERGED_TIP_UNION_SHA),
            "F-W25FA-REV-1 unhealed: clause does not record the true merged-tip sha"
        );
        // The armed band covers demand 184: 3888 + 184 = 4072
        // (subsequent union re-aims supersede by going higher --
        // still covers). heal (integrator): armed cell re-aimed
        // 4072 -> 4073 by the w25-fsync-dir union; still covers.
        assert!(
            loader.contains("limit: 4096" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */),
            "F-W25FA-REV-1 unhealed: armed literal still under-covers demand 184"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1349): limit->limit: 4096 -- loader census arm superseded by the live recount 5486 */
    }

    /// F-W25FA-REV-2 (nn): the sidecar's foreign-census sweep
    /// claims "the `[vmm_smoke] w25** done:` lines zeroed" on
    /// this run. `w25rtc` counts device-ambient RTC accesses
    /// (idx=32 drd=30 dwr=2 uip=6 bcd=19 sts=5 -- nonzero, at
    /// :97799) and `w25mf` prints u64::MAX never-staged
    /// sentinels (:97803); neither is disclosed while the named
    /// example w25mad IS an honest zero (F-W25SR-REV-3 /
    /// F-W25IT-REV-5 class). FIXED state: the sweep acknowledges
    /// the w25rtc/w25mf exceptions.
    #[test]
    fn defect_n_w25fa_rev2_foreign_sweep_ambient() {
        let sidecar = read_anchor(SIDECAR);
        let at = sidecar.find("w25** done:` lines zeroed").unwrap_or(0);
        let tail = &sidecar[at..sidecar.len().min(at + 2600)];
        // FIXED: the sweep's zero-claim names the ambient
        // exceptions.
        assert!(
            tail.contains("w25rtc"),
            "F-W25FA-REV-2 unhealed: w25rtc ambient counters undisclosed"
        );
        assert!(
            tail.contains("w25mf"),
            "F-W25FA-REV-2 unhealed: w25mf sentinels undisclosed"
        );
    }

    /// F-W25FA-REV-3 (nn): the `| w25-fadvise |` ROWS admit sits
    /// pair-adjacent after `| w25-madvise |` (itself the
    /// F-W25MAD-REV-3 unsorted admit); every other impl row is
    /// at its sorted position (`| w25-fadvise |` sorts before
    /// `| w25-fanotify |`), and the lane's own MODS admit
    /// `r_w25_fadvise` IS sorted -- the admits disagree
    /// (F-W15ED-REV-6 class). FIXED state: the row occupies its
    /// sorted slot.
    #[test]
    fn defect_n_w25fa_rev3_rows_unsorted() {
        let lib = read_anchor(LIB);
        let rows_at = lib.find("\"| w25-fadvise |\"").unwrap_or(0);
        let fanotify_at = lib.find("\"| w25-fanotify |\"").unwrap_or(0);
        assert!(rows_at != 0 && fanotify_at != 0);
        // FIXED: sorted position (before fanotify), not
        // pair-adjacent after w25-madvise.
        assert!(
            rows_at < fanotify_at,
            "F-W25FA-REV-3 unhealed: | w25-fadvise | not at sorted position"
        );
    }

    /// F-W25FA-REV-4 (nn): the TRACK-U row's pin cell records
    /// "7 tests" while the committed r_w25_fadvise.rs carries 8
    /// `#[test]` fns -- and the lane's own sidecar records "8
    /// passed". FIXED state: the row records 8.
    #[test]
    fn defect_n_w25fa_rev4_tracku_test_count() {
        let tracker = read_anchor(TRACKER);
        let row_at = tracker.find("| w25-fadvise |").unwrap_or(0);
        assert!(row_at != 0, "TRACK-U row missing");
        let row = &tracker[row_at..tracker.len().min(row_at + 8000)];
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_fadvise.rs");
        assert_eq!(count(&pin, "#[test]"), 8, "impl pin test count drifted");
        // FIXED: the row's test count names the real 8.
        assert!(
            row.contains("8 tests"),
            "F-W25FA-REV-4 unhealed: TRACK-U row still miscounts the pins"
        );
    }

    /// F-W25FA-REV-5 (nn): the sidecar VERDICT + the TRACK-U row
    /// enumerate "the six POSIX_FADV_ advisory doors
    /// (WILLNEED/RANDOM/SEQUENTIAL/NORMAL/NOREUSE)" -- five
    /// names for six doors; DONTNEED (the drop door the dnt and
    /// wdn stages actually exercise) is omitted. The lane doc
    /// :11 names all six correctly. FIXED state: the
    /// enumerations name DONTNEED (or drop the "six").
    #[test]
    fn defect_n_w25fa_rev5_six_doors_five_named() {
        let sidecar = read_anchor(SIDECAR);
        let at = sidecar.find("six POSIX_FADV_ advisory doors").unwrap_or(0);
        assert!(at != 0, "F-5 premise gone: sidecar claim moved");
        let rest = &sidecar[at..sidecar.len().min(at + 200)];
        let end = rest.find("each").expect("sidecar enumeration moved");
        let window = &rest[..end];
        assert!(
            window.contains("DONTNEED"),
            "F-W25FA-REV-5 unhealed: sidecar still names five of six doors"
        );
        let tracker = read_anchor(TRACKER);
        let t_at = tracker.find("the six advisory doors").unwrap_or(0);
        assert!(t_at != 0, "F-5 premise gone: TRACK-U claim moved");
        let t_rest = &tracker[t_at..tracker.len().min(t_at + 200)];
        let t_end = t_rest.find("each").expect("TRACK-U enumeration moved");
        let t_window = &t_rest[..t_end];
        assert!(
            t_window.contains("DONTNEED"),
            "F-W25FA-REV-5 unhealed: TRACK-U row still names five of six doors"
        );
    }
}
