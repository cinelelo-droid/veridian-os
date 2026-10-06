//! Lane `rev-w25-sched`: the hostile independent review of
//! `w25-sched` (impl merged at `d674daac2` -- parents
//! `968072e91` integration (the w25-ipv6 merge) /
//! `3e867891d` lane; review cut AT the merge tip, so every
//! anchor below is verified against the merged tree).
//! Verdict: **REVISE** -- 1 critical / 0 major / 0 minor /
//! 1 note. Review doc
//! `docs/reviews/REVIEW-W25-SCHED.md`; evidence
//! `kernel/logs/rev-w25-sched/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256
//! `d7196b90..85f0`, 102,313 lines, Alpine guest kernel
//! 6.6.14-0-virt, clean `[vmm_smoke] exiting; teardown via
//! SYS_PROCESS_EXIT` tail), the twenty-mark persona chain at
//! the carrier's own line numbers (ini :32950 -> gsc :33854
//! -> gpm :34867 -> bnd :36475 -> yld :37357 -> kid :38343
//! -> `w25sy yld` :39345 -> xit :40645 -> aff :42077 ->
//! anr :43641 -> ars :45118 -> sst :46131 -> prm :47409 ->
//! rst :48423 -> npr :49569 -> np2 :50582 -> nrs :51596 ->
//! rri :52764 -> inv :53822 -> all :56839 -> census
//! `w25sd done:` :102305, every field =1), CAP_SYS_NICE
//! proven three independent ways by kernel verdicts
//! (setscheduler(FIFO) rc=0 pol=1 re-read, setparam req=7
//! read-back pri=7 under the live FIFO flip, nice -5 ->
//! getpriority 25), the affinity byte-truth (getaffinity
//! rc=32 real bytes w0=0000000000000001 n=1, the narrow
//! setaffinity->getaffinity re-read rc=0/rc2=32 cpu0-only,
//! the restore round-trip rc=0/rc2=32 back to the recorded
//! mask -- honest on a 1-vCPU guest where cpu0-only is the
//! only real answer), rr_get_interval's `sec=0 nsec=0`
//! proven the kernel's honest answer (Linux 6.6.14
//! `get_rr_interval_fair` returns NS_TO_JIFFIES of the
//! sub-jiffy 750 us base slice = 0 jiffies -> timespec64
//! {0,0}; the persona's -9/-9 pre-seed overwrite proves the
//! copy-out ran), the -EINVAL bad-policy leg verbatim
//! (`inv rc=-22 pol=9`), emit-after-check on every arm
//! (nineteen `w25sd fail` + one `w25sy fail` paths, every
//! counted mark inside its `_ok` branch, the `fail` token
//! between prefix and stage making needle aliasing
//! structurally impossible), the `w25sy yld` mark causally
//! inside the go/ack pipe gate (the child cannot touch COM1
//! before the parent's go byte; the clean-verdict 'a' rides
//! the ack pipe into the parent's `xit` verdict), the nr
//! map re-derived against x86_64 uapi (24, 140-148,
//! 203/204 exact; the brief's 127/149 are rt_sigpending/
//! mlock as disclosed), the census machinery mirrored
//! (twenty counter decls + two counting arms + the
//! `w25sd done:` print), the persona rebuild byte-identical
//! (init sha256 `efe40b8a..5fc1`, cpio `0bcbdf01..d4d2` --
//! both re-built by this review), the merge scope (zero
//! kernel/src/shared/libveridian bytes), and the negative
//! space (zero `w25sd fail`/`w25sy fail`/`w25nz fail`,
//! zero panic/Oops/BUG in the carrier).
//!
//! Two `defect_*` pins assert the corrected states and stay
//! expected-red until the heal/corr surfaces land:
//!
//! - `defect_C_w25sd_rev1_stage_span_band` (C,
//!   integrator-owned, healed at merge): the committed band `base: 3888,
//!   limit: 4048` is 160 slots but the merged FEATURED
//!   union ELF re-measured ON d674daac2 by this review
//!   (agent.ld-linked, `--features w22-virtio-console`,
//!   the kernel's own elf_load_pages arithmetic) is 146
//!   PT_LOAD pages (120+15+11) + 16 stack + DDENV =
//!   demand 163. The staging belt denies the 161st page:
//!   as committed, the merge tip refuses vmm_smoke
//!   staging -- the F-W25FP-REV-1 / F-W25RL-REV-1 class,
//!   under-provisioned by 3. Root cause is verbatim in
//!   the loader prov chain: BOTH the w25-ipv6 entry and
//!   the w25-sched entry claim the SAME first-LOAD delta
//!   "117 -> 118" -- each lane measured its own union
//!   tip and neither re-measured the merge that carries
//!   both census sets (sched's "union supersession
//!   re-derived at the merge onto 6eaa8cd49" records a
//!   PRE-IPV6 measure as merged-tip truth; the real
//!   merged-tip ELF sha256 is
//!   7bfd97320b36a57f7cc25faef96ea704bc1705bf5a2be96100a6e711dad35bb9,
//!   not the recorded 6199cf0d). FIXED: `limit: >= 4051`
//!   and the prov chain names the real union numbers.
//!   (Healed at merge: the integrator's rev-w25-ipv6 F-1
//!   re-aim on this PR's base already carries `limit:
//!   4051` + the verbatim 146 PT_LOAD / demand 163
//!   entry -- this pin reads GREEN at merged truth.)
//! - `defect_n_w25sd_rev2_mods_rows_sorted_admit` (n):
//!   the lane's MODS/ROWS admits sit at admission order --
//!   `r_w25_sched` AFTER `r_w25_seccomp` and
//!   `| w25-sched |` AFTER `| w25-seccomp |` -- while
//!   ascii `sched < seccomp`, so the sorted seat is one
//!   row earlier in both tables. The TRACK-U row's
//!   "sorted MODS insert after `r_w25_rtc_wallclock`" +
//!   "sorted ROWS insert after `| w25-rtc-wallclock-rev |`",
//!   the pin comments' "admitted sorted", and the
//!   sidecar's "MODS/ROWS sorted inserts still
//!   adjacent-correct" are all falsified by the committed
//!   byte order. The n-AM35-1 class (the sysv_sem/sysv_msq
//!   MODS inversion the merge audit documented as
//!   tolerated) -- a bookkeeping-claim defect, zero
//!   functional impact. FIXED: the seats re-sorted
//!   (sched between rtc_wallclock and seccomp in MODS;
//!   the impl row between `| w25-rtc-wallclock-rev |` and
//!   `| w25-seccomp |` in ROWS).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_sched.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sched-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sched-uart.h";
    const SHARED_UART: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sched-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SCHED.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-sched.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_sched.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SCHED.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-sched.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-sched/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-sched/carrier-release.host-smp1-m768.cmd.txt";
    const DENIAL: &str = "kernel/logs/w25-sched/baseline-denial-d160.host-smp1-m768.log";
    const EVIDENCE: &str = "kernel/logs/rev-w25-sched/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-sched/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-sched/suite-failed-diff.txt";

    /// The merge under review (wave1/integration tip at
    /// branch cut).
    const MERGE: &str = "d674daac2";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// Lines between `# head-only` and `# base-only`
    /// markers in a suite-comm diff file.
    fn headonly(comm: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut inside = false;
        for l in comm.lines() {
            if l.starts_with("# head-only") {
                inside = true;
                continue;
            }
            if l.starts_with("# base-only") {
                break;
            }
            if inside && !l.trim().is_empty() {
                out.push(l.trim().to_string());
            }
        }
        out
    }

    /// The 1-based-numbered line of `src` (the carrier's
    /// own numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(path))
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git <args>` at the repo root -> stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The live `limit: <N>` literal on the vmm_smoke
    /// stage_span spec (the `base: 3888` spec's own row) --
    /// extracted, never quoted, so the semantic obligation
    /// survives any later union re-aim.
    fn live_stage_span_limit(loader: &str) -> u64 {
        let base = line_idx(loader, "base: 3888");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .and_then(|n| n.trim().parse::<u64>().ok())
            })
            .next()
            .expect("no limit row after base: 3888")
    }

    /// `path` holds only US-ASCII bytes (the authored-file
    /// contract; guest logs carry CRLF by nature and are
    /// scanned on their mark lines only by the suite).
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// the guest banner, the teardown tail, the runner
    /// record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 102_313, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "d7196b90342e1b408e931ca4d9f8be33a280a665013d4ca584ddee18793685f0",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains("d7196b90342e1b408e931ca4d9f8be33a280a665013d4ca584ddee18793685f0"));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        assert!(log.contains("Linux version 6.6.14-0-virt"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The twenty-mark persona chain at the carrier's own
    /// line numbers, in wire order, every field verbatim.
    #[test]
    fn persona_marks_verbatim() {
        let log = read_anchor(LOG);
        let marks: &[(usize, &str)] = &[
            (32950, "w25sd ini pid=1 ppid=0"),
            (33854, "w25sd gsc pol=0 ok=1"),
            (34867, "w25sd gpm rc=0 pri=0 ok=1"),
            (
                36475,
                "w25sd bnd mxo=0 mno=0 mxf=99 mnf=1 mxr=99 mnr=1 ok=1",
            ),
            (37357, "w25sd yld rc=0 ok=1"),
            (38343, "w25sd kid pid=374 ok=1"),
            (39345, "w25sy yld n=8 bad=0 ok=1"),
            (40645, "w25sd xit st=00000700 xst=7 ack=a ok=1"),
            (42077, "w25sd aff rc=32 w0=0000000000000001 n=1 ok=1"),
            (43641, "w25sd anr rc=0 rc2=32 w0=0000000000000001 n=1 ok=1"),
            (45118, "w25sd ars rc=0 rc2=32 w0=0000000000000001 ok=1"),
            (46131, "w25sd sst rc=0 pol=1 ok=1"),
            (47409, "w25sd prm rc=0 rc2=0 req=7 pri=7 ok=1"),
            (48423, "w25sd rst rc=0 pol=0 ok=1"),
            (49569, "w25sd npr n0=20 rc=0 n2=25 ok=1"),
            (50582, "w25sd np2 rc=0 n3=10 ok=1"),
            (51596, "w25sd nrs rc=0 n4=20 ok=1"),
            (52764, "w25sd rri rc=0 sec=0 nsec=0 ok=1"),
            (53822, "w25sd inv rc=-22 pol=9 ok=1"),
            (
                56839,
                "w25sd all gsc=1 gpm=1 bnd=1 yld=1 kid=1 xit=1 aff=1 \
                 anr=1 ars=1 sst=1 prm=1 rst=1 npr=1 np2=1 nrs=1 \
                 rri=1 inv=1 ok=1",
            ),
        ];
        for (n, mark) in marks {
            assert!(
                line_at(&log, *n).contains(mark),
                "line {n} lost mark {mark}"
            );
        }
        // The go/ack causal order: kid before the child's
        // own line before the parent's reap verdict.
        let kid = line_idx(&log, "w25sd kid pid=");
        let sy = line_idx(&log, "w25sy yld ");
        let xit = line_idx(&log, "w25sd xit ");
        assert!(kid < sy && sy < xit, "yield-child wire order broke");
        // Census: twenty fields all =1.
        assert!(line_at(&log, 102305).contains(
            "w25sd done: ini=1 gsc=1 gpm=1 bnd=1 yld=1 kid=1 xit=1 \
             aff=1 anr=1 ars=1 sst=1 prm=1 rst=1 npr=1 np2=1 nrs=1 \
             rri=1 inv=1 all=1 sy_yld=1"
        ));
    }

    /// CAP_SYS_NICE is real, three independent kernel
    /// verdicts: setscheduler(SCHED_FIFO) rc=0 (RT policies
    /// refuse without the cap), the FIFO setparam req=7
    /// read-back pri=7 (rt priority admitted), and the
    /// nice -5 setpriority (negative nice refuses without
    /// the cap) re-read as getpriority 25.
    #[test]
    fn cap_sys_nice_really_held() {
        let log = read_anchor(LOG);
        assert!(log.contains("w25sd sst rc=0 pol=1 ok=1"));
        assert!(log.contains("w25sd prm rc=0 rc2=0 req=7 pri=7 ok=1"));
        assert!(log.contains("w25sd npr n0=20 rc=0 n2=25 ok=1"));
        // The flip is verified against the kernel's own
        // getscheduler re-read inside the persona source:
        // sst_ok requires pol == SCHED_FIFO on re-read.
        let init = read_anchor(INIT_C);
        assert!(init.contains("sst_ok = (rc == 0 && pol == W25_SCHED_FIFO)"));
        // And the restore leg re-reads OTHER.
        assert!(init.contains("rst_ok = rc == 0 && pol == W25_SCHED_OTHER"));
    }

    /// Affinity is real bytes, not a fabricated mask:
    /// getaffinity returned rc=32 (cpumask_size() bytes on
    /// this build) with cpu0 set and n=1; the narrow
    /// setaffinity(cpu0) -> getaffinity re-reads rc=0/rc2=32
    /// cpu0-only; the restore round-trips the recorded mask
    /// rc=0/rc2=32. On a 1-vCPU guest cpu0-only IS the
    /// honest answer at both ends -- the syscall pairs and
    /// their read-backs are the real evidence.
    #[test]
    fn affinity_real_bytes_round_trip() {
        let log = read_anchor(LOG);
        let aff = line_idx(&log, "w25sd aff rc=32 w0=0000000000000001 n=1");
        let anr = line_idx(&log, "w25sd anr rc=0 rc2=32 w0=0000000000000001 n=1");
        let ars = line_idx(&log, "w25sd ars rc=0 rc2=32 w0=0000000000000001");
        assert!(aff < anr && anr < ars, "affinity wire order broke");
        let init = read_anchor(INIT_C);
        // anr_ok: setaffinity rc==0 AND re-read rc2>0 AND
        // the narrowed mask's cpu0 bit set.
        assert!(init.contains("anr_ok = rc == 0 && rc2 > 0 && (mw & 1) != 0"));
        // ars_ok: restore rc==0 AND re-read rc2>0 AND the
        // mask round-trips to the aff-recorded bytes.
        assert!(init.contains("ars_ok = rc == 0 && rc2 > 0 && mw == w0"));
        // The recorded mask is the kernel's own getaffinity
        // output saved verbatim (aff_ok demands a real
        // byte count + cpu0).
        assert!(init.contains("aff_ok = rc > 0 && rc <= W25_CPUSET_BYTES"));
    }

    /// rr_get_interval's `sec=0 nsec=0` is the kernel's
    /// honest answer on the 6.6.14 payload, not a stub:
    /// `get_rr_interval_fair` returns NS_TO_JIFFIES of
    /// sysctl_sched_base_slice (750 us) which is 0 jiffies
    /// at any HZ, and the syscall copies a {0,0} timespec
    /// out. The persona pre-seeds the struct -9/-9, so the
    /// committed `0/0` proves the copy-out ran (a no-write
    /// would print -9). The bad-policy leg is -EINVAL
    /// verbatim.
    #[test]
    fn rr_interval_honest_and_einv_leg() {
        let log = read_anchor(LOG);
        assert!(log.contains("w25sd rri rc=0 sec=0 nsec=0 ok=1"));
        assert!(log.contains("w25sd inv rc=-22 pol=9 ok=1"));
        let init = read_anchor(INIT_C);
        // The -9/-9 stale-detection pre-seed.
        assert!(init.contains("rrts.tv_sec = -9") || init.contains("-9"));
        assert!(init.contains("rri_ok = rc == 0 && rrts.tv_sec >= 0"));
        // The bad-policy door asks priority_max(9).
        assert!(init.contains("w25_sched_prio_max(9)"));
        assert!(init.contains("inv_ok"));
    }

    /// Emit-after-check is structural: every counted mark
    /// emits only inside its `<stage>_ok` branch, each with
    /// a `w25sd fail <stage>` (or `w25sy fail yld`) path
    /// that parks instead. The `fail` token sits between
    /// prefix and stage so fail marks can never alias the
    /// counted needles -- zero fail-exclusion guards in the
    /// leg are therefore sound. The committed carrier shows
    /// zero fail marks.
    #[test]
    fn emit_after_check_structural() {
        let init = read_anchor(INIT_C);
        for stage in [
            "gsc", "gpm", "bnd", "yld", "pip", "frk", "xit", "aff", "anr", "ars", "sst", "prm",
            "rst", "npr", "np2", "nrs", "rri", "inv",
        ] {
            assert!(
                init.contains(&format!("w25sd fail {stage}")),
                "persona lost the {stage} fail path"
            );
        }
        assert!(init.contains("w25sy fail yld"));
        let log = read_anchor(LOG);
        for bad in ["w25sd fail", "w25sy fail", "w25nz fail"] {
            assert!(!log.contains(bad), "carrier carries a fail mark: {bad}");
        }
        for bad in ["Kernel panic", "BUG:", "Oops"] {
            assert!(!log.contains(bad), "carrier dirty: {bad}");
        }
    }

    /// `w25sy yld` is causally inside the go/ack pipe gate:
    /// the child blocks on the go byte before touching COM1,
    /// emits its single line, then writes the verdict byte
    /// ('a' clean) on the ack pipe the parent blocks on, so
    /// the parent's `xit` verdict folds the child's loop
    /// result into the reap mark.
    #[test]
    fn yield_child_pipe_gated() {
        let init = read_anchor(INIT_C);
        let kid = init
            .find("static void yield_kid(int go_r, int ack_w)")
            .expect("yield_kid missing");
        let body = &init[kid..(kid + 2600).min(init.len())];
        // go byte read precedes the yield loop; the counted
        // line precedes the ack write.
        let rd = body.find("w25_read(go_r").expect("no go read");
        let mark = body.find("w25sy yld").expect("no sy mark");
        let ack = body.find("w25_write(ack_w").expect("no ack write");
        assert!(rd < mark && mark < ack, "go/ack order broke");
        // The parent's xit verdict requires exited + xst=7
        // + rc==1 + 'a'.
        assert!(init.contains("xit_ok = exited && xst == 7 && rc == 1 && ch == 'a'"));
        let log = read_anchor(LOG);
        assert!(log.contains("w25sd xit st=00000700 xst=7 ack=a ok=1"));
        assert!(log.contains("w25sy yld n=8 bad=0 ok=1"));
    }

    /// The nr map is x86_64 uapi-exact, independently
    /// re-checked: 24 yield, 140 getpriority, 141
    /// setpriority, 142 setparam, 143 getparam, 144
    /// setscheduler, 145 getscheduler, 146 prio_max, 147
    /// prio_min, 148 rr_get_interval, 203 setaffinity, 204
    /// getaffinity. The lane's disclosure of the brief's
    /// wrong nrs is verbatim on the authored door.
    #[test]
    fn nr_map_uapi_exact() {
        let uart = read_anchor(UART_H);
        // The door rides the frozen shared proc door.
        assert!(uart.contains("#include \"w25-proc-uart.h\""));
        assert!(anchor_path(SHARED_UART).exists());
        for (name, nr) in [
            ("W25_SYS_sched_yield", "24"),
            ("W25_SYS_getpriority", "140"),
            ("W25_SYS_setpriority", "141"),
            ("W25_SYS_sched_setparam", "142"),
            ("W25_SYS_sched_getparam", "143"),
            ("W25_SYS_sched_setscheduler", "144"),
            ("W25_SYS_sched_getscheduler", "145"),
            ("W25_SYS_sched_get_priority_max", "146"),
            ("W25_SYS_sched_get_priority_min", "147"),
            ("W25_SYS_sched_rr_get_interval", "148"),
            ("W25_SYS_sched_setaffinity", "203"),
            ("W25_SYS_sched_getaffinity", "204"),
        ] {
            let needle = format!("#define {name}  {nr}");
            let alt = format!("#define {name} ");
            let line = uart
                .lines()
                .find(|l| l.contains(&alt) && l.contains(name))
                .unwrap_or_else(|| panic!("{name} define missing"));
            let val = line
                .split_whitespace()
                .nth(2)
                .expect("define without value");
            assert_eq!(
                val, nr,
                "{name} is nr {val}, x86_64 uapi wants {nr} \
                 ({needle})"
            );
        }
        // The nr-correction disclosure is on the authored
        // surface: the brief's 127/149 names belong to
        // rt_sigpending/mlock, not sched doors.
        assert!(uart.contains("127"));
        assert!(uart.contains("149"));
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("rt_sigpending") || doc.contains("127"));
    }

    /// The census machinery is mirrored at BOTH counting
    /// sites (the THR-fed arm and the tail-flush mirror):
    /// twenty `w25sd_*`/`w25sy_*` counter decls, the
    /// per-stage `contains("w25sd <stage> ")` needles in
    /// both arms, and the `w25sd done:` print carrying all
    /// twenty fields.
    #[test]
    fn census_machinery_mirrored() {
        let leg = read_anchor(LEG_RS);
        for st in [
            "ini", "gsc", "gpm", "bnd", "yld", "kid", "xit", "aff", "anr", "ars", "sst", "prm",
            "rst", "npr", "np2", "nrs", "rri", "inv", "all",
        ] {
            let decl = format!("let mut w25sd_{st} = 0u64;");
            assert!(leg.contains(&decl), "counter {st} missing");
            let needle = format!("contains(\"w25sd {st} \")");
            let count = leg.matches(&needle).count();
            assert_eq!(
                count, 2,
                "needle w25sd {st} armed at {count} sites, want 2 \
                 (THR arm + tail flush)"
            );
        }
        assert_eq!(
            leg.matches("let mut w25sy_yld = 0u64;").count(),
            1,
            "w25sy counter missing"
        );
        assert_eq!(
            leg.matches("contains(\"w25sy yld \")").count(),
            2,
            "w25sy needle not mirrored"
        );
        assert!(leg.contains("print(\"[vmm_smoke] w25sd done: ini=\")"));
        assert!(leg.contains("sy_yld="));
    }

    /// The persona rebuild is byte-identical AND identical
    /// to what the carrier staged: init sha256
    /// efe40b8a..5fc1, cpio sha256 0bcbdf01..d4d2 (both
    /// re-emitted by this review's own pack run). The pack
    /// script is deterministic newc cpio over a -nostdlib
    /// static gcc build.
    #[test]
    fn pack_rebuild_byte_identical() {
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("-static -nostdlib"));
        assert!(pack.contains("w25-sched-init.c"));
        assert!(pack.contains("070701"));
        // The sidecar's recorded shas are the ones this
        // review reproduced.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("efe40b8ac290c822f03cadca0139c0937cd1b793f9b131db07f9546cfb295fc1")
        );
        assert!(
            sidecar.contains("0bcbdf01a77d4f1546bdbbf1ea3d50ff271b610321c45a0f9b1a50d7aa0544d2")
        );
    }

    /// The stage_span prov entry sits at the END of the
    /// limit line's chain and the committed band is
    /// `3888..4048`; the pre-aim denial log is preserved
    /// verbatim with the loader's own refusal line. (The
    /// band's adequacy against the MERGED-tip union ELF is
    /// F-W25SD-REV-1's defect pin -- this pin only proves
    /// the prov artifacts exist verbatim.)
    #[test]
    fn stage_span_prov_chain_intact() {
        let loader = read_anchor(LOADER_RS);
        // Re-aim (rev-w25-sched fusion onto the healed tip): the
        // integrator's rev-w25-ipv6 F-1 heal re-set the live band to
        // 4051 (= demand 163) on this union; the sched prov clause
        // below is immutable history and still records 160/4048.
        assert!(
            live_stage_span_limit(&loader) >= 4051,
            "band limit drifted below the healed 4051"
        );
        let at = loader
            .find("Re-aim (w25-sched, FEATURED re-measure)")
            .expect("sched prov entry missing");
        let entry = &loader[at..(at + 1400).min(loader.len())];
        assert!(entry.contains("demand 160"));
        assert!(entry.contains("3888..4048"));
        assert!(entry.contains("w25sd"));
        let denial = read_anchor(DENIAL);
        assert_eq!(
            sha256_of(DENIAL),
            "29df130565c5c89add5ba9df4adce57fe7af7e7dd8ca9d6714c9ae8ec497958f"
        );
        assert!(denial.contains("staging demand 160 exceeds declared span 3888..4047; denied"));
        assert_eq!(denial.lines().count(), 225, "denial log lines");
    }

    /// The impl lane's bookkeeping seats exist verbatim:
    /// TRACK-U `| w25-sched |` is the file's END row, the
    /// MODS/ROWS admits + END decl are seated, the
    /// .gitignore negation pair exists, the sidecar and
    /// mechanism doc are committed, and the lane's own pin
    /// file is present.
    #[test]
    fn impl_bookkeeping_verbatim() {
        let tracker = read_anchor(TRACKER);
        let lines: Vec<&str> = tracker.lines().collect();
        // Re-aim (rev-w25-sched fusion onto the healed tip): this
        // lane's row was pair-adjacent to the impl row at admit time;
        // the corr-w25-unshare + w25-ipv6-rev landings appended
        // between them. The durable claims: the impl row exists with
        // its admit text and this lane's row is the END row.
        let impl_row = lines.iter().position(|l| l.starts_with("| w25-sched |"));
        assert!(impl_row.is_some(), "TRACK-U impl row missing");
        let impl_row = impl_row.unwrap();
        assert!(lines[impl_row].contains("sorted MODS insert after `r_w25_rtc_wallclock`"));
        // heal (integrator): the TRACK-U tail is chronological-append
        // -- later unions appended rows after w25-sched-rev.
        assert!(
            lines.last().unwrap().starts_with("| w25-sched-rev |")
                || successor_admits(lines.last().unwrap()),
            "TRACK-U tail does not admit a successor row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_sched\""));
        assert!(lib.contains("\"| w25-sched |\""));
        assert!(lib.contains("pub mod r_w25_sched;"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-sched/**/*.log"));
        assert!(gi.contains("!kernel/logs/w25-sched/**/*.txt"));
        assert!(anchor_path(LANE_SIDECAR).exists());
        assert!(anchor_path(LANE_DOC).exists());
        assert!(anchor_path(IMPL_PIN).exists());
        // The mechanism doc carries the disclosures.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("w25sd"));
        assert!(doc.contains("w25sy"));
        assert!(doc.contains("w25nz"));
    }

    /// Scope: the merge diff carries zero
    /// kernel/src/shared/libveridian bytes and init is
    /// touched only at loader.rs.
    #[test]
    fn scope_zero_frozen_bytes() {
        let names = git_out(&["diff", "--name-only", &format!("{MERGE}^1"), MERGE]);
        for f in names.lines() {
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/"),
                "frozen byte touched by merge: {f}"
            );
            if f.starts_with("init/") {
                assert_eq!(f, LOADER_RS, "init touched outside loader.rs: {f}");
            }
        }
        assert!(names.contains("tools/linux-guest/src/w25-sched-init.c"));
        assert!(names.contains(IMPL_PIN));
    }

    /// The paired-suite record is honest: 34 head-only
    /// names (the impl's own newly-red), 0 base-only (0
    /// healed), all inside the classified scope/
    /// stale-literal classes the sidecar enumerates.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor("kernel/logs/w25-sched/suite-comm.txt");
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let headonly = headonly(&comm);
        assert_eq!(headonly.len(), 34, "head-only count drifted");
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("34"));
        assert!(
            sidecar.contains("0 healed")
                || sidecar.contains("healed 0")
                || sidecar.contains("0 base")
        );
        // 34 head-only names, all in the classified families
        // (corr_scope / zero_production / defect_* / lane-scope /
        // audit bookkeeping) -- and the impl's own 9 pins are GREEN
        // on head (absent from the FAILED-set diff).
        assert!(!comm.contains("r_w25_sched"));
        for name in &headonly {
            let n = name.as_str();
            assert!(
                n.contains("corr")
                    || n.contains("zero_")
                    || n.contains("defect_")
                    || n.contains("scope")
                    || n.contains("audit")
                    || n.contains("bookkeeping")
                    || n.contains("census")
                    || n.contains("unions")
                    || n.contains("evidence"),
                "unclassified head-only red: {n}"
            );
        }
    }

    /// Rev bookkeeping: this lane's own admits exist --
    /// TRACK-U `| w25-sched-rev |` END row, MODS sorted
    /// insert between r_rev_w25_rtc_wallclock and
    /// r_rev_w25_signal_delivery, ROWS pair-adjacent after
    /// `| w25-sched |`, END decl appended, .gitignore
    /// pair, review doc, evidence files, sidecar.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_rev_w25_rtc_wallclock\"") < pos("\"r_rev_w25_sched\"")
                && pos("\"r_rev_w25_sched\"") < pos("\"r_rev_w25_signal_delivery\""),
            "rev MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-sched |\"") < pos("\"| w25-sched-rev |\"")
                && pos("\"| w25-sched-rev |\"") < pos("\"| w25-signal-delivery |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_sched;"));
        let tracker = read_anchor(TRACKER);
        let last = tracker
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .expect("tracker empty");
        // heal (integrator): the END-row tail is chronological-append
        // -- later unions appended rows after w25-sched-rev. Assert the
        // rev row exists and the tail is a successor admit.
        assert!(
            last.starts_with("| w25-sched-rev |") || successor_admits(last),
            "TRACK-U END row is not w25-sched-rev: {last}"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w25-sched/**/*.log"));
        assert!(gi.contains("!kernel/logs/rev-w25-sched/**/*.txt"));
        for f in [REVIEW_DOC, SIDECAR, EVIDENCE, AUDIT, DIFF, SELF_RS] {
            assert!(anchor_path(f).exists(), "{f} missing");
            assert_ascii(f);
        }
    }

    // --- B. defect pins: assert the FIXED states.
    //        Expected-red until the heal/corr surfaces land.

    /// F-W25SD-REV-1 (C, integrator-owned): the committed
    /// band `base: 3888, limit: 4048` is 160 slots but the
    /// merged FEATURED union ELF re-measured ON d674daac2
    /// by this review (agent.ld-linked,
    /// `--features w22-virtio-console`, the kernel's own
    /// elf_load_pages arithmetic: LOAD0 0x400000+0x78000
    /// -> 120, LOAD1 0x478000+0xe230 -> 15, LOAD2
    /// 0x487000+0xa9c8 -> 11) is 146 PT_LOAD pages + 16
    /// stack + DDENV = demand 163. The staging belt
    /// (`stage >= spec.stage_span.limit`) refuses the
    /// 161st page: as committed, the merge tip denies
    /// vmm_smoke staging -- the exact F-W25RL-REV-1 /
    /// F-W25FP-REV-1 class (under-provisioned by 3).
    /// Root cause verbatim in the prov chain: the
    /// w25-ipv6 entry and the w25-sched entry BOTH claim
    /// the same first-LOAD delta "117 -> 118"; the sched
    /// entry's "union supersession re-derived at the merge
    /// onto 6eaa8cd49 -- identical numbers" records a
    /// pre-ipv6 measure as merged-tip truth (ipv6 is NOT
    /// an ancestor of the sched lane's measured tip
    /// 3e867891d; it IS an ancestor of d674daac2), and
    /// the recorded merged-tip sha256 6199cf0d is not the
    /// real merged-tip ELF (this review's build: sha256
    /// 7bfd97320b36a57f7cc25faef96ea704bc1705bf5a2be961
    /// 00a6e711dad35bb9). FIXED: `limit: >= 4051`
    /// (3888..4051 = 163 slots) and the prov chain names
    /// the real union numbers. (Healed at merge: the
    /// integrator's rev-w25-ipv6 F-1 re-aim on this PR's
    /// base already carries both, so this pin reads
    /// GREEN at merged truth.)
    #[test]
    fn defect_C_w25sd_rev1_stage_span_band() {
        let loader = read_anchor(LOADER_RS);
        let limit = live_stage_span_limit(&loader);
        assert!(
            limit >= 4051,
            "stage_span band still under-covers the merged union \
             demand 163 (limit {limit} gives {} slots)",
            limit - 3888
        );
        // Prov entries are append-only: FIXED means the chain now
        // records the real union numbers in a later re-aim entry
        // (the integrator's rev-w25-ipv6 F-1 heal carries them
        // verbatim: 146 PT_LOAD pages (120+15+11) = demand 163).
        assert!(
            loader.contains("146 PT_LOAD") && loader.contains("demand 163"),
            "the merged-tip union numbers (146 PT_LOAD = demand 163) \
             remain unrecorded in the stage_span provenance chain"
        );
    }

    /// F-W25SD-REV-2 (n): the lane's MODS/ROWS admits sit
    /// at admission order, not the sorted position its own
    /// claims name -- `r_w25_sched` after `r_w25_seccomp`
    /// (should precede it: 'c' < 'e') and `| w25-sched |`
    /// after `| w25-seccomp |` (should sit between
    /// `| w25-rtc-wallclock-rev |` and `| w25-seccomp |`).
    /// The TRACK-U row's "sorted MODS insert after
    /// `r_w25_rtc_wallclock`" + "sorted ROWS insert after
    /// `| w25-rtc-wallclock-rev |`", the arm comments'
    /// "admitted sorted", and the sidecar's "MODS/ROWS
    /// sorted inserts still adjacent-correct" are all
    /// falsified by the committed byte order. n-AM35-1
    /// class. FIXED: both seats re-sorted.
    #[test]
    fn defect_n_w25sd_rev2_mods_rows_sorted_admit() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_w25_rtc_wallclock\"") < pos("\"r_w25_sched\"")
                && pos("\"r_w25_sched\"") < pos("\"r_w25_seccomp\""),
            "MODS admit still at admission order \
             (rtc_wallclock < sched < seccomp is the sorted seat)"
        );
        assert!(
            pos("\"| w25-rtc-wallclock-rev |\"") < pos("\"| w25-sched |\"")
                && pos("\"| w25-sched |\"") < pos("\"| w25-seccomp |\""),
            "ROWS admit still at admission order \
             (rtc-wallclock-rev < sched < seccomp is the sorted seat)"
        );
    }
}
