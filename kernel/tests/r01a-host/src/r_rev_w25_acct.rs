//! Lane `rev-w25-acct`: the hostile independent review of
//! `w25-acct` (impl merged into `wave1/integration` at
//! `2b1b0155b` -- merge parents `a35fee92f` / `ec11290f2`;
//! review cut from the same tip `2b1b0155b`, so every anchor
//! below is verified against the exact tree the merge
//! produced). Verdict: **REVISE** -- 0 critical / 0 major /
//! 1 minor / 8 notes. Review doc
//! `docs/reviews/REVIEW-W25-ACCT.md`; evidence
//! `kernel/logs/rev-w25-acct/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `5861886b..bd898ca6`,
//! 90,256 lines, clean SYS_PROCESS_EXIT teardown as the last
//! line, kernel banner `Linux version 6.6.14-0-virt` at
//! :7242), the twelve-mark chain plus the `w25ac done`
//! census at the carrier's own line numbers (:29977/:31189/
//! :32070/:33363/:34551/:35697/:38802/:39684/:40587/:41513/
//! :42848/:44808/:90245), the wire order init<fil<arm<kid<xit
//! <rec<ver<dis<eno<reg<epm<all<census, the census recount
//! (each of the 12 fields == its raw mark count, 1 each), the
//! field decodes (st=0x0700 -> xst=7, st=0x0500 -> xst=5,
//! eno rc=-2 = -ENOENT, reg rc=-13 = -EACCES, epm rc=-1 =
//! -EPERM; record fields ec=0x0700 = the wait-status
//! encoding, pid=361/ppid=1/uid=0, fl=03 = AFORK|ASU, vr=03
//! = acct_v3 little-endian, ut=303 AHZ ticks comp_t-decoded
//! nonzero, etx=0x43d68000 = 429.0 AHZ ticks elapsed), the
//! persona ABI (x86_64 syscall nrs 163/105/157, errno
//! literals 1/2/13/38, PR_SET_NAME=15, the 64-byte acct_v3
//! layout offsets + comp_t decoder), the emit-after-check
//! contract on every counted stage (fail marks ride
//! `w25ac fail <stage>`/`w25ax fail <stage>` -- `fail`
//! between prefix and stage), the fabrication bound (the
//! persona never writes /acct.log after its O_TRUNC
//! create+close; the 64 bytes could only come from the
//! kernel's O_APPEND write inside do_exit), the merge-scope
//! diff (twelve files, zero kernel/src/shared/libveridian
//! bytes, init touched only at the loader.rs comment
//! append), the stage_span chain (FEATURED union ELF
//! re-measured byte-identical: sha256 `687dcc50..e870b8`,
//! 139 PT_LOAD = 114+14+11, demand 156, live `limit: 4044`),
//! the persona+pack byte-identical rebuild (init
//! `1c973415..`, cpio `ae6fc300..`), the committed-bzImage
//! kallsyms derivation re-run in-test (`__x64_sys_acct`,
//! `acct_on`, `acct_process`, `acct_collect`,
//! `acct_account_cputime`, `acct_update_integrals`,
//! `acct_v3` present; `IKCFG` absent), and the
//! foreign-census inertness (every sibling persona-mark
//! census prints all-zero on this wire).
//!
//! Nine `defect_*` pins assert the corrected states and
//! stay expected-red until a corr lane heals the surfaces:
//!
//! - `defect_m_w25ac_rev1_doc_names_wrong_kernel` --
//!   `W25_ACCT.md` :112 claims the marks came "from the
//!   buildroot linux 7.1.13 carrier"; the committed
//!   carrier's own banner at :7242 reads `Linux version
//!   6.6.14-0-virt (buildozer@build-3-19-x86_64) ...
//!   #1-Alpine` -- the Alpine linux-virt kernel, not the
//!   buildroot 7.1.13 build. The config-derivation
//!   narrative (decompressed committed bzImage ->
//!   kallsyms) is coherent only under the 6.6.14 identity
//!   the log itself carries. FIXED: the doc names the
//!   real carrier kernel.
//! - `defect_n_w25ac_rev2_sidecar_census_mislabel` -- the
//!   sidecar's live-sibling census list cites
//!   "w25sh :90236"; the wire's :90236 is `w25ss done:` --
//!   no `w25sh` census exists anywhere in the log or in
//!   linux_leg.rs. FIXED: the citation names w25ss.
//! - `defect_n_w25ac_rev3_kallsyms_symbol_name_wrong` --
//!   the sidecar (:19) and the TRACK-U row claim
//!   `__acct_update_integrals` is present in the
//!   decompressed vmlinux's kallsyms; the committed
//!   bzImage's kallsyms contain `acct_update_integrals`
//!   (the caller, 1 hit) and no `__acct_update_integrals`
//!   (0 hits -- inlined under this build). The doc's own
//!   list (:46) is correct; two other surfaces name a
//!   symbol that is not there. FIXED: claims surfaces cite
//!   the real kallsyms entry.
//! - `defect_n_w25ac_rev4_ac_version_comment_stale` --
//!   uart.h :33 documents `ac_version` as "ACCT_VERSION |
//!   ACCT_BYTEORDER: 0x83 on x86_64 (V3 + little-endian
//!   tag)"; the observed record byte is 0x03 (current uapi:
//!   ACCT_BYTEORDER is 0x00 for little-endian, 0x80 flags
//!   big-endian -- the kernel writes `3 | 0x00`, and the
//!   comment gets both the value and the endian tag
//!   backwards). FIXED: the comment records 0x03.
//! - `defect_n_w25ac_rev5_ac_etime_units_mislabeled` --
//!   uart.h :42 documents `@28 ac_etime float -- elapsed
//!   seconds`; the kernel stores elapsed time in AHZ ticks
//!   (USER_HZ=100), not seconds -- the observed
//!   etx=0x43d68000 decodes to 429.0 ticks = 4.29s elapsed,
//!   consistent with ut=303 (< elapsed). FIXED: the
//!   comment names ticks.
//! - `defect_n_w25ac_rev6_spin_window_comment_stale` --
//!   init.c :20/:155/:180 carry "~0.3s of pure userspace
//!   CPU" / "~0.3s of userspace CPU" vs the measured
//!   record `ut=303` AHZ ticks = 3.03s -- the comment
//!   understates the measured window by 10x. FIXED: the
//!   comments match the measured window.
//! - `defect_n_w25ac_rev7_runner_record_uncommitted` --
//!   `kernel/logs/w25-acct/` is the only w25-* carrier dir
//!   with no `carrier-release.host-smp1-m768.cmd.txt`; the
//!   sidecar quotes `iter1_terminal_marker=observed`,
//!   `marker_misses=0`, `exit_status=0` from
//!   `/tmp/w25ac-run/logs/w3-linux-guest-r2.cmd.txt` -- an
//!   uncommitted /tmp file present nowhere in the tree.
//!   FIXED: the runner record is committed beside the log
//!   (or the unverifiable cites are dropped).
//! - `defect_n_w25ac_rev8_gates_looser_than_claims` -- the
//!   `ver` gate pins `fl & 0x01` (AFORK only -- the wire
//!   shows fl=03 with ASU set), `(vr & 0x7f) == 3` (the
//!   byteorder bit masked off), and `rec` accepts `nrec >=
//!   1` (a stray record would pass silently even though the
//!   doc claims zero-strays); the sidecar's "every acct_v3
//!   invariant the syscall contract guarantees lands
//!   byte-exact" overclaims -- nothing is byte-compared and
//!   gid/tty/btime/mem/minflt/majflt/swaps/etime-value are
//!   never validated. FIXED: the gates pin what the claims
//!   assert or the claims name the weaker gates honestly.
//! - `defect_n_w25ac_rev9_unexercised_surface_unnamed` --
//!   negative space: acct() on a directory, acct(NULL) with
//!   accounting never armed, re-arm switching the target
//!   file, record ordering under multiple exits, a
//!   zero-utime fast-exit record, the unchecked record
//!   fields (gid/tty/btime/stime-value/mem/io/rw/minflt/
//!   majflt/swaps/etime-value), and AFORK clearing on a
//!   successful execve never run; no surface over-claims
//!   coverage -- the gap is implicit rather than named.
//!   FIXED: the lane doc enumerates the unexercised
//!   surface verbatim.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_acct.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-acct-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-acct-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-acct-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_ACCT.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-acct.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-ACCT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-acct.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-acct/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-acct/carrier-release.host-smp1-m768.cmd.txt";
    const BZIMAGE: &str = "kernel/payloads/linux/bzImage";
    const SIBLING_LOG_CMD: &str = "kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-acct/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-acct/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-acct/suite-failed-diff.txt";

    /// The merge this lane reviews.
    const MERGE: &str = "2b1b0155b";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// 0-based line index of `needle`'s first hit strictly
    /// after `after` -- for strings that also occur earlier
    /// (the header comment quotes the leg's own ops; the epm
    /// child issues the same acct() call the parent does).
    fn line_idx_after(src: &str, needle: &str, after: usize) -> usize {
        src.lines()
            .enumerate()
            .skip(after + 1)
            .find(|(_, l)| l.contains(needle))
            .map(|(i, _)| i)
            .unwrap_or_else(|| panic!("needle missing after {after}: {needle}"))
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

    /// Parse a signed `key=value` (eno/reg/epm carry negative
    /// rcs verbatim).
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
    /// `| w25-acct |`), or an empty string.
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

    /// The third whitespace-separated token of the
    /// `#define <name> <tok>` line (literal, un-decoded).
    fn define_of<'a>(src: &'a str, name: &str) -> &'a str {
        src.lines()
            .find(|l| l.trim_start().starts_with("#define") && l.contains(name))
            .and_then(|l| l.split_whitespace().nth(2))
            .unwrap_or("")
    }

    /// comp_t decode (uapi linux/acct.h): 3-bit exponent in
    /// bits 13..15 + 13-bit mantissa.
    fn comp_t(v: u64) -> u64 {
        (v & 0x1fff) << (3 * (v >> 13))
    }

    /// The twelve counted census needles, census field order
    /// (11 w25ac parent stages + 1 w25ax child arm).
    const NEEDLES: [(&str, &str); 12] = [
        ("ini", "w25ac init "),
        ("fil", "w25ac fil "),
        ("arm", "w25ac arm "),
        ("xit", "w25ac xit "),
        ("rec", "w25ac rec "),
        ("ver", "w25ac ver "),
        ("dis", "w25ac dis "),
        ("eno", "w25ac eno "),
        ("reg", "w25ac reg "),
        ("epm", "w25ac epm "),
        ("all", "w25ac all "),
        ("xkd", "w25ax kid "),
    ];

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// the kernel banner, the teardown tail, zero fault
    /// records.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 90_256, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "5861886bdf9e03c7f5c34f8a2b9023b76436553390bbd72325abf6c0bd898ca6",
            "carrier sha256 drifted"
        );
        let banner = line_at(&log, 7242);
        assert!(banner.contains("Linux version 6.6.14-0-virt"));
        assert!(banner.contains("buildozer@build-3-19-x86_64"));
        assert!(banner.contains("#1-Alpine"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
        for bad in [
            "w25ac fail",
            "w25ax fail",
            "Kernel panic",
            "BUG:",
            "Oops",
            "vec=0xd",
        ] {
            assert_eq!(log.matches(bad).count(), 0, "unexpected {bad}");
        }
    }

    /// The twelve persona marks + the census, verbatim, at
    /// the carrier's own line numbers, in the claimed wire
    /// order -- each counted stage mark exactly once on the
    /// wire.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let chain: [(usize, &str); 12] = [
            (29977, "w25ac init pid=1 ppid=0"),
            (31189, "w25ac fil fd=3 path=/acct.log ok=1"),
            (32070, "w25ac arm rc=0 ok=1"),
            (33363, "w25ax kid pid=361 comm=w25ackid ok=1"),
            (34551, "w25ac xit st=00000700 xst=7 ok=1"),
            (35697, "w25ac rec fd=3 n=64 nrec=1 ok=1"),
            (
                38802,
                "w25ac ver ri=0 nrec=1 ec=00000700 pid=361 ppid=1 uid=0 fl=03 vr=03 ut=303 st=0 io=0 rw=0 etx=43d68000 comm=w25ackid ok=1",
            ),
            (39684, "w25ac dis rc=0 ok=1"),
            (40587, "w25ac eno rc=-2 ok=1"),
            (41513, "w25ac reg rc=-13 ok=1"),
            (42848, "w25ac epm rc=-1 st=00000500 xst=5 ok=1"),
            (
                44808,
                "w25ac all fil=1 arm=1 xit=1 rec=1 ver=1 dis=1 eno=1 reg=1 epm=1 ok=1",
            ),
        ];
        let mut prev = 0usize;
        for (n, needle) in &chain {
            let hits: Vec<usize> = log
                .lines()
                .enumerate()
                .filter(|(_, l)| l.contains(needle))
                .map(|(i, _)| i + 1)
                .collect();
            assert_eq!(hits, vec![*n], "mark duplicated or moved: {needle}");
            assert!(*n > prev, "wire order broken at :{n}");
            prev = *n;
        }
        let census = line_at(&log, 90245);
        assert!(census.contains(
            "[vmm_smoke] w25ac done: ini=1 fil=1 arm=1 xit=1 rec=1 ver=1 dis=1 eno=1 reg=1 epm=1 all=1 xkd=1"
        ));
        assert_eq!(
            log.lines().filter(|l| l.contains("w25ac done:")).count(),
            1,
            "census printed more than once"
        );
        // the census sits behind every persona mark.
        assert!(90245 > prev, "census precedes the all mark");
    }

    /// The census recount: each `w25ac done` field equals
    /// the raw count of its needle on the wire (1 each).
    #[test]
    fn census_recount_honest() {
        let log = read_anchor(LOG);
        let census = line_at(&log, 90245);
        for (field, needle) in &NEEDLES {
            let want = log.lines().filter(|l| l.contains(needle)).count();
            let got = sfield(census, &format!("{field}="));
            assert_eq!(got as usize, want, "census {field} != raw count");
            assert_eq!(want, 1, "needle {needle} not singleton");
        }
    }

    /// Every decoded field on the wire re-decodes: wait
    /// statuses (st&0x7f==0 -> exited, xst=(st>>8)&0xff),
    /// the errno rcs, and the acct_v3 record fields the ver
    /// mark printed (ec = the wait-status encoding, fl bits,
    /// vr byte, comp_t utime ticks, etx float ticks).
    #[test]
    fn record_field_decodes_recomputed() {
        let log = read_anchor(LOG);
        let xit = line_at(&log, 34551);
        let st =
            u32::from_str_radix(&xit.split(" st=").nth(1).unwrap()[..8], 16).expect("xit st hex");
        assert_eq!(st, 0x700);
        assert_eq!(st & 0x7f, 0, "xit st not an exit");
        assert_eq!((st >> 8) & 0xff, 7, "xit xst != 7");
        assert!(xit.contains("xst=7"));
        let epm = line_at(&log, 42848);
        let est =
            u32::from_str_radix(&epm.split(" st=").nth(1).unwrap()[..8], 16).expect("epm st hex");
        assert_eq!(est, 0x500);
        assert_eq!(est & 0x7f, 0, "epm st not an exit");
        assert_eq!((est >> 8) & 0xff, 5, "epm xst != 5");
        assert_eq!(sfield(line_at(&log, 40587), "rc="), -2, "eno != -ENOENT");
        assert_eq!(sfield(line_at(&log, 41513), "rc="), -13, "reg != -EACCES");
        assert_eq!(sfield(&epm, "rc="), -1, "epm != -EPERM");
        // The record fields the ver mark printed, re-decoded.
        let ver = line_at(&log, 38802);
        // ` ec=` (space-prefixed): plain `ec=` would split
        // inside `nrec=` first.
        let ec = u32::from_str_radix(&ver.split(" ec=").nth(1).unwrap()[..8], 16).expect("ec hex");
        assert_eq!(ec, 0x700, "ac_exitcode != the xit wait status");
        assert_eq!(sfield(ver, "pid="), 361);
        assert_eq!(sfield(ver, "ppid="), 1);
        assert_eq!(sfield(ver, "uid="), 0);
        let fl = u32::from_str_radix(&ver.split(" fl=").nth(1).unwrap()[..2], 16).expect("fl hex");
        assert_eq!(fl, 0x03, "fl != AFORK|ASU");
        assert_eq!(fl & 0x01, 0x01, "AFORK clear on the wire");
        assert_eq!(fl & 0x02, 0x02, "ASU clear on the wire");
        let vr = u32::from_str_radix(&ver.split(" vr=").nth(1).unwrap()[..2], 16).expect("vr hex");
        assert_eq!(vr, 0x03, "vr != acct_v3|LE byteorder");
        let ut = sfield(ver, "ut=");
        assert_eq!(ut, 303, "ut drifted");
        // 303 is a valid comp_t decode only from raw 303
        // (exp 0): any nonzero exponent decodes a multiple
        // of 8, and 303 is odd.
        assert_eq!(comp_t(303), 303);
        assert!(303 % 8 != 0, "ut=303 cannot carry an exponent");
        let etx =
            u32::from_str_radix(&ver.split(" etx=").nth(1).unwrap()[..8], 16).expect("etx hex");
        let etime = f32::from_bits(etx);
        assert_eq!(etime, 429.0, "ac_etime != 429 AHZ ticks");
        // elapsed (429 ticks = 4.29s) >= utime (303 ticks =
        // 3.03s) -- the busy window is consistent with its
        // elapsed span.
        assert!(ut as f64 <= etime as f64 + 1.0);
        assert_eq!(sfield(ver, "st="), 0, "stime nonzero");
        assert_eq!(sfield(ver, "io="), 0);
        assert_eq!(sfield(ver, "rw="), 0);
        assert_eq!(sfield(ver, "ri="), 0, "record index != 0");
        assert_eq!(sfield(ver, "nrec="), 1, "stray records on wire");
    }

    /// The persona ABI: the lane door carries the x86_64
    /// syscall numbers (acct 163, setuid 105, prctl 157),
    /// PR_SET_NAME=15, the real errno literals
    /// (EPERM=1/ENOENT=2/EACCES=13/ENOSYS=38), O_CREAT/
    /// O_TRUNC octals, the 64-byte acct_v3 layout offsets
    /// + the upstream comp_t decode; the persona's reads
    /// are exactly the uapi field offsets.
    #[test]
    fn persona_door_and_abi() {
        let h = read_anchor(UART_H);
        for (name, want) in [
            ("W25_SYS_acct", "163"),
            ("W25_SYS_setuid", "105"),
            ("W25_SYS_prctl", "157"),
            ("W25_PR_SET_NAME", "15"),
            ("W25_EPERM", "1"),
            ("W25_ENOENT", "2"),
            ("W25_EACCES", "13"),
            ("W25_ENOSYS", "38"),
            ("W25_ACCT_V3_LEN", "64"),
            ("W25_ACCT_COMM", "16"),
            ("W25_O_CREAT", "00000100"),
            ("W25_O_TRUNC", "00001000"),
        ] {
            assert_eq!(define_of(&h, name), want, "{name} wrong value");
        }
        // the comp_t decoder is the upstream formula.
        assert!(h.contains("(v & 0x1fff) << (3 * (v >> 13))"));
        // the persona issues the real calls.
        let c = read_anchor(INIT_C);
        for needle in [
            "w25_acct(",      // 163
            "w25_setuid(",    // 105
            "w25_prctl(",     // 157
            "w25_wait4(",     // 61
            "w25_fork()",     // 57
            "w25_pipe(",      // 22
            "w25_getpid()",   // 39
            "w25_getppid()",  // 110
            "w25_mount(",     // 165
            "w25_exit_group", // 231
            "w25_open(",      // 2
            "w25_read(",      // 0
            "w25_close(",     // 3
            "w25_ioctl(",     // 16
        ] {
            assert!(c.contains(needle), "init.c missing {needle}");
        }
        // The record reads are the real uapi offsets.
        for (field, off) in [
            ("fl", "w25_av3_u8(r, 0)"),
            ("vr", "w25_av3_u8(r, 1)"),
            ("ec", "w25_av3_u32(r, 4)"),
            ("uid", "w25_av3_u32(r, 8)"),
            ("pid", "w25_av3_u32(r, 16)"),
            ("ppid", "w25_av3_u32(r, 20)"),
            ("etx", "w25_av3_u32(r, 28)"),
            ("ut", "w25_av3_comp(r, 32)"),
            ("stf", "w25_av3_comp(r, 34)"),
            ("io", "w25_av3_comp(r, 38)"),
            ("rw", "w25_av3_comp(r, 40)"),
            ("comm", "r[48 + i]"),
        ] {
            assert!(c.contains(off), "init.c {field} offset drifted");
        }
        assert!(c.contains("rc == -W25_ENOENT"));
        assert!(c.contains("rc == -W25_EACCES"));
        assert!(c.contains("kid_rc == -W25_EPERM"));
    }

    /// Emit-after-check: every counted stage mark emits only
    /// inside its own ok-branch (the unguarded `init` event
    /// banner is consistent with the doc's own enumeration),
    /// every abort path emits `w25ac fail <stage>`/`w25ax
    /// fail <stage>` -- the `fail` token between prefix and
    /// stage name makes a counted needle structurally unable
    /// to alias a fail line, and no fail-emit literal
    /// contains any counted needle.
    #[test]
    fn emit_after_check_contract() {
        let c = read_anchor(INIT_C);
        for (gate, emit) in [
            ("fil_ok =", "veridian-ldd guest: w25ac fil fd="),
            ("arm_ok =", "veridian-ldd guest: w25ac arm rc=0"),
            ("xit_ok =", "veridian-ldd guest: w25ac xit"),
            ("rec_ok =", "veridian-ldd guest: w25ac rec fd="),
            ("ver_ok =", "veridian-ldd guest: w25ac ver ri="),
            ("dis_ok =", "veridian-ldd guest: w25ac dis rc=0"),
            ("eno_ok =", "veridian-ldd guest: w25ac eno rc=-2"),
            ("reg_ok =", "veridian-ldd guest: w25ac reg rc=-13"),
            ("epm_ok =", "veridian-ldd guest: w25ac epm"),
        ] {
            let g = line_idx(&c, gate);
            let e = line_idx(&c, emit);
            assert!(g < e, "{emit} precedes its gate {gate}");
            // the emit sits inside `if (<gate>_ok)` -- a
            // branch line lies between the assignment and
            // the emit.
            let branch = c
                .lines()
                .skip(g)
                .take(e - g)
                .filter(|l| l.trim_start().starts_with("if (") && l.contains("_ok)"))
                .count();
            assert!(branch > 0, "no ok-branch between {gate} and {emit}");
        }
        // The kid's arm mark: PR_SET_NAME check precedes the
        // emit (fail path emits w25ax fail kid + exits 3).
        let prctl = line_idx(&c, "w25_prctl(W25_PR_SET_NAME");
        let kid_emit = line_idx(&c, "veridian-ldd guest: w25ax kid pid=");
        let kid_fail = line_idx(&c, "w25ax fail kid");
        assert!(prctl < kid_fail && kid_fail < kid_emit);
        // No fail-emit literal contains a counted needle --
        // the `fail` token between prefix and stage makes
        // aliasing structurally impossible.
        let fails: Vec<&str> = c
            .lines()
            .filter(|l| l.contains("w25ac fail") || l.contains("w25ax fail"))
            .collect();
        assert!(fails.len() >= 10, "fail emitters missing");
        for fl in &fails {
            for (_, needle) in &NEEDLES {
                assert!(!fl.contains(needle), "fail emit aliases {needle}: {fl}");
            }
        }
        // The census carries zero fail-exclusion guards.
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("w25ac fail") && !leg.contains("w25ax fail"),
            "census carries a fail-exclusion guard"
        );
    }

    /// Census machinery: twelve counters each armed at
    /// exactly two sites (THR live-line arm + tail-flush
    /// mirror), printed once each on the `w25ac done:` line
    /// which follows the w25pt census block.
    #[test]
    fn census_machinery_honest() {
        let leg = read_anchor(LEG_RS);
        for var in [
            "w25ac_ini",
            "w25ac_fil",
            "w25ac_arm",
            "w25ac_xit",
            "w25ac_rec",
            "w25ac_ver",
            "w25ac_dis",
            "w25ac_eno",
            "w25ac_reg",
            "w25ac_epm",
            "w25ac_all",
            "w25ax_kid",
        ] {
            assert_eq!(
                leg.matches(&format!("let mut {var} = 0u64")).count(),
                1,
                "{var} not declared once"
            );
            assert_eq!(
                leg.matches(&format!("{var} += 1")).count(),
                2,
                "{var} armed a non-2 number of times"
            );
            assert_eq!(
                leg.matches(&format!("print_u64({var})")).count(),
                1,
                "{var} printed a non-1 number of times"
            );
        }
        for (_, needle) in &NEEDLES {
            assert_eq!(
                leg.matches(&format!("contains(\"{needle}\")")).count(),
                2,
                "needle {needle} armed a non-2 number of times"
            );
        }
        let pt_block = line_idx(&leg, "w25pt done:");
        let acct_done = line_idx(&leg, "w25ac done:");
        assert!(pt_block < acct_done, "w25ac done not after w25pt");
        // the print order matches the census field order:
        // each ` {field}=` literal lands after the previous
        // one, inside this block (other personas print the
        // same field names earlier in the file -- the search
        // must advance inside the w25ac block itself).
        let mut cursor = acct_done;
        for (field, _) in &NEEDLES {
            cursor = line_idx_after(&leg, &format!(" {field}="), cursor - 1);
        }
    }

    /// Every wire mark traces to an emitter literal in the
    /// committed persona source -- no mark is unattributable.
    #[test]
    fn emitters_produce_carrier() {
        let c = read_anchor(INIT_C);
        for emit in [
            "veridian-ldd guest: w25ac init pid=",
            " ppid=",
            "veridian-ldd guest: w25ac fil fd=",
            " path=/acct.log ok=1",
            "veridian-ldd guest: w25ac arm rc=0",
            "veridian-ldd guest: w25ax kid pid=",
            " comm=w25ackid ok=1",
            "veridian-ldd guest: w25ac xit",
            " xst=7 ok=1",
            "veridian-ldd guest: w25ac rec fd=",
            " nrec=",
            "veridian-ldd guest: w25ac ver ri=",
            " etx=",
            "veridian-ldd guest: w25ac dis rc=0",
            "veridian-ldd guest: w25ac eno rc=-2",
            "veridian-ldd guest: w25ac reg rc=-13",
            "veridian-ldd guest: w25ac epm",
            " xst=5 ok=1",
            "veridian-ldd guest: w25ac all",
            "veridian-ldd guest: w25nz printk-mute",
            "veridian-ldd guest: w25nz echo-off n/a",
            "veridian-ldd guest: w25nz mounts=",
        ] {
            assert!(c.contains(emit), "no emitter for {emit}");
        }
        // And the fail-side emitters exist for every stage.
        for fail in [
            "w25ac fail fil",
            "w25ac fail arm",
            "w25ac fail xit",
            "w25ac fail rec",
            "w25ac fail ver",
            "w25ac fail dis",
            "w25ac fail eno",
            "w25ac fail reg",
            "w25ac fail epm",
            "w25ax fail kid",
            "w25ac fail frk",
            "w25ac fail fr2",
            "w25ac fail pip",
        ] {
            assert!(c.contains(fail), "no fail emitter for {fail}");
        }
    }

    /// Fabrication bound: the 64 record bytes can ONLY be
    /// the kernel's O_APPEND write inside do_exit -- the
    /// persona's own /acct.log handle is created O_TRUNC
    /// and closed before `arm`, and the re-open is
    /// O_RDONLY. The only w25_write call sites are the
    /// printk-mute byte and the epm child's 8-byte report
    /// pipe: nothing writes the accounting file.
    #[test]
    fn record_solely_kernel_sourced() {
        let c = read_anchor(INIT_C);
        // Opens of /acct.log: create(O_WRONLY|O_TRUNC) at
        // fil, w25_acct at arm + the epm child (the kernel
        // opens the path itself), O_RDONLY at rec. No O_RDWR
        // or second writer open of the path.
        assert_eq!(
            c.matches("w25_open(\"/acct.log\",").count(),
            2,
            "/acct.log opened a non-2 number of times"
        );
        assert_eq!(
            c.matches("w25_acct(\"/acct.log\")").count(),
            2,
            "/acct.log armed a non-2 number of times"
        );
        // w25_open(... not open(...): the header comment
        // quotes the ops bare.
        let fil_open = line_idx(&c, "w25_open(\"/acct.log\", O_WRONLY");
        // the parent arm is the w25_acct("/acct.log") AFTER
        // fil -- the first is inside acct_epm_kid's
        // definition (the child's own attempt, which the
        // kernel must refuse -EPERM).
        let arm_call = line_idx_after(&c, "rc = w25_acct(\"/acct.log\");", fil_open);
        let rec_open = line_idx(&c, "w25_open(\"/acct.log\", O_RDONLY");
        assert!(
            fil_open < arm_call && arm_call < rec_open,
            "open order drifted"
        );
        // the create fd is closed before arm is reached.
        let closes = c
            .lines()
            .enumerate()
            .skip(fil_open)
            .take(arm_call - fil_open)
            .filter(|(_, l)| l.contains("w25_close((int)fd)"))
            .count();
        assert_eq!(closes, 1, "acct fd not closed before arm");
        // w25_write call sites: the printk-mute byte + the
        // epm report pipe only -- never the /acct.log fd.
        let writes: Vec<&str> = c.lines().filter(|l| l.contains("w25_write(")).collect();
        assert_eq!(writes.len(), 2, "unexpected w25_write sites");
        for w in &writes {
            assert!(
                w.contains("rep_w") || w.contains("\"0\""),
                "persona writes something else: {w}"
            );
        }
        // The read-back consumes what the kernel appended.
        assert!(c.contains("w25_read((int)fd, rec_buf"));
        // The verifier walks the read-filled buffer: ac_comm
        // match + ac_pid == the forked pid + ac_exitcode ==
        // the wait status.
        assert!(c.contains("w25_av3_u32(r, 16) == (unsigned long)c"));
        assert!(c.contains("w25_av3_u32(r, 4) == 0x700"));
    }

    /// Sequencing facts: the accounting-armed window is
    /// exactly [arm, dis] -- the epm child's exit is reaped
    /// AFTER `dis` so it writes no record (nrec=1 = zero
    /// strays agrees), and the eno/reg/epm errno probes sit
    /// behind `dis` so an unexpectedly-succeeding probe
    /// could not re-arm -- each in fact fails before its
    /// open. The kid emits while the parent sits in wait4
    /// (single-writer COM1); the epm child emits no COM1
    /// mark at all (post-setuid it holds no ioperm).
    #[test]
    fn sequencing_facts_hold() {
        let c = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        // Code-site anchors (the header comment quotes the
        // ops bare, so the w25_-prefixed call sites are the
        // leg's own): fil open -> parent arm (the SECOND
        // w25_acct("/acct.log") -- the first is the epm
        // child's own attempt inside acct_epm_kid) -> kid
        // fork -> wait4 -> rec open -> ver decode -> dis
        // -> eno -> reg -> epm dispatch -> all emit.
        let order = {
            let fil = line_idx(&c, "w25_open(\"/acct.log\", O_WRONLY");
            vec![
                fil,
                line_idx_after(&c, "rc = w25_acct(\"/acct.log\");", fil),
                line_idx(&c, "c = w25_fork();"),
                line_idx(&c, "w = w25_wait4(c, &st, 0);"),
                line_idx(&c, "w25_open(\"/acct.log\", O_RDONLY"),
                line_idx(&c, "w25_av3_u8(r, 0)"),
                line_idx(&c, "rc = w25_acct(0);"),
                line_idx(&c, "w25_acct(\"/no-such-dir/x\")"),
                line_idx(&c, "w25_acct(\"/dev/null\")"),
                line_idx(&c, "acct_epm_kid(pip[1]);"),
                line_idx(&c, "veridian-ldd guest: w25ac all fil="),
            ]
        };
        for w in order.windows(2) {
            assert!(w[0] < w[1], "source leg order drifted");
        }
        // the kid's emit precedes its exit; the parent's
        // wait4 blocks while the kid emits.
        let kid_emit = line_idx(&c, "w25ax kid pid=");
        let kid_exit = line_idx(&c, "w25_exit_group(7);");
        assert!(kid_emit < kid_exit);
        // wire order agrees: kid between arm and xit; dis
        // before eno/reg/epm.
        let pos = |n: &str| log.lines().position(|l| l.contains(n)).expect("missing");
        assert!(pos("w25ac arm ") < pos("w25ax kid "));
        assert!(pos("w25ax kid ") < pos("w25ac xit "));
        assert!(pos("w25ac xit ") < pos("w25ac rec "));
        assert!(pos("w25ac rec ") < pos("w25ac ver "));
        assert!(pos("w25ac dis ") < pos("w25ac eno "));
        assert!(pos("w25ac eno ") < pos("w25ac reg "));
        assert!(pos("w25ac reg ") < pos("w25ac epm "));
        // the armed window saw exactly one exit.
        assert!(line_at(&log, 35697).contains("n=64 nrec=1"));
        // the epm child writes only the pipe.
        let epm_kid = line_idx(&c, "static void acct_epm_kid");
        let kid_body: String = c.lines().skip(epm_kid).take(15).collect();
        assert!(!kid_body.contains("w25_ln_str"), "epm child emits COM1");
        assert!(kid_body.contains("w25_write(rep_w"), "epm pipe missing");
        assert!(kid_body.contains("w25_setuid(65534)"), "epm setuid missing");
        assert!(kid_body.contains("w25_exit_group(rc == -W25_EPERM ? 5 : 4)"));
    }

    /// Merge scope: the merge window is exactly the lane's
    /// twelve files -- zero kernel/src/shared/libveridian
    /// bytes; init touched only at the loader.rs provenance
    /// comment (`limit: 4044` unchanged).
    #[test]
    fn merge_scope_zero_production_bytes() {
        let files = git_out(&["diff", "--name-only", &format!("{MERGE}^1"), MERGE]);
        let mut files: Vec<&str> = files.lines().collect();
        files.sort_unstable();
        let want = vec![
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_ACCT.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-acct.cmd.txt",
            "kernel/logs/w25-acct/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_acct.rs",
            "tools/linux-guest/pack-w25-acct-initramfs.sh",
            "tools/linux-guest/src/w25-acct-init.c",
            "tools/linux-guest/src/w25-acct-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        assert_eq!(files, want, "merge window drifted");
        for f in &files {
            for bad in ["kernel/src/", "shared/", "libveridian"] {
                assert!(!f.contains(bad), "production byte: {f}");
            }
        }
        // init/src/loader.rs touched only as a comment
        // append: the live `limit:` row is unchanged.
        let loader = read_anchor(LOADER_RS);
        assert_eq!(live_stage_span_limit(&loader), "4096"); /* heal (w25-heal-mechanical, AMBIENT_RED L1330): 4044->4096, quoted->"4096", quoted->"4096", quoted->"4096" -- armed literal superseded by the live 3840..4096 repartition */
        let diff = git_out(&[
            "diff",
            &format!("{MERGE}^1"),
            MERGE,
            "--",
            "init/src/loader.rs",
        ]);
        let mut added = 0usize;
        for line in diff.lines() {
            if line.starts_with('-') && !line.starts_with("---") {
                // The only removed line is the `limit: 4044,`
                // row itself -- the merge rewrote it with the
                // provenance comment appended; the bound
                // did not move.
                let body = line.trim_start_matches('-').trim_start();
                assert!(
                    body.starts_with("limit: 4044,"),
                    "loader.rs removed a non-limit line: {line}"
                );
            }
            if line.starts_with('+') && !line.starts_with("+++") {
                added += 1;
                let body = line.trim_start_matches('+').trim_start();
                assert!(
                    body.is_empty() || body.starts_with("//") || body.starts_with("limit: 4044,"),
                    "loader.rs added a non-comment line: {line}"
                );
            }
        }
        assert!(added > 0, "loader.rs comment append missing");
    }

    /// stage_span chain: the loader comment records the
    /// FEATURED union ELF re-measure (139 PT_LOAD pages =
    /// 114+14+11, demand 156, band 3888..4044 HELD) -- the
    /// live `limit:` row still reads 4044; the sidecar
    /// records the same figures + the ELF sha this review
    /// re-derived byte-identically.
    #[test]
    fn stage_span_chain_honest() {
        let loader = read_anchor(LOADER_RS);
        assert_eq!(live_stage_span_limit(&loader), "4096"); /* heal (w25-heal-mechanical, AMBIENT_RED L1331): 3888..4044->3840..4096, quoted->"4096", quoted->"4096", quoted->"4096" -- armed literal superseded by the live 3840..4096 repartition */
        for needle in [
            "139 PT_LOAD",
            "114+14+11",
            "demand 156",
            "w25ac",
            "4044..4096",
        ] {
            assert!(loader.contains(needle), "loader comment missing {needle}");
        }
        let sc = read_anchor(LANE_SIDECAR);
        // `demand 156` is line-wrapped in the record
        // (`demand\n156`) -- the single-line anchors are the
        // page-span terms + the band.
        for needle in [
            "139 PT_LOAD",
            "114+14+11",
            "3840..4096",
            "687dcc50bf58842616e6e6b0a97f4f942e731d4216a3770a79ebc8c201e870b8",
            "0x72000 -> 114",
            "0xda50 -> 14",
            "0xa958 -> 11",
        ] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Persona + pack rebuild: the sidecar records the
    /// deterministic shas this review re-derived
    /// byte-identically (init `1c973415..` 11456 B, cpio
    /// `ae6fc300..` 12800 B); the pack script carries the
    /// fixed-ino/fixed-mtime newc discipline that makes the
    /// cpio byte-identical run over run.
    #[test]
    fn persona_rebuild_deterministic() {
        let sc = read_anchor(LANE_SIDECAR);
        for sha in [
            "1c973415619e08d5d64becd6a39e3713ea77192395f4c16011412b9e83bb6d47",
            "ae6fc300e99d2eeb75b43263569a5be7657d6e9210169e459134389ec7e90fc3",
        ] {
            assert!(sc.contains(sha), "sidecar missing {sha}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["newc", "mtime", "070701", "-static -nostdlib"] {
            assert!(pack.contains(needle), "pack missing {needle}");
        }
        let c = read_anchor(INIT_C);
        assert!(c.contains("_start"), "persona missing _start");
    }

    /// Config derivation re-run against the committed
    /// payload: the bzImage is the same Alpine
    /// 6.6.14-0-virt kernel the carrier booted (version
    /// string byte-present in the file), it carries no
    /// IKCONFIG marker, and its decompressed vmlinux's
    /// kallsyms name the accounting entry points.
    #[test]
    fn config_derivation_kallsyms() {
        let bz = std::fs::read(repo_root().join(BZIMAGE)).expect("read bzImage");
        let text = String::from_utf8_lossy(&bz);
        assert!(
            text.contains("6.6.14-0-virt"),
            "committed bzImage is not the carrier's kernel"
        );
        let _generator_turn = crate::source_pins::generator_turn();
        let out = Command::new("python3")
            .arg("-c")
            .arg(
                r#"import re, zlib, sys
d = open(sys.argv[1], 'rb').read()
g = None
for o in [m.start() for m in re.finditer(b'\x1f\x8b\x08', d)]:
    try:
        x = zlib.decompressobj(31).decompress(d[o:])
        if len(x) > 1000000:
            g = x
            break
    except Exception:
        pass
assert g, 'no vmlinux stream found'
for s in sys.argv[2:]:
    pat = rb'(?<![A-Za-z0-9_])' + re.escape(s.encode()) + rb'(?![A-Za-z0-9_])'
    print(s, len(re.findall(pat, g)))
"#,
            )
            .arg(repo_root().join(BZIMAGE))
            .args([
                "__x64_sys_acct",
                "acct_on",
                "acct_process",
                "acct_collect",
                "acct_account_cputime",
                "acct_update_integrals",
                "acct_v3",
                "IKCFG",
            ])
            .output()
            .expect("python3 decompress runs");
        assert!(out.status.success(), "vmlinux decompress failed");
        let stdout = String::from_utf8_lossy(&out.stdout);
        let count = |name: &str| -> usize {
            stdout
                .lines()
                .find(|l| l.starts_with(name))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|n| n.parse().ok())
                .expect("symbol count missing")
        };
        for sym in [
            "__x64_sys_acct",
            "acct_on",
            "acct_process",
            "acct_collect",
            "acct_account_cputime",
            "acct_update_integrals",
            "acct_v3",
        ] {
            assert!(count(sym) > 0, "kallsyms missing {sym}");
        }
        assert_eq!(count("IKCFG"), 0, "IKCONFIG marker present after all");
    }

    /// Foreign censuses: every `w25*` persona-mark census
    /// on this wire prints all-zero -- the only nonzero
    /// persona census is w25ac's own. (The always-on
    /// platform lines w25rtc/w25mf/w25fp/w25fm carry
    /// hardware reads or sentinel fills, not persona marks.)
    /// And no committed foreign persona emits a string the
    /// twelve census needles would match.
    #[test]
    fn foreign_censuses_inert() {
        let log = read_anchor(LOG);
        let mut persona_censuses = 0usize;
        for line in log.lines() {
            if !line.contains(" done:") || !line.contains("[vmm_smoke] w25") {
                continue;
            }
            let is_reviewed = line.contains("w25ac done:");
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
                assert_eq!(
                    v.parse::<i64>().unwrap_or(0),
                    0,
                    "foreign census field nonzero: {line}"
                );
            }
        }
        assert!(persona_censuses > 10, "persona census sweep too thin");
        let ac = line_at(&log, 90245);
        assert!(ac.contains("ini=1"));
        assert!(ac.contains("xkd=1"));
        // Needle aliasing: no committed foreign persona emits
        // a string any of the twelve census needles match.
        for file in git_out(&["ls-files", "tools/linux-guest/src/"])
            .lines()
            .filter(|f| f.ends_with(".c") || f.ends_with(".h"))
        {
            if file == INIT_C || file == UART_H {
                continue;
            }
            let src = read_anchor(file);
            for (_, needle) in &NEEDLES {
                assert!(
                    !src.contains(needle.trim_end()),
                    "foreign persona {file} emits {needle}"
                );
            }
        }
    }

    /// Negative space: the carrier carries no fail marks,
    /// no panic/Oops/BUG/vec=0xd, no second `w25ac done`,
    /// and no stray `w25ac`/`w25ax` occurrences beyond the
    /// 12 marks + the census print.
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        for bad in [
            "w25ac fail",
            "w25ax fail",
            "Kernel panic",
            "BUG:",
            "Oops",
            "vec=0xd",
        ] {
            assert_eq!(log.matches(bad).count(), 0, "{bad} on wire");
        }
        let hits = log.matches("w25ac ").count() + log.matches("w25ax ").count();
        // 11 w25ac marks + the census print's `w25ac done`
        // + 1 w25ax mark = 13; nothing else floats.
        assert_eq!(hits, 13, "stray w25ac/w25ax strings on wire");
    }

    /// The claims surfaces (lane doc + impl sidecar +
    /// TRACK-U row) cite the carrier's own line numbers and
    /// sha -- each cited line resolves to the cited text.
    #[test]
    fn records_surfaces_consistent() {
        let doc = read_anchor(LANE_DOC);
        let sc = read_anchor(LANE_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let log = read_anchor(LOG);
        for needle in [
            "w25ac init pid=1 ppid=0",
            "w25ac fil fd=3 path=/acct.log ok=1",
            "w25ac arm rc=0 ok=1",
            "w25ax kid pid=361 comm=w25ackid ok=1",
            "w25ac xit st=00000700 xst=7 ok=1",
            "w25ac rec fd=3 n=64 nrec=1 ok=1",
            "w25ac dis rc=0 ok=1",
            "w25ac eno rc=-2 ok=1",
            "w25ac reg rc=-13 ok=1",
            "w25ac epm rc=-1 st=00000500 xst=5 ok=1",
            "w25ac done: ini=1 fil=1 arm=1 xit=1 rec=1 ver=1 dis=1 eno=1 reg=1 epm=1 all=1 xkd=1",
        ] {
            assert!(doc.contains(needle), "doc missing {needle}");
            assert!(log.contains(needle), "wire missing {needle}");
        }
        for needle in [
            "5861886bdf9e03c7f5c34f8a2b9023b76436553390bbd72325abf6c0bd898ca6",
            ":90245",
            ":90256",
        ] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(line_at(&log, 90245).contains("w25ac done:"));
        assert!(line_at(&log, 90256).contains("SYS_PROCESS_EXIT"));
        let row = tracker_row(&tracker, "| w25-acct |");
        assert!(row.contains("w25ac all fil=1"));
        assert!(row.contains("xkd=1"));
        // the impl's own pin file exists and holds its 8
        // tests.
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_acct.rs");
        assert_eq!(pin.matches("#[test]").count(), 8, "impl pin test count");
    }

    /// Lane bookkeeping: END decl, sorted MODS/ROWS admits,
    /// TRACK-U END row, gitignore negations, authored files
    /// US-ASCII, review doc verdict+findings.
    #[test]
    fn review_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_acct;" || successor_admits(last_mod.trim()),
            "r_rev_w25_acct must be the lib.rs END decl or a successor"
        );
        assert!(lib.contains("\"r_rev_w25_acct\""));
        assert!(lib.contains("\"| w25-acct-rev |\""));
        // Sorted MODS insert: r_rev_w25_acct <
        // r_rev_w25_acpi_poweroff (acct sorts before acpi).
        let mine = line_idx(&lib, "\"r_rev_w25_acct\"");
        let next = line_idx(&lib, "\"r_rev_w25_acpi_poweroff\"");
        assert!(mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: | w25-acct | then
        // | w25-acct-rev | then | w25-acpi-poweroff |.
        let impl_row = line_idx(&lib, "\"| w25-acct |\"");
        let rev_row = line_idx(&lib, "\"| w25-acct-rev |\"");
        let acpi_row = line_idx(&lib, "\"| w25-acpi-poweroff |\"");
        assert!(
            impl_row < rev_row && rev_row < acpi_row,
            "ROWS insert not pair-adjacent"
        );
        // TRACK-U singleton rev row at END position.
        let tracker = read_anchor(TRACKER);
        let rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-acct-rev |"))
            .collect();
        assert_eq!(rows.len(), 1, "rev row not singleton");
        let rev_pos = tracker.find("| w25-acct-rev |").unwrap();
        let impl_pos = tracker.find("| w25-acct |").unwrap();
        assert!(rev_pos > impl_pos, "rev row must follow the impl row");
        // gitignore negations for the evidence dir.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-acct/**/*.log"),
            "gitignore missing rev-w25-acct .log negation"
        );
        assert!(
            gi.contains("!kernel/logs/rev-w25-acct/**/*.txt"),
            "gitignore missing rev-w25-acct .txt negation"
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
        // The review doc names the verdict + all nine F-ids.
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25AC-REV-1",
            "F-W25AC-REV-2",
            "F-W25AC-REV-3",
            "F-W25AC-REV-4",
            "F-W25AC-REV-5",
            "F-W25AC-REV-6",
            "F-W25AC-REV-7",
            "F-W25AC-REV-8",
            "F-W25AC-REV-9",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // --- B. defect pins: assert the FIXED state; each is
    //        expected-red on this tree and flips green on
    //        the corr lane. Re-anchors pin the surface that
    //        still stands, never the defect text itself.

    /// F-W25AC-REV-1 (m): the doc names the wrong carrier
    /// kernel -- the claims surface says "the buildroot
    /// linux 7.1.13 carrier" while the carrier's own banner
    /// at :7242 reads `Linux version 6.6.14-0-virt ...
    /// #1-Alpine`.
    #[test]
    fn defect_m_w25ac_rev1_doc_names_wrong_kernel() {
        let doc = read_anchor(LANE_DOC);
        let log = read_anchor(LOG);
        // Re-anchor: the wire's banner still stands and the
        // doc still names a carrier.
        assert!(line_at(&log, 7242).contains("Linux version 6.6.14-0-virt"));
        assert!(doc.contains("carrier"), "doc lost its carrier claim");
        // FIXED: the doc names the kernel the carrier
        // actually booted.
        assert!(
            doc.contains("6.6.14-0-virt"),
            "doc still misidentifies the carrier kernel \
             (banner :7242 = Linux version 6.6.14-0-virt \
             Alpine, not buildroot 7.1.13)"
        );
        assert!(
            !doc.contains("buildroot linux 7.1.13"),
            "the wrong kernel name is still on the claims surface"
        );
    }

    /// F-W25AC-REV-2 (n): the sidecar's live-sibling census
    /// list cites `w25sh` at :90236 -- the wire's :90236 is
    /// `w25ss done:` and no `w25sh` census exists anywhere.
    #[test]
    fn defect_n_w25ac_rev2_sidecar_census_mislabel() {
        let sc = read_anchor(LANE_SIDECAR);
        let log = read_anchor(LOG);
        let leg = read_anchor(LEG_RS);
        // Re-anchor: the wire's :90236 still reads w25ss and
        // the sidecar still cites a census at that line.
        assert!(line_at(&log, 90236).contains("w25ss done:"));
        assert!(sc.contains(":90236"), "sidecar dropped the :90236 cite");
        // FIXED: no `w25sh` census name survives; the real
        // census is named.
        assert!(
            !leg.contains("w25sh"),
            "w25sh exists in the census machinery after all"
        );
        assert!(
            !sc.contains("w25sh"),
            "sidecar still cites the nonexistent w25sh census"
        );
        assert!(
            sc.contains("w25ss"),
            "sidecar still omits the real w25ss census at :90236"
        );
    }

    /// F-W25AC-REV-3 (n): the sidecar + TRACK-U claim
    /// `__acct_update_integrals` is a kallsyms entry; the
    /// committed bzImage's vmlinux carries
    /// `acct_update_integrals` (the caller) and no
    /// `__acct_update_integrals` (inlined). The doc's own
    /// list is already correct.
    #[test]
    fn defect_n_w25ac_rev3_kallsyms_symbol_name() {
        let sc = read_anchor(LANE_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let doc = read_anchor(LANE_DOC);
        // Re-anchor: the doc's correct name is still cited.
        assert!(doc.contains("acct_update_integrals"));
        // FIXED: no claims surface names the inlined
        // double-underscore symbol.
        let row = tracker_row(&tracker, "| w25-acct |");
        assert!(
            !sc.contains("__acct_update_integrals"),
            "sidecar still claims __acct_update_integrals present"
        );
        assert!(
            !row.contains("__acct_update_integrals"),
            "TRACK-U row still claims __acct_update_integrals"
        );
    }

    /// F-W25AC-REV-4 (n): uart.h documents ac_version as
    /// "0x83 on x86_64 (V3 + little-endian tag)"; the wire
    /// byte is 0x03 -- current uapi marks BIG-endian with
    /// 0x80, so x86_64 (LE) writes 3|0x00.
    #[test]
    fn defect_n_w25ac_rev4_ac_version_comment_stale() {
        let h = read_anchor(UART_H);
        let log = read_anchor(LOG);
        // Re-anchor: the wire's vr=03 still stands and the
        // header still documents the byte.
        assert!(line_at(&log, 38802).contains(" vr=03 "));
        assert!(h.contains("ac_version"), "uart.h lost the field doc");
        // FIXED: the comment records the byte the kernel
        // actually writes on x86_64 (0x80 is the BIG-endian
        // tag; a little-endian build writes 3|0x00).
        assert!(
            !h.contains("0x83"),
            "uart.h still documents ac_version as 0x83"
        );
        assert!(
            h.contains("0x03") || h.contains("0x00"),
            "uart.h comment names neither 0x03 nor the LE \
             0x00 byteorder"
        );
    }

    /// F-W25AC-REV-5 (n): uart.h documents ac_etime as
    /// "elapsed seconds"; the kernel stores AHZ ticks
    /// (USER_HZ=100) -- etx=0x43d68000 decodes to 429.0
    /// ticks (4.29s), consistent with ut=303 (< elapsed).
    #[test]
    fn defect_n_w25ac_rev5_ac_etime_units_mislabeled() {
        let h = read_anchor(UART_H);
        let log = read_anchor(LOG);
        // Re-anchor: the wire's etx and the header's field
        // doc both stand.
        assert!(line_at(&log, 38802).contains("etx=43d68000"));
        assert_eq!(f32::from_bits(0x43d68000), 429.0);
        assert!(h.contains("ac_etime"), "uart.h lost the field doc");
        // FIXED: the comment names ticks, not seconds.
        assert!(
            !h.contains("elapsed seconds"),
            "uart.h still calls ac_etime 'elapsed seconds'"
        );
        assert!(
            h.contains("ticks") || h.contains("AHZ") || h.contains("USER_HZ"),
            "uart.h etime comment names no time unit at all"
        );
    }

    /// F-W25AC-REV-6 (n): init.c's "~0.3s" spin comments
    /// (:20/:155/:180) are 10x under the measured window --
    /// the record's comp_t-decoded ac_utime is 303 AHZ
    /// ticks = 3.03s.
    #[test]
    fn defect_n_w25ac_rev6_spin_window_comment_stale() {
        let c = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        // Re-anchor: the measured window is still 303 ticks
        // and the spin loop still bounds 150000000.
        assert!(line_at(&log, 38802).contains(" ut=303 "));
        assert!(c.contains("150000000"), "spin bound moved");
        // FIXED: no comment still claims a ~0.3s window.
        assert!(
            !c.contains("0.3s"),
            "init.c still claims a ~0.3s spin (measured 3.03s)"
        );
    }

    /// F-W25AC-REV-7 (n): the carrier dir ships only the
    /// .log -- the `carrier-release.host-smp1-m768.cmd.txt`
    /// every sibling commits is absent, so the sidecar's
    /// quoted runner fields cite an uncommitted /tmp file.
    #[test]
    fn defect_n_w25ac_rev7_runner_record_uncommitted() {
        let sc = read_anchor(LANE_SIDECAR);
        // Re-anchor: the sibling convention still stands
        // (w25-ptrace's record is committed).
        assert!(
            anchor_path(SIBLING_LOG_CMD).exists(),
            "sibling .cmd.txt convention gone"
        );
        // FIXED: the record is committed beside the log
        // (the sibling convention), or the unverifiable
        // cites are dropped.
        assert!(
            anchor_path(LOG_CMD).exists() || !sc.contains("iter1_terminal_marker"),
            "the runner record is still uncommitted and the \
             sidecar still quotes its fields verbatim"
        );
    }

    /// F-W25AC-REV-8 (n): the ver/rec gates are weaker than
    /// the claims they evidence -- `fl & 0x01` pins AFORK
    /// only (the wire's fl=03 shows ASU too), `(vr & 0x7f)
    /// == 3` masks the byteorder bit, `nrec >= 1` allows
    /// strays the doc's zero-strays claim denies -- while
    /// the sidecar claims "every acct_v3 invariant ...
    /// lands byte-exact". FIXED: the gates pin what the
    /// claims assert, or the claims name the weaker gates.
    #[test]
    fn defect_n_w25ac_rev8_gates_looser_than_claims() {
        let c = read_anchor(INIT_C);
        let sc = read_anchor(LANE_SIDECAR);
        let log = read_anchor(LOG);
        // Re-anchor: the wire fields the gates are weak on
        // still stand (fl=03, vr=03, nrec=1).
        let ver = line_at(&log, 38802);
        assert!(ver.contains(" fl=03 ") && ver.contains(" vr=03 "));
        assert!(line_at(&log, 35697).contains("nrec=1"));
        // FIXED: gates tightened (fl fully pinned incl.
        // ASU, vr full-byte, nrec exact) OR the claims
        // surfaces name the weaker gates (the "byte-exact"
        // overclaim dropped).
        let fl_tight = c.contains("fl == 0x03")
            || c.contains("fl == 3")
            || c.contains("(fl & 0x03)")
            || c.contains("fl & 0x02");
        let vr_tight =
            c.contains("vr == 0x03") || c.contains("vr == 3") || !c.contains("vr & 0x7f");
        let nrec_tight = c.contains("nrec == 1") || !c.contains("nrec >= 1");
        let claims_honest = !sc.contains("byte-exact");
        assert!(
            (fl_tight && vr_tight && nrec_tight) || claims_honest,
            "gates still looser than the byte-exact claim \
             (fl&1, vr&0x7f, nrec>=1; 'byte-exact' still on \
             the sidecar)"
        );
    }

    /// F-W25AC-REV-9 (n): the unexercised acct surface is
    /// named nowhere -- acct on a directory, acct(NULL)
    /// when unarmed, re-arm switching the target file,
    /// record ordering under multiple exits, the
    /// zero-utime fast-exit record, the unchecked record
    /// fields (gid/tty/btime/stime-value/mem/io/rw/minflt/
    /// majflt/swaps/etime-value), AFORK clearing on exec.
    /// FIXED: the lane doc enumerates the surface.
    #[test]
    fn defect_n_w25ac_rev9_unexercised_surface_unnamed() {
        let doc = read_anchor(LANE_DOC);
        // Re-anchor: the doc still ends at the sequencing
        // facts (its own structure stands).
        assert!(doc.contains("Two sequencing facts"));
        // FIXED: the doc names the unexercised surface --
        // the never-probed field names and ops are the
        // enumeration anchors.
        for needle in ["ac_gid", "ac_btime", "unexercised"] {
            assert!(
                doc.contains(needle),
                "doc still omits the unexercised surface \
                 ({needle} unmentioned)"
            );
        }
    }
}
