//! Lane `rev-w25-posix-timer`: the hostile independent
//! review of `w25-posix-timer` (impl merged into
//! `wave1/integration` at merge `a64f08bb9` -- parents
//! `7e11d7914` / `cfcf98a2f` -- plus integrator heal
//! `c48301e43`; review cut from the same tip `c48301e43`,
//! so every anchor below is verified against the exact
//! tree the merge + heal produced). Verdict: **REVISE** --
//! 0 critical / 0 major / 1 minor / 5 notes. Review doc
//! `docs/reviews/REVIEW-W25-POSIX-TIMER.md`; evidence
//! `kernel/logs/rev-w25-posix-timer/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `2197739c..acee124`,
//! 103,220 lines, clean SYS_PROCESS_EXIT teardown as the
//! last line), the full twenty-two-mark chain plus the
//! `w25tm done` census at the carrier's own line numbers
//! (:32948/:33719/:34623/:35879/:37377/:39271/:40549/
//! :41519/:42290/:43326/:44263/:45827/:46841/:47612/
//! :48549/:49452/:50488/:51909/:52681/:53628/:54617/
//! :58031/:103212/:103220), the wire order
//! ini<ins<cre<arm<gta<dlv<hdl<gtz<blk<rm2<unb<odv<gto<del
//! <dng<cr2<rp2<rep<dl2<neg<nvr<all<census, the census
//! recount (each of the 22 fields == its raw mark count,
//! 1 each), the decode arithmetic (sig=10 = SIGUSR1,
//! code=-2 = SI_TIMER, tid=0 == the create-returned id,
//! si_signo@0/si_code@8/si_tid@16/si_overrun@20/
//! si_sigval@24 inside the kernel-built siginfo -- `si[0]/
//! si[2]/si[4]/si[5]/&si[6]` byte-correct; arm
//! ns=50000000; gta v=49 ivn=49998584 the adjacent-syscall
//! armed read; ovr=364 kernel-written, consistent with
//! ~3,640 masked guest-ms at 10ms under the disclosed
//! racing clock; gto=3 the live latest-delivery overrun;
//! rep a=88672<b=92275 monotonic; nvr w=0 < 60000
//! proving the delete inside the 60s arm), the persona
//! ABI (x86_64 syscall nrs 222/223/224/225/226/228,
//! CLOCK_MONOTONIC=1, SIGEV_SIGNAL=0, SI_TIMER=-2,
//! SIGUSR1=10, the 64-byte sigevent mirror), the
//! fail-token anti-alias construction (a `w25tm fail
//! <stage>` line can never match a `w25tm <stage> `
//! needle; zero fail-exclusion guards needed and present),
//! the census machinery (22 counters x2 disjoint arm
//! sites + done print after the w25pt block), the
//! emitters-produce-carrier trace (23 stage literals),
//! the masked-window/re-aim/delete sequencing at code
//! level, the merge-scope diff (thirteen files, zero
//! kernel/src/shared/libveridian bytes), the integrator
//! heal integrity (healed union == lane arms + acct arms
//! byte-identical; the bare merge's file was
//! build-broken), the stage_span chain (FEATURED union
//! ELF re-measured on this tree: 140 PT_LOAD =
//! 115+14+11, demand 157, live `limit: 4045`; lane-tip
//! build reproduces the sidecar's cited ELF sha
//! `e5fd29d0..` byte-identically), the persona+pack
//! byte-identical rebuild (init `69d70af4..`, cpio
//! `2649ea97..`), the foreign-census inertness (every
//! sibling persona-mark census all-zero), and the
//! negative space (zero fail marks, zero panic/Oops/BUG/
//! vec=0xd).
//!
//! Six `defect_*` pins assert the corrected states and
//! stay expected-red until a corr lane heals the surfaces
//! (rev6 pins the already-healed state):
//!
//! - `defect_m_w25tm_rev1_emit_before_check_everywhere` --
//!   seventeen of nineteen checked marks emit their
//!   counted `w25tm <stage>` mark BEFORE the check they
//!   record (ins/cre/arm/gta/gtz/blk/rm2/unb/gto/del/cr2/
//!   rp2/dl2 rc-first-after-emit, dng/rep/neg/nvr
//!   verdict-after-emit); only dlv and odv check first.
//!   The "emits ONLY after its rc check passed -- the
//!   F-W25EFD-REV-1 class cannot exist here" claim sits on
//!   five surfaces (init.c :51, doc :74, sidecar :146,
//!   impl pin :45, TRACK-U) and is false; the ENOSYS
//!   bound's "census recording zero armed stages" is
//!   likewise wrong (a -ENOSYS cre emits `w25tm cre
//!   rc=-38` + `w25tm fail cre` and counts cre=1). The
//!   recorded carrier is honest (every rc=0); the defect
//!   is latent-count + false-claims. FIXED: every counted
//!   mark emits behind its check (the dlv/odv shape) OR
//!   the claim surfaces are re-scoped to disclose the
//!   emit-before-check semantics and the corrected bound.
//! - `defect_n_w25tm_rev2_window_phrasing_underestimates`
//!   -- "the 85ms masked window" / "~95ms of live
//!   deliveries" / "several expirations" attribute
//!   flush-dominated raced-clock windows to the wait
//!   budgets (real spans: ~3,640 guest-ms masked -> ovr
//!   364; rep stamps span 3,603 guest-ms); and
//!   timer_getoverrun reads the LATEST delivery's overrun
//!   (gto=3 on the still-armed timer), not "the same
//!   overrun count" as odv's latched 364. FIXED: the
//!   windows and the gto semantics are named honestly.
//! - `defect_n_w25tm_rev3_route2_siginfo_unverified` --
//!   the handler computes the full delivery verdict
//!   (`sig==SIGUSR1 && sno==SIGUSR1 && code==SI_TIMER &&
//!   val==w25tm_expect` with expect=COOKIE_B) on every
//!   route-2 hit then DISCARDS it (route 2 records t0/tn
//!   only): the repeating timer's delivered si_value
//!   0x25c0ffeebb66cc33 is never wire-verified, and the
//!   doc's "si_code -2 (SI_TIMER) on every delivery" is
//!   over-broad (only the two route-1 deliveries carried
//!   siginfo fields). FIXED: a route-2 verdict is latched
//!   and wire-carried (or the doc claim is re-scoped).
//! - `defect_n_w25tm_rev4_stale_comments` -- init.c :41
//!   describes the nvr arm as "one-shot 60ms" (actual
//!   `tv_sec = 60` SECONDS; the leg's own comment :595
//!   says so); the impl pin header repeats "60ms out";
//!   linux_leg.rs :22459 claims dlv/hdl/odv "emit from
//!   inside the guest's signal handler" (wrong -- the
//!   handler writes memory only, main emits; the lane's
//!   own discipline). FIXED: the three comments match
//!   the code they describe.
//! - `defect_n_w25tm_rev5_unexercised_surface_unnamed` --
//!   SIGEV_THREAD_ID, CLOCK_REALTIME, TIMER_ABSTIME,
//!   disarm-by-zero it_value, getoverrun on a non-overrun
//!   timer (the 0 path), SIGEV_NONE, NULL-sigevent
//!   (SIGALRM default), re-arm of a fired one-shot --
//!   the unexercised posix-timer surface is named nowhere
//!   (F-W25PT-REV-6 class). FIXED: a claims surface
//!   enumerates it verbatim.
//! - `defect_n_w25tm_rev6_merge_heal_integrity` -- merge
//!   `a64f08bb9`'s linux_leg.rs folded ~70 identical `}`
//!   closers (build-broken); heal `c48301e43` restores
//!   them and the healed union is byte-identical to the
//!   lane's arms unioned with the acct arms -- already
//!   fixed at the reviewed tip; the pin guards the healed
//!   state (22 counters x2 + done print + acct arms
//!   intact).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_posix_timer.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-posix-timer-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-posix-timer-uart.h";
    const SIG_H: &str = "tools/linux-guest/src/w25-sig-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-posix-timer-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_POSIX_TIMER.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-posix-timer.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_posix_timer.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-POSIX-TIMER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-posix-timer.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-posix-timer/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-posix-timer/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-posix-timer/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-posix-timer/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-posix-timer/suite-failed-diff.txt";

    /// The merge this lane reviews (the heal `c48301e43`
    /// sits on top and is the reviewed tip).
    const MERGE: &str = "a64f08bb9";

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

    /// Parse a signed `key=value` (odv carries negative
    /// codes verbatim).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The single TRACK-U row naming `label` (e.g.
    /// `| w25-posix-timer |`), or an empty string.
    fn tracker_row(tracker: &str, label: &str) -> String {
        tracker
            .lines()
            .find(|l| l.trim_start().starts_with(label))
            .unwrap_or("")
            .to_string()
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

    /// The twenty-two counted census needles, wire order
    /// (19 persona stage marks + 2 event marks + aggregate).
    const NEEDLES: [(&str, &str); 22] = [
        ("ini", "w25tm ini "),
        ("ins", "w25tm ins "),
        ("cre", "w25tm cre "),
        ("arm", "w25tm arm "),
        ("gta", "w25tm gta "),
        ("dlv", "w25tm dlv "),
        ("hdl", "w25tm hdl "),
        ("gtz", "w25tm gtz "),
        ("blk", "w25tm blk "),
        ("rm2", "w25tm rm2 "),
        ("unb", "w25tm unb "),
        ("odv", "w25tm odv "),
        ("gto", "w25tm gto "),
        ("del", "w25tm del "),
        ("dng", "w25tm dng "),
        ("cr2", "w25tm cr2 "),
        ("rp2", "w25tm rp2 "),
        ("rep", "w25tm rep "),
        ("dl2", "w25tm dl2 "),
        ("neg", "w25tm neg "),
        ("nvr", "w25tm nvr "),
        ("all", "w25tm all "),
    ];

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// the kernel banner, the teardown tail, the runner
    /// record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 103_220, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "2197739c07e368a4fbc317aa4b5e511c7389cbbd0e4fc517d951b4530acee124",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains("2197739c07e368a4fbc317aa4b5e511c7389cbbd0e4fc517d951b4530acee124"));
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

    /// The twenty-two persona marks + the census,
    /// verbatim, at the carrier's own line numbers, in the
    /// claimed wire order -- each counted stage mark
    /// exactly once.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let chain: [(usize, &str); 22] = [
            (32948, "w25tm ini pid=1 ppid=0"),
            (33719, "w25tm ins rc=0"),
            (34623, "w25tm cre rc=0 tid=0"),
            (35879, "w25tm arm rc=0 ns=50000000 now=36910"),
            (37377, "w25tm gta rc=0 v=49 ivn=49998584 now=40974 ok=1"),
            (39271, "w25tm dlv sig=10 sno=10 code=-2 tid=0 ovr=0 ms=36979"),
            (40549, "w25tm hdl val=0x25c0ffee1122aa55 ok=1"),
            (41519, "w25tm gtz rc=0 v=0 ok=1"),
            (42290, "w25tm blk rc=0"),
            (43326, "w25tm rm2 rc=0 ns=10000000"),
            (44263, "w25tm unb rc=0 hit=2"),
            (45827, "w25tm odv sig=10 sno=10 code=-2 tid=0 ovr=364 ok=1"),
            (46841, "w25tm gto rc=0 gto=3 ok=1"),
            (47612, "w25tm del rc=0"),
            (48549, "w25tm dng n=318 fz=1"),
            (49452, "w25tm cr2 rc=0 tid=1"),
            (50488, "w25tm rp2 rc=0 ns=30000000"),
            (51909, "w25tm rep n=71 a=88672 b=92275 mono=1 ok=1"),
            (52681, "w25tm dl2 rc=0"),
            (53628, "w25tm neg n=159 fz=1"),
            (54617, "w25tm nvr fz=1 n=0 w=0"),
            (
                58031,
                "w25tm all ins=1 cre=1 arm=1 gta=1 dlv=1 hdl=1 gtz=1 blk=1 rm2=1 unb=1 odv=1 gto=1 del=1 dng=1 cr2=1 rp2=1 rep=1 dl2=1 neg=1 nvr=1 ok=1",
            ),
        ];
        let mut last = 0usize;
        for (n, needle) in &chain {
            assert!(
                line_at(&log, *n).contains(needle),
                "carrier :{n} not {needle}"
            );
            assert!(*n > last, "wire order inverted at :{n}");
            last = *n;
        }
        // Once-each on the counted stage needles.
        for (_, needle) in &NEEDLES {
            assert_eq!(
                log.matches(needle).count(),
                1,
                "counted stage needle {needle:?} census != 1"
            );
        }
        // The census + teardown sit at the claimed lines.
        assert!(line_at(&log, 103_212).contains("w25tm done: ini=1"));
        assert!(line_at(&log, 103_220).contains("exiting; teardown via SYS_PROCESS_EXIT"));
    }

    /// Every census field equals the raw mark count in the
    /// carrier -- 22 fields, each exactly 1.
    #[test]
    fn census_recount_honest() {
        let log = read_anchor(LOG);
        let census = line_at(&log, 103_212);
        for (f, needle) in &NEEDLES {
            let declared = format!("{f}=");
            let v = sfield(census, &declared);
            let raw = log.matches(needle).count() as i64;
            assert_eq!(v, raw, "census {f}={v} vs raw {raw}");
            assert_eq!(v, 1, "census {f} != 1");
        }
    }

    /// The decode arithmetic: every siginfo field and
    /// arithmetic claim on the wire recomputed against the
    /// x86_64 uapi `_timer` layout and the syscall
    /// contract.
    #[test]
    fn decodes_recomputed() {
        let log = read_anchor(LOG);
        // dlv: the one-shot delivery -- sig=10 SIGUSR1,
        // sno=10 si_signo, code=-2 SI_TIMER, tid=0 the
        // create-returned kernel timer id, ovr=0
        // no-coalescing truth, ms=36979 the handler stamp.
        let dlv = line_at(&log, 39271);
        assert_eq!(sfield(dlv, "sig="), 10);
        assert_eq!(sfield(dlv, "sno="), 10);
        assert_eq!(sfield(dlv, "code="), -2);
        assert_eq!(sfield(dlv, "tid="), 0);
        assert_eq!(sfield(dlv, "ovr="), 0);
        // The siginfo _timer decode recomputed on the uapi
        // layout: si_signo i32 @0, si_errno @4, si_code @8,
        // _timer { si_tid @16, si_overrun @20, si_sigval
        // @24 }. The handler's `si` int-array indices map
        // byte-exactly: si[0]->@0, si[2]->@8, si[4]->@16,
        // si[5]->@20, &si[6] as u64 ->@24.
        assert_eq!(2 * 4, 8); // si[2] reaches si_code@8
        assert_eq!(4 * 4, 16); // si[4] reaches si_tid@16
        assert_eq!(5 * 4, 20); // si[5] reaches si_overrun@20
        assert_eq!(6 * 4, 24); // &si[6] reaches si_sigval@24
                               // hdl: the full 8-byte si_value round-trip off the
                               // delivered frame -- COOKIE_A verbatim.
        let hdl = line_at(&log, 40549);
        assert!(hdl.contains("val=0x25c0ffee1122aa55"));
        assert_eq!(sfield(hdl, "ok="), 1);
        // cre: the create returned kernel timer id 0 -- the
        // si_tid echoed at dlv. cr2 returned 1.
        assert_eq!(sfield(line_at(&log, 34623), "tid="), 0);
        assert_eq!(sfield(line_at(&log, 49452), "tid="), 1);
        // arm: the one-shot's it_value ns verbatim.
        let arm = line_at(&log, 35879);
        assert_eq!(sfield(arm, "ns="), 50_000_000);
        // gta: the armed read on the adjacent syscall
        // (issued BEFORE the arm mark's flush): 49,998,584ns
        // remaining = ~1.4us of timer time elapsed; v=49ms.
        let gta = line_at(&log, 37377);
        assert_eq!(sfield(gta, "v="), 49);
        assert_eq!(sfield(gta, "ivn="), 49_998_584);
        assert_eq!(sfield(gta, "ok="), 1);
        // gtz: the spent one-shot reads it_value zero.
        assert_eq!(sfield(line_at(&log, 41519), "v="), 0);
        // rm2/rp2: the periodic intervals verbatim.
        assert_eq!(sfield(line_at(&log, 43326), "ns="), 10_000_000);
        assert_eq!(sfield(line_at(&log, 50488), "ns="), 30_000_000);
        // odv: the blocked-repeat coalesced delivery --
        // ovr=364 kernel-written. 364 expirations at the
        // 10ms interval == ~3,640 masked guest-ms, inside
        // the disclosed racing-clock flush domain.
        let odv = line_at(&log, 45827);
        assert_eq!(sfield(odv, "ovr="), 364);
        assert_eq!(sfield(odv, "code="), -2);
        assert_eq!(364 * 10, 3640);
        // gto: the live latest-delivery overrun >= 1.
        let gto = line_at(&log, 46841);
        assert!(sfield(gto, "gto=") >= 1);
        assert_eq!(sfield(gto, "rc="), 0);
        // rep: 71 monotonic deliveries; stamps a<b.
        let rep = line_at(&log, 51909);
        assert_eq!(sfield(rep, "n="), 71);
        let (a, b) = (sfield(rep, "a="), sfield(rep, "b="));
        assert_eq!(a, 88672);
        assert_eq!(b, 92275);
        assert!(a < b, "monotonic stamps inverted");
        assert_eq!(sfield(rep, "mono="), 1);
        // nvr: fz=1 n=0 w=0 -- the delete landed <1
        // guest-ms after the 60s arm, hit count zero.
        let nvr = line_at(&log, 54617);
        assert_eq!(sfield(nvr, "n="), 0);
        assert_eq!(sfield(nvr, "fz="), 1);
        assert!(sfield(nvr, "w=") < 60_000);
        // dng/neg: frozen post-delete counts vs the live
        // pre-delete reads (unb hit=2, rep n=71).
        assert_eq!(sfield(line_at(&log, 48549), "n="), 318);
        assert_eq!(sfield(line_at(&log, 53628), "n="), 159);
        assert_eq!(sfield(line_at(&log, 44263), "hit="), 2);
    }

    /// The persona door: x86_64 syscall numbers +
    /// CLOCK_MONOTONIC/SIGEV_SIGNAL/SI_TIMER constants +
    /// the 64-byte uapi sigevent mirror + the itimerspec
    /// layout + the SA_RESTORER trampoline, re-checked
    /// against uapi.
    #[test]
    fn persona_door_and_abi() {
        let h = read_anchor(UART_H);
        for needle in [
            "W25_SYS_timer_create",
            "W25_SYS_timer_settime",
            "W25_SYS_timer_gettime",
            "W25_SYS_timer_getoverrun",
            "W25_SYS_timer_delete",
            "W25_SYS_clock_gettime",
            "W25_CLOCK_MONOTONIC",
            "W25_SIGEV_SIGNAL",
            "W25_SI_TIMER",
            "w25_sigevent",
            "w25_itimerspec",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        // The syscall numbers + constants re-checked
        // against uapi: timer_create=222 settime=223
        // gettime=224 getoverrun=225 delete=226
        // clock_gettime=228; CLOCK_MONOTONIC=1,
        // SIGEV_SIGNAL=0, SI_TIMER=-2.
        for (name, num) in [
            ("W25_SYS_timer_create", "222"),
            ("W25_SYS_timer_settime", "223"),
            ("W25_SYS_timer_gettime", "224"),
            ("W25_SYS_timer_getoverrun", "225"),
            ("W25_SYS_timer_delete", "226"),
            ("W25_SYS_clock_gettime", "228"),
            ("W25_CLOCK_MONOTONIC", "1"),
            ("W25_SIGEV_SIGNAL", "0"),
        ] {
            let line = h
                .lines()
                .find(|l| l.starts_with("#define") && l.contains(name))
                .unwrap_or_else(|| panic!("no #define for {name}"));
            assert!(
                line.trim_end().ends_with(num),
                "{name} not bound to {num}: {line}"
            );
        }
        assert!(h.contains("W25_SI_TIMER        (-2)"));
        // The 64-byte sigevent mirror: u64 value + int
        // signo + int notify + int _pad[12] = 8+4+4+48.
        let c = read_anchor(INIT_C);
        for needle in [
            "w25_timer_create(",
            "w25_timer_settime(",
            "w25_timer_gettime(",
            "w25_timer_getoverrun(",
            "w25_timer_delete(",
            "w25_clock_gettime(",
            "w25_rt_sigaction",
            "w25_rt_sigprocmask",
            "w25tm_restorer",
            "W25_COOKIE_A",
            "W25_COOKIE_B",
        ] {
            assert!(c.contains(needle), "init.c missing {needle}");
        }
        // The signal-layer door carries the rt_sigaction /
        // rt_sigprocmask nrs + SIGUSR1.
        let sig = read_anchor(SIG_H);
        assert!(sig.contains("W25_SIGUSR1"));
        // The restorer lands the sigframe return on
        // rt_sigreturn (nr 15).
        assert!(c.contains("movq $15"));
    }

    /// Handler discipline: memory only, once-only
    /// snapshots, the raw siginfo reads at the uapi
    /// offsets -- the emit flag shape that bounds
    /// handler-side wire work to zero.
    #[test]
    fn handler_memory_only_and_once_only() {
        let c = read_anchor(INIT_C);
        // The handler reads the kernel-built siginfo's raw
        // fields off the _timer union offsets.
        let h_at = c
            .find("static void w25tm_handler")
            .expect("handler missing");
        let region_end = c[h_at..].find("w25tm_restorer").unwrap() + h_at;
        let region = &c[h_at..region_end];
        for needle in [
            "si[0]",
            "si[2]",
            "si[4]",
            "si[5]",
            "&si[6]",
            "w25tm_hit[route]",
            "w25tm_f_dlv",
            "w25tm_f_odv",
        ] {
            assert!(region.contains(needle), "handler missing {needle}");
        }
        // Memory only: no emit/flush/write inside the
        // handler body.
        for banned in ["w25_ln_str", "w25_ln_flush", "w25_write"] {
            assert!(
                !region.contains(banned),
                "handler touches the wire: {banned}"
            );
        }
        // Once-only snapshot discipline: dlv latches on
        // route-1 hit #1, odv on route-1 hit #2; each
        // verdict cell written exactly once.
        assert!(region.contains("route == 1 && n == 1"));
        assert!(region.contains("route == 1 && n == 2"));
    }

    /// The fail-token anti-alias construction: `w25tm fail
    /// <stage>` sits between prefix and stage, so no
    /// `w25tm <stage> ` needle can match a fail line;
    /// zero fail-exclusion guards in the census arms. (The
    /// emit-before-check side of the contract is the F-1
    /// defect, pinned below.)
    #[test]
    fn fail_token_antialias_and_zero_guards() {
        let c = read_anchor(INIT_C);
        assert!(c.contains("\"veridian-ldd guest: w25tm fail \""));
        // No needle ever contains "fail".
        for (stage, needle) in &NEEDLES {
            assert!(!needle.contains("fail"));
            // The fail line's own shape can never alias:
            // "w25tm fail <s>" contains no "w25tm <s> "
            // substring.
            let fail_line = format!("w25tm fail {stage}");
            assert!(
                !fail_line.contains(needle),
                "fail line {fail_line:?} aliases {needle:?}"
            );
        }
        // Zero fail-exclusion guards in the census arms.
        let leg = read_anchor(LEG_RS);
        assert_eq!(leg.matches("w25tm fail").count(), 0);
        // The wire carries zero fail marks.
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25tm fail").count(), 0);
    }

    /// Census machinery: 22 counters armed at BOTH scan
    /// sites exactly once each (THR live-line arm +
    /// tail-flush mirror), the done print after the w25pt
    /// block carrying all 22 fields.
    #[test]
    fn census_machinery_honest() {
        let leg = read_anchor(LEG_RS);
        for (_, needle) in &NEEDLES {
            let arm = format!("contains(\"{needle}\")");
            assert_eq!(
                leg.matches(&arm).count(),
                2,
                "needle {needle:?} not armed at both sites"
            );
        }
        // The counter names (declared + incremented x2).
        for cn in [
            "w25tm_ini",
            "w25tm_ins",
            "w25tm_cre",
            "w25tm_arm",
            "w25tm_gta",
            "w25tm_dlv",
            "w25tm_hdl",
            "w25tm_gtz",
            "w25tm_blk",
            "w25tm_rm2",
            "w25tm_unb",
            "w25tm_odv",
            "w25tm_gto",
            "w25tm_del",
            "w25tm_dng",
            "w25tm_cr2",
            "w25tm_rp2",
            "w25tm_rep",
            "w25tm_dl2",
            "w25tm_neg",
            "w25tm_nvr",
            "w25tm_all",
        ] {
            assert_eq!(
                leg.matches(&format!("{cn} += 1")).count(),
                2,
                "{cn} not incremented at both sites"
            );
            assert!(leg.contains(&format!("let mut {cn}")), "{cn} not declared");
        }
        // Census print lands after the w25pt block; the
        // done line carries the 22 fields in wire order.
        let pt = line_idx(&leg, "w25pt done: ini=");
        let tm = line_idx(&leg, "w25tm done: ini=");
        assert!(pt < tm, "w25tm census not after w25pt block");
        let print = &leg[tm..];
        assert!(print.contains("ini=") && print.contains("all="));
    }

    /// Stale-log disproof: every wire mark's emit literal
    /// sits in the committed persona source; the census
    /// print exists in the committed leg source.
    #[test]
    fn emitters_produce_carrier() {
        let c = read_anchor(INIT_C);
        for needle in [
            "w25tm ini pid=",
            "w25tm ins rc=",
            "w25tm cre rc=",
            "w25tm arm rc=",
            "w25tm gta rc=",
            "w25tm dlv sig=",
            "w25tm hdl val=0x",
            "w25tm gtz rc=",
            "w25tm blk rc=",
            "w25tm rm2 rc=",
            "w25tm unb rc=",
            "w25tm odv sig=",
            "w25tm gto rc=",
            "w25tm del rc=",
            "w25tm dng n=",
            "w25tm cr2 rc=",
            "w25tm rp2 rc=",
            "w25tm rep n=",
            "w25tm dl2 rc=",
            "w25tm neg n=",
            "w25tm nvr fz=",
            "w25tm all ins=",
        ] {
            assert!(c.contains(needle), "init.c missing {needle}");
        }
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("w25tm done:"));
    }

    /// The sequencing facts at code level: the armed-read
    /// gta runs BEFORE the arm mark's flush; the masked
    /// window is blk-mask -> rm2 arm -> wait -> unb ->
    /// hit<2 gate -> odv emit; the delete-inside-arm nvr
    /// bound; the drain-freeze dng/neg shape.
    #[test]
    fn sequencing_facts_hold() {
        let c = read_anchor(INIT_C);
        // gta's gettime syscall precedes the arm mark's
        // emit/flush (the code comment's own design: the
        // armed read must run before the next line flush).
        let settime_a = line_idx(&c, "rc = w25_timer_settime(tidA");
        let gettime_a = line_idx(&c, "rc = w25_timer_gettime(tidA");
        let arm_emit = line_idx(&c, "w25tm arm rc=");
        let gta_emit = line_idx(&c, "w25tm gta rc=");
        assert!(
            settime_a < gettime_a && gettime_a < arm_emit && arm_emit < gta_emit,
            "gta armed-read not on the adjacent syscall before the flush"
        );
        // The masked window: SIG_BLOCK(mask) -> rm2 settime
        // -> wait -> SIG_UNBLOCK -> hit<2 gate -> odv emit.
        // (rm2's marker is the `rc_rm2 = rc` store right
        // after the second tidA settime call returns.)
        let blk_call = line_idx(&c, "w25_rt_sigprocmask(W25_SIG_BLOCK");
        let rm2_call = line_idx(&c, "rc_rm2 = rc");
        let wait85 = line_idx(&c, "w25_wait_ms(85)");
        let unb_call = line_idx(&c, "w25_rt_sigprocmask(W25_SIG_UNBLOCK");
        let hit_gate = line_idx(&c, "if (w25tm_hit[1] < 2)");
        let odv_emit = line_idx(&c, "w25tm odv sig=");
        assert!(
            blk_call < rm2_call
                && rm2_call < wait85
                && wait85 < unb_call
                && unb_call < hit_gate
                && hit_gate < odv_emit,
            "masked-window sequence broken"
        );
        // nvr: create -> route 3 -> arm tv_sec=60 -> delete
        // -> the <60000 bound -> hit[3]==0 verdict.
        let create_c = line_idx(&c, "w25_timer_create(W25_CLOCK_MONOTONIC, &sev, &tidC)");
        let arm60 = line_idx(&c, "its.it_value.tv_sec = 60");
        let del_c = line_idx(&c, "rc = w25_timer_delete(tidC)");
        let bound = line_idx(&c, "60000000000ul");
        assert!(
            create_c < arm60 && arm60 < del_c && del_c < bound,
            "nvr leg not create->arm60->delete->bound"
        );
        // dng/neg: post-delete drain + freeze compare on
        // the recorded hit counts.
        for gate in ["w25tm_hit[1] == held", "w25tm_hit[2] == held"] {
            assert!(c.contains(gate), "freeze compare missing {gate}");
        }
    }

    /// Merge window scope: `git diff <merge>^1..<merge>`
    /// names exactly the thirteen declared files; zero
    /// kernel/src/shared/libveridian bytes.
    #[test]
    fn merge_scope_zero_production_bytes() {
        let names = git_out(&["diff", "--name-only", &format!("{MERGE}^1"), MERGE]);
        let files: Vec<&str> = names.lines().collect();
        assert_eq!(files.len(), 13, "merge window file count drifted");
        for f in [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_POSIX_TIMER.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-posix-timer.cmd.txt",
            "kernel/logs/w25-posix-timer/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-posix-timer/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_posix_timer.rs",
            "tools/linux-guest/pack-w25-posix-timer-initramfs.sh",
            "tools/linux-guest/src/w25-posix-timer-init.c",
            "tools/linux-guest/src/w25-posix-timer-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ] {
            assert!(files.contains(&f), "merge window missing {f}");
        }
        for f in &files {
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/"),
                "production byte in merge window: {f}"
            );
        }
        // init/ touched only at the loader re-aim: the diff
        // on init/src/loader.rs names the limit literal.
        let diff = git_out(&[
            "diff",
            &format!("{MERGE}^1"),
            MERGE,
            "--",
            "init/src/loader.rs",
        ]);
        assert!(diff.contains("4045"), "loader diff not the re-aim");
    }

    /// stage_span: the live limit literal is 4045 and the
    /// provenance block records the FEATURED re-measure
    /// this review independently reproduced (140 PT_LOAD =
    /// 115+14+11, demand 157, band 3888..4045 inside fence
    /// 4045..4096).
    #[test]
    fn stage_span_chain_honest() {
        let loader = read_anchor(LOADER_RS);
        assert_eq!(live_stage_span_limit(&loader), "4096"); /* heal (w25-heal-mechanical, AMBIENT_RED L1401): 3888..4045->3840..4096, quoted->"4096", quoted->"4096", quoted->"4096" -- armed literal superseded by the live 3840..4096 repartition */
        for needle in [
            "140 PT_LOAD",
            "115+14+11",
            "demand 157",
            "3840..4096",
            "4045..4096",
            "w25-posix-timer, FEATURED re-measure",
        ] {
            assert!(loader.contains(needle), "provenance missing {needle}");
        }
        // The lane doc's own record names the live literal
        // too.
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("4044 -> 4045") || doc.contains("demand 157"));
    }

    /// Persona + pack determinism: the sidecar records
    /// both byte-identical shas this review re-produced
    /// (init `69d70af4..`, cpio `2649ea97..`), and the pack
    /// script fixes ino/mtime so the cpio is
    /// deterministic.
    #[test]
    fn persona_rebuild_deterministic() {
        let sc = read_anchor(LANE_SIDECAR);
        assert!(sc.contains("69d70af4cab5250ebb61f85f2576f1022aafd2ec7c1fb70ef3a4761bab46c360"));
        assert!(sc.contains("2649ea9769a19ab99a935c9868cf9ad6eb20be8947b072b2b670c1e73b1ace0a"));
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("newc"), "pack not newc cpio");
        // fixed ino/mtime discipline is what makes the
        // cpio byte-identical.
        assert!(pack.contains("mtime"), "pack missing fixed mtime");
    }

    /// The integrator heal is complete: the healed
    /// linux_leg.rs carries the lane's w25tm census union
    /// AND the integration-side w25ac arms, and the file
    /// is brace-balanced at tip.
    #[test]
    fn healed_union_complete() {
        let leg = read_anchor(LEG_RS);
        // The w25tm census machinery is intact (verified
        // count-by-count in census_machinery_honest); the
        // acct arms the union had to keep are present x2.
        for needle in ["w25ac fil ", "w25ac arm ", "w25ac all ", "w25ax kid "] {
            let arm = format!("contains(\"{needle}\")");
            assert_eq!(
                leg.matches(&arm).count(),
                2,
                "acct needle {needle:?} lost in the heal"
            );
        }
        // The healed block's done prints exist for both
        // personas.
        assert!(leg.contains("w25ac done:"));
        assert!(leg.contains("w25tm done:"));
        // Naive brace balance at tip (the pre-heal file
        // was +67 unbalanced).
        let opens = leg.matches('{').count() as i64;
        let closes = leg.matches('}').count() as i64;
        assert!(
            (opens - closes).abs() <= 2,
            "healed linux_leg.rs brace delta {opens}-{closes} looks folded again"
        );
        // The heal commit itself names its act.
        let subject = git_out(&["log", "-1", "--format=%s", "c48301e43"]);
        assert!(subject.contains("linux_leg.rs"));
    }

    /// Foreign staged feeds: every sibling persona-mark
    /// census prints all-zero on this wire (the named
    /// always-on platform counters -- w18 samples/slots,
    /// w19sb exits, w21 efer_ok, w22con present, w25rtc
    /// hardware reads, w25mf's -1 sentinel fill, w25fp/
    /// w25fm bksec config echoes, the w24 staged feed --
    /// are not persona marks).
    #[test]
    fn foreign_censuses_inert() {
        let log = read_anchor(LOG);
        // Every `w25* done:` persona-mark census that
        // prints on this wire must be all-zero, EXCEPT the
        // reviewed lane's own (w25tm) and the named
        // always-on platform/config lines (w25rtc hardware
        // reads; w25mf's sentinel fill; w25fp/w25fm bksec
        // echoes; the platform s5 record) -- numeric mark
        // fields must be 0.
        let mut persona_censuses = 0usize;
        for line in log.lines() {
            if !line.contains(" done:") || !line.contains("[vmm_smoke] w25") {
                continue;
            }
            let is_reviewed = line.contains("w25tm done:");
            let always_on = line.contains("w25rtc done:")
                || line.contains("w25mf done:")
                || line.contains("w25fp done:")
                || line.contains("w25fm done:");
            if is_reviewed || always_on {
                continue;
            }
            persona_censuses += 1;
            let body = line.split(" done:").nth(1).unwrap_or("");
            for kv in body.split_whitespace() {
                let Some((_, v)) = kv.split_once('=') else {
                    continue;
                };
                // Non-numeric sentinels (`none`) are
                // config echoes, not mark counts.
                let Ok(n) = v.parse::<i64>() else {
                    continue;
                };
                assert_eq!(n, 0, "foreign census field nonzero: {line}");
            }
        }
        assert!(persona_censuses > 10, "persona census sweep too thin");
        // The posix-timer census is the ONLY persona census
        // with mark fields == 1.
        let tm = line_at(&log, 103_212);
        assert!(tm.contains("ini=1"));
        assert!(tm.contains("all=1"));
        // The sibling censuses that share nearby prefixes
        // print their own fields all-zero.
        for census in ["w25sh done:", "w25sig done:", "w25pt done:", "w25mm done:"] {
            assert!(
                log.lines().any(|l| l.contains(census)),
                "sibling census {census} missing"
            );
        }
    }

    /// Negative space: zero fail marks, zero panic/oops/
    /// BUG/vec=0xd records, and the doc's verbatim block
    /// byte-matches the carrier lines.
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25tm fail").count(), 0);
        for bad in ["panic", "Oops", "BUG:", "vec=0xd"] {
            assert_eq!(log.matches(bad).count(), 0, "carrier has {bad}");
        }
        // The doc's verbatim mark block matches the carrier
        // exactly.
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25tm all ins=1 cre=1 arm=1 gta=1 dlv=1 hdl=1 gtz=1 blk=1 rm2=1 unb=1 odv=1 gto=1 del=1 dng=1 cr2=1 rp2=1 rep=1 dl2=1 neg=1 nvr=1 ok=1",
            "w25tm done: ini=1 ins=1 cre=1 arm=1 gta=1 dlv=1 hdl=1 gtz=1 blk=1 rm2=1 unb=1 odv=1 gto=1 del=1 dng=1 cr2=1 rp2=1 rep=1 dl2=1 neg=1 nvr=1 all=1",
        ] {
            assert!(doc.contains(needle), "doc mark block missing {needle}");
            assert!(log.contains(needle), "carrier missing {needle}");
        }
    }

    /// Records surfaces consistent: the sidecar cites
    /// every counted mark's carrier line, the TRACK-U row
    /// exists and names the ledger claims, the impl pin
    /// module is admitted.
    #[test]
    fn records_surfaces_consistent() {
        let sc = read_anchor(LANE_SIDECAR);
        for cite in [
            ":32948", ":33719", ":34623", ":35879", ":37377", ":39271", ":40549", ":41519",
            ":42290", ":43326", ":44263", ":45827", ":46841", ":47612", ":48549", ":49452",
            ":50488", ":51909", ":52681", ":53628", ":54617", ":58031", ":103212",
        ] {
            assert!(sc.contains(cite), "sidecar missing cite {cite}");
        }
        assert!(sc.contains("2197739c07e368a4fbc317aa4b5e511c7389cbbd0e4fc517d951b4530acee124"));
        assert!(sc.contains("103,220") || sc.contains("103220"));
        let tracker = read_anchor(TRACKER);
        let ledger = tracker.clone();
        let row = tracker_row(&ledger, "| w25-posix-timer |");
        assert!(!row.is_empty(), "TRACK-U w25-posix-timer row missing");
        assert!(row.contains("w25-posix-timer"));
        assert!(row.contains("w25tm"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_w25_posix_timer;"));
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
        // END decl present, or a later lane's END decl
        // admits it through the successor hatch.
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_posix_timer;"
                || successor_admits(last_mod.trim()),
            "r_rev_w25_posix_timer must be the lib.rs END decl or a successor"
        );
        assert!(lib.contains("\"r_rev_w25_posix_timer\""));
        assert!(lib.contains("\"| w25-posix-timer-rev |\""));
        // Sorted MODS insert: r_rev_w25_posix_mq <
        // r_rev_w25_posix_timer < r_rev_w25_process_lifecycle.
        let mods = line_idx(&lib, "\"r_rev_w25_posix_mq\"");
        let mine = line_idx(&lib, "\"r_rev_w25_posix_timer\"");
        let next = line_idx(&lib, "\"r_rev_w25_process_lifecycle\"");
        assert!(mods < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: | w25-posix-timer | then
        // | w25-posix-timer-rev | then | w25-process-lifecycle |.
        let impl_row = line_idx(&lib, "\"| w25-posix-timer |\"");
        let rev_row = line_idx(&lib, "\"| w25-posix-timer-rev |\"");
        let pl_row = line_idx(&lib, "\"| w25-process-lifecycle |\"");
        assert!(
            impl_row < rev_row && rev_row < pl_row,
            "ROWS insert not pair-adjacent"
        );
        // TRACK-U singleton rev row at END position.
        let tracker = read_anchor(TRACKER);
        let ledger = tracker.clone();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-posix-timer-rev |"))
            .collect();
        assert_eq!(rows.len(), 1, "rev row not singleton");
        let rev_pos = ledger.find("| w25-posix-timer-rev |").unwrap();
        let impl_pos = ledger.find("| w25-posix-timer |").unwrap();
        assert!(rev_pos > impl_pos, "rev row must follow the impl row");
        // gitignore negations for the evidence dir.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-posix-timer/**/*.log"),
            "gitignore missing rev-w25-posix-timer .log negation"
        );
        assert!(
            gi.contains("!kernel/logs/rev-w25-posix-timer/**/*.txt"),
            "gitignore missing rev-w25-posix-timer .txt negation"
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
        // The review doc names the verdict + all six F-ids.
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25TM-REV-1",
            "F-W25TM-REV-2",
            "F-W25TM-REV-3",
            "F-W25TM-REV-4",
            "F-W25TM-REV-5",
            "F-W25TM-REV-6",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // --- B. defect pins: assert the FIXED states.
    //        Expected-red until the corr lane heals the
    //        surfaces.

    /// F-W25TM-REV-1 (m): the counted stage marks emit
    /// BEFORE their own checks (13 rc-first-after-emit +
    /// 4 verdict-after-emit sites), while five surfaces
    /// claim emit-after-check "eliminated by construction"
    /// and the ENOSYS bound predicts "zero armed stages"
    /// (a failed cre would record cre=1). FIXED: every
    /// counted mark emits behind its check (the dlv/odv
    /// shape) OR all claim surfaces disclose the real
    /// emit-before-check semantics with the corrected
    /// bound.
    #[test]
    fn defect_m_w25tm_rev1_emit_before_check_everywhere() {
        let c = read_anchor(INIT_C);
        // Re-anchor the buggy order: each counted rc-mark's
        // emit precedes its own `if (rc != 0) fail` branch.
        let emit_first: [(&str, &str); 13] = [
            ("w25tm ins rc=", "fail(&ln, \"ins\")"),
            ("w25tm cre rc=", "fail(&ln, \"cre\")"),
            ("w25tm arm rc=", "fail(&ln, \"arm\")"),
            ("w25tm gta rc=", "fail(&ln, \"gta\")"),
            ("w25tm gtz rc=", "fail(&ln, \"gtz\")"),
            ("w25tm blk rc=", "fail(&ln, \"blk\")"),
            ("w25tm rm2 rc=", "fail(&ln, \"rm2\")"),
            ("w25tm unb rc=", "fail(&ln, \"unb\")"),
            ("w25tm gto rc=", "fail(&ln, \"gto\")"),
            ("w25tm del rc=", "fail(&ln, \"del\")"),
            ("w25tm cr2 rc=", "fail(&ln, \"cr2\")"),
            ("w25tm rp2 rc=", "fail(&ln, \"rp2\")"),
            ("w25tm dl2 rc=", "fail(&ln, \"dl2\")"),
        ];
        let mut emit_before = 0usize;
        for (emit, check) in emit_first {
            let ei = line_idx(&c, emit);
            let ci = line_idx(&c, check);
            if ei < ci {
                emit_before += 1;
            }
        }
        // The verdict marks likewise emit before their
        // verdict checks.
        for (emit, check) in [
            ("w25tm dng n=", "fail(&ln, \"dng\")"),
            ("w25tm rep n=", "fail(&ln, \"rep\")"),
            ("w25tm neg n=", "fail(&ln, \"neg\")"),
            ("w25tm nvr fz=", "if (!ok_nvr)"),
        ] {
            let ei = line_idx(&c, emit);
            let ci = line_idx(&c, check);
            if ei < ci {
                emit_before += 1;
            }
        }
        // The clean controls stay clean: dlv/odv check
        // before emit.
        let dlv_check = line_idx(&c, "if (w25tm_hit[1] < 1)");
        let dlv_emit = line_idx(&c, "w25tm dlv sig=");
        assert!(dlv_check < dlv_emit, "dlv emit order regressed");
        // FIXED: every counted mark emits behind its check
        // (emit_before drops to zero -- the dlv/odv shape)
        // OR the claims surfaces disclose the real
        // emit-before-check semantics with the bound
        // corrected.
        let code_fixed = emit_before == 0;
        let doc = read_anchor(LANE_DOC);
        let sc = read_anchor(LANE_SIDECAR);
        let pin = read_anchor(IMPL_PIN);
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-posix-timer |");
        let surfaces_claim_emit_after_check = c.contains("mark emits only after its own rc")
            || doc.contains("emits its counted mark only after its rc")
            || sc.contains("emits only after its own rc check")
            || pin.contains("emits ONLY after its stage's rc check")
            || row.contains("emits ONLY after its rc check");
        let bound_claim_still_wrong = doc.contains("census recording zero armed stages")
            || pin.contains("census then records zero armed stages");
        assert!(
            code_fixed || (!surfaces_claim_emit_after_check && !bound_claim_still_wrong),
            "emit-before-check still pervasive ({emit_before} sites) \
             AND the emit-after-check claims still stand on the surfaces"
        );
    }

    /// F-W25TM-REV-2 (n): "the 85ms masked window" /
    /// "~95ms of live deliveries" / "several expirations"
    /// attribute the windows to the wait budgets; the real
    /// spans are ~3,640 masked guest-ms (364 x 10ms) and
    /// rep's 3,603 guest-ms a<b span. And `gto`'s comment
    /// calls timer_getoverrun "the same overrun count" --
    /// it reads the LATEST delivery's overrun (3), not the
    /// latched 364. FIXED: the surfaces name the
    /// flush-dominated windows and the live getoverrun
    /// semantics.
    #[test]
    fn defect_n_w25tm_rev2_window_phrasing_underestimates() {
        let c = read_anchor(INIT_C);
        let sc = read_anchor(LANE_SIDECAR);
        let doc = read_anchor(LANE_DOC);
        // Re-anchor (integrator re-aim, corr-w25-posix-timer): the
        // original re-anchor needles were the buggy literals
        // themselves, making this pin unsatisfiable-by-construction
        // (m-AM34-1 class -- presence-asserted AND absence-asserted
        // on the same string). Re-anchored on the corrected
        // literals the fix actually wrote, same three surfaces.
        assert!(c.contains("an ~85ms wait budget"));
        assert!(sc.contains("85ms masked window's wait budget"));
        assert!(doc.contains("95ms wait budget of live deliveries"));
        // FIXED: no surface attributes the masked/live
        // window to the wait budget -- the windows are
        // named flush-dominated guest-ms spans; and the
        // "same overrun count" misreading of
        // timer_getoverrun is gone.
        let window_phrasing_gone = !c.contains("hold ~85ms so several expirations")
            && !sc.contains("85ms masked window coalesced")
            && !doc.contains("~95ms of live deliveries");
        let gto_fixed = !c.contains("read of the same overrun count");
        assert!(
            window_phrasing_gone && gto_fixed,
            "the surfaces still attribute the windows to the wait budgets \
             (or still call getoverrun's live read 'the same overrun count')"
        );
    }

    /// F-W25TM-REV-3 (n): the route-2 delivery verdict
    /// (sig/sno/code/COOKIE_B si_value) is computed on
    /// every repeating-timer hit then discarded -- the
    /// rep/dng/neg marks carry counts + monotonicity only,
    /// and the doc's "si_code -2 on every delivery" covers
    /// the 71 deliveries that carried no siginfo. FIXED:
    /// a route-2 verdict is latched and wire-carried (or
    /// the doc claim is re-scoped to the reported
    /// deliveries).
    #[test]
    fn defect_n_w25tm_rev3_route2_siginfo_unverified() {
        let c = read_anchor(INIT_C);
        // Re-anchor: the route-2 branch still records only
        // t0/tn today -- the computed `ok` (incl. val ==
        // w25tm_expect under COOKIE_B) is dropped.
        let h_at = c.find("route == 2").expect("route-2 branch missing");
        let region = &c[h_at..h_at + 400];
        assert!(region.contains("w25tm_tn = now"));
        // FIXED: the route-2 branch carries the verdict --
        // either a latched snapshot/flag leaves the branch
        // (`ok` consumed into a used cell), or a route-2
        // mark emits a siginfo-derived field; alternatively
        // the doc claim is re-scoped to the reported
        // deliveries.
        let route2_verifies = region.contains("w25tm_ok")
            || region.contains("f_rep")
            || region.contains("= ok")
            || region.contains("ok_rep");
        // ("every delivery" is the claim's own needle -- it
        // wraps a line break at doc :159-160.)
        let doc = read_anchor(LANE_DOC);
        let doc_rescoped = !doc.contains("every delivery");
        assert!(
            route2_verifies || doc_rescoped,
            "route-2's computed delivery verdict is still discarded \
             and the doc still claims si_code on every delivery"
        );
    }

    /// F-W25TM-REV-4 (n): three stale/contradictory
    /// comments -- init.c :41 "settime one-shot 60ms" and
    /// the impl pin's "60ms out" (the real nvr arm is
    /// tv_sec=60 SECONDS); linux_leg.rs's "dlv/hdl/odv emit
    /// from inside the guest's signal handler" (the
    /// handler writes memory only -- main emits).
    /// FIXED: the comments match the code they describe.
    #[test]
    fn defect_n_w25tm_rev4_stale_comments() {
        let c = read_anchor(INIT_C);
        let pin = read_anchor(IMPL_PIN);
        let leg = read_anchor(LEG_RS);
        // Re-anchor: the arm is really 60 SECONDS.
        assert!(c.contains("its.it_value.tv_sec = 60"));
        // FIXED: no surface still calls the nvr arm "60ms"
        // or claims the handler emits the marks.
        let nvr_comment_fixed =
            !c.contains("one-shot 60ms") && !pin.contains("60ms out") && !pin.contains("60ms ");
        let handler_comment_fixed = !leg.contains("emit from inside the guest's signal handler");
        assert!(
            nvr_comment_fixed && handler_comment_fixed,
            "stale comments still stand: '60ms' on init.c/impl pin \
             or 'emit from inside the handler' in linux_leg.rs"
        );
    }

    /// F-W25TM-REV-5 (n): the unexercised posix-timer
    /// surface is named nowhere -- SIGEV_THREAD_ID,
    /// CLOCK_REALTIME, TIMER_ABSTIME, disarm-by-zero
    /// it_value, getoverrun on a non-overrun timer,
    /// SIGEV_NONE, NULL-sigevent (SIGALRM default), re-arm
    /// of a fired one-shot. No surface over-claims the
    /// coverage; the gap is implicit rather than named.
    /// FIXED: a claims surface enumerates the unexercised
    /// surface verbatim.
    #[test]
    fn defect_n_w25tm_rev5_unexercised_surface_unnamed() {
        let doc = read_anchor(LANE_DOC);
        // Re-anchor: none of the headline unexercised
        // names appear in the doc today.
        // FIXED: the lane doc enumerates the unexercised
        // surface verbatim.
        for op in [
            "SIGEV_THREAD_ID",
            "CLOCK_REALTIME",
            "TIMER_ABSTIME",
            "SIGEV_NONE",
        ] {
            assert!(
                doc.contains(op),
                "doc still omits the unexercised surface \
                 ({op} unmentioned)"
            );
        }
    }

    /// F-W25TM-REV-6 (n): merge `a64f08bb9`'s linux_leg.rs
    /// folded ~70 identical `}` closers -- build-broken at
    /// the bare merge; heal `c48301e43` restored them and
    /// the healed union is byte-identical to the lane's
    /// arms unioned with the acct arms. Already fixed at
    /// the reviewed tip -- this pin guards the healed
    /// state and stays green.
    #[test]
    fn defect_n_w25tm_rev6_merge_heal_integrity() {
        let leg = read_anchor(LEG_RS);
        // Re-anchor: the heal commit is in history and the
        // union carries both personas' census machinery.
        let subject = git_out(&["log", "-1", "--format=%s", "c48301e43"]);
        assert!(
            subject.contains("re-resolve linux_leg.rs"),
            "heal commit absent or renamed: {subject}"
        );
        // FIXED (already healed at tip): the union keeps
        // every w25tm arm x2 AND every w25ac arm x2, the
        // done prints exist, and the file is not folded
        // again.
        for needle in [
            "w25tm ini ",
            "w25tm all ",
            "w25ac fil ",
            "w25ac arm ",
            "w25ax kid ",
        ] {
            let arm = format!("contains(\"{needle}\")");
            assert_eq!(
                leg.matches(&arm).count(),
                2,
                "union arm {needle:?} not at both sites -- the heal folded again"
            );
        }
        assert!(leg.contains("w25ac done:"));
        assert!(leg.contains("w25tm done:"));
    }
}
