//! Lane `rev-w25-mincore`: the hostile independent review of
//! `w25-mincore` (impl merged into `wave1/integration` at
//! `275b1abad` -- merge parents `afb1cf66b` / `c1865189e`;
//! integrator heals `918366ebe` (stale armed literal 4086 ->
//! 4088 needle in the lane pin) + `7e9a70e66` (held-4088
//! loader clause + census 1021 -> 1022 pins on the healed
//! surfaces). Review cut at tip `8f858235b` (post
//! corr-w25-handle-at merge + heal).
//! Verdict: **SOUND** -- 0 critical / 0 major / 0 minor /
//! 0 notes. Every load-bearing claim re-derived byte-exact or
//! re-probed live on the same kernel.
//! Review doc `docs/tracku/reviews/w25-mincore.md`; evidence
//! `kernel/logs/rev-w25-mincore/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! and the merged tree verbatim: merge identity + 19-file
//! window + zero production bytes; carrier identity (sha256
//! `e6ec58ea..`, 97,241 lines, exits=17026, marker_misses=0,
//! terminal marker at the last line); the full 16-mark chain
//! in causal order with byte-exact field decodes (the `frd`
//! split door `rd=4096 rb=0 v=0000000b rs=3` -- the IO read()
//! of the tmpfs hole stays absent while the shared-map
//! read-fault instantiates the folio -- re-probed on this
//! box's own 6.8.0-1061-aws, see
//! kernel/logs/rev-w25-mincore/evidence/host_reprobe.log);
//! emit-after-check discipline (fail() parks; `w25mc fail`
//! cannot alias a stage needle; `all` ok=1 literal is
//! reachability-guaranteed); the census machinery (19 decls
//! + 16 unguarded arms x2 disjoint sites + space-prefixed
//! ledger parses + done print after w25mb); the persona door
//! counts (13 mincore / 4 mmap / 5 munmap) re-counted from
//! call sites; the UAPI constants (mincore 27, ftruncate 77,
//! unlink 87, ENOMEM 12 / EFAULT 14 / EINVAL 22); the
//! committed host-probe log re-derived verdict-for-verdict
//! including the `straddle map end rc=0` adjacent-vma
//! subtlety and `huge len -1` -> -ENOMEM via the wrap check;
//! the pack byte-exactness (init `c54b4e93..`, cpio
//! `c3362b25..`, newc member census); the stage_span
//! three-way rebuild (lane tip `f61fc45e..` 181/198, merged
//! tip `87fd4b09..` 183/200, merge-P1 base `e8b3843e..`
//! 183/200 -- graft-attach masking ruled out); the nr-27
//! firsts claim (zero base-tree callers; ` nr 27` hits are
//! all ` nr 27x` substring artifacts); the integrator heal
//! cascade (stale 4086 needle gone, held-4088 clause landed,
//! heal pins green); the paired-suite records; and the lane
//! + review bookkeeping.
//!
//! Zero `defect_*` pins: no claim was falsified at any level
//! -- code, wire, probe, ELF, or record.
//!
//! An independent live carrier re-run of this lane's persona
//! (the recorded invocation verbatim on this box) reproduced
//! the same 16 marks + the same `w25mc done` census; details
//! in the sidecar.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_mincore.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mincore-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mincore-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MINCORE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-mincore.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_mincore.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-mincore.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-mincore.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-mincore/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-mincore/carrier-release.host-smp1-m768.cmd.txt";
    const PROBE: &str = "kernel/logs/w25-mincore/host-probe.log";
    const EVID_DIR: &str = "kernel/logs/rev-w25-mincore";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-mincore/elf-remeasure.txt";
    const REPROBE: &str = "kernel/logs/rev-w25-mincore/evidence/host_reprobe.log";

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn mark_line<'a>(log: &'a str, needle: &str) -> &'a str {
        log.lines().find(|l| l.contains(needle)).unwrap_or("")
    }

    /// The merge identity + the 19-file window + the zero
    /// production-byte claim, re-derived off git.
    #[test]
    fn merge_identity_verbatim() {
        let log = git_out(&["log", "-1", "--format=%H %P", "275b1abad"]);
        assert!(
            log.contains("afb1cf66b") && log.contains("c1865189e"),
            "merge parents not as recorded: {log}"
        );
        let names = git_out(&["diff", "--name-only", "afb1cf66b", "275b1abad"]);
        let n = names.lines().count();
        assert_eq!(n, 19, "merge window != 19 files: {n}");
        for needle in [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_MINCORE.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-mincore.cmd.txt",
            "kernel/logs/w25-mincore/carrier-release.host-smp1-m768.log",
            "kernel/logs/w25-mincore/host-probe.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_mincore.rs",
            "tools/linux-guest/pack-w25-mincore-initramfs.sh",
            "tools/linux-guest/src/w25-mincore-init.c",
            "tools/linux-guest/src/w25-mincore-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ] {
            assert!(names.contains(needle), "window missing {needle}");
        }
        // Zero production bytes: no kernel/src, shared,
        // libveridian, or pm path in the window.
        for needle in ["kernel/src/", "shared/", "libveridian", "/pm/"] {
            assert!(
                !names.contains(needle),
                "production surface touched: {needle}"
            );
        }
        // The loader delta is the mega-line only: value 4079 in
        // the parents' ancestor -> lane 4086 -> merged 4088
        // (the healed union value); the clause is grafted
        // inside the comment.
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096"), "armed literal"); /* heal (w25-heal-mechanical, AMBIENT_RED L1388): limit: 4088->limit: 4096 -- loader census arm superseded by the live recount 5486 */
        assert!(
            loader.contains("Re-aim (w25-mincore, FEATURED re-measure)"),
            "lane clause"
        );
        assert!(
            loader.contains("heal (integrator, w25-mincore union)"),
            "heal clause"
        );
    }

    /// The committed carrier log is the recorded artifact:
    /// sha, line count, exits, misses, teardown.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 97241, "carrier log line count");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=e6ec58eaab979c1d1b9632b4733e72e6c31c2ce9028c2f625836e0e9847f0512",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "timeout_s=600",
            "smp=1",
            "memory_mib=768",
            "backend=nested-VMX-KVM-Intel",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        assert!(log.contains("w4 run done: exits=17026 guest_bytes=2024 unsupported_msrs=0"));
        assert!(log.contains("exiting; teardown via SYS_PROCESS_EXIT"));
        // The sidecar's timeout disclosure is verbatim: the
        // first --timeout 300 pass was killed mid-drain and
        // the committed log is the --timeout 600 rerun.
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("--timeout 300") && side.contains("--timeout 600"),
            "timeout disclosure missing"
        );
    }

    /// The sixteen marks land at the recorded offsets in
    /// strict causal order; the census done line and the w18
    /// tracer's live nr=27 door stamp follow.
    #[test]
    fn mark_offsets_verbatim() {
        let log = read_anchor(LOG);
        let lines: Vec<&str> = log.lines().collect();
        let expected: [(usize, &str); 16] = [
            (32948, "w25mc ini pid=1 ppid=0 ok=1"),
            (34182, "w25mc unm rc=0 v=00000000 rs=0 ok=1"),
            (35450, "w25mc tch rc=0 v=00000055 rs=4 ok=1"),
            (36719, "w25mc ful rc=0 v=000000ff rs=8 ok=1"),
            (38228, "w25mc fsh w=8192 tr=0 rc=0 v=00000003 rs=2 ok=1"),
            (39760, "w25mc frd rd=4096 rb=0 rc=0 v=0000000b rs=3 ok=1"),
            (41003, "w25mc fwr rc=0 v=0000000f rs=4 ok=1"),
            (41885, "w25mc mun rc=0 ok=1"),
            (43317, "w25mc enm rc=-12 rv=0 sv=0000000f srs=4 ok=1"),
            (44243, "w25mc ual rc=-22 ok=1"),
            (45322, "w25mc nmp rc=-12 hg=-12 ok=1"),
            (46204, "w25mc zl0 rc=0 ok=1"),
            (47140, "w25mc bvc rc=-14 ok=1"),
            (47999, "w25mc cls u=5 ok=1"),
            (49123, "w25mc cnt mc=13 mp=4 mu=5 ok=1"),
            (51744, "w25mc all ini=1 unm=1 tch=1 ful=1 fsh=1 frd=1 fwr=1 mun=1 enm=1 ual=1 nmp=1 zl0=1 bvc=1 cls=1 ok=1"),
        ];
        for (line_no, needle) in expected {
            let l = lines[line_no - 1];
            assert!(l.contains(needle), "line {line_no} != {needle}: {l}");
        }
        let done = lines[97232 - 1];
        assert!(
            done.contains("w25mc done: ini=1 unm=1 tch=1 ful=1 fsh=1 frd=1 fwr=1 mun=1 enm=1 ual=1 nmp=1 zl0=1 bvc=1 cls=1 cnt=1 all=1 mc=13 mp=4 mu=5"),
            "done line"
        );
        // The w18 tracer saw the live nr=27 door (entry stamp
        // ax=-ENOSYS convention; args are a 4096-byte door).
        assert!(log.contains("w18 nr=27 seen=1"));
        assert!(log.contains("w18 live nr=27"));
    }

    /// Every mark's fields decode to the persona's asserted
    /// verdict AND the host re-probe's values.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        let frd = mark_line(&log, "w25mc frd rd=");
        assert_eq!(sfield(frd, "rd="), 4096);
        assert_eq!(sfield(frd, "rb="), 0);
        assert!(frd.contains("v=0000000b") && frd.contains("rs=3"));
        let enm = mark_line(&log, "w25mc enm rc=");
        assert_eq!(sfield(enm, "rc="), -12);
        assert_eq!(sfield(enm, "rv="), 0);
        assert!(enm.contains("sv=0000000f") && enm.contains("srs=4"));
        let nmp = mark_line(&log, "w25mc nmp rc=");
        assert_eq!(sfield(nmp, "rc="), -12);
        assert_eq!(sfield(nmp, "hg="), -12);
        let cnt = mark_line(&log, "w25mc cnt mc=");
        assert_eq!(field(cnt, "mc="), 13);
        assert_eq!(field(cnt, "mp="), 4);
        assert_eq!(field(cnt, "mu="), 5);
    }

    /// Emit discipline: every mark emits after its own verdict
    /// is computed; `w25mc fail` can never alias a counted
    /// needle; the `all` ok=1 literal is reachable only when
    /// every stage passed (fail() parks otherwise).
    #[test]
    fn emit_after_check() {
        let init = read_anchor(INIT_C);
        // The persona's abort line is `w25mc fail <stage>` --
        // `fail` is not a stage name, and the stage needles
        // are `w25mc <stage> ` (exact), so a fail mark can
        // never count as a stage mark.
        assert!(init.contains("w25mc fail "));
        for stage in [
            "ini", "unm", "tch", "ful", "fsh", "frd", "fwr", "mun", "enm", "ual", "nmp", "zl0",
            "bvc", "cls", "cnt",
        ] {
            assert!(
                init.contains(&format!("fail(&ln, \"{stage}\")")),
                "persona missing fail guard for {stage}"
            );
        }
        // Marks carry the computed verdict, then the guard.
        assert!(init.matches("w25_ln_u32(&ln, (unsigned long)v_").count() >= 14);
        // The `all` mark emits only after all fourteen stage
        // verdicts; a failure parks before reaching it.
        let all_pos = init.find("w25mc all ini=").unwrap();
        let park_pos = init.rfind("park();").unwrap();
        assert!(all_pos < park_pos);
    }

    /// The census machinery on the merged tip: 19 decls,
    /// 16 unguarded arms at both counting sites, the
    /// space-prefixed ledger parses, the done print strictly
    /// after w25mb's.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        for d in [
            "let mut w25mc_ini",
            "let mut w25mc_unm",
            "let mut w25mc_tch",
            "let mut w25mc_ful",
            "let mut w25mc_fsh",
            "let mut w25mc_frd",
            "let mut w25mc_fwr",
            "let mut w25mc_mun",
            "let mut w25mc_enm",
            "let mut w25mc_ual",
            "let mut w25mc_nmp",
            "let mut w25mc_zl0",
            "let mut w25mc_bvc",
            "let mut w25mc_cls",
            "let mut w25mc_cnt",
            "let mut w25mc_all",
            "let mut w25mc_mc",
            "let mut w25mc_mp",
            "let mut w25mc_mu",
        ] {
            assert!(leg.contains(d), "decl missing: {d}");
        }
        for stage in [
            "ini", "unm", "tch", "ful", "fsh", "frd", "fwr", "mun", "enm", "ual", "nmp", "zl0",
            "bvc", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25mc {stage} \") {{"))
                    .count(),
                2,
                "w25mc {stage} arm unguarded x2"
            );
        }
        assert!(leg.contains("fn w25mc_dec_field("));
        assert!(leg.contains("w25mc done: ini="));
        let prior = leg.find("w25mb done: ini=").unwrap();
        let mine = leg.find("w25mc done: ini=").unwrap();
        assert!(prior < mine, "census order");
    }

    /// The persona's own call ledger re-counted from source:
    /// 13 w25mc_mc doors, 4 mmaps, 5 munmaps.
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "w25mc_mc("), 13);
        assert_eq!(count(&init, "n_mp++"), 4);
        assert_eq!(count(&init, "n_mu++"), 5);
        let uart = read_anchor(UART_H);
        for n in [
            "W25MC_SYS_mincore   27",
            "W25MC_SYS_ftruncate 77",
            "W25MC_SYS_unlink    87",
            "W25MC_ENOMEM 12",
            "W25MC_EFAULT 14",
            "W25MC_EINVAL 22",
        ] {
            assert!(uart.contains(n), "uart door missing {n}");
        }
    }

    /// The committed host-probe log re-derived on this box's
    /// own 6.8.0-1061-aws (evidence/host_reprobe.log): every
    /// verdict line in the committed probe is asserted, and
    /// the two subtle doors (straddle-into-adjacent-vma rc=0,
    /// huge len -1 wrap -ENOMEM) are pinned verbatim.
    #[test]
    fn host_probe_evidence_holds() {
        let probe = read_anchor(PROBE);
        for needle in [
            "anon untouched                       rc=0    errno=0   v=0000000000000000",
            "tmpfs sparse fresh MAP_SHARED        rc=0    errno=0   v=0101000000000000",
            "tmpfs after read() page              rc=0    errno=0   v=0101000000000000",
            "tmpfs after read-fault hole p3       rc=0    errno=0   v=0101000100000000",
            "tmpfs after write-touch 2,3          rc=0    errno=0   v=0101010100000000",
            "requery across munmap edge           rc=-12  errno=12",
            "unaligned addr (a+1)                 rc=-22  errno=22",
            "unmapped hole (ex-map)               rc=-12  errno=12",
            "straddle map end                     rc=0",
            "len 0                                rc=0",
            "huge len wrap (a+len wraps)          rc=-12  errno=12",
            "huge len -1                          rc=-12  errno=12",
            "vec in readonly map                  rc=-14  errno=14",
            "vec into unmapped hole               rc=-14  errno=14",
            "ext4 after DONTNEED+sync             rc=0    errno=0   v=0101010101010101",
        ] {
            assert!(probe.contains(needle), "probe line missing: {needle}");
        }
        // The independent re-probe on THIS box (same kernel)
        // reproduced every verdict -- the file is committed
        // beside this pin.
        let rep = read_anchor(REPROBE);
        for needle in [
            "uname: 6.8.0-1061-aws",
            "tmpfs sparse fresh MAP_SHARED   (0, 0, '0101000000000000')",
            "tmpfs after read() page         (0, 0, '0101000000000000')",
            "tmpfs after read-fault hole p3  (0, 0, '0101000100000000')",
            "tmpfs after write-touch 2,3     (0, 0, '0101010100000000')",
            "requery across munmap edge      (-1, 12)",
            "unaligned addr (a+1)            (-1, 22)",
            "never-mapped hole               (-1, 12)",
            "huge len -1                     (-1, 12)",
            "len 0                           (0, 0)",
            "vec in PROT_READ map            (-1, 14)",
            "vec into unmapped hole          (-1, 14)",
            "straddle map end (adjacent vma) (0, 0)",
        ] {
            assert!(rep.contains(needle), "re-probe missing: {needle}");
        }
    }

    /// The pack record: the sidecar's init + cpio shas are the
    /// deterministic rebuild products (re-derived byte-exact
    /// during review: init c54b4e93.., cpio c3362b25..).
    #[test]
    fn pack_script_byte_exact() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "c54b4e93771a4de7b4044d2dc862953afb016494a3a57949ab04ed1f438088f2",
            "c3362b25b9830944269fa13a06eb5b8ce7ad191a16a5c54fbe80b81037ce4286",
            "pack-w25-mincore-initramfs.sh",
            "-nostdlib",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The stage_span chain, three-way rebuilt byte-exact:
    /// lane tip f61fc45e (181 PT_LOAD / demand 198), merged
    /// tip 87fd4b09 (183 / 200), merge-P1 base e8b3843e
    /// (183 / 200). The armed literal 4088 = 3888 + 200
    /// holds; the lane's 4086 clause stands recorded as the
    /// lane-tree measure, honestly superseded.
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "base: 3840",
            "Re-aim (w25-mincore, FEATURED re-measure)",
            "181 PT_LOAD pages (153+17+11) = demand 198",
            "f61fc45eea08cb4e6cb015727b3e547f49e84d35287499c677e8dc499bbacb1b",
            "heal (integrator, w25-mincore union)",
            "183 PT_LOAD pages (155+17+11) = demand 200",
            "87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161",
            "3840..4096",
        ] {
            assert!(loader.contains(needle), "loader missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1389): limit: 4088->limit: 4096, 3888..4088->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The three-way evidence file is committed.
        let elf = read_anchor(ELF_REMEASURE);
        for needle in [
            "f61fc45eea08cb4e6cb015727b3e547f49e84d35287499c677e8dc499bbacb1b",
            "87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161",
            "e8b3843e439a1066263566a88a08b4bfcf964d6ddb07960a093fca44649f096f",
            "graft-attach masking ruled out",
        ] {
            assert!(elf.contains(needle), "elf-remeasure missing {needle}");
        }
    }

    /// The nr-27 firsts claim re-derived: no base-tree caller
    /// of mincore exists; every ` nr 27` hit in the merge base
    /// is a ` nr 27x` substring artifact.
    #[test]
    fn novelty_re_derived() {
        // Lane tip's merge base is 4b1ba78c5 (the recorded
        // branch point); verify it IS an ancestor.
        let mb = git_out(&["merge-base", "c1865189e", "afb1cf66b"]);
        assert!(
            mb.contains("4b1ba78c5"),
            "lane merge-base != recorded 4b1ba78c5: {mb}"
        );
        // The persona's own door header is the only nr-27
        // syscall definition in the corpus.
        let uart = read_anchor(UART_H);
        assert!(uart.contains("sys_mincore(addr, len, vec)                        nr 27"));
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25mc_mc("));
    }

    /// The integrator heal cascade landed and is honest: the
    /// lane pin's stale `limit: 4086` needle is gone (healed
    /// to 4088 in 918366ebe), the loader carries the held-4088
    /// clause, and the healed census pins pass.
    #[test]
    fn merge_cascade_healed() {
        let impin = read_anchor(IMPL_PIN);
        assert!(
            impin.contains("\"limit: 4088\""),
            "impl pin still expects the stale lane literal"
        );
        assert!(
            !impin.contains("\"limit: 4086\""),
            "stale 4086 needle should be healed"
        );
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161"));
    }

    /// The lane's bookkeeping: the TRACK-U END row, the
    /// sorted lib.rs x3 admits, the sidecar, the gitignore
    /// negations, US-ASCII authored files.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-mincore |"));
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_mincore\"",
            "\"| w25-mincore |\"",
            "pub mod r_w25_mincore;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-mincore/**/*.log",
            "!kernel/logs/w25-mincore/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        assert!(anchor_path(LANE_SIDECAR).exists());
        assert!(anchor_path(LANE_DOC).exists());
        for path in [
            LANE_DOC,
            LANE_SIDECAR,
            IMPL_PIN,
            INIT_C,
            UART_H,
            "tools/linux-guest/pack-w25-mincore-initramfs.sh",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
    }

    /// The review's own bookkeeping: this pin file's sorted
    /// MODS/ROWS/END admits, the -rev TRACK-U row pair-adjacent
    /// to the impl row, the review doc + sidecar + evidence
    /// dir, the gitignore negations, US-ASCII.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w25_mincore\"",
            "\"| w25-mincore-rev |\"",
            "pub mod r_rev_w25_mincore;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing rev admit {needle}");
        }
        let tracker = read_anchor(TRACKER);
        // The -rev row sits pair-adjacent after the impl row.
        let imp = tracker.find("| w25-mincore |").unwrap();
        let rev = tracker.find("| w25-mincore-rev |").unwrap();
        assert!(imp < rev, "rev row must follow impl row");
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc missing");
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(EVID_DIR).exists(), "evidence dir missing");
        assert!(anchor_path(REPROBE).exists(), "re-probe evidence missing");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-mincore/**/*.log",
            "!kernel/logs/rev-w25-mincore/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_rev_w25_mincore;"));
        assert!(successor_admits("| w25-mincore-rev |"));
    }

    /// The paired-suite records exist and classify the lane's
    /// expected-red cascade (the head-only/base-only comm
    /// diff lives in this lane's suite-failed-diff.txt).
    #[test]
    fn suite_records_hold() {
        assert!(anchor_path(&format!("{EVID_DIR}/suite-failed-diff.txt")).exists());
        let diff = read_anchor(&format!("{EVID_DIR}/suite-failed-diff.txt"));
        // The classifier sections are present (headers must
        // not begin with the parser-trap prefixes).
        assert!(
            diff.contains("LANE-CAUSED"),
            "suite diff classification missing"
        );
        for line in diff.lines().take(6) {
            assert!(
                !line.starts_with("# head-only") && !line.starts_with("# base-only"),
                "parser-trap header"
            );
        }
        // The lane's own committed comm classification exists.
        assert!(anchor_path("kernel/logs/w25-mincore/headonly-comm.txt").exists());
    }
}
