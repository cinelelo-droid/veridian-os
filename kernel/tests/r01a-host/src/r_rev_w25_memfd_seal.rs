//! Lane `rev-w25-memfd-seal`: the hostile independent
//! review of `w25-memfd-seal` (impl merged into
//! `wave1/integration` at `f5e418750` -- merge parents
//! `abdd9f93c` / `ca32911c3`; review cut from the same tip
//! `f5e418750`, so every anchor below is verified against
//! the exact tree the merge produced). Verdict: **REVISE**
//! -- 0 critical / 0 major / 2 minor / 3 notes. Review doc
//! `docs/reviews/REVIEW-W25-MEMFD-SEAL.md`; evidence
//! `kernel/logs/rev-w25-memfd-seal/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `71d7bbf8..bd4eefd`,
//! 123,914 lines, clean SYS_PROCESS_EXIT teardown as the
//! last line, the committed `.cmd.txt` runner record's
//! marker_misses=0 + iter1_terminal_marker=observed +
//! exit_status=0), the 23-mark chain plus the `w25md done:`/
//! `w25me done:` censuses at the carrier's own line numbers
//! (:47945 ini pid=1 ppid=0 -> :49441 cre fd=3 fl=3 ino=2 ->
//! :50765 wrt rc=28 -> :52111 lrd cmp=1 -> :53651 tr0
//! grc=0 src=0 cmp=1 -> :54812 gs0 rc=0 -> :56211 sl1
//! mask=15 -> :57393/:58576/:59759/:60942 wep/trg/trs/sl2
//! each rc=-1 (-EPERM) -> :62125 gs1 rc=15 -> :63818 map
//! va=51ffa000 cmp=1 um=0 -> :65023 reg rc=-22 -> :66259
//! efl rc=-22 -> :67367 cl rc=0 -> :70966 all 15 fields=1;
//! then :72484 w25me cre fd=3 ino=3 dif=1 -> :73808 wrt
//! rc=26 -> :75154 lrd cmp=1 -> :76315 gs0 rc=0 -> :77454
//! cl -> :79298 all; censuses :123908/:123909 all fields
//! 1), the wire order ini<cre<wrt<lrd<tr0<gs0<sl1<wep<trg<
//! trs<sl2<gs1<map<reg<efl<cl<all<me-cre<me-wrt<me-lrd<
//! me-gs0<me-cl<me-all<census, the census recount (each of
//! the 23 fields == its raw mark count, 1 each), the field
//! decodes (fl=3 = MFD_CLOEXEC|MFD_ALLOW_SEALING, mask=15 =
//! the full 0x0f seal mask walked 0->15 across gs0->gs1,
//! wep/trg/trs/sl2 -1 = -EPERM, reg/efl -22 = -EINVAL,
//! ino=2 vs ino=3 the fresh-inode dif=1), the persona ABI
//! (x86_64 syscall nrs 5/8/9/11/77/72/319, F_ADD_SEALS=1033,
//! F_GET_SEALS=1034, seal bits 0x01/0x02/0x04/0x08,
//! F_SEAL_ALL=0x0f, MFD_CLOEXEC=0x01, MFD_ALLOW_SEALING=0x02,
//! errno literals 1/22/38, the 6-arg sc6 mmap form, st_ino
//! @ offset 8), the emit-after-check contract re-derived
//! HONESTLY (22 of 23 counted stages emit inside their
//! `_ok` branch; `ini` is the single unconditional emit --
//! F-W25MD-REV-1), the fail-token aliasing bound (`fail`
//! between prefix and stage can never match a counted
//! needle), the census machinery (17 `w25md_*` + 6 `w25me_*`
//! counters x2 arm sites each, the two `done:` prints after
//! `w25tm done:`), the merge-scope diff (thirteen files,
//! zero kernel/src/shared/libveridian bytes, init touched
//! only at the loader.rs limit-line rewrite), the
//! stage_span chain (FEATURED union ELF re-measured
//! byte-identical: sha256 `ae3e0409..e79d`, 141 PT_LOAD =
//! 116+14+11, demand 158, live `limit: 4046`), the
//! persona+pack byte-identical rebuild (init `ecdf2672..`,
//! cpio `c46b94f6..`), the disclosed deviations verified
//! true (wire pair `w25md`/`w25me` vs mount-fs's claimed
//! `w25mf`/`w25mx`; flags=0x3 vs the born-F_SEAL_SEAL kernel
//! truth; procfs `/proc/sys/kernel/printk` for the -EINVAL
//! bound; -ENOSYS bound = `fail cre` + park), and the
//! foreign-census inertness (every sibling persona-mark
//! census prints all-zero on this wire; the always-on
//! w25rtc/w25mf/w25fp/w25fm lines carry platform counters
//! or sentinel fills, not persona marks).
//!
//! Five `defect_*` pins assert the corrected states and
//! stay expected-red until a corr lane heals the surfaces:
//!
//! - `defect_m_w25md_rev1_ini_emits_before_check` -- the
//!   `w25md ini` mark emits unconditionally (init.c :239-244)
//!   with a literal `ok=1` BEFORE its own bound
//!   `if (pid != 1) park()` (:245-246) -- the only counted
//!   stage whose emit precedes its check, and the only
//!   counted mark whose `ok` field is not derived from a
//!   gate result: a non-pid-1 persona would still post
//!   `w25md ini pid=7 ppid=1 ok=1` and park, the counted
//!   arm firing anyway. The lane's own contract ("a counted
//!   `w25md <stage>`/`w25me <stage>` mark is emitted only
//!   after the stage's rc check passed") is stated on six
//!   surfaces (init.c :66-73, the lane doc's stage-chain
//!   lead + census section, the sidecar's GUEST DELTA +
//!   CENSUS sections, the impl pin's header, the TRACK-U
//!   row) and is false at ini. FIXED: the ini emit lands
//!   behind the pid gate like every other stage's.
//! - `defect_m_w25md_rev2_seal_scope_misdescribed` -- six
//!   claims surfaces assert seals are memfd-scoped and a
//!   '/'-created tmpfs file is "self-sealed" answering
//!   -EPERM ("proven by run 1"): uart.h :41-44 (inventing a
//!   nonexistent `FMODE_MEMFD` door), init.c :451-459, the
//!   doc's reg stage (:91-100), the sidecar's DEVIATIONS-3 +
//!   VERDICT, the impl pin header (:28-29), the TRACK-U
//!   row. Kernel truth (mm/memfd.c re-derived):
//!   `memfd_file_seals_ptr` covers ANY shmem inode -- every
//!   tmpfs regular file included -- and hugetlbfs; a
//!   '/'-created file is born `seals=0`, not self-sealed,
//!   and a writable fd on it ACCEPTS F_ADD_SEALS (rc=0).
//!   -EPERM sources in `memfd_add_seals` are exactly
//!   `!(f_mode & FMODE_WRITE)` (checked FIRST, on any
//!   filesystem) and `*file_seals & F_SEAL_SEAL`; run-1's
//!   observed `-1` is consistent only with the FMODE_WRITE
//!   door (a read-only fd) and proves nothing about
//!   self-sealing. The demonstrated bound itself is real:
//!   -EINVAL on the procfs non-shmem inode is the honest
//!   "seals need a shmem/hugetlbfs backing" bound.
//!   FIXED: the claims surfaces state the real contract
//!   (seals are shmem/hugetlbfs-scoped; a tmpfs '/'-file
//!   accepts seals on a writable fd -- the bound is
//!   unreachable there because sealing SUCCEEDS, not
//!   because the file is self-sealed; run-1's -EPERM was
//!   the FMODE_WRITE door).
//! - `defect_n_w25md_rev3_sidecar_init_size_wrong` -- the
//!   sidecar (:60) claims "the packed init is the w25md
//!   persona binary, 11624 bytes"; the init binary the same
//!   file's sha256 (`ecdf2672..9823a`, cited twice) proves
//!   is 11608 bytes -- a stale figure from the superseded
//!   run-1 persona. FIXED: the sidecar records the real
//!   size.
//! - `defect_n_w25md_rev4_foreign_census_claim_overbroad`
//!   -- the sidecar (:41) claims "every foreign w25 census
//!   printed all-zero fields"; `w25mf done:` (:123886)
//!   prints -1 sentinel fills and w25rtc/w25fp/w25fm print
//!   platform counters. The enumerated =0 list (:156-159)
//!   is exact, but the lead-in is literally false. FIXED:
//!   the claim scopes to persona-mark censuses (or names
//!   the always-on exceptions).
//! - `defect_n_w25md_rev5_unexercised_surface_unnamed` --
//!   the never-probed seal surface is named nowhere:
//!   MFD_HUGETLB (the other sealable backing -- a real
//!   -EINVAL-vs-success discriminator), the born-sealed
//!   bound itself (MFD_ALLOW_SEALING=0 -> F_GET_SEALS==1 ->
//!   F_ADD_SEALS -EPERM; it is the load-bearing
//!   justification for the flags=0x3 deviation and is
//!   asserted kernel truth, never guest-exercised),
//!   F_SEAL_FUTURE_WRITE (0x10), F_SEAL_EXEC (0x20), the
//!   writable-map-then-seal -EBUSY bound, MAP_SHARED
//!   semantics, and dup()/fork seal sharing (seals are
//!   inode-scoped). FIXED: the lane doc enumerates the
//!   surface.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_memfd_seal.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-memfd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-memfd-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-memfd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MEMFD_SEAL.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-memfd-seal.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_memfd_seal.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-MEMFD-SEAL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-memfd-seal.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-memfd-seal/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-memfd-seal/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-memfd-seal/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-memfd-seal/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-memfd-seal/suite-failed-diff.txt";

    /// The merge this lane reviews.
    const MERGE: &str = "f5e418750";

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
    /// after `after`.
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

    /// Parse a signed `key=value` (rcs carry negative values
    /// verbatim).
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
    /// `| w25-memfd-seal |`), or an empty string.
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

    /// The 23 counted census needles in wire order (the
    /// leg's arm literals, trailing space included): 17
    /// `w25md` stages + 6 `w25me` stages.
    const NEEDLES: [(&str, &str); 23] = [
        ("ini", "w25md ini "),
        ("cre", "w25md cre "),
        ("wrt", "w25md wrt "),
        ("lrd", "w25md lrd "),
        ("tr0", "w25md tr0 "),
        ("gs0", "w25md gs0 "),
        ("sl1", "w25md sl1 "),
        ("wep", "w25md wep "),
        ("trg", "w25md trg "),
        ("trs", "w25md trs "),
        ("sl2", "w25md sl2 "),
        ("gs1", "w25md gs1 "),
        ("map", "w25md map "),
        ("reg", "w25md reg "),
        ("efl", "w25md efl "),
        ("cl", "w25md cl "),
        ("all", "w25md all "),
        ("cre", "w25me cre "),
        ("wrt", "w25me wrt "),
        ("lrd", "w25me lrd "),
        ("gs0", "w25me gs0 "),
        ("cl", "w25me cl "),
        ("all", "w25me all "),
    ];

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// the committed runner record's own figures, the
    /// teardown tail, zero fault records.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 123_914, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "71d7bbf80fb8c98edc4ad477b03bb560af53ee99d2885edbfe6e8f54fbd4eefd",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "marker_misses=0",
            "iter1_terminal_marker=observed",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "runner record missing {needle}");
        }
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
        for bad in [
            "w25md fail",
            "w25me fail",
            "Kernel panic",
            "BUG:",
            "Oops",
            "vec=0xd",
        ] {
            assert_eq!(log.matches(bad).count(), 0, "unexpected {bad}");
        }
    }

    /// The 23 persona marks + the two censuses, verbatim, at
    /// the carrier's own line numbers, in the claimed wire
    /// order -- each counted stage mark exactly once on the
    /// wire.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 23] = [
            (47945, "w25md ini pid=1 ppid=0 ok=1"),
            (49441, "w25md cre fd=3 fl=3 ino=2 ok=1"),
            (50765, "w25md wrt rc=28 n=28 ok=1"),
            (52111, "w25md lrd rc=28 cmp=1 ok=1"),
            (53651, "w25md tr0 grc=0 src=0 cmp=1 ok=1"),
            (54812, "w25md gs0 rc=0 ok=1"),
            (56211, "w25md sl1 rc=0 mask=15 ok=1"),
            (57393, "w25md wep rc=-1 ok=1"),
            (58576, "w25md trg rc=-1 ok=1"),
            (59759, "w25md trs rc=-1 ok=1"),
            (60942, "w25md sl2 rc=-1 ok=1"),
            (62125, "w25md gs1 rc=15 ok=1"),
            (63818, "w25md map va=51ffa000 cmp=1 um=0 ok=1"),
            (65023, "w25md reg rc=-22 ok=1"),
            (66259, "w25md efl rc=-22 ok=1"),
            (67367, "w25md cl rc=0 ok=1"),
            (70966, "w25md all cre=1 wrt=1 lrd=1 tr0=1 gs0=1 sl1=1 wep=1 trg=1 trs=1 sl2=1 gs1=1 map=1 reg=1 efl=1 cl=1 ok=1"),
            (72484, "w25me cre fd=3 ino=3 dif=1 ok=1"),
            (73808, "w25me wrt rc=26 n=26 ok=1"),
            (75154, "w25me lrd rc=26 cmp=1 ok=1"),
            (76315, "w25me gs0 rc=0 ok=1"),
            (77454, "w25me cl rc=0 ok=1"),
            (79298, "w25me all cre=1 wrt=1 lrd=1 gs0=1 cl=1 ok=1"),
        ];
        let mut prev = 0usize;
        for (n, mark) in marks {
            let line = line_at(&log, n);
            assert!(line.contains(mark), ":{n} does not carry {mark}");
            assert!(n > prev, "mark order broke at :{n}");
            prev = n;
        }
        // Each counted needle appears exactly once.
        for (_, needle) in &NEEDLES {
            assert_eq!(
                log.matches(needle).count(),
                1,
                "needle {needle} counted {} times",
                log.matches(needle).count()
            );
        }
        // The hush marks precede the first counted mark.
        assert!(line_idx(&log, "w25nz echo-off0") < 47944);
        assert!(line_idx(&log, "w25nz mounts=0") < 47944);
        // The censuses close the wire, then teardown.
        assert!(line_at(&log, 123908).contains("[vmm_smoke] w25md done:"));
        assert!(line_at(&log, 123909).contains("[vmm_smoke] w25me done:"));
        assert!(line_at(&log, 123914).contains("SYS_PROCESS_EXIT"));
    }

    /// Census recount: each of the 23 `done:` fields equals
    /// its raw mark count on the wire (1 each) -- the census
    /// reports observed marks, nothing else.
    #[test]
    fn census_recount_honest() {
        let log = read_anchor(LOG);
        let done_md = line_at(&log, 123908);
        let done_me = line_at(&log, 123909);
        for (field, needle) in &NEEDLES {
            let observed = log.matches(needle).count() as i64;
            let reported = if needle.starts_with("w25md") {
                sfield(done_md, &format!("{field}="))
            } else {
                sfield(done_me, &format!("{field}="))
            };
            assert_eq!(reported, observed, "census field {field} lies");
            assert_eq!(reported, 1, "census field {field} not 1");
        }
        // w25md's 17 fields and w25me's 6 are the whole
        // lines: no extra fields ride along.
        let md_fields = done_md
            .split(" done:")
            .nth(1)
            .unwrap_or("")
            .split_whitespace()
            .filter(|kv| kv.contains('='))
            .count();
        let me_fields = done_me
            .split(" done:")
            .nth(1)
            .unwrap_or("")
            .split_whitespace()
            .filter(|kv| kv.contains('='))
            .count();
        assert_eq!(md_fields, 17, "w25md census field count");
        assert_eq!(me_fields, 6, "w25me census field count");
    }

    /// Field decodes recomputed: every reported field equals
    /// its wire value, and the errno/flag literals decode
    /// against the persona's own uapi constants.
    #[test]
    fn record_field_decodes_recomputed() {
        let log = read_anchor(LOG);
        let uart = read_anchor(UART_H);
        // The errno literals the marks print are the persona
        // header's own values.
        assert_eq!(define_of(&uart, "W25_EPERM").parse::<i64>(), Ok(1));
        assert_eq!(define_of(&uart, "W25_EINVAL").parse::<i64>(), Ok(22));
        assert_eq!(define_of(&uart, "W25_ENOSYS").parse::<i64>(), Ok(38));
        // cre: fd=3 (first free slot), fl=3 =
        // MFD_CLOEXEC|MFD_ALLOW_SEALING, ino=2 kernel-issued.
        let cre = line_at(&log, 49441);
        assert_eq!(sfield(cre, "fd="), 3);
        assert_eq!(sfield(cre, "fl="), 0x3);
        assert_eq!(sfield(cre, "ino="), 2);
        assert_eq!(define_of(&uart, "W25_MFD_CLOEXEC"), "0x01");
        assert_eq!(define_of(&uart, "W25_MFD_ALLOW_SEALING"), "0x02");
        // The -EPERM legs carry -1; -EINVAL legs carry -22.
        for n in [57393usize, 58576, 59759, 60942] {
            assert_eq!(sfield(line_at(&log, n), "rc="), -1, ":{n} not -EPERM");
        }
        for n in [65023usize, 66259] {
            assert_eq!(sfield(line_at(&log, n), "rc="), -22, ":{n} not -EINVAL");
        }
        // The seal mask walked 0 -> 15 == the full 0x0f
        // (SEAL|SHRINK|GROW|WRITE) the persona added at sl1.
        assert_eq!(sfield(line_at(&log, 54812), "rc="), 0);
        assert_eq!(sfield(line_at(&log, 56211), "mask="), 0x0f);
        assert_eq!(sfield(line_at(&log, 62125), "rc="), 0x0f);
        assert_eq!(define_of(&uart, "W25_F_SEAL_ALL"), "0x0f");
        assert_eq!(define_of(&uart, "W25_F_SEAL_SEAL"), "0x01");
        assert_eq!(define_of(&uart, "W25_F_SEAL_WRITE"), "0x08");
        // The pre-seal truncate bound: grow 8192 + shrink
        // back, both rc=0, payload still byte-exact.
        let tr0 = line_at(&log, 53651);
        assert_eq!(sfield(tr0, "grc="), 0);
        assert_eq!(sfield(tr0, "src="), 0);
        assert_eq!(sfield(tr0, "cmp="), 1);
        // mmap-after-seal byte-exact: kernel-chosen va,
        // cmp=1, munmap rc=0.
        let map = line_at(&log, 63818);
        assert!(map.contains(" va=51ffa000"));
        assert_eq!(sfield(map, "cmp="), 1);
        assert_eq!(sfield(map, "um="), 0);
        // Fresh-inode: w25me's ino=3 != the first's ino=2,
        // dif computed (not asserted literal).
        let e_cre = line_at(&log, 72484);
        assert_eq!(sfield(e_cre, "fd="), 3);
        assert_eq!(sfield(e_cre, "ino="), 3);
        assert_eq!(sfield(e_cre, "dif="), 1);
        assert_eq!(sfield(line_at(&log, 76315), "rc="), 0);
    }

    /// The persona ABI: the lane-local header carries the
    /// real x86_64 syscall numbers (fstat 5, lseek 8, mmap 9,
    /// munmap 11, ftruncate 77, fcntl 72, memfd_create 319),
    /// F_ADD_SEALS=1033/F_GET_SEALS=1034 (F_LINUX_SPECIFIC_
    /// BASE 1024 + 9/10), the seal bits, the MFD flag
    /// literals, the 6-arg sc6 form for mmap, and st_ino at
    /// struct-stat offset 8.
    #[test]
    fn persona_door_and_abi() {
        let uart = read_anchor(UART_H);
        for (name, val) in [
            ("W25_SYS_fstat", "5"),
            ("W25_SYS_lseek", "8"),
            ("W25_SYS_mmap", "9"),
            ("W25_SYS_munmap", "11"),
            ("W25_SYS_ftruncate", "77"),
            ("W25_SYS_fcntl", "72"),
            ("W25_SYS_memfd_create", "319"),
            ("W25_F_ADD_SEALS", "1033"),
            ("W25_F_GET_SEALS", "1034"),
            ("W25_F_SEAL_SEAL", "0x01"),
            ("W25_F_SEAL_SHRINK", "0x02"),
            ("W25_F_SEAL_GROW", "0x04"),
            ("W25_F_SEAL_WRITE", "0x08"),
            ("W25_F_SEAL_ALL", "0x0f"),
            ("W25_MFD_CLOEXEC", "0x01"),
            ("W25_MFD_ALLOW_SEALING", "0x02"),
            ("W25_EPERM", "1"),
            ("W25_EINVAL", "22"),
            ("W25_ENOSYS", "38"),
        ] {
            assert_eq!(define_of(&uart, name), val, "{name} value drifted");
        }
        // The shared-door ABI the lane rides: the persona
        // issues the real raw syscalls.
        let c = read_anchor(INIT_C);
        for needle in [
            "w25_memfd_create(", // 319
            "w25_fcntl(",        // 72
            "w25_fstat(",        // 5
            "w25_lseek(",        // 8
            "w25_mmap(",         // 9
            "w25_munmap(",       // 11
            "w25_ftruncate(",    // 77
            "w25_open(",         // 2
            "w25_close(",        // 3
            "w25_write(",        // 1
            "w25_read(",         // 0
            "w25_getpid()",      // 39
            "w25_getppid()",     // 110
            "w25_mount(",        // 165
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        assert!(uart.contains("w25_sc6"), "mmap needs the 6-arg form");
        assert!(uart.contains("st_ino"), "header lost the ino decode");
    }

    /// Emit-after-check, re-derived honestly: 22 of the 23
    /// counted marks emit inside their own `*_ok` branch (or
    /// behind an inline fail emit + park); `w25md ini` is the
    /// SINGLE unconditional emit -- its literal `ok=1` posts
    /// before the `if (pid != 1) park()` bound. The defect
    /// pin asserts the FIXED state; this pin records the
    /// real shape. Fail marks carry `fail` between prefix
    /// and stage, so no counted needle can alias them, and
    /// the census carries zero fail-exclusion guards.
    #[test]
    fn emit_after_check_contract() {
        let c = read_anchor(INIT_C);
        // ini: emit precedes its own bound -- the one
        // violation (F-W25MD-REV-1). /* Re-aim
        // (integrator, corr-w25-memfd-seal): the corr fix
        // moved the emit behind the pid gate -- the
        // contract now asserts the fixed ordering
        // (gate < emit), same needles. */
        let ini_emit = line_idx(&c, "w25md ini pid=");
        let ini_gate = line_idx(&c, "if (pid != 1)");
        assert!(
            ini_gate < ini_emit,
            "ini emit must follow its pid gate (corr-w25-memfd-seal)"
        );
        // Every other counted stage's emit literal follows
        // its `*_ok` assignment AND sits inside a gated
        // branch (an `if (` line lies between them). The
        // `all` aggregates carry computed flags -- their
        // check IS the `ok = cre_ok && ...` conjunction,
        // emitted after it (no gate line owed).
        for (field, needle) in &NEEDLES {
            if *field == "ini" {
                continue;
            }
            let emit = line_idx(&c, &format!("guest: {}", needle.trim_end()));
            let (md_assign, me_assign, needs_if) = if *field == "all" {
                ("ok = cre_ok", "e_ok = e_cre", false)
            } else {
                ("", "", true)
            };
            let ok_assign = if *field == "all" {
                md_assign.to_string()
            } else {
                format!("{}_ok =", field)
            };
            // w25me rides its own e_<field> flag names.
            let me_ok = if *field == "all" {
                me_assign.to_string()
            } else {
                format!("e_{} =", field)
            };
            // The LAST ok-assign before the emit is the
            // stage's own (map_ok is zero-initialized then
            // re-set; the md/me pairs share field names).
            let assign = c
                .lines()
                .enumerate()
                .take(emit)
                .filter(|(_, l)| l.contains(&ok_assign) || l.contains(&me_ok))
                .map(|(i, _)| i)
                .last()
                .unwrap_or_else(|| panic!("no ok-assign for {field}"));
            if needs_if {
                let gated = c
                    .lines()
                    .skip(assign)
                    .take(emit - assign)
                    .any(|l| l.contains("if ("));
                assert!(gated, "{field}: no gate between assign and emit");
            }
        }
        // Fail emits exist for both prefixes and none of
        // them can alias a counted needle (`fail` sits
        // between prefix and stage).
        assert!(c.contains("\"veridian-ldd guest: w25md fail \""));
        assert!(c.contains("\"veridian-ldd guest: w25me fail \""));
        for line in c.lines() {
            if line.contains("w25md fail") || line.contains("w25me fail") {
                for (_, needle) in &NEEDLES {
                    assert!(
                        !line.contains(needle.trim_end()),
                        "fail line aliases counted needle {needle}: {line}"
                    );
                }
            }
        }
        // The census arms carry no fail-exclusion guard --
        // the needles cannot match a fail line.
        let leg = read_anchor(LEG_RS);
        for line in leg.lines() {
            if line.contains("w25md") || line.contains("w25me") {
                assert!(
                    !line.contains("!ln.contains(\"w25md fail")
                        && !line.contains("!ln.contains(\"w25me fail"),
                    "fail guard exists (census claim false)"
                );
            }
        }
    }

    /// Census machinery: seventeen `w25md_*` + six `w25me_*`
    /// counters, each armed at exactly two sites (THR
    /// live-line arm + tail-flush mirror), printed once each
    /// on the `w25md done:`/`w25me done:` lines which follow
    /// the w25tm census block.
    #[test]
    fn census_machinery_honest() {
        let leg = read_anchor(LEG_RS);
        assert_eq!(leg.matches("let mut w25md_").count(), 17);
        assert_eq!(leg.matches("let mut w25me_").count(), 6);
        // Every counted needle is armed at exactly two sites
        // (the THR live-line arm + the tail-flush mirror --
        // both quote the needle with its trailing space).
        for (_, needle) in &NEEDLES {
            let arm = format!("contains(\"{}\"", needle);
            assert_eq!(
                leg.matches(&arm).count(),
                2,
                "needle {needle} armed {} times",
                leg.matches(&arm).count()
            );
        }
        // Both census prints exist once each and follow the
        // w25tm block.
        assert_eq!(leg.matches("w25md done:").count(), 1);
        assert_eq!(leg.matches("w25me done:").count(), 1);
        let tm_done = line_idx(&leg, "w25tm done:");
        let md_done = line_idx(&leg, "w25md done:");
        let me_done = line_idx(&leg, "w25me done:");
        assert!(tm_done < md_done && md_done < me_done);
        // The field print order inside the w25md block is the
        // census order.
        let mut at = md_done;
        for field in [
            " cre=", " wrt=", " lrd=", " tr0=", " gs0=", " sl1=", " wep=", " trg=", " trs=",
            " sl2=", " gs1=", " map=", " reg=", " efl=", " cl=", " all=",
        ] {
            at = line_idx_after(&leg, field, at);
        }
        assert!(at < line_idx_after(&leg, "w18 done:", md_done));
    }

    /// Every wire mark traces to an emitter literal in the
    /// committed persona source -- no mark is unattributable
    /// (stale-log bound).
    #[test]
    fn emitters_produce_carrier() {
        let c = read_anchor(INIT_C);
        // Each counted mark's literal lives in init.c.
        for (_, needle) in &NEEDLES {
            assert!(
                c.contains(needle.trim_end()),
                "persona emits no literal for {needle}"
            );
        }
        // And the hush marks + the field-carrying emit
        // builders are real.
        // NB: the map literal is split across C string concat
        // ("w25md map" " va=") -- assert both fragments.
        for needle in [
            "w25nz echo-off",
            "w25nz mounts=",
            "w25md cre fd=",
            "w25md sl1 rc=",
            "w25md map",
            "\" va=\"",
            "w25me cre fd=",
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        let log = read_anchor(LOG);
        // No wire mark exists without a persona literal:
        // every w25md/w25me line on the wire is one of the
        // 23 counted marks or a census print.
        for line in log.lines() {
            if !line.contains("w25md ") && !line.contains("w25me ") {
                continue;
            }
            let counted = NEEDLES.iter().any(|(_, n)| line.contains(n));
            let census = line.contains("w25md done:") || line.contains("w25me done:");
            let garble = line.contains("ver1idian-ldd guest: w25nz");
            assert!(
                counted || census || garble,
                "unattributable wire line: {line}"
            );
        }
    }

    /// Sequencing facts: the hush marks precede the first
    /// counted mark; the two-persona order holds (md chain
    /// completes before me chain starts; the md `cl` frees
    /// fd=3 before me's `cre` reuses it); the censuses print
    /// as the chronological tail after every foreign census.
    #[test]
    fn sequencing_facts_hold() {
        let log = read_anchor(LOG);
        // hush < ini.
        assert!(line_idx(&log, "w25nz echo-off1") < line_idx(&log, "w25md ini "));
        // md cl (fd=3 freed) precedes me cre (fd=3 reused).
        assert!(line_idx(&log, "w25md cl ") < line_idx(&log, "w25me cre "));
        // md all precedes the whole me chain; me all
        // precedes the censuses.
        assert!(line_idx(&log, "w25md all ") < line_idx(&log, "w25me cre "));
        assert!(line_idx(&log, "w25me all ") < line_idx(&log, "w25md done:"));
        // The foreign sibling censuses printed BEFORE the
        // w25md/w25me tail.
        assert!(line_idx(&log, "w25tm done:") < line_idx(&log, "w25md done:"));
    }

    /// Merge scope: `f5e418750^1..f5e418750` is exactly
    /// thirteen files -- zero kernel/src/shared/libveridian
    /// bytes; init/src/loader.rs touched only by the
    /// limit-line rewrite (the removed row is the previous
    /// `limit: 4045,`; the added row is `limit: 4046,` with
    /// the provenance comment appended inside the same
    /// line).
    #[test]
    fn merge_scope_zero_production_bytes() {
        let files = git_out(&["diff", "--name-only", &format!("{MERGE}^1"), MERGE]);
        let mut files: Vec<&str> = files.lines().collect();
        files.sort_unstable();
        let want = vec![
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_MEMFD_SEAL.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-memfd-seal.cmd.txt",
            "kernel/logs/w25-memfd-seal/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-memfd-seal/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_memfd_seal.rs",
            "tools/linux-guest/pack-w25-memfd-initramfs.sh",
            "tools/linux-guest/src/w25-memfd-init.c",
            "tools/linux-guest/src/w25-memfd-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        assert_eq!(files, want, "merge window drifted");
        for f in &files {
            for bad in ["kernel/src/", "shared/", "libveridian"] {
                assert!(!f.contains(bad), "production byte: {f}");
            }
        }
        // init/src/loader.rs touched only as the limit-line
        // rewrite: one line swapped, bound moved 4045->4046.
        let loader = read_anchor(LOADER_RS);
        assert_eq!(live_stage_span_limit(&loader), "4096"); /* heal (w25-heal-mechanical, AMBIENT_RED L1386): 4046->4096, quoted->"4096", quoted->"4096", quoted->"4096" -- armed literal superseded by the live 3840..4096 repartition */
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
                let body = line.trim_start_matches('-').trim_start();
                assert!(
                    body.starts_with("limit: 4045,"),
                    "loader.rs removed a non-limit line: {line}"
                );
            }
            if line.starts_with('+') && !line.starts_with("+++") {
                added += 1;
                let body = line.trim_start_matches('+').trim_start();
                assert!(
                    body.starts_with("limit: 4046,"),
                    "loader.rs added a non-limit line: {line}"
                );
            }
        }
        assert_eq!(added, 1, "loader.rs line swap missing");
    }

    /// stage_span chain: the loader comment records the
    /// FEATURED union ELF re-measure (141 PT_LOAD pages =
    /// 116+14+11, demand 158, band 3888..4046) -- the live
    /// `limit:` row still reads 4046; the sidecar records
    /// the same figures + the ELF sha this review re-derived
    /// byte-identically.
    #[test]
    fn stage_span_chain_honest() {
        let loader = read_anchor(LOADER_RS);
        assert_eq!(live_stage_span_limit(&loader), "4096"); /* heal (w25-heal-mechanical, AMBIENT_RED L1387): 3888..4046->3840..4096, quoted->"4096", quoted->"4096", quoted->"4096" -- armed literal superseded by the live 3840..4096 repartition */
        for needle in [
            "141 PT_LOAD",
            "116+14+11",
            "demand 158",
            "w25md",
            "4046..4096",
        ] {
            assert!(loader.contains(needle), "loader comment missing {needle}");
        }
        let sc = read_anchor(LANE_SIDECAR);
        for needle in [
            "116+14+11",
            "3840..4096",
            "ae3e0409fa3870fb7a8097ae6483ef5ae85ec93cd3c9065fbbe8ad16ef50e79d",
            "0x74000 -> 116",
            "0xdd20 -> 14",
            "0xa970 -> 11",
        ] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        // The acct/dns/memfd prov chain entries are all
        // verbatim inside the limit comment -- no prov loss
        // from the integrator's splice.
        for needle in [
            "w25ac/w25ax census arms",
            "w25dr census arms",
            "w25md/w25me census arms",
        ] {
            assert!(loader.contains(needle), "prov chain lost {needle}");
        }
    }

    /// Persona + pack rebuild: the sidecar records the
    /// deterministic shas this review re-derived
    /// byte-identically (init `ecdf2672..`, cpio
    /// `c46b94f6..`); the pack script carries the
    /// fixed-ino/fixed-mtime newc discipline that makes the
    /// cpio byte-identical run over run.
    #[test]
    fn persona_rebuild_deterministic() {
        let sc = read_anchor(LANE_SIDECAR);
        for sha in [
            "ecdf26727f439bd0d24f7152c1fa63330b3ab36701075163dc53ad01b6a9823a",
            "c46b94f6e537493e58e64bdf196cfec2d5419abd977beb643880baec6a9a439e",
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

    /// Disclosed deviations, re-verified true: the wire pair
    /// `w25md`/`w25me` (the dispatch's `w25mf`/`w25mx` pair
    /// is w25-mount-fs's counted marks + hush prefix -- the
    /// collision claim is real), flags=0x3 with the
    /// born-F_SEAL_SEAL justification named (kernel truth:
    /// without MFD_ALLOW_SEALING a memfd is born
    /// F_SEAL_SEAL'd), the procfs reg substitution, and the
    /// -ENOSYS honest bound (`fail cre` + park).
    #[test]
    fn deviations_disclosed_and_true() {
        let c = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let sc = read_anchor(LANE_SIDECAR);
        // The wire pair is w25md/w25me; the NAME strings
        // handed to memfd_create stay w25mf/w25mx.
        assert!(c.contains("\"w25mf\"") && c.contains("\"w25mx\""));
        assert!(c.contains("w25md ini") && c.contains("w25me cre"));
        // The w25mf/w25mx pair is w25-mount-fs's own.
        let mount = read_anchor("tools/linux-guest/src/w25-mount-init.c");
        assert!(mount.contains("w25mx "), "mount-fs lost its hush prefix");
        // flags=0x3 deviation + the born-sealed reason are
        // named on the claims surfaces.
        for surface in [&doc, &sc] {
            assert!(
                surface.contains("F_SEAL_SEAL") && surface.contains("ALLOW_SEALING"),
                "claims surface lost the born-sealed deviation reason"
            );
        }
        assert!(sc.contains("DEVIATIONS"));
        // reg opens the procfs file O_WRONLY.
        assert!(c.contains("\"/proc/sys/kernel/printk\", O_WRONLY"));
        // -ENOSYS bound: `fail cre` + park on fd<0.
        let cre_fail = line_idx(&c, "\"cre\", fd");
        assert!(c[..].contains("ENOSYS"), "persona lost the -ENOSYS bound");
        let park_after = c.lines().skip(cre_fail).any(|l| l.contains("park()"));
        assert!(park_after, "cre fail path no longer parks");
        // The runner record is committed beside the log.
        assert!(anchor_path(LOG_CMD).exists(), "runner record uncommitted");
    }

    /// Foreign censuses: every `w25*` persona-mark census
    /// on this wire prints all-zero -- the only nonzero
    /// persona censuses are w25md's and w25me's own. (The
    /// always-on platform lines w25rtc/w25mf/w25fp/w25fm
    /// carry hardware reads or sentinel fills, not persona
    /// marks.) And no committed foreign persona emits a
    /// string the 23 census needles would match.
    #[test]
    fn foreign_censuses_inert() {
        let log = read_anchor(LOG);
        let mut persona_censuses = 0usize;
        for line in log.lines() {
            if !line.contains(" done:") || !line.contains("[vmm_smoke] w25") {
                continue;
            }
            let is_reviewed = line.contains("w25md done:") || line.contains("w25me done:");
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
        let md = line_at(&log, 123908);
        assert!(md.contains("ini=1"));
        assert!(md.contains("map=1"));
        // Needle aliasing: no committed foreign persona emits
        // a string any of the 23 census needles match.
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
    /// no panic/Oops/BUG/vec=0xd, no stray `w25md`/`w25me`
    /// occurrences beyond the 23 marks + the two census
    /// prints, no `w25mx` wire marks at all, and exactly one
    /// `w25mf ` line (the mount-fs sentinel census).
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        for bad in [
            "w25md fail",
            "w25me fail",
            "Kernel panic",
            "BUG:",
            "Oops",
            "vec=0xd",
        ] {
            assert_eq!(log.matches(bad).count(), 0, "{bad} on wire");
        }
        let md = log.matches("w25md ").count();
        let me = log.matches("w25me ").count();
        // 17 marks + the `w25md done:` census = 18; 6 + the
        // `w25me done:` census = 7; nothing else floats.
        assert_eq!(md, 18, "stray w25md strings on wire");
        assert_eq!(me, 7, "stray w25me strings on wire");
        // The dispatch's pair never hits the wire: zero
        // w25mx marks, and `w25mf ` only inside the foreign
        // mount-fs census line.
        assert_eq!(log.matches("w25mx ").count(), 0, "w25mx on wire");
        assert_eq!(log.matches("w25mf ").count(), 1, "w25mf drifted");
    }

    /// Records surfaces: doc, sidecar, TRACK-U row and impl
    /// pin all carry the same verbatim marks + figures the
    /// carrier proves.
    #[test]
    fn records_surfaces_consistent() {
        let doc = read_anchor(LANE_DOC);
        let sc = read_anchor(LANE_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let log = read_anchor(LOG);
        // Doc phrasing (its stage table wraps fields across lines
        // and writes `ini  pid=1` / `ino=<k'>` forms) -- assert the
        // needles the doc actually carries verbatim.
        for needle in [
            "pid=1 ppid=0",
            "fd=3 fl=3",
            "wep rc=-1",
            "gs1 rc=15",
            "efl rc=-22",
            "dif=1",
            "w25md done:",
            "w25me done:",
        ] {
            assert!(doc.contains(needle), "doc missing {needle}");
        }
        // The wire carries the full marks verbatim.
        for needle in [
            "w25md ini pid=1 ppid=0",
            "w25md cre fd=3 fl=3",
            "w25md sl1 rc=0 mask=15",
            "w25md wep rc=-1",
            "w25md gs1 rc=15",
            "w25md reg rc=-22",
            "w25md efl rc=-22",
            "w25me cre fd=3 ino=3 dif=1",
            "w25md done:",
            "w25me done:",
        ] {
            assert!(log.contains(needle), "wire missing {needle}");
        }
        for needle in [
            "71d7bbf80fb8c98edc4ad477b03bb560af53ee99d2885edbfe6e8f54fbd4eefd",
            ":123908",
            "123914",
            "misses=0",
        ] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        let row = tracker_row(&tracker, "| w25-memfd-seal |");
        for needle in ["w25md", "w25me", "F_SEAL_SEAL"] {
            assert!(row.contains(needle), "TRACK-U impl row missing {needle}");
        }
        // The impl's own pin file exists and holds its 8
        // tests.
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(pin.matches("#[test]").count(), 8, "impl pin test count");
    }

    /// Lane bookkeeping: END decl, sorted MODS admit +
    /// pair-adjacent ROWS admit, TRACK-U END row, gitignore
    /// negations, authored files US-ASCII, review doc
    /// verdict+findings.
    #[test]
    fn review_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_memfd_seal;" || successor_admits(last_mod.trim()),
            "r_rev_w25_memfd_seal must be the lib.rs END decl or a successor"
        );
        assert!(lib.contains("\"r_rev_w25_memfd_seal\""));
        assert!(lib.contains("\"| w25-memfd-seal-rev |\""));
        // Sorted MODS insert: r_rev_w25_inotify <
        // r_rev_w25_memfd_seal < r_rev_w25_mmap_fault.
        let mine = line_idx(&lib, "\"r_rev_w25_memfd_seal\"");
        let prev = line_idx(&lib, "\"r_rev_w25_inotify\"");
        let next = line_idx(&lib, "\"r_rev_w25_mmap_fault\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: | w25-memfd-seal | then
        // | w25-memfd-seal-rev |.
        let impl_row = line_idx(&lib, "\"| w25-memfd-seal |\"");
        let rev_row = line_idx(&lib, "\"| w25-memfd-seal-rev |\"");
        assert!(impl_row < rev_row, "ROWS insert not pair-adjacent");
        // TRACK-U singleton rev row at END position.
        let tracker = read_anchor(TRACKER);
        let rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-memfd-seal-rev |"))
            .collect();
        assert_eq!(rows.len(), 1, "rev row not singleton");
        let rev_pos = tracker.find("| w25-memfd-seal-rev |").unwrap();
        let impl_pos = tracker.find("| w25-memfd-seal |").unwrap();
        assert!(rev_pos > impl_pos, "rev row must follow the impl row");
        // gitignore negations for the evidence dir.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-memfd-seal/**/*.log"),
            "gitignore missing .log negation"
        );
        assert!(
            gi.contains("!kernel/logs/rev-w25-memfd-seal/**/*.txt"),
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
            "F-W25MD-REV-1",
            "F-W25MD-REV-2",
            "F-W25MD-REV-3",
            "F-W25MD-REV-4",
            "F-W25MD-REV-5",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // --- B. defect pins: assert the FIXED state; each is
    //        expected-red on this tree and flips green on
    //        the corr lane. Re-anchors pin the surface that
    //        still stands, never the defect text itself.

    /// F-W25MD-REV-1 (m): `w25md ini` emits unconditionally
    /// with a literal `ok=1` BEFORE `if (pid != 1) park()`
    /// -- the only counted stage whose emit precedes its
    /// bound and the only counted mark whose `ok` is not
    /// derived from a gate. The lane's stated contract is
    /// emit-after-check on every counted mark.
    #[test]
    fn defect_m_w25md_rev1_ini_emits_before_check() {
        let c = read_anchor(INIT_C);
        // Re-anchor: the persona still carries the ini mark
        // and the pid bound.
        let emit = line_idx(&c, "w25md ini pid=");
        let gate = line_idx(&c, "if (pid != 1)");
        assert!(c.contains("park()"), "persona lost the park bound");
        // FIXED: the emit lands behind the pid gate -- the
        // check precedes the counted mark like every other
        // stage's.
        assert!(
            gate < emit,
            "w25md ini still emits before its `pid != 1` bound \
             (the counted mark posts unconditionally with a \
             literal ok=1)"
        );
    }

    /// F-W25MD-REV-2 (m): the seal-scope mechanism is
    /// misdescribed on six claims surfaces -- "seals are
    /// memfd-only" / a tmpfs '/'-file is "self-sealed"
    /// answering -EPERM / a nonexistent `FMODE_MEMFD` door.
    /// Kernel truth (mm/memfd.c): seals live on ANY shmem
    /// inode (every tmpfs file) + hugetlbfs; a '/'-created
    /// file is born seals=0 and a writable fd ACCEPTS
    /// F_ADD_SEALS (rc=0); the -EPERM run-1 observed was
    /// the FMODE_WRITE door (a read-only fd), checked before
    /// the seals pointer on any filesystem.
    #[test]
    fn defect_m_w25md_rev2_seal_scope_misdescribed() {
        let uart = read_anchor(UART_H);
        let c = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let sc = read_anchor(LANE_SIDECAR);
        let pin = read_anchor(IMPL_PIN);
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-memfd-seal |");
        // Re-anchors: the surfaces still document the reg
        // bound and the deviation.
        assert!(c.contains("/proc/sys/kernel/printk"));
        assert!(sc.contains("DEVIATIONS"));
        assert!(row.contains("w25md"));
        // FIXED: no claims surface asserts memfd-scoped
        // seals, a self-sealed tmpfs file, or the invented
        // FMODE_MEMFD door; the named surfaces state the
        // real shmem/hugetlbfs scope.
        for (name, surface) in [
            ("uart.h", &uart),
            ("init.c", &c),
            ("lane doc", &doc),
            ("lane sidecar", &sc),
            ("impl pin", &pin),
            ("TRACK-U row", &row),
        ] {
            for bad in ["FMODE_MEMFD", "self-sealed", "memfd-only"] {
                assert!(
                    !surface.contains(bad),
                    "{name} still claims the wrong seal scope ({bad})"
                );
            }
        }
        // The healed surfaces name the real contract: seals
        // live on shmem/hugetlbfs inodes, not on the memfd
        // door.
        assert!(
            uart.contains("hugetlb") || doc.contains("hugetlb"),
            "no surface names the real shmem/hugetlbfs seal scope"
        );
    }

    /// F-W25MD-REV-3 (n): the sidecar records "11624 bytes"
    /// for the packed init; the binary the co-cited sha256
    /// (`ecdf2672..`) proves is 11608 bytes.
    #[test]
    fn defect_n_w25md_rev3_sidecar_init_size_wrong() {
        let sc = read_anchor(LANE_SIDECAR);
        // Re-anchor: the sidecar still cites the real init
        // sha and a byte size.
        assert!(sc.contains("ecdf26727f439bd0d24f7152c1fa63330b3ab36701075163dc53ad01b6a9823a"));
        // FIXED: the recorded size is the real one.
        assert!(
            !sc.contains("11624"),
            "sidecar still records the stale 11624-byte figure"
        );
        assert!(
            sc.contains("11608"),
            "sidecar omits the real 11608-byte size"
        );
    }

    /// F-W25MD-REV-4 (n): the sidecar's "every foreign w25
    /// census printed all-zero fields" over-reads the wire
    /// -- `w25mf done:` prints -1 sentinel fills and
    /// w25rtc/w25fp/w25fm print platform counters.
    #[test]
    fn defect_n_w25md_rev4_foreign_census_claim_overbroad() {
        let sc = read_anchor(LANE_SIDECAR);
        let log = read_anchor(LOG);
        // Re-anchor: the wire's sentinel census still stands
        // and the sidecar still makes a foreign-census
        // claim.
        assert!(line_at(&log, 123886).contains("w25mf done:"));
        assert!(sc.contains("foreign"), "sidecar dropped the census claim");
        // FIXED: the claim no longer reads every foreign
        // w25 census as all-zero.
        assert!(
            !sc.contains("foreign w25 census printed all-zero fields"),
            "sidecar still claims every foreign w25 census \
             printed all-zero fields (w25mf sentinel fills + \
             platform counters contradict it)"
        );
    }

    /// F-W25MD-REV-5 (n): the unexercised seal surface is
    /// named nowhere -- MFD_HUGETLB, the born-sealed
    /// negative bound itself (the flags deviation's own
    /// justification, never guest-proven), F_SEAL_FUTURE_
    /// WRITE / F_SEAL_EXEC, writable-map-then-seal -EBUSY,
    /// MAP_SHARED, dup/fork seal sharing.
    /// FIXED: the lane doc enumerates the surface.
    #[test]
    fn defect_n_w25md_rev5_unexercised_surface_unnamed() {
        let doc = read_anchor(LANE_DOC);
        // Re-anchor: the doc still ends at the stage_span
        // note (its own structure stands).
        assert!(doc.contains("stage_span"));
        // FIXED: the doc names the unexercised surface --
        // the never-probed flags and bounds are the
        // enumeration anchors.
        assert!(
            doc.contains("unexercised") || doc.contains("Not exercised"),
            "doc still carries no unexercised-surface enumeration"
        );
        for needle in ["MFD_HUGETLB", "F_SEAL_FUTURE_WRITE"] {
            assert!(
                doc.contains(needle),
                "doc still omits the unexercised surface \
                 ({needle} unmentioned)"
            );
        }
    }
}
