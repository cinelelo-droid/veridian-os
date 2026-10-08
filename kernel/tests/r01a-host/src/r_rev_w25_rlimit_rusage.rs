//! Lane `rev-w25-rlimit-rusage`: the hostile independent
//! review of `w25-rlimit-rusage` (impl merged at
//! `09c0a491f` -- parents `f5e418750` integration /
//! `94758becd` lane -- plus the integrator heal
//! `d6cb11ed9`; review cut at `wave1/integration` tip
//! `d6297e9ad`, so every anchor below is verified against
//! the merged tree). Verdict: **REVISE** -- 1 critical /
//! 0 major / 1 minor / 3 notes. Review doc
//! `docs/reviews/REVIEW-W25-RLIMIT-RUSAGE.md`; evidence
//! `kernel/logs/rev-w25-rlimit-rusage/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256
//! `bebdad75..68f667`, 104,225 lines, Alpine guest kernel
//! 6.6.14-0-virt, clean `[vmm_smoke] exiting; teardown via
//! SYS_PROCESS_EXIT` tail), the full fourteen-stage persona
//! mark chain at the carrier's own line numbers (ini
//! :32945 -> grl :34223 -> srl :35369 -> emf :36558 -> rst
//! :37968 -> spn :44598 -> rus :46449 -> kid :49984 -> xit
//! :51152 -> ruc :52826 -> cor :53972 -> epm :55295 -> inv
//! :56397 -> all :58754 -> census `w25rl done:` :104217,
//! every field =1), the -EMFILE arithmetic re-derived exact
//! ({8,8} bound + fds 0..2 already held -> opens land 3..7,
//! the sixth open answers -24: opn=5 nth=6 -- hush() closes
//! both transient fds so the count is honest), the rusage
//! fields shown kernel-derived not fabricated (`mx=4096` is
//! exactly the 1024-page rss_press; `mn=1028` = 1024 press
//! faults + ~4; ruc `mx=6148` = the child's inherited COW
//! pages + its own 512-page press; `mj=0` consistent with a
//! no-IO workload), the RUSAGE_CHILDREN attribution proven
//! by source order (the wait4 reap of usage_kid precedes the
//! getrusage(RUSAGE_CHILDREN) read which precedes the epm
//! fork -- only usage_kid's usage sits in the slot), the
//! -EPERM semantics correct for this kernel (do_prlimit's
//! `new_max > old_max` check refuses hard-limit raises
//! without CAP_SYS_RESOURCE -- the setuid(65534) child lost
//! the cap, `rc=-1` verbatim over the pipe), the cor {0,0}
//! read-back a real round-trip (setrlimit wrote, getrlimit
//! into a second struct read {0,0}), the emit-after-check
//! audit (thirteen of fourteen counted marks emit only
//! inside their own rc-gated branches with `w25rl fail
//! <stage>` + park on failure; `spn` is the exception --
//! F-2), the census discipline (fourteen `w25rl_<stage>`
//! counters increment on mark emission; the `fail` token
//! between prefix and stage makes needle aliasing
//! structurally impossible, zero fail-exclusion guards),
//! the frozen shared door (`w25-proc-uart.h` tops at
//! `w25_sc5`, untouched in the lane window; the
//! six-argument `w25_sc6` lives only in the lane-local
//! `w25-rlimit-uart.h`), the stage_span pin chains (the
//! loader mega-line carries the `Re-aim (w25-rlimit-rusage`
//! entry and the healed lib.rs arm row is complete and
//! newest-first), the pack byte-identical claim reproduced
//! live (init sha256 `31b8aa83..d58d3f`, cpio sha256
//! `687df9cd..c84702e9` -- both re-built by this review),
//! the merge scope (the lane side of `09c0a491f` carries
//! zero kernel/src/shared/libveridian bytes), and the
//! negative space (zero `w25rl fail`, zero panic/Oops/
//! BUG:/vec=0xd in the carrier).
//!
//! Five `defect_*` pins assert the corrected states and
//! stay expected-red until the heal surfaces land:
//!
//! - `defect_C_w25rl_rev1_stage_span_band` -- the union
//!   stage_span band is under-provisioned for the shipped
//!   member: the FEATURED union ELF re-measured on the
//!   merged tree by this review (agent.ld-linked, readelf
//!   per-segment page-span + 16 stack + DDENV -- the
//!   recorded carrier invocation passes
//!   `--features w22-virtio-console`) is 142 PT_LOAD pages
//!   (117+14+11) = demand 159, but the committed band
//!   `base: 3840, limit: 4046` is 158 slots. The staging
//!   belt (`stage >= spec.stage_span.limit` -> `[loader]
//!   staging overran declared span; denied`) refuses the
//!   159th page: as committed, the merge tip denies
//!   vmm_smoke staging -- the exact F-W25FP-REV-1 class
//!   (critical there, under-provisioned by 4; here by 1).
//!   The rlimit prov entry is doubly falsified: it claims
//!   "the fourteen w25rl census arms + `w25rl done` print
//!   grew the union ELF's first PT_LOAD one page
//!   (115 -> 116)" -- the identical delta the adjacent
//!   w25-memfd-seal entry already recorded (the real
//!   rlimit union delta is 116 -> 117) -- and it claims a
//!   "FEATURED union ELF re-measured on this tree" of 141
//!   PT_LOAD (116+14+11) = demand 158, which is the
//!   LANE-tip measure recorded verbatim as union fact;
//!   every sibling entry carries the "(lane measure
//!   recorded verbatim ...; union supersession re-derived
//!   at merge)" caveat and this one does not. Two later
//!   records on the new tip repeat the same class (the
//!   corr-w25-posix-timer entry's "140 PT_LOAD
//!   (115+14+11) = demand 157, band 3888..4045 HELD" and
//!   the integrator-union entry's "union tip demand 158
//!   (141 PT_LOAD) -> band 3888..4046 HELD" both assert a
//!   band that does not hold against the real demand 159).
//!   Integrator-owned, healed at merge per the ruling.
//!   FIXED: `limit: 4047` and the rlimit prov names the
//!   real delta/demand.
//! - `defect_m_w25rl_rev2_spn_mark_unconditional` -- the
//!   spn stage emits its counted census mark
//!   unconditionally: `w25rl spn map=<...> pg=<n>
//!   n=250000000 ok=1` prints `ok=1` as a format-string
//!   literal whatever the mmap answered (`map=` carries the
//!   verbatim rc, but a failed mmap still yields a counted
//!   mark claiming ok=1); it is the only stage with no
//!   `w25rl fail spn` path; the `all` aggregate hardcodes
//!   ` spn=1` while every sibling field derives from a
//!   `<stage>_ok`; and the `ok` AND-chain has no spn term
//!   at all (no spn_ok exists). Latent on the committed
//!   carrier (the mmap succeeded so no false mark emitted)
//!   but the emit-after-check contract the lane doc and
//!   TRACK-U row claim for every counted mark is violated.
//!   FIXED: the counted mark gated on the mmap verdict
//!   with a fail path, and the aggregate derives spn.
//! - `defect_n_w25rl_rev3_stray_prov_tail` -- the
//!   integrator heal `d6cb11ed9` restored the loader arm
//!   row (rlimit prov correctly first, newest-first) but
//!   the splice's off-by-one residue survives: the
//!   `init/src/pm_delegation.rs` arm row still carries a
//!   duplicated `Re-aim (w25-rlimit-rusage): arm holds
//!   5_260 ...` prov tail claiming a recount of loader's
//!   5_260 the pm row never had. Integrator-owned, dropped
//!   in the same heal. FIXED: the foreign row carries no
//!   rlimit prov.
//! - `defect_n_w25rl_rev4_unexercised_surface` -- the proof
//!   covers one getrlimit/setrlimit pair on RLIMIT_NOFILE
//!   at a symmetric {8,8} bound (soft==hard cannot isolate
//!   the soft-bound clause the claims name), one
//!   getrusage on SELF and CHILDREN, one CORE {0,0}
//!   round-trip, one priv-drop EPERM and one bad-resource
//!   EINVAL; the unexercised surface (prlimit64 nr 302 --
//!   the actual glibc door on modern systems; RUSAGE_THREAD
//!   -1; the other RLIMIT_* resources STACK/AS/CPU/FSIZE/
//!   DATA/NPROC/MSGQUEUE/NICE/RTPRIO/RTTIME/SIGPENDING/
//!   MEMLOCK/RSS; cur > max -EINVAL bound-order clause the
//!   uart.h contract names but no leg sends; soft < hard
//!   asymmetry; RLIM_INFINITY; EMFILE inheritance across
//!   fork; wait4's own rusage out-param) is named nowhere.
//!   FIXED: a claims surface enumerates it verbatim.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_rlimit_rusage.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-rlimit-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-rlimit-uart.h";
    const SHARED_UART: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-rlimit-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_RLIMIT_RUSAGE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-rlimit-rusage.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_rlimit_rusage.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-RLIMIT-RUSAGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-rlimit-rusage.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-rlimit-rusage/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-rlimit-rusage/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-rlimit-rusage/suite-failed-diff.txt";

    /// The self-union merge this lane reviews (plus the
    /// integrator heal `d6cb11ed9` on top).
    const MERGE: &str = "09c0a491f";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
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
    /// stage_span spec (the `base: 3840` spec's own row) --
    /// extracted, never quoted, so the semantic obligation
    /// survives any later union re-aim.
    fn live_stage_span_limit(loader: &str) -> String {
        let base = line_idx(loader, "base: 3840");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .map(|n| n.trim().to_string())
            })
            .next()
            .expect("no limit row after base: 3840")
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
        assert_eq!(log.lines().count(), 104_225, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "bebdad75c645da2dc8e6a9779545e6df3fa2c3871f19e8a85519df9db968f667",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains("bebdad75c645da2dc8e6a9779545e6df3fa2c3871f19e8a85519df9db968f667"));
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

    /// The fourteen-stage persona mark chain + the leg
    /// census, verbatim, at the carrier's own line numbers,
    /// in the claimed wire order. Every counted stage mark
    /// appears exactly once; the census prints exactly once;
    /// zero `w25rl fail` marks; the three uncounted hush
    /// marks ride the `w25nz` prefix.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let at = |n: usize, needle: &str| {
            let line = line_at(&log, n);
            assert!(line.contains(needle), "line {n} missing {needle:?}: {line}");
            n
        };
        let chain = [
            at(32945, "w25rl ini pid=1 ppid=0"),
            at(34223, "w25rl grl rc=0 cur=1024 max=4096 ok=1"),
            at(35369, "w25rl srl rc=0 cur=8 max=8 ok=1"),
            at(36558, "w25rl emf rc=-24 opn=5 nth=6 ok=1"),
            at(37968, "w25rl rst rc=0 cur=1024 max=4096 cls=5 ok=1"),
            at(44598, "w25rl spn map=ok pg=1024 n=250000000 ok=1"),
            at(
                46449,
                "w25rl rus rc=0 ut=25845006 st=9765861 mx=4096 mn=1028 mj=0 ok=1",
            ),
            at(49984, "w25rl kid pid=374 ok=1"),
            at(51152, "w25rl xit st=00000300 xst=3 ok=1"),
            at(
                52826,
                "w25rl ruc rc=0 ut=9318360 st=0 mx=6148 mn=514 mj=0 ok=1",
            ),
            at(53972, "w25rl cor rc=0 cur=0 max=0 ok=1"),
            at(55295, "w25rl epm rc=-1 st=00000500 xst=5 ok=1"),
            at(56397, "w25rl inv rc=-22 res=255 ok=1"),
            at(
                58754,
                "w25rl all grl=1 srl=1 emf=1 rst=1 spn=1 rus=1 kid=1 \
                 xit=1 ruc=1 cor=1 epm=1 inv=1 ok=1",
            ),
            at(
                104217,
                "w25rl done: ini=1 grl=1 srl=1 emf=1 rst=1 spn=1 rus=1 \
                 kid=1 xit=1 ruc=1 cor=1 epm=1 inv=1 all=1",
            ),
        ];
        for w in chain.windows(2) {
            assert!(w[0] < w[1], "wire order broken");
        }
        // Each counted persona mark emits exactly once.
        for needle in [
            "w25rl ini ",
            "w25rl grl ",
            "w25rl srl ",
            "w25rl emf ",
            "w25rl rst ",
            "w25rl spn ",
            "w25rl rus ",
            "w25rl kid ",
            "w25rl xit ",
            "w25rl ruc ",
            "w25rl cor ",
            "w25rl epm ",
            "w25rl inv ",
            "w25rl all ",
        ] {
            assert_eq!(
                log.matches(needle).count(),
                1,
                "mark {needle:?} not singleton"
            );
        }
        // The leg census prints exactly once (teardown);
        // zero fail marks anywhere; the hush marks stay on
        // the uncounted w25nz prefix.
        assert_eq!(log.matches("w25rl done:").count(), 1);
        assert_eq!(log.matches("w25rl fail").count(), 0);
        assert_eq!(log.matches("w25nz ").count(), 3);
        // Negative space: no kernel death or vec storm.
        for bad in ["panic", "Oops", "BUG:", "vec=0xd"] {
            assert_eq!(log.matches(bad).count(), 0, "carrier has {bad}");
        }
    }

    /// (a) The -EMFILE arithmetic is exact. srl pins
    /// RLIMIT_NOFILE {8,8}; stdio+console already hold fds
    /// 0..2 (init's own three descriptors), hush() closes
    /// both of its transient opens (printk-mute + ttyS0), so
    /// the emf loop's opens land fds 3..7 -- five successes
    /// (opn=5) and the SIXTH call (nth=6) answers the
    /// kernel's alloc_fd refusal -EMFILE (-24) verbatim.
    /// The mark's rc prints whatever the kernel answered.
    #[test]
    fn emfile_arithmetic_rederived() {
        let init = read_anchor(INIT_C);
        // The loop opens until refusal; nth = opn + 1; the
        // mark is gated on rc < 0 && opn >= 1.
        assert!(init.contains("rc = w25_open(\"/dev/null\""));
        assert!(init.contains("nth = opn + 1"));
        assert!(init.contains("emf_ok = rc < 0 && opn >= 1"));
        // hush() closes both transients -- the fd census is
        // honest (printk fd closed after the write; ttyS0 fd
        // closed unless it fell back to fd 0 = stdio).
        // hush() ends before w25_main; the helpers between them
        // (spin_cycles/rss_press/rusage_emit/usage_kid/epm_kid)
        // carry no w25_close, so this slice counts hush's two
        // transient closes only.
        let hush = &init
            .lines()
            .skip(line_idx(&init, "static void hush"))
            .take(line_idx(&init, "void w25_main") - line_idx(&init, "static void hush"))
            .collect::<String>();
        assert_eq!(hush.matches("w25_close").count(), 2);
        // The carrier fields are the re-derived arithmetic:
        // 3 held + 5 opened = 8 = the soft bound; the next
        // request is refused.
        let log = read_anchor(LOG);
        let line = line_at(&log, 36558);
        assert!(line.contains("emf rc=-24 opn=5 nth=6 ok=1"));
    }

    /// (b) The rusage fields are kernel-derived, not
    /// fabricated: rusage_emit prints the returned struct's
    /// own fields verbatim (ru_utime/ru_stime composed to
    /// microseconds, ru_maxrss, ru_minflt, ru_majflt), the
    /// `ok` bit derives from rc==0 plus nonzero fields, and
    /// a failed read rides `w25rl fail <stage>` -- never a
    /// fabricated mark. The observed values are consistent
    /// with the persona's own work: rus mx=4096KB is exactly
    /// the 1024-page rss_press (hiwater_rss samples only new
    /// faults -- the disclosed reason for the press), mn=1028
    /// is the press's 1024 minor faults plus ~4 others; the
    /// child's ruc mx=6148KB matches ~4 MiB of inherited COW
    /// pages plus its own 512-page press (2 MiB + stack).
    #[test]
    fn rusage_fields_derived_not_fabricated() {
        let init = read_anchor(INIT_C);
        // rusage_emit reads the kernel struct verbatim.
        let emit = &init
            .lines()
            .skip(line_idx(&init, "static void rusage_emit"))
            .take(
                line_idx(&init, "/* The usage child") - line_idx(&init, "static void rusage_emit"),
            )
            .collect::<String>();
        for needle in [
            "ru->ut_sec",
            "ru->st_sec",
            "ru->maxrss",
            "ru->minflt",
            "ru->majflt",
        ] {
            assert!(emit.contains(needle), "rusage_emit fabricates {needle}");
        }
        assert!(emit.contains("if (!ok)"));
        assert!(emit.contains("\"fail \""));
        // The child presses 2 MiB + spins 150M; the parent
        // presses 4 MiB + spins 250M -- the field magnitudes
        // in the carrier track the persona's own constants.
        assert!(init.contains("rss_press(2UL * 1024 * 1024"));
        assert!(init.contains("rss_press(4UL * 1024 * 1024"));
        assert!(init.contains("spin_cycles(150000000UL)"));
        assert!(init.contains("spin_cycles(250000000UL)"));
        let log = read_anchor(LOG);
        assert!(line_at(&log, 46449).contains("mx=4096"));
        assert!(line_at(&log, 44598).contains("pg=1024"));
        assert!(line_at(&log, 52826).contains("mx=6148"));
    }

    /// (c) RUSAGE_CHILDREN attributes the reaped child only:
    /// the wait4 reap of usage_kid precedes the
    /// getrusage(RUSAGE_CHILDREN) read, which precedes the
    /// epm fork -- at the read the only reaped child is
    /// usage_kid, so the fields are its usage (ut=9318360
    /// us for a 150M-iteration spin, mx=6148KB).
    #[test]
    fn rusage_children_attribution_ordering() {
        let init = read_anchor(INIT_C);
        let reap = line_idx(&init, "w25_wait4(c, &st, 0)");
        let ruc = line_idx(&init, "w25_getrusage(W25_RUSAGE_CHILDREN");
        let fork2 = line_idx(&init, "c2 = w25_fork()");
        assert!(reap < ruc && ruc < fork2, "attribution order broken");
        // The child path exits 3 via exit_group.
        assert!(init.contains("w25_exit_group(3)"));
        let log = read_anchor(LOG);
        // xit (reap) strictly before ruc (read).
        assert!(line_at(&log, 51152).contains("w25rl xit st=00000300 xst=3"));
        assert!(line_at(&log, 52826).contains("w25rl ruc rc=0"));
    }

    /// (d)+(e) The bound semantics are correct on this
    /// kernel: the epm child's setrlimit(RLIMIT_CORE, {1,1})
    /// against the inherited {0,0} is a hard-limit raise by
    /// a setuid(65534)'d process -- do_prlimit's
    /// `new_max > old_max` path answers -EPERM verbatim
    /// (rc=-1 over the pipe; exit 5 only on an enforced
    /// refusal), not a clamp and not -EINVAL. The cor leg is
    /// a real round-trip: setrlimit writes {0,0}, getrlimit
    /// reads a second struct back {0,0}; the field asserts
    /// gate on the read-back values, not the written ones.
    /// The inv leg's getrlimit(255) answers -EINVAL (-22) --
    /// resource >= RLIM_NLIMITS (16) names no real slot.
    #[test]
    fn eperm_inv_cor_semantics() {
        let init = read_anchor(INIT_C);
        // The child drops priv then raises a zeroed hard
        // bound; the verbatim rc rides the pipe; exit code
        // distinguishes enforced refusal (5) from
        // non-refusal (4).
        let kid = &init
            .lines()
            .skip(line_idx(&init, "static void epm_kid"))
            .take(line_idx(&init, "void w25_main") - line_idx(&init, "static void epm_kid"))
            .collect::<String>();
        assert!(kid.contains("w25_setuid(65534)"));
        assert!(kid.contains("rl.cur = 1"));
        assert!(kid.contains("rl.max = 1"));
        assert!(kid.contains("w25_write(rep_w, (const char *)&rc, 8)"));
        assert!(kid.contains("w25_exit_group(rc < 0 ? 5 : 4)"));
        // The parent's verdict needs all four: pipe read of
        // exactly 8 bytes, a negative child rc, a clean reap,
        // and exit status 5.
        assert!(init.contains("epm_ok = rc == 8 && kid_rc < 0 && exited && xst == 5"));
        // cor: two distinct structs -- the read-back is a
        // separate w25_rlimit, gated on both syscalls.
        assert!(init.contains("rc2 = w25_getrlimit(W25_RLIMIT_CORE, &rl2)"));
        assert!(init.contains("rl2.cur == 0 && rl2.max == 0"));
        let log = read_anchor(LOG);
        assert!(line_at(&log, 55295).contains("epm rc=-1 st=00000500 xst=5"));
        assert!(line_at(&log, 53972).contains("cor rc=0 cur=0 max=0"));
        assert!(line_at(&log, 56397).contains("inv rc=-22 res=255"));
    }

    /// (f) Emit-after-check audit: thirteen of fourteen
    /// counted marks emit only inside their own rc-gated
    /// success branches, each with a `w25rl fail <stage>`
    /// sibling (the `fail` token between prefix and stage
    /// makes needle aliasing structurally impossible) and
    /// park on hard failure; `epm`/`inv` continue after a
    /// fail mark but their `all` fields derive from
    /// epm_ok/inv_ok. The spn stage is the one violation --
    /// it emits unconditionally (F-2).
    #[test]
    fn emit_after_check_audit() {
        let init = read_anchor(INIT_C);
        for stage in ["grl", "srl", "emf", "rst", "xit", "cor", "epm", "inv"] {
            let mark = format!("\"veridian-ldd guest: w25rl {stage}");
            let fail = format!("w25rl fail {stage}");
            assert!(init.contains(&mark), "{stage} counted mark missing");
            assert!(init.contains(&fail), "{stage} fail path missing");
        }
        // rus/ruc ride rusage_emit's `fail ` insert.
        assert_eq!(init.matches("rusage_emit(&ln, \"rus\"").count(), 1);
        assert_eq!(init.matches("rusage_emit(&ln, \"ruc\"").count(), 1);
        // The fork/pipe aborts carry their own fail marks.
        for abort in ["w25rl fail frk", "w25rl fail fr2", "w25rl fail pip"] {
            assert!(init.contains(abort), "abort mark {abort} missing");
        }
        // The leg has zero fail-exclusion guards: the census
        // needles end in `w25rl <stage> ` with the stage
        // token directly after the prefix, so a `w25rl fail
        // <stage>` line can never satisfy a counted needle.
        let leg = read_anchor(LEG_RS);
        assert_eq!(leg.matches("w25rl fail").count(), 0);
    }

    /// Census discipline: fourteen `w25rl_<stage>` counters
    /// plus the `w25rl done:` print live in linux_leg.rs,
    /// each arm increments on mark emission, and the carrier
    /// recount is field-exact (all fourteen ==1). The spn
    /// arm counts an unconditional mark (F-2) -- the
    /// committed carrier is still honest because the mmap
    /// succeeded and the emitted mark was true.
    #[test]
    fn census_discipline_honest() {
        let leg = read_anchor(LEG_RS);
        for counter in [
            "w25rl_ini",
            "w25rl_grl",
            "w25rl_srl",
            "w25rl_emf",
            "w25rl_rst",
            "w25rl_spn",
            "w25rl_rus",
            "w25rl_kid",
            "w25rl_xit",
            "w25rl_ruc",
            "w25rl_cor",
            "w25rl_epm",
            "w25rl_inv",
            "w25rl_all",
        ] {
            assert!(leg.contains(counter), "census counter {counter} missing");
        }
        for needle in [
            "w25rl ini ",
            "w25rl grl ",
            "w25rl srl ",
            "w25rl emf ",
            "w25rl rst ",
            "w25rl spn ",
            "w25rl rus ",
            "w25rl kid ",
            "w25rl xit ",
            "w25rl ruc ",
            "w25rl cor ",
            "w25rl epm ",
            "w25rl inv ",
            "w25rl all ",
        ] {
            assert!(leg.contains(needle), "census needle {needle:?} missing");
        }
        assert!(leg.contains("w25rl done:"));
        let log = read_anchor(LOG);
        let census = line_at(&log, 104217);
        for f in [
            "ini=1", "grl=1", "srl=1", "emf=1", "rst=1", "spn=1", "rus=1", "kid=1", "xit=1",
            "ruc=1", "cor=1", "epm=1", "inv=1", "all=1",
        ] {
            assert!(census.contains(f), "census field {f} wrong");
        }
    }

    /// The frozen shared door is untouched: w25-proc-uart.h
    /// tops at `w25_sc5` and the lane commit did not modify
    /// it; the six-argument `w25_sc6` lives only in the
    /// lane-local w25-rlimit-uart.h (needed for mmap's six
    /// register arguments).
    #[test]
    fn frozen_door_sc6_lane_local() {
        let shared = read_anchor(SHARED_UART);
        assert!(shared.contains("w25_sc5"));
        assert!(
            !shared.contains("w25_sc6"),
            "shared door grew a sixth-arg door -- freeze broken"
        );
        let uart = read_anchor(UART_H);
        assert!(uart.contains("w25_sc6"));
        assert!(uart.contains("w25-proc-uart.h"));
        // The lane commit itself never touched the shared
        // door.
        let lane_diff = git_out(&[
            "diff",
            "--name-only",
            "94758becd^..94758becd",
            "--",
            SHARED_UART,
        ]);
        assert!(lane_diff.trim().is_empty(), "lane touched the shared door");
    }

    /// (h) Both stage_span pin chains carry the rlimit
    /// entry: the loader mega-line names `Re-aim
    /// (w25-rlimit-rusage` and the healed lib.rs arm row is
    /// complete and newest-first (rlimit prov first, then
    /// memfd, then dns -- the splice off-by-one was healed).
    /// The entry's recorded numbers are falsified -- that is
    /// F-1, asserted by defect_C; this pin binds only the
    /// chain structure so it stays true through the heal.
    #[test]
    fn stage_span_chain_honest() {
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("base: 3840"));
        assert!(loader.contains("Re-aim (w25-rlimit-rusage"));
        assert!(loader.contains("Re-aim (w25-memfd-seal"));
        // The live limit parses; the integrator heal re-aims
        // it to the union's real demand (F-1).
        let limit: usize = live_stage_span_limit(&loader)
            .parse()
            .expect("stage_span limit parses");
        assert!(
            limit >= 4046,
            "stage_span limit {limit} below the reviewed 4046"
        );
        let lib = read_anchor(LIB_RS);
        let row = lib
            .lines()
            .find(|l| l.contains("\"init/src/loader.rs\" =>"))
            .expect("loader arm row");
        let rl = row
            .find("Re-aim (w25-rlimit-rusage")
            .expect("rlimit prov missing");
        let md = row
            .find("Re-aim (w25-memfd-seal")
            .expect("memfd prov missing");
        let dr = row
            .find("Re-aim (w25-dns-resolve")
            .expect("dns prov missing");
        assert!(rl < md && md < dr, "arm row prov chain not newest-first");
    }

    /// (i) The byte-identical pack claim reproduces: the
    /// lane sidecar records init sha256 `31b8aa83..d58d3f`
    /// and cpio sha256 `687df9cd..c84702e9`; this review
    /// rebuilt both on the merged tree and reproduced the
    /// pair verbatim (transcript in evidence-slices.log).
    #[test]
    fn pack_reproduced_verbatim() {
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("31b8aa8352e40189d2f42fc0227c050e6ee58b5298308d28508ddc233cd58d3f")
        );
        assert!(
            sidecar.contains("687df9cdf0d5b05b474de308514f978594dbcd58afa034007d21b991c84702e9")
        );
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("w25-rlimit-init") || pack.contains("w25rl"));
    }

    /// The merged surface is intact: the impl pin file
    /// carries exactly nine `#[test]`s (the TRACK-U row's
    /// "9 tests" claim is honest), the impl TRACK-U row is
    /// a singleton, and the lane side of the self-union
    /// merge carries zero kernel/src/shared/libveridian
    /// bytes.
    #[test]
    fn impl_surface_and_merge_scope() {
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(pin.matches("#[test]").count(), 9, "impl pin count drifted");
        let tracker = read_anchor(TRACKER);
        let rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-rlimit-rusage |"))
            .collect();
        assert_eq!(rows.len(), 1, "impl TRACK-U row not singleton");
        assert!(rows[0].contains("w25rl all"));
        // Lane-side merge diff: zero frozen-dir bytes.
        let lane_side = git_out(&[
            "diff",
            "--name-only",
            &format!("{MERGE}^2..{MERGE}"),
            "--",
            "kernel/src",
            "shared",
            "libveridian",
        ]);
        assert!(lane_side.trim().is_empty(), "lane side touched frozen dirs");
        // The lane's init/ touch is only the stage_span
        // re-aim surface (init/src/loader.rs), as TRACK-U
        // claims.
        let init_diff = git_out(&[
            "diff",
            "--name-only",
            &format!("{MERGE}^2..{MERGE}"),
            "--",
            "init",
        ]);
        assert_eq!(init_diff.trim(), "init/src/loader.rs");
    }

    /// The persona's syscall wiring rides the lane-local
    /// door: the rlimit-uart header declares the verified
    /// x86_64 numbers (getrlimit 97, getrusage 98, setuid
    /// 105, setrlimit 160, mmap 9) over the shared raw door,
    /// and init.c's stage order matches the carrier's wire
    /// order ini < grl < srl < emf < rst < spn < rus < kid
    /// < xit < ruc < cor < epm < inv < all.
    #[test]
    fn persona_wiring_intact() {
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_getrlimit  97",
            "W25_SYS_getrusage  98",
            "W25_SYS_setuid    105",
            "W25_SYS_setrlimit 160",
            "W25_SYS_mmap       9",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle:?}");
        }
        let init = read_anchor(INIT_C);
        let order = [
            line_idx(&init, "w25rl ini pid="),
            line_idx(&init, "w25rl grl rc=0"),
            line_idx(&init, "w25rl srl rc=0"),
            line_idx(&init, "w25rl emf rc="),
            line_idx(&init, "w25rl rst rc=0"),
            line_idx(&init, "w25rl spn map="),
            line_idx(&init, "rusage_emit(&ln, \"rus\""),
            line_idx(&init, "w25rl kid pid="),
            line_idx(&init, "w25rl xit"),
            line_idx(&init, "rusage_emit(&ln, \"ruc\""),
            line_idx(&init, "w25rl cor"),
            line_idx(&init, "w25rl epm"),
            line_idx(&init, "w25rl inv rc="),
            line_idx(&init, "w25rl all grl="),
        ];
        for w in order.windows(2) {
            assert!(w[0] < w[1], "persona stage order broken");
        }
    }

    /// Review bookkeeping: this pin module's own admits --
    /// the END decl (or its successor hatch), the sorted
    /// MODS insert, the pair-adjacent ROWS insert, the
    /// singleton TRACK-U rev row, the gitignore negations,
    /// US-ASCII on every authored file, and the evidence
    /// files on disk.
    #[test]
    fn review_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_rlimit_rusage;"
                || successor_admits(last_mod.trim()),
            "r_rev_w25_rlimit_rusage must be the lib.rs END decl or a successor"
        );
        assert!(lib.contains("\"r_rev_w25_rlimit_rusage\""));
        assert!(lib.contains("\"| w25-rlimit-rusage-rev |\""));
        // Sorted MODS insert: r_rev_w25_ptrace <
        // r_rev_w25_rlimit_rusage < r_rev_w25_rtc_wallclock.
        let prev = line_idx(&lib, "\"r_rev_w25_ptrace\"");
        let mine = line_idx(&lib, "\"r_rev_w25_rlimit_rusage\"");
        let next = line_idx(&lib, "\"r_rev_w25_rtc_wallclock\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: | w25-rlimit-rusage | then
        // | w25-rlimit-rusage-rev | then | w25-rtc-wallclock |.
        let impl_row = line_idx(&lib, "\"| w25-rlimit-rusage |\"");
        let rev_row = line_idx(&lib, "\"| w25-rlimit-rusage-rev |\"");
        let rtc_row = line_idx(&lib, "\"| w25-rtc-wallclock |\"");
        assert!(
            impl_row < rev_row && rev_row < rtc_row,
            "ROWS insert not pair-adjacent"
        );
        // TRACK-U singleton rev row after the impl row.
        let tracker = read_anchor(TRACKER);
        let rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-rlimit-rusage-rev |"))
            .collect();
        assert_eq!(rows.len(), 1, "rev row not singleton");
        let rev_pos = tracker.find("| w25-rlimit-rusage-rev |").unwrap();
        let impl_pos = tracker.find("| w25-rlimit-rusage |").unwrap();
        assert!(rev_pos > impl_pos, "rev row must follow the impl row");
        // gitignore negations for the evidence dir.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-rlimit-rusage/**/*.log"),
            "gitignore missing .log negation"
        );
        assert!(
            gi.contains("!kernel/logs/rev-w25-rlimit-rusage/**/*.txt"),
            "gitignore missing .txt negation"
        );
        // Every authored file exists and is US-ASCII.
        for f in [SELF_RS, REVIEW_DOC, SIDECAR, EVIDENCE, AUDIT, DIFF] {
            let p = anchor_path(f);
            assert!(p.exists(), "missing authored file {f}");
            let bytes = std::fs::read(&p).expect("read authored file");
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-US-ASCII byte in {f}"
            );
        }
        // The review doc names the verdict + all five F-ids.
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25RL-REV-1",
            "F-W25RL-REV-2",
            "F-W25RL-REV-3",
            "F-W25RL-REV-4",
            "F-W25RL-REV-5",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // --- B. defect pins: assert the FIXED states.
    //        Expected-red until the heal/corr surfaces land.

    /// F-W25RL-REV-1 (C, integrator-owned, healed at merge):
    /// the committed band `base: 3840, limit: 4046` is 158
    /// slots but the merged FEATURED union ELF measures 142
    /// PT_LOAD pages (117+14+11 by the kernel's own
    /// elf_load_pages formula on the recorded
    /// `--features w22-virtio-console` build) + 16 stack +
    /// DDENV = demand 159 -- the staging belt
    /// (`stage >= spec.stage_span.limit`) denies the 159th
    /// page, so the merge tip refuses vmm_smoke staging.
    /// The rlimit prov entry claims the union ELF grew
    /// "115 -> 116" -- verbatim the memfd-seal entry's own
    /// delta (the real rlimit union delta is 116 -> 117) --
    /// and records the lane-tip 141/158 measure as a
    /// "re-measured on this tree" union fact with no
    /// supersession caveat. FIXED: `limit: 4047` (3888..4047
    /// = 159 slots) and the rlimit prov names the real
    /// numbers -- this pin passes when the heal lands.
    #[test]
    fn defect_C_w25rl_rev1_stage_span_band() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("limit: 4096"),
            "stage_span band still under-covers the union demand \
             (158 slots vs the measured demand 159)"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1420): limit: 4047->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        // The rlimit prov entry must stop asserting the
        // lane-tip measure as union fact.
        let at = loader
            .find("Re-aim (w25-rlimit-rusage")
            .expect("rlimit prov entry missing");
        let entry = &loader[at..(at + 800).min(loader.len())];
        assert!(
            entry.contains("demand 159") || !entry.contains("demand 158"),
            "rlimit prov still records the lane-tip 141/158 \
             measure as union truth"
        );
        assert!(
            entry.contains("117") || !entry.contains("115 -> 116"),
            "rlimit prov still claims the 115 -> 116 delta that \
             belongs to the memfd-seal entry"
        );
    }

    /// F-W25RL-REV-2 (m): the spn stage emits its counted
    /// census mark unconditionally -- `n=250000000 ok=1` is a
    /// format-string literal, so a failed mmap would still
    /// emit a counted `w25rl spn ... ok=1`; it is the only
    /// counted stage with no `w25rl fail spn` path; the `all`
    /// line hardcodes ` spn=1` while every sibling field
    /// derives from its stage's ok bit; and the aggregate
    /// `ok` AND-chain has no spn term at all. The committed
    /// carrier is honest (the mmap succeeded) but the
    /// counted-mark contract is violated. FIXED: the spn
    /// counted mark gated on the mmap verdict with a fail
    /// path, and `all` derives spn like its siblings.
    #[test]
    fn defect_m_w25rl_rev2_spn_mark_unconditional() {
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25rl fail spn"),
            "spn still has no fail path -- the counted mark emits \
             unconditionally"
        );
        assert!(
            !init.contains("n=250000000 ok=1"),
            "spn counted mark still hardcodes the ok=1 literal"
        );
        assert!(
            !init.contains("\" spn=1 rus=\""),
            "the all aggregate still hardcodes spn=1"
        );
        // Re-anchor: the committed truth the fix rides -- the
        // leg does mmap a 4 MiB region and spin, and the
        // census arm counts `w25rl spn ` emissions.
        assert!(init.contains("rss_press(4UL * 1024 * 1024"));
        assert!(init.contains("spin_cycles(250000000UL)"));
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("w25rl spn "));
    }

    /// F-W25RL-REV-3 (n, integrator-owned, healed at merge):
    /// the healed loader arm row carries the rlimit prov
    /// first (newest-first, correct) but the splice residue
    /// survives on the foreign `init/src/pm_delegation.rs`
    /// arm row -- a duplicated `Re-aim (w25-rlimit-rusage):
    /// arm holds 5_260 ...` tail claiming a loader recount
    /// the pm row never performed. FIXED: the pm_delegation
    /// row carries no rlimit prov.
    #[test]
    fn defect_n_w25rl_rev3_stray_prov_tail() {
        let lib = read_anchor(LIB_RS);
        let pm_row = lib
            .lines()
            .find(|l| l.contains("\"init/src/pm_delegation.rs\""))
            .expect("pm_delegation arm row");
        assert!(
            !pm_row.contains("Re-aim (w25-rlimit-rusage"),
            "stray rlimit prov tail still on the pm_delegation arm row"
        );
        // Re-anchor: the loader arm row keeps its own rlimit
        // prov (the healed position).
        let ld_row = lib
            .lines()
            .find(|l| l.contains("\"init/src/loader.rs\" =>"))
            .expect("loader arm row");
        assert!(ld_row.contains("Re-aim (w25-rlimit-rusage"));
    }

    /// F-W25RL-REV-4 (n): the unexercised surface is named
    /// nowhere -- prlimit64 (nr 302, the actual glibc door),
    /// RUSAGE_THREAD, the other RLIMIT_* resources, the
    /// `cur > max is -EINVAL` bound-order clause the uart.h
    /// contract names but no leg sends, soft < hard
    /// asymmetry ({8,8} cannot isolate it), RLIM_INFINITY,
    /// EMFILE inheritance across fork, wait4's own rusage
    /// out-param. FIXED: a claims surface enumerates it.
    #[test]
    fn defect_n_w25rl_rev4_unexercised_surface() {
        let doc = read_anchor(LANE_DOC);
        for op in [
            "prlimit64",
            "RUSAGE_THREAD",
            "RLIMIT_STACK",
            "RLIM_INFINITY",
        ] {
            assert!(
                doc.contains(op),
                "lane doc still omits the unexercised surface \
                 ({op} unmentioned)"
            );
        }
    }

    /// F-W25RL-REV-5 (n): the sidecar's carrier record
    /// claims `lines: 104,227` but the committed carrier is
    /// 104,225 lines (wc -l; the same record's own tail
    /// cites :104225 as the final line) -- the count is
    /// falsified by two on a claims surface. FIXED: the
    /// sidecar records the true 104,225.
    #[test]
    fn defect_n_w25rl_rev5_sidecar_line_count() {
        let cmd = read_anchor(LOG_CMD);
        assert!(
            !cmd.contains("lines: 104,227"),
            "sidecar still records the falsified 104,227 line count"
        );
        assert!(
            cmd.contains("lines: 104,225"),
            "sidecar must record the true carrier line count"
        );
    }
}
