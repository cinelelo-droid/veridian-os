//! Lane `rev-w25-futex`: the hostile independent review of
//! `feat/w25-futex` (merged at `a404731f9` onto
//! `wave1/integration`; merge parents `6aa9cb563` integration /
//! `df6e20640` lane tip; lane-authored window
//! `578590baf..df6e20640`; doc `docs/tracku/W25_FUTEX.md`;
//! carrier
//! `kernel/logs/w25-futex/carrier-release.host-smp1-m768.log`).
//! Review tree: healed tip `64700c0dc` (the integrator's own
//! post-merge heal -- armed-literal re-anchored 4074 -> 4075,
//! ppoll dup clause dropped, itimer clause annotated; no lane
//! claim under review is touched by it).
//!
//! Review-only: this file, the lib.rs sorted MODS insert + the
//! pair-adjacent ROWS insert + the END decl, the TRACK-U END
//! row, `docs/tracku/reviews/w25-futex.md`, the
//! `kernel/logs/rev-w25-futex/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-futex.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins read
//! them, never write them.
//!
//! **REVISE -- 0C/0M/0m/1nn** (see
//! `docs/tracku/reviews/w25-futex.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `a404731f9` is the w25-futex merge
//!   (parents `6aa9cb563` + `df6e20640`); both windows touch
//!   zero kernel/src/shared/libveridian bytes; the merge-side
//!   window `6aa9cb563..a404731f9` adds exactly the seventeen
//!   sanctioned files (identical to the lane-authored set --
//!   the integrator's graft touched only the loader
//!   mega-line + TRACK-U + lib.rs);
//! - carrier identity byte-exact: the committed log is 95,909
//!   lines, sha256
//!   `ee36061c7a0166dc3705d53add20052e8b3804244f0cadea42325e16a73ca609`,
//!   identical to the `.cmd.txt`'s own `iter1_log_sha256`;
//!   terminal marker is the last line (:95909);
//!   `marker_misses=0`, `exit_status=0`; zero panic/BUG/Oops;
//! - all seventeen sidecar needle offsets reproduce byte-exact
//!   (:33081 ini -> :50698 all -> `w25fu done:` :95901 ->
//!   teardown :95909), the four uncounted `w25fw` hush marks
//!   verbatim (:30336/:31252/:32006/:43361), every mark a
//!   singleton, zero `w25fu fail ` occurrences;
//! - every field decode verbatim (ini pid=1 ppid=0; ega
//!   rc=-11; ewk rc=0; tmo rc=-110 ms=50; map stk nonzero;
//!   crt tid=375 ptid=375; wak/prv waits=1 woke=1 val=1
//!   wkr=1; ext waits=1 woke=1 ctid=0 kid=375; zro rc=0; unm
//!   rc=0; cnt w=5 e=1 t=1 z=2 k=5 n=2 pw=1 thr=1; all ones);
//! - census machinery: `w25fu_dec_field` :11248, 21 counter
//!   decls :14177.. (13 stage + 8 ledger), 13 unguarded
//!   `contains("w25fu <stage> ")` arms at BOTH sites (26 arm
//!   sites), 8 dec_field ledger parses x2, `w25fu done:`
//!   :28864 strictly after `w25fs done:` :28803, zero w25fw
//!   arms;
//! - emit-after-check everywhere in the persona (every mark
//!   flushes after its own ok_* verdict; the three abort sites
//!   map/crt/unm emit the ok=0 mark THEN `w25fu <stage> fail`
//!   + park -- see F-1 for the prose defect);
//! - persona ledger: 15 `w25fu_futex(` + 1 `w25_clone(` sites;
//!   the self-check `w25fu_w == 5 && ... && w25fu_thr == 1`
//!   reproduces the wire fields exactly;
//! - uapi constants all real x86_64 (futex=202 clone=56
//!   gettid=186 mmap=9 munmap=11 clock_gettime=228; FUTEX
//!   op/PRIVATE words; the NPTL clone flag set minus SETTLS;
//!   CLOCK_MONOTONIC=1; EAGAIN=11 ETIMEDOUT=110);
//! - pack script mode 100755, re-run byte-exact (init
//!   `2590e28c..` + cpio `8e07e6f0..`);
//! - host probe on this box (6.8.0-1061-aws, sudo unshare):
//!   the full taxonomy PASS -- -EAGAIN, empty-wake 0,
//!   -ETIMEDOUT ~50ms, parked-parent F_WAKE hit at the
//!   kernel's own wkr=1, the _PRIVATE pair at wkr=1, the
//!   CAS-published ctid join resumed by the exit clear+wake;
//! - stage_span: armed `base: 3840` / `limit: 4075` covers
//!   the true merged-tip demand 187 exactly; the recorded
//!   sha `dc2b8661..` reproduces byte-exact at BOTH the lane
//!   tip and the merged tip (identical inputs), and the
//!   "first LOAD 142 -> 143" antecedent is TRUE -- lane base
//!   `578590baf` rebuilds to `dc9e2373..` = 142 pages;
//! - novelty: zero `w25fu` anywhere at merge P1 `6aa9cb563`;
//!   futex rode only as persona-internal machinery
//!   (w25-pthread ctid join, w25-pt-uart mutex doors,
//!   w25-process-lifecycle gates, the W25UF_FUTEX_WAIT
//!   needle) -- never the measured object;
//! - foreign census state honest: w25fs all-zero :95900,
//!   w25rtc ambient :95845, w25mf u64::MAX sentinels :95849,
//!   w22 sectors :95813, w14 blk cfg :95815, w24 m fed :4497;
//! - suite records recompute (873/904/31/0; head-only
//!   taxonomy 20+10+1; zero r_w25_futex reds committed);
//! - bookkeeping present: TRACK-U `| w25-futex |` END row,
//!   lib.rs sorted MODS + pair-adjacent ROWS + END decl,
//!   sidecar, .gitignore +2 negations, authored files ASCII,
//!   impl pin 8 tests.
//!
//! Findings (expected-red `defect_*` pin until a corr lane or
//! integrator graft heals it):
//! - F-W25FU-REV-1 (nn): the lane doc's and sidecar's
//!   failure-path prose misdescribe the persona's own emit
//!   discipline -- "the stage mark is skipped" / the fail
//!   line "IS the stage's terminal line". Falsified: every
//!   stage mark flushes with ok=0 BEFORE any fail line; only
//!   map/crt/unm carry an abort at all (the other ten stages
//!   continue past a failed check); and under the deliberate
//!   `contains("w25fu <stage> ")` alias an aborted stage
//!   counts TWICE (ok=0 mark + fail line), so the "each
//!   stage exactly once" singleton rationale both surfaces
//!   rest on holds only because the run went green.
//!   Prose-only defect; the recorded wire is untouched.
//!   FIXED: the surfaces describe mark-then-fail + the
//!   three-stage abort scope + the fail-path double count.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-futex/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-futex/carrier-release.host-smp1-m768.cmd.txt";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-futex-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-futex-uart.h";
    const PT_UART_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const PROC_UART_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-futex-initramfs.sh";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FUTEX.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-futex.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-futex.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-futex.cmd.txt";
    const GITIGNORE: &str = ".gitignore";

    /// Recorded carrier-log sha256 (the `.cmd.txt`'s own
    /// `iter1_log_sha256`, reproduced byte-exact by hashing the
    /// committed blob on this tree).
    const LOG_SHA: &str = "ee36061c7a0166dc3705d53add20052e8b3804244f0cadea42325e16a73ca609";
    /// Sidecar-recorded init ELF sha256 (reproduced byte-exact).
    const RECORDED_INIT_SHA: &str =
        "2590e28c2d4030acae935ef68782c4b46ded00ea0def5294a34da5c8b1ffbf71";
    /// Sidecar-recorded cpio sha256 (reproduced byte-exact).
    const RECORDED_CPIO_SHA: &str =
        "8e07e6f0ad4b820cab0fc76c93abea88c37eb1c5335341dcfc93a4c2de2f1703";
    /// The union ELF sha256 recorded in the grafted clause --
    /// identical at lane tip `df6e20640` and merged tip
    /// `a404731f9` (byte-exact rebuilds on both; the graft
    /// touched no ELF input).
    const LANE_TIP_UNION_SHA: &str =
        "dc2b866164cee7f2b649fe0f36a2492f3b18e9d706a3e15fcaaf0fa6822a1b5d";
    const MERGED_TIP_UNION_SHA: &str = LANE_TIP_UNION_SHA;
    /// The union ELF at the lane's own base `578590baf` (the
    /// corr-w25-fadvise union tip the grafted clause unioned
    /// upon): first LOAD 142 pages -- the TRUE antecedent, and
    /// the lane recorded it honestly this time.
    const BASE_UNION_SHA: &str = "dc9e237395dbca68ca5d79042e9e876fcebf79475336bd527b9979f53db035f6";

    /// The merge under review and its verbatim lineage.
    const MERGE: &str = "a404731f9";
    const PARENT: &str = "6aa9cb563";
    const LANE_TIP: &str = "df6e20640";
    /// The lane's own base (the corr-w25-fadvise union tip).
    const LANE_BASE: &str = "578590baf";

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
            subject.contains("w25-futex"),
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
                "docs/tracku/W25_FUTEX.md",
                "init/src/loader.rs",
                "kernel/logs/solo-integration/w25-futex.cmd.txt",
                "kernel/logs/w25-futex/carrier-release.host-smp1-m768.cmd.txt",
                "kernel/logs/w25-futex/carrier-release.host-smp1-m768.log",
                "kernel/logs/w25-futex/comm-head-only.txt",
                "kernel/logs/w25-futex/comm-healed.txt",
                "kernel/logs/w25-futex/suite-base-57859-failed.txt",
                "kernel/logs/w25-futex/suite-head-failed.txt",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_w25_futex.rs",
                "tools/linux-guest/pack-w25-futex-initramfs.sh",
                "tools/linux-guest/src/w25-futex-init.c",
                "tools/linux-guest/src/w25-futex-uart.h",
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
        let tmp = std::env::temp_dir().join("w25fu-rev-log.bin");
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
        assert_eq!(lines.len(), 95_909, "carrier log line count");
        assert!(
            lines.last().unwrap().contains("exiting; teardown"),
            "terminal marker missing: {}",
            lines.last().unwrap()
        );
    }

    /// All thirteen mark offsets reproduce at their verbatim
    /// line numbers; every mark is a singleton; the four
    /// `w25fw` hush marks are uncounted; zero `w25fu fail `.
    #[test]
    fn mark_offsets_verbatim() {
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        let want: &[(&str, usize)] = &[
            ("w25fu ini ", 33081),
            ("w25fu ega ", 34007),
            ("w25fu ewk ", 34888),
            ("w25fu tmo ", 36300),
            ("w25fu map ", 37534),
            ("w25fu crt ", 38691),
            ("w25fu wak ", 40167),
            ("w25fu prv ", 41643),
            ("w25fu ext ", 45036),
            ("w25fu zro ", 45918),
            ("w25fu unm ", 46800),
            ("w25fu cnt ", 48342),
            ("w25fu all ", 50698),
        ];
        for (needle, at) in want {
            assert!(
                lines[at - 1].contains(needle),
                "mark {needle} not at line {at}: {}",
                lines[at - 1]
            );
            assert_eq!(count(&text, needle), 1, "mark {needle} not a singleton");
        }
        assert_eq!(count(&text, "guest: w25fu "), 13, "extra w25fu marks");
        assert_eq!(count(&text, "w25fu fail"), 0, "fail mark fired");
        // The four uncounted hush marks, verbatim.
        for (needle, at) in [
            ("w25fw printk-mute", 30336),
            ("w25fw echo-off", 31252),
            ("w25fw mounts=", 32023),
            ("w25fw dbg kid=", 43361),
        ] {
            assert!(lines[at - 1].contains(needle), "hush {needle} drifted");
        }
        // Census + terminal.
        assert!(lines[95900].contains("[vmm_smoke] w25fu done:"));
        assert!(lines[95908].contains("exiting; teardown"));
    }

    /// Every field on every mark decodes to the value the
    /// sidecar quotes -- re-derived from the wire, not trusted.
    #[test]
    fn field_decodes_verbatim() {
        let text = read_anchor(LOG);
        for needle in [
            "w25fu ini pid=1 ppid=0 ok=1",
            "w25fu ega rc=-11 ok=1",
            "w25fu ewk rc=0 ok=1",
            "w25fu tmo rc=-110 ms=50 ok=1",
            "w25fu map stk=00007f383f85d000 ok=1",
            "w25fu crt tid=375 ptid=375 ok=1",
            "w25fu wak waits=1 woke=1 val=1 wkr=1 ok=1",
            "w25fu prv waits=1 woke=1 val=1 wkr=1 ok=1",
            "w25fu ext waits=1 woke=1 ctid=0 kid=375 ok=1",
            "w25fu zro rc=0 ok=1",
            "w25fu unm rc=0 ok=1",
            "w25fu cnt w=5 e=1 t=1 z=2 k=5 n=2 pw=1 thr=1 ok=1",
            "w25fu all ini=1 ega=1 ewk=1 tmo=1 map=1 crt=1 wak=1 \
             prv=1 ext=1 zro=1 unm=1 cnt=1 ok=1",
            "[vmm_smoke] w25fu done: ini=1 ega=1 ewk=1 tmo=1 \
             map=1 crt=1 wak=1 prv=1 ext=1 zro=1 unm=1 cnt=1 \
             all=1 w=5 e=1 t=1 z=2 k=5 n=2 pw=1 thr=1",
            // The dbg hush mark's own cross-checks: kid=375 ==
            // crt's tid, ctid=375 the published slot.
            "w25fw dbg kid=375 arm=1 arm2=1 ca=1 cb=1 ctid=375 w=4 k=3",
        ] {
            assert!(text.contains(needle), "field decode missing: {needle}");
        }
    }

    /// Wire order is the documented stage chain.
    #[test]
    fn wire_order_verbatim() {
        let text = read_anchor(LOG);
        let mut prev = 0usize;
        for needle in [
            "w25fu ini ",
            "w25fu ega ",
            "w25fu ewk ",
            "w25fu tmo ",
            "w25fu map ",
            "w25fu crt ",
            "w25fu wak ",
            "w25fu prv ",
            "w25fu ext ",
            "w25fu zro ",
            "w25fu unm ",
            "w25fu cnt ",
            "w25fu all ",
        ] {
            let at = line_no(&text, needle);
            assert!(at > prev, "wire order broken at {needle} ({at} <= {prev})");
            prev = at;
        }
        // Census done strictly after the guest's all mark and
        // after w25fs's done print in source order.
        let leg = read_anchor(LEG);
        let fs_done = line_no(&leg, "w25fs done: ini=");
        let fu_done = line_no(&leg, "w25fu done: ini=");
        assert!(fu_done > fs_done, "w25fu done not after w25fs done");
        let all_at = line_no(&text, "w25fu all ");
        let done_at = line_no(&text, "w25fu done:");
        assert!(done_at > all_at, "census precedes the all mark");
    }

    /// Emit-after-check, line by line: every `w25fu <stage>`
    /// emit in the persona is preceded by that stage's verdict
    /// computation; only map/crt/unm carry the fail + park.
    #[test]
    fn emit_after_check() {
        let init = read_anchor(INIT_C);
        // Each stage emit appears AFTER its ok_* computation
        // in source order.
        let order = [
            ("ok_ini =", "w25fu ini pid="),
            ("ok_ega =", "w25fu ega rc="),
            ("ok_ewk =", "w25fu ewk rc="),
            ("ok_tmo =", "w25fu tmo rc="),
            ("ok_map =", "w25fu map stk="),
            ("ok_crt =", "w25fu crt tid="),
            ("ok_wak =", "w25fu wak waits="),
            ("ok_prv =", "w25fu prv waits="),
            ("ok_ext =", "w25fu ext waits="),
            ("ok_zro =", "w25fu zro rc="),
            ("ok_unm =", "w25fu unm rc="),
            ("ok_cnt =", "w25fu cnt w="),
            ("ok_all =", "w25fu all ini="),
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
        // Exactly three abort sites, each AFTER its stage mark
        // flush: mark emits ok=0, then the fail line + park.
        for (mark, fail) in [
            ("w25fu map stk=", "w25fu map fail"),
            ("w25fu crt tid=", "w25fu crt fail"),
            ("w25fu unm rc=", "w25fu unm fail"),
        ] {
            let m_at = init.find(mark).unwrap_or(0);
            let f_at = init.find(fail).unwrap_or(0);
            assert!(
                m_at != 0 && f_at > m_at,
                "fail {fail} not after its stage mark {mark}"
            );
        }
        // And no other stage carries a fail emit at all.
        assert_eq!(
            count(&init, "fail"),
            count(&init, "w25fu map fail")
                + count(&init, "w25fu crt fail")
                + count(&init, "w25fu unm fail"),
            "extra fail sites outside map/crt/unm"
        );
    }

    /// Census machinery: dec_field, 21 decls, 13 arms x2
    /// sites, 8 ledger parses x2, done print after w25fs's.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG);
        assert!(leg.contains("fn w25fu_dec_field("));
        for d in [
            "w25fu_ini",
            "w25fu_ega",
            "w25fu_ewk",
            "w25fu_tmo",
            "w25fu_map",
            "w25fu_crt",
            "w25fu_wak",
            "w25fu_prv",
            "w25fu_ext",
            "w25fu_zro",
            "w25fu_unm",
            "w25fu_cnt",
            "w25fu_all",
            "w25fu_w",
            "w25fu_e",
            "w25fu_t",
            "w25fu_z",
            "w25fu_k",
            "w25fu_n",
            "w25fu_pw",
            "w25fu_thr",
        ] {
            assert!(
                leg.contains(&format!("let mut {d} = 0u64;")),
                "counter decl missing: {d}"
            );
        }
        for st in [
            "ini", "ega", "ewk", "tmo", "map", "crt", "wak", "prv", "ext", "zro", "unm", "cnt",
            "all",
        ] {
            let arm = format!("contains(\"w25fu {st} \")");
            assert_eq!(count(&leg, &arm), 2, "arm {st} not at both census sites");
        }
        for f in [" w=", " e=", " t=", " z=", " k=", " n=", " pw=", " thr="] {
            assert_eq!(
                count(&leg, &format!("w25fu_dec_field(uart.line(n), \"{f}\")")),
                1,
                "THR-line dec_field {f} missing"
            );
            assert_eq!(
                count(
                    &leg,
                    &format!("w25fu_dec_field(uart.line(uart.pending()), \"{f}\")")
                ),
                1,
                "tail-flush dec_field {f} missing"
            );
        }
        let fs = line_no(&leg, "\"[vmm_smoke] w25fs done:");
        let fu = line_no(&leg, "\"[vmm_smoke] w25fu done:");
        assert!(fu > fs && fu != 0, "done print order");
        // The hush prefix is never counted.
        assert_eq!(count(&leg, "w25fw"), 0, "w25fw arm leaked into census");
    }

    /// Persona door ledger: 15 futex + 1 clone call sites; the
    /// self-check binds the printed ledger exactly.
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "w25fu_futex("), 15);
        assert_eq!(count(&init, "w25_clone("), 1);
        // The ledger asserts itself: cnt compares the counters
        // to the printed literals.
        assert!(init.contains("w25fu_w == 5"));
        assert!(init.contains("w25fu_e == 1"));
        assert!(init.contains("w25fu_t == 1"));
        assert!(init.contains("w25fu_z == 2"));
        assert!(init.contains("w25fu_k == 5"));
        assert!(init.contains("wkr_n == 2"));
        assert!(init.contains("w25fu_pw == 1"));
        assert!(init.contains("w25fu_thr == 1"));
        // The clone flag word carries the NPTL set minus
        // SETTLS, with both SETTID doors (the two SETTLS
        // mentions in init.c are both comments; it never
        // appears in flag position).
        assert!(init.contains("W25_CLONE_PARENT_SETTID"));
        assert!(init.contains("W25_CLONE_CHILD_CLEARTID"));
        assert_eq!(
            count(&init, "W25_CLONE_SETTLS |"),
            0,
            "SETTLS leaked into the clone flags"
        );
        // The ctid publish is the CAS on -1 (a child that
        // already cleared its slot is not re-armed).
        assert!(init.contains("__sync_val_compare_and_swap(&w25fu_ctid, -1,"));
    }

    /// uapi constants: the persona's ABI binds the real x86_64
    /// numbers.
    #[test]
    fn uapi_constants_verbatim() {
        let pt = read_anchor(PT_UART_H);
        for needle in [
            "W25_SYS_mmap         9",
            "W25_SYS_munmap       11",
            "W25_SYS_clone        56",
            "W25_SYS_gettid       186",
            "W25_SYS_futex        202",
            "W25_CLONE_VM             0x00000100ul",
            "W25_CLONE_FS             0x00000200ul",
            "W25_CLONE_FILES          0x00000400ul",
            "W25_CLONE_SIGHAND        0x00000800ul",
            "W25_CLONE_THREAD         0x00010000ul",
            "W25_CLONE_SYSVSEM        0x00040000ul",
            "W25_CLONE_PARENT_SETTID  0x00100000ul",
            "W25_CLONE_CHILD_CLEARTID 0x00200000ul",
            "W25_FUTEX_WAIT         0",
            "W25_FUTEX_WAKE         1",
            "W25_FUTEX_PRIVATE      0x80",
        ] {
            assert!(pt.contains(needle), "w25-pt-uart.h missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25FU_SYS_clock_gettime 228",
            "W25FU_CLOCK_MONOTONIC   1",
            "W25FU_EAGAIN     11",
            "W25FU_ETIMEDOUT  110",
        ] {
            assert!(uart.contains(needle), "w25-futex-uart.h missing {needle}");
        }
        let proc_h = read_anchor(PROC_UART_H);
        assert!(proc_h.contains("W25_SYS_exit_group 231"), "exit nr drifted");
    }

    /// Host-kernel truth probe (recorded evidence): on real
    /// Linux 6.8.0-1061-aws the doors behave exactly as the
    /// marks claim -- -EAGAIN mismatch, empty-wake 0,
    /// -ETIMEDOUT at 50ms, wkr=1 on both rendezvous legs, the
    /// CAS-published ctid join resumed by the exit clear+wake.
    #[test]
    fn host_probe_evidence_holds() {
        let probe = read_anchor("kernel/logs/rev-w25-futex/host-probe.txt");
        for needle in [
            "ega rc=-1 errno=11 ok=1",
            "ewk rc=0 ok=1",
            "tmo rc=-1 errno=110",
            "crt tid=2 ptid=2",
            "wak rc=0 waits=1 woke=1 val=1 ok=1",
            "prv rc=0 val=7 ok=1",
            "ext rc=0 ctid=0 kid=2 tid=2 ok=1",
            "zro rc=0 ok=1",
            "unm rc=0 ok=1",
            "PROBE PASS fails=0",
            "wkr=1 wkr2=1",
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
        let rerun = read_anchor("kernel/logs/rev-w25-futex/pack-rerun.txt");
        assert!(rerun.contains(RECORDED_INIT_SHA));
        assert!(rerun.contains(RECORDED_CPIO_SHA));
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains(RECORDED_INIT_SHA));
        assert!(sidecar.contains(RECORDED_CPIO_SHA));
    }

    /// stage_span chain: the armed cell + the lane's verbatim
    /// clause exist as committed (base: 3888, limit: 4075, the
    /// 170-page narrative + the sha literal) -- AND this
    /// review's measure file records all three rebuilt ELFs
    /// (base dc9e2373 142 first LOAD / lane dc2b8661 / merged
    /// dc2b8661, both 170 pages = demand 187). The armed band
    /// covers the TRUE demand; the "142 -> 143" antecedent is
    /// TRUE this time.
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER);
        for needle in [
            "base: 3840",
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */
            /* heal (integrator): armed literal superseded 4075 -> 4076 at the w25-vfs-links union re-measure (171 PT_LOAD = demand 188, sha 35c2233c); the chain-record `band 3888..4075` stays verbatim */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */ /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            "170 PT_LOAD",
            "demand 187",
            "band 3840..4096",
            LANE_TIP_UNION_SHA,
        ] {
            assert!(loader.contains(needle), "loader missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1371): limit: 4088->limit: 4096, band 3888..4075->band 3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let measure = read_anchor("kernel/logs/rev-w25-futex/stage-span-measure.txt");
        assert!(measure.contains(BASE_UNION_SHA));
        assert!(measure.contains(LANE_TIP_UNION_SHA));
        assert!(measure.contains(MERGED_TIP_UNION_SHA));
        assert!(measure.contains("170 PT_LOAD -> demand 187"));
    }

    /// Foreign census state on the run's own wire -- the w25
    /// family's mark-driven censuses are honest zeros (named
    /// example w25fs :95900), w25rtc device-ambient nonzero
    /// (:95845), w25mf u64::MAX sentinels (:95849), w22
    /// sectors (:95813), w14 blk cfg (:95815), w24 m fed
    /// (:4497) -- the sidecar's own disclosure verified.
    #[test]
    fn foreign_census_state() {
        let text = read_anchor(LOG);
        let rtc = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25rtc done:"))
            .unwrap_or("");
        assert!(
            rtc.contains("idx=32") && rtc.contains("drd=30"),
            "w25rtc ambient line: {rtc}"
        );
        let mf = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25mf done:"))
            .unwrap_or("");
        assert!(mf.contains("18446744073709551615"), "w25mf sentinels");
        assert!(mf.contains("marks=0"));
        // The named example IS an honest zero on this wire.
        let fs = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25fs done:"))
            .unwrap_or("");
        assert!(fs.contains("ini=0"), "w25fs named-example not zero: {fs}");
        // The named non-mark ambient lines.
        let w22 = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w22 done:"))
            .unwrap_or("");
        assert!(w22.contains("sectors=16384"), "w22 line: {w22}");
        let w14 = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w14 blk done:"))
            .unwrap_or("");
        assert!(w14.contains("cfg=175,25"), "w14 line: {w14}");
        // And the sidecar discloses the ambient exceptions.
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains("w25rtc"), "sidecar must name w25rtc");
        assert!(sidecar.contains("w25mf"), "sidecar must name w25mf");
    }

    /// Novelty re-derived: zero `w25fu` marks at merge P1, and
    /// futex present only as persona-internal machinery
    /// (w25-pthread ctid join, w25-pt-uart mutex doors,
    /// w25-process-lifecycle gates, the userfaultfd pin).
    #[test]
    fn novelty_re_derived() {
        // The lane's own prefix is new at its base AND at P1.
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "tools",
            "init",
        ] {
            let names = git_out(&["grep", "-l", "w25fu", PARENT, "--", dir]);
            assert!(
                names.trim().is_empty(),
                "w25fu present at P1 in {dir}: {names}"
            );
        }
        // futex as the MEASURED object is new: at P1 the
        // syscall rode only inside persona machinery -- the
        // pthread door header's own mutex + ctid join.
        let pt_p1 = git_out(&["show", &format!("{PARENT}:{PT_UART_H}")]);
        assert!(pt_p1.contains("W25_FUTEX_WAIT"));
        assert!(pt_p1.contains("W25_FUTEX_WAKE_PRIVATE"));
        // No w25fu census arms exist at P1.
        let leg_p1 = git_out(&["show", &format!("{PARENT}:{LEG}")]);
        assert_eq!(count(&leg_p1, "w25fu"), 0, "w25fu census at P1");
    }

    /// The lane's committed suite records recompute: base 873 /
    /// head 904 FAILED lists, comm-head-only 31 (the recorded
    /// 20+10+1 drift taxonomy), comm-healed empty, and the
    /// lane's own module absent from the head FAILED set.
    #[test]
    fn suite_records_hold() {
        let base = read_anchor("kernel/logs/w25-futex/suite-base-57859-failed.txt");
        let head = read_anchor("kernel/logs/w25-futex/suite-head-failed.txt");
        assert_eq!(base.lines().count(), 873, "base FAILED count drifted");
        assert_eq!(head.lines().count(), 904, "head FAILED count drifted");
        assert!(
            !head.contains("r_w25_futex::"),
            "the lane's own pins appear in the head FAILED set"
        );
        let comm = read_anchor("kernel/logs/w25-futex/comm-head-only.txt");
        assert_eq!(comm.lines().count(), 31, "comm head-only count drifted");
        let healed = read_anchor("kernel/logs/w25-futex/comm-healed.txt");
        assert_eq!(healed.trim().len(), 0, "healed comm not empty");
        // The sidecar claims the suite ran paired vs the lane base.
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("578590baf") || sidecar.contains("57859"),
            "sidecar must name the suite base"
        );
    }

    /// Lane bookkeeping: TRACK-U row, lib.rs x3 admits,
    /// sidecar, .gitignore negations, ASCII, successor_admits.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-futex |"));
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w25_futex\"",
            "\"| w25-futex |\"",
            "pub mod r_w25_futex;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-futex/**/*.log",
            "!kernel/logs/w25-futex/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            INIT_C,
            UART_H,
            PACK_SH,
            "kernel/tests/r01a-host/src/r_w25_futex.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        assert!(successor_admits("pub mod r_w25_futex;"));
        assert!(successor_admits("| w25-futex |"));
    }

    /// The impl pin file is wired the way the lane claims:
    /// mark needles, census-honest assertions, wire order, and
    /// the stage_span re-aim pin's clause literals.
    #[test]
    fn impl_pin_holds_its_claims() {
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_futex.rs");
        for needle in [
            "w25fu ini pid=",
            "w25fu wak waits=",
            "w25fu cnt w=",
            "w25fu all ini=",
            "w25fu done: ini=",
            "w25fu_futex(",
            "base: 3840",
            "limit: 4088", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
        ] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
        }
        assert_eq!(count(&pin, "#[test]"), 8, "impl pin test count drifted");
    }

    /// This lane's own surfaces: review doc + rev sidecar +
    /// evidence dir exist; the doc holds the verdict + finding.
    #[test]
    fn review_surfaces_present() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["REVISE", "F-W25FU-REV-1", "a404731f9"] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(anchor_path(REV_SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-futex/**/*.log",
            "!kernel/logs/rev-w25-futex/**/*.txt",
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
            let p = format!("kernel/logs/rev-w25-futex/{ev}");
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
            pos("\"r_rev_w25_fsync_dir\"") < pos("\"r_rev_w25_futex\"")
                && pos("\"r_rev_w25_futex\"") < pos("\"r_rev_w25_getrandom\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-futex |\"") < pos("\"| w25-futex-rev |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_futex;"));
        assert!(successor_admits("pub mod r_rev_w25_futex"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-futex-rev |"));
        let this = read_anchor("kernel/tests/r01a-host/src/r_rev_w25_futex.rs");
        assert!(this.is_ascii(), "non-ASCII in rev pin file");
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25FU-REV-1 (nn): the lane doc's and sidecar's
    /// failure-path prose misdescribe the persona's emit
    /// discipline. W25_FUTEX.md :87-89 claims "on failure the
    /// stage mark is skipped, a `w25fu <stage> fail` abort
    /// line emits, and the persona parks"; the sidecar's GATES
    /// claim a fail line "IS the stage's terminal line".
    /// Falsified by w25-futex-init.c three ways: the stage
    /// mark flushes unconditionally with ok=0 BEFORE the fail
    /// emit (map :328-335, crt :361-370, unm :511-518); only
    /// map/crt/unm carry an abort at all (the other ten
    /// stages continue past a failed check); and under the
    /// deliberate `contains("w25fu <stage> ")` alias an
    /// aborted stage counts TWICE (ok=0 mark + fail line),
    /// so the "each stage exactly once" singleton rationale
    /// holds only on the green wire. Prose-only defect; the
    /// recorded run is untouched.
    /// FIXED: the surfaces describe mark-then-fail (the ok=0
    /// mark emits first) + the three-stage abort scope.
    #[test]
    fn defect_n_w25fu_rev1_fail_mark_not_skipped() {
        // Premise: the falsified prose is still carried.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("emitted AFTER each stage's own rc check"),
            "F-1 premise gone: doc emit-discipline paragraph moved"
        );
        // FIXED: the doc records the true wire shape -- the
        // mark emits its ok=0 verdict before any fail line.
        assert!(
            doc.contains("ok=0"),
            "F-W25FU-REV-1 unhealed: lane doc still claims the stage mark is skipped on failure"
        );
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("ok=0"),
            "F-W25FU-REV-1 unhealed: sidecar still frames the fail line as the stage's terminal line"
        );
    }
}
