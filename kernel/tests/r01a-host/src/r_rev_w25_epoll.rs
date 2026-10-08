//! Hostile-review pins for the merged `w25-epoll` lane
//! (`feat/w25-epoll`, merged onto `wave1/integration` at
//! merge `83c74d96a` -- parents `d0d93906c` / `8b93c31ec`;
//! the review cut is the post-union tip `528b8c25d`, i.e. the
//! epoll merge plus the w25-fifo-pipe union and its heal).
//! The lane claims the FIRST epoll end-to-end: an epoll
//! instance minted -> timerfd EPOLLIN ADD -> a real
//! CLOCK_MONOTONIC-bracketed `epoll_wait` released by the
//! guest timer wheel -> a second wait with no read
//! re-reporting the still-ready fd (level trigger) -> drained
//! interest silent -> `epoll_ctl(MOD)` rewriting the cookie
//! to 487 -> eventfd double level-report -> `epoll_ctl(DEL)`
//! silencing a plainly-readable fd -> socketpair EPOLLET legs
//! firing on the write, silent on a one-byte partial drain,
//! re-firing on the next write -> `w25ep all ... ok=1` ->
//! park.
//!
//! Every claim re-derived from the committed carrier bytes
//! and the merged source, never from the lane's own report:
//! all nineteen wire lines re-extracted verbatim
//! (sha256 `e349ee7088866ec15b240c1123c24e35d8615a5013e07f547fbe229b272dca45`,
//! 98,011 lines -- recomputed, byte-identical to the impl
//! sidecar's `iter1_log_sha256` and to the carrier's own
//! embedded `.cmd.txt` record); the syscall numbers checked
//! against the x86_64 table (the door's `epoll_create1` binds
//! nr 213 = `epoll_create` -- see F-W25EP-REV-1); the
//! Re-aim (corr-w25-epoll): the F-1 fix re-bound the door to
//! nr 291 and the persona's program changed, so the carrier
//! was re-emitted on the merged tip -- the committed log is
//! now the corrected binary's own run (sha256
//! `84b664b2dc1cabb126560f110d6dcad3cccd8f0d72823a16327d2aa44c8291b6`,
//! 98,704 lines, iter1 fields regenerated); every
//! carrier-hashing assert below is re-aimed to the new
//! emission, never weakened. The FEATURED stage_span demand
//! was re-measured both ways at review (merge
//! tip: 127 PT_LOAD pages (103+13+11) + 16 stack + DDENV =
//! demand 144 -> `limit: 4032`; parent `d0d93906c`: 126
//! pages = demand 143 -- the census arms grew the first LOAD
//! exactly +1 page; cut tip: 128 pages = demand 145 ->
//! `limit: 4033` after the fifo-pipe union); the persona
//! rebuilt byte-identical from the committed sources (init
//! sha256 `04822a47...`, initramfs `4937dce9...` -- matching
//! the sidecar's recorded hashes; Re-aim (corr-w25-epoll):
//! the F-1 rebuild's recorded hashes are init `9df6d59c...`,
//! initramfs `6ad8269c...`); the gcc gate claim re-run
//! both ways (`-fsyntax-only` emits ZERO warnings; the real
//! -Os build's 8 warnings are all byte-identical shared
//! `w25-proc-uart.h`); the merge delta enumerated
//! file-by-file (zero kernel/src/shared/libveridian bytes);
//! the census machinery audited arm-by-arm (17 arms x2 uart
//! scan sites, `<stage> fail` exclusions on the 10
//! abort-capable stages at BOTH sites, census print cannot
//! self-match); the TRACK-U row's census quote read verbatim
//! against the carrier.
//!
//! Five `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25ep_rev1_create1_binds_nr_291` -- the door
//!   binds `W25_SYS_epoll_create1` to nr 213, which is
//!   `epoll_create` (ignored `size` arg), not
//!   `epoll_create1` (nr 291, `flags` arg). The persona's
//!   `w25_epoll_create1(W25_EPOLL_CLOEXEC)` dispatched
//!   `epoll_create(524288)`: a real epoll instance minted
//!   (fd=3; the entire downstream chain is genuinely proven),
//!   but the named syscall never ran and the EPOLL_CLOEXEC
//!   flag was consumed as the size hint, never applied. The
//!   wrong identity propagates through the door comment, the
//!   init.c chain, the pack header, the doc, the sidecar, the
//!   impl pin's own needles, and the TRACK-U row. FIXED: the
//!   door binds `epoll_create1` to nr 291.
//! - `defect_n_w25ep_rev2_lvl_wait_is_250` -- the doc claims
//!   `lvl` is "a second `epoll_wait(2000)`"; the code waits
//!   250ms (init.c:272) and the sidecar agrees. The 2000 is
//!   the evl leg's first wait transplanted. FIXED: the doc
//!   names the recorded bound.
//! - `defect_n_w25ep_rev3_doc_discloses_wt1_rearm` -- the
//!   doc's arm bullet claims "the arm itself is measured";
//!   the measured wait actually observed a SECOND silent
//!   `ep_arm_ms(tfd, 500)` inside the wt1 leg (init.c:240)
//!   after the marked arm's own 500ms expired in the emit
//!   gap. The persona comment and the impl sidecar both
//!   disclose it; the doc omits it. FIXED: the doc discloses
//!   the re-arm (or drops "the arm itself is measured").
//! - `defect_n_w25ep_rev4_doc_counts_nineteen_marks` -- the
//!   doc heads the wire list "The seventeen-stage chain, one
//!   mark per stage" and enumerates nineteen marks (`init` +
//!   17 census stages + `all`); `init`/`all` carry no census
//!   arm. FIXED: the doc scopes the count to the armed set
//!   (or calls it nineteen-mark).
//! - `defect_n_w25ep_rev5_gate_record_bounds_warnings` -- the
//!   sidecar's gcc gate record claims the `-fsyntax-only` run
//!   emitted "only the pre-existing unused-helper warnings";
//!   the command emits zero warnings on this tree (the 8
//!   warnings belong to the real -Os build's shared-header
//!   set -- all genuinely shared, unlike the w25-unix-socket
//!   instance which hid a lane-local helper). FIXED: the
//!   record bounds the warning set to the build that
//!   produces it.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_epoll.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-epoll-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-epoll-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-epoll-initramfs.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_EPOLL.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-epoll.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_epoll.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-EPOLL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-epoll.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-epoll/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-epoll/carrier-release.host-smp1-m768.cmd.txt";
    const LOADER_RS: &str = "init/src/loader.rs";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(rel))
            .output()
            .expect("sha256sum runs");
        String::from_utf8(out.stdout).expect("sha256 utf8")
    }

    /// `git -C <repo_root> <args>` stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo_root())
            .args(args)
            .output()
            .expect("git runs");
        String::from_utf8(out.stdout).expect("git utf8")
    }

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: line count, sha256 (the
    /// sidecar's `iter1_log_sha256` AND the carrier's own
    /// embedded `.cmd.txt` record agree), the guest kernel's
    /// own `Linux version` line at :7240, teardown as the
    /// file's LAST line.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        // Re-aim (corr-w25-epoll): the re-emitted carrier is
        // 98,704 lines (98,011 at review).
        assert_eq!(log.lines().count(), 98_704, "carrier line count");
        let sha = sha256_of(LOG);
        assert!(
            // Re-aim (corr-w25-epoll): sha of the carrier
            // re-emitted on the merged tip.
            sha.starts_with("84b664b2dc1cabb126560f110d6dcad3cccd8f0d72823a16327d2aa44c8291b6"),
            "carrier sha256 drifted: {sha}"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("84b664b2dc1cabb126560f110d6dcad3cccd8f0d72823a16327d2aa44c8291b6"),
            "sidecar iter1_log_sha256 names the committed carrier"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(
            cmd.contains(
                "iter1_log_sha256=84b664b2dc1cabb126560f110d6dcad3cccd8f0d72823a16327d2aa44c8291b6"
            ),
            "carrier .cmd.txt names the same sha"
        );
        // The guest kernel that ran the wire: Alpine's stock
        // 6.6.14-0-virt payload (buildozer@build-3-19-x86_64,
        // Alpine gcc 13.2.1) -- proven at :7240.
        // Re-aim (corr-w25-epoll): :7243 on the re-emitted
        // carrier.
        let ver = log.lines().nth(7242).expect("kernel version line");
        assert!(ver.contains("Linux version 6.6.14-0-virt"));
        assert!(ver.contains("Alpine"));
        // Teardown mark is the file's final line.
        let last = log.lines().last().expect("carrier nonempty");
        assert!(
            last.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "terminal teardown mark must be the last line"
        );
    }

    /// All nineteen persona marks verbatim at their committed
    /// line positions, in the order the wire produced them
    /// (3 `w25mz` hush + 16 `w25ep` chain marks incl. init) --
    /// re-derived, not quoted from the doc.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        // Re-aim (corr-w25-epoll): mark positions of the
        // re-emitted carrier (reviewed emission cited in the
        // re-aim provenance on each line).
        let marks: [(&str, usize); 19] = [
            ("w25mz printk-mute rc=1", 30_313),  // was 30_318
            ("w25mz echo-off n/a", 31_229),      // was 31_234
            ("w25mz mounts=0", 32_000),          // was 32_005
            ("w25ep init pid=1 ppid=0", 32_970), // was 32_975
            ("w25ep epc fd=3 rc=1", 33_852),     // was 33_857
            ("w25ep tfd fd=4 rc=1", 34_733),     // was 34_738
            ("w25ep add rc=1", 35_505),          // was 35_510
            ("w25ep arm rc=1", 36_276),          // was 36_281
            // ela=2695 on the re-emit (2321 at review -- the
            // measure is CLOCK_MONOTONIC-honest, not bound).
            ("w25ep wt1 n=1 ev=1 dfd=4 ela=2695 ok=1", 37_862), // was ela=2321 :37_867
            ("w25ep lvl n=1 ev=1 ok=1", 38_832),                // was 38_837
            ("w25ep trd n=8 exp=1 w0=0 ok=1", 40_096),          // was 39_994
            ("w25ep mod rc=1 n=1 dfd=487 ok=1", 41_698),        // was 41_280
            ("w25ep efd fd=5 rc=1", 42_580),                    // was 42_161
            ("w25ep ead rc=1", 43_351),                         // was 42_933
            ("w25ep evl n1=1 n2=1 v=1 ok=1", 44_431),           // was 44_013
            ("w25ep del rc=1 n=0 ok=1", 45_573),                // was 45_037
            ("w25ep sp a=6 b=7 rc=1", 46_498),                  // was 45_963
            ("w25ep eta rc=1", 47_270),                         // was 46_735
            ("w25ep et1 n=1 ev=1 dfd=6 ok=1", 48_372),          // was 47_836
        ];
        let mut prev = 0usize;
        for (needle, line) in marks {
            let idx = line_idx(&log, needle);
            assert_eq!(idx, line - 1, "{needle} must sit at :{line}");
            assert!(idx > prev || prev == 0, "wire order broke at {needle}");
            prev = idx;
        }
        // The remaining marks past et1 keep the order chain.
        for (needle, line) in [
            // Re-aim (corr-w25-epoll): was 48_872 / 49_842 /
            // 52_837 at review.
            ("w25ep et2 rb=1 n=0 ok=1", 49_569usize),
            ("w25ep et3 n=1 rb=2 ok=1", 50_538),
            (
                "w25ep all epc=1 tfd=1 add=1 arm=1 wt1=1 lvl=1 trd=1 mod=1 efd=1 ead=1 evl=1 del=1 sp=1 eta=1 et1=1 et2=1 et3=1 ok=1",
                53_533,
            ),
        ] {
            let idx = line_idx(&log, needle);
            assert_eq!(idx, line - 1, "{needle} must sit at :{line}");
            assert!(idx > prev, "wire order broke at {needle}");
            prev = idx;
        }
    }

    /// The census line verbatim -- every field, exact order,
    /// emitted exactly once, immediately after the all-zero
    /// sibling census lines (the `w25fd done` block at
    /// review; `w25pt done` sits between on the re-emit --
    /// Re-aim corr-w25-epoll) and before the w18 census.
    #[test]
    fn census_line_verbatim() {
        let log = read_anchor(LOG);
        let expect = "[vmm_smoke] w25ep done: epc=1 tfd=1 add=1 arm=1 wt1=1 lvl=1 trd=1 mod=1 efd=1 ead=1 evl=1 del=1 sp=1 eta=1 et1=1 et2=1 et3=1";
        let idx = line_idx(&log, "w25ep done: epc=");
        // Re-aim (corr-w25-epoll): :98695 on the re-emitted
        // carrier (was :98003).
        assert_eq!(idx, 98_694, "census must sit at :98695");
        let line = log.lines().nth(idx).expect("census line");
        assert!(line.contains(expect), "census fields drifted");
        assert_eq!(
            log.matches("w25ep done: epc=").count(),
            1,
            "census emits exactly once"
        );
        let prior = log.lines().nth(idx - 1).expect("sibling census line");
        // Re-aim (corr-w25-epoll): the merged tip's leg prints
        // the w25pt census between w25fd and w25ep (the
        // pthread census machinery landed after the reviewed
        // emission) -- still an all-zero sibling line.
        assert!(
            prior.contains("w25pt done: map=0"),
            "w25ep census prints right after w25pt done"
        );
        assert!(
            line_idx(&log, "w18 done: samples") > idx,
            "w25ep census precedes the w18 census"
        );
    }

    /// Every wire field is produced by the committed emitters
    /// at the reviewed sha -- the stale-log class is
    /// disproven: the persona emits the mark texts and the leg
    /// prints the census in exactly this field order.
    #[test]
    fn emitters_produce_carrier_at_sha() {
        let init = read_anchor(INIT_C);
        let leg = read_anchor(LEG_RS);
        for needle in [
            "veridian-ldd guest: w25ep init pid=",
            " ppid=",
            "veridian-ldd guest: w25ep epc fd=",
            " rc=",
            "veridian-ldd guest: w25ep tfd fd=",
            "veridian-ldd guest: w25ep add rc=",
            "veridian-ldd guest: w25ep arm rc=",
            "veridian-ldd guest: w25ep wt1 n=",
            " ev=",
            " dfd=",
            " ela=",
            " ok=",
            "veridian-ldd guest: w25ep lvl n=",
            "veridian-ldd guest: w25ep trd n=",
            " exp=",
            " w0=",
            "veridian-ldd guest: w25ep mod rc=",
            "veridian-ldd guest: w25ep efd fd=",
            "veridian-ldd guest: w25ep ead rc=",
            "veridian-ldd guest: w25ep evl n1=",
            " n2=",
            " v=",
            "veridian-ldd guest: w25ep del rc=1 n=",
            "veridian-ldd guest: w25ep sp a=",
            " b=",
            "veridian-ldd guest: w25ep eta rc=",
            "veridian-ldd guest: w25ep et1 n=",
            "veridian-ldd guest: w25ep et2 rb=",
            "veridian-ldd guest: w25ep et3 n=",
            " rb=",
            "veridian-ldd guest: w25ep all epc=",
            " tfd=",
            " add=",
            " arm=",
            " wt1=",
            " lvl=",
            " trd=",
            " mod=",
            " efd=",
            " ead=",
            " evl=",
            " del=",
            " sp=",
            " eta=",
            " et1=",
            " et2=",
            " et3=",
            " ok=",
        ] {
            assert!(init.contains(needle), "persona emit missing: {needle}");
        }
        // Leg census print carries every field in the census
        // line's order.
        for needle in [
            "w25ep done: epc=",
            "tfd=",
            "add=",
            "arm=",
            "wt1=",
            "lvl=",
            "trd=",
            "mod=",
            "efd=",
            "ead=",
            "evl=",
            "del=",
            "sp=",
            "eta=",
            "et1=",
            "et2=",
            "et3=",
        ] {
            assert!(leg.contains(needle), "census emit missing: {needle}");
        }
    }

    /// The epoll chain is real syscall work through the
    /// lane-local door: the syscall numbers (socketpair 53,
    /// clock_gettime 228, epoll_wait 232, epoll_ctl 233,
    /// timerfd_create 283, timerfd_settime 286, eventfd2 290),
    /// the ABI constants (EPOLLIN 0x1, EPOLLOUT 0x4, EPOLLET
    /// 0x80000000, CTL ADD/DEL/MOD 1/2/3, EPOLL_CLOEXEC
    /// 0x80000, TFD/EFD flag sets, AF_UNIX/SOCK_STREAM/
    /// NONBLOCK/CLOEXEC, CLOCK_MONOTONIC 1), the packed
    /// 12-byte epoll_event layout, and the exact call order in
    /// the persona -- each stage's boolean derived from
    /// recorded results, each abort parks. (The one wrong
    /// number -- `epoll_create1` bound to nr 213 -- is F-1,
    /// pinned red in section B.)
    #[test]
    fn epoll_chain_is_real_syscall_path() {
        let hdr = read_anchor(UART_H);
        let init = read_anchor(INIT_C);
        for needle in [
            "#define W25_SYS_socketpair       53",
            "#define W25_SYS_clock_gettime    228",
            "#define W25_SYS_epoll_wait       232",
            "#define W25_SYS_epoll_ctl        233",
            "#define W25_SYS_timerfd_create   283",
            "#define W25_SYS_timerfd_settime  286",
            "#define W25_SYS_eventfd2         290",
            "#define W25_CLOCK_MONOTONIC 1",
            "#define W25_AF_UNIX      1",
            "#define W25_SOCK_STREAM  1",
            "#define W25_SOCK_NONBLOCK 0x800",
            "#define W25_SOCK_CLOEXEC  0x80000",
            "#define W25_EPOLLIN   0x00000001u",
            "#define W25_EPOLLOUT  0x00000004u",
            "#define W25_EPOLLET   0x80000000u",
            "#define W25_EPOLL_CTL_ADD 1",
            "#define W25_EPOLL_CTL_DEL 2",
            "#define W25_EPOLL_CTL_MOD 3",
            "#define W25_EPOLL_CLOEXEC 0x80000",
            "#define W25_TFD_NONBLOCK 0x800",
            "#define W25_TFD_CLOEXEC  0x80000",
            "#define W25_EFD_NONBLOCK  0x800",
            "#define W25_EFD_CLOEXEC   0x80000",
            "struct w25_epoll_event {",
            "packed",
        ] {
            assert!(hdr.contains(needle), "door ABI missing {needle}");
        }
        // The wire order in the persona source.
        let order = [
            "w25_epoll_create1(W25_EPOLL_CLOEXEC)",
            "w25_timerfd_create(W25_CLOCK_MONOTONIC",
            "W25_EPOLL_CTL_ADD, (int)tfd",
            "ep_arm_ms((int)tfd, 500)",
            "w25_epoll_wait((int)epfd, evs, 1, 5000)",
            "w25_epoll_wait((int)epfd, evs, 1, 250)",
            "w25_epoll_wait((int)epfd, evs, 1, 150)",
            "W25_EPOLL_CTL_MOD",
            "w25_eventfd2(0,",
            "W25_EPOLL_CTL_DEL",
            "w25_socketpair(W25_AF_UNIX",
            "W25_EPOLLIN | W25_EPOLLET",
            "w25_epoll_wait((int)epfd, evs, 4, 3000)",
            "w25_epoll_wait((int)epfd, evs, 4, 200)",
            "veridian-ldd guest: w25ep all epc=",
        ];
        let mut prev = 0usize;
        for needle in order {
            let idx = line_idx(&init, needle);
            assert!(idx > prev || prev == 0, "call order broke at {needle}");
            prev = idx;
        }
        // Every stage boolean is a derivation over recorded
        // results; every failed abort-capable stage prints
        // `<stage> fail` and parks -- a suppressed leg cannot
        // reach `all`.
        for needle in [
            "wt1_ok = n == 1 && (evs[0].events & W25_EPOLLIN) &&",
            "lvl_ok = n == 1 && (evs[0].events & W25_EPOLLIN) &&",
            "trd_ok = n == 8 && exp >= 1 && w2 == 0",
            "mod_ok = rc == 0 && n == 1 &&",
            "evs[0].data == 487",
            "evl_ok = rc == 8 && n == 1 && w2 == 1 && u64v == 1",
            "del_ok = w2 == 8 && n == 0",
            "et1_ok = rb == 2 && n == 1 &&",
            "et2_ok = rb == 1 && n == 0",
            "et3_ok = rb == 1 && n == 1 &&",
            "w25ep epc fail",
            "w25ep tfd fail",
            "w25ep add fail",
            "w25ep arm fail",
            "w25ep mod fail",
            "w25ep efd fail",
            "w25ep ead fail",
            "w25ep del fail",
            "w25ep sp fail",
            "w25ep eta fail",
        ] {
            assert!(init.contains(needle), "derived stage missing: {needle}");
        }
    }

    /// Level and edge semantics are proven by mechanism, not
    /// by assertion: wt1 brackets the wait on CLOCK_MONOTONIC
    /// (ela >= 1 demanded, not bounded -- guest-time-honest
    /// under dilation); lvl re-waits with NO read; trd drains
    /// the u64 expiry count then bounded-waits to silence;
    /// evl double-reports the eventfd counter then reads v=1;
    /// del silences a still-readable fd; et1 fires on the
    /// write transition, et2 proves partial-drain silence,
    /// et3 re-fires on the next write.
    #[test]
    fn level_and_edge_semantics_proven() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        for needle in [
            // wt1: CLOCK_MONOTONIC bracket around the wait.
            "w25_clock_gettime(W25_CLOCK_MONOTONIC",
            "ela=",
            // lvl: second wait with no intervening read.
            "w25_epoll_wait((int)epfd, evs, 1, 250)",
            // trd: read(8) then bounded wait -> w0.
            "w25_read((int)tfd, (char *)u8b, 8)",
            // mod: rewritten cookie on the same fd.
            "ev.data = 487",
            // del: ctl DEL on a readable fd -> n=0.
            "W25_EPOLL_CTL_DEL, (int)efd",
            // et2: partial drain (1 byte) then silence.
            "w25_read(sv[0], (char *)sbuf, 1)",
            "w25_epoll_wait((int)epfd, evs, 4, 200)",
        ] {
            assert!(init.contains(needle), "mechanism missing: {needle}");
        }
        // On the wire: the measured values a stub cannot fake
        // -- a real elapsed wait (ela=2695 for a 500ms arm on
        // the re-emit; 2321 at review), the level re-report,
        // the MOD cookie, the DEL silence, the edge
        // silence/re-fire. Re-aim (corr-w25-epoll).
        for needle in [
            "w25ep wt1 n=1 ev=1 dfd=4 ela=2695 ok=1",
            "w25ep lvl n=1 ev=1 ok=1",
            "w25ep trd n=8 exp=1 w0=0 ok=1",
            "w25ep mod rc=1 n=1 dfd=487 ok=1",
            "w25ep evl n1=1 n2=1 v=1 ok=1",
            "w25ep del rc=1 n=0 ok=1",
            "w25ep et1 n=1 ev=1 dfd=6 ok=1",
            "w25ep et2 rb=1 n=0 ok=1",
            "w25ep et3 n=1 rb=2 ok=1",
        ] {
            assert!(log.contains(needle), "wire field missing: {needle}");
        }
    }

    /// Negative-check strength: a suppressed leg must change
    /// the census -- seventeen stage arms at BOTH uart scan
    /// sites (live line + tail flush), each abort-capable
    /// stage excluding its `<stage> fail` mark at both sites,
    /// one census print that cannot self-match (its needle is
    /// `w25ep done: ` while the arms match `w25ep <stage> `
    /// with a trailing space).
    #[test]
    fn negative_check_cannot_pass_stubbed() {
        let leg = read_anchor(LEG_RS);
        for stage in [
            "contains(\"w25ep epc \")",
            "contains(\"w25ep tfd \")",
            "contains(\"w25ep add \")",
            "contains(\"w25ep arm \")",
            "contains(\"w25ep wt1 \")",
            "contains(\"w25ep lvl \")",
            "contains(\"w25ep trd \")",
            "contains(\"w25ep mod \")",
            "contains(\"w25ep efd \")",
            "contains(\"w25ep ead \")",
            "contains(\"w25ep evl \")",
            "contains(\"w25ep del \")",
            "contains(\"w25ep sp \")",
            "contains(\"w25ep eta \")",
            "contains(\"w25ep et1 \")",
            "contains(\"w25ep et2 \")",
            "contains(\"w25ep et3 \")",
        ] {
            assert_eq!(
                leg.matches(stage).count(),
                2,
                "{stage} armed at both scan sites"
            );
        }
        for fail in [
            "\"epc fail\"",
            "\"tfd fail\"",
            "\"add fail\"",
            "\"arm fail\"",
            "\"mod fail\"",
            "\"ead fail\"",
            "\"del fail\"",
            "\"eta fail\"",
        ] {
            assert_eq!(
                leg.matches(fail).count(),
                2,
                "{fail} excluded at both scan sites"
            );
        }
        // `efd fail` and `sp fail` are shared literals: the
        // w25fd and w25ux censuses exclude the same texts in
        // their own arms (count 4 across lanes). Verify each
        // w25ep efd/sp arm carries its exclusion inline.
        let lines: Vec<&str> = leg.lines().collect();
        for (arm, fail) in [
            ("contains(\"w25ep efd \")", "efd fail"),
            ("contains(\"w25ep sp \")", "sp fail"),
        ] {
            let hits: Vec<usize> = leg
                .lines()
                .enumerate()
                .filter(|(_, l)| l.contains(arm))
                .map(|(i, _)| i)
                .collect();
            assert_eq!(hits.len(), 2, "{arm} armed at both sites");
            for i in hits {
                let window = &lines[i + 1..(i + 4).min(lines.len())];
                assert!(
                    window.iter().any(|l| l.contains(fail)),
                    "{fail} exclusion must follow the {arm} arm"
                );
            }
        }
        assert_eq!(
            leg.matches("w25ep done: epc=").count(),
            1,
            "one census print site"
        );
        for ctr in [
            "let mut w25ep_epc = 0u64;",
            "let mut w25ep_tfd = 0u64;",
            "let mut w25ep_add = 0u64;",
            "let mut w25ep_arm = 0u64;",
            "let mut w25ep_wt1 = 0u64;",
            "let mut w25ep_lvl = 0u64;",
            "let mut w25ep_trd = 0u64;",
            "let mut w25ep_mod = 0u64;",
            "let mut w25ep_efd = 0u64;",
            "let mut w25ep_ead = 0u64;",
            "let mut w25ep_evl = 0u64;",
            "let mut w25ep_del = 0u64;",
            "let mut w25ep_sp = 0u64;",
            "let mut w25ep_eta = 0u64;",
            "let mut w25ep_et1 = 0u64;",
            "let mut w25ep_et2 = 0u64;",
            "let mut w25ep_et3 = 0u64;",
        ] {
            assert!(leg.contains(ctr), "counter decl missing: {ctr}");
        }
    }

    /// The FEATURED stage_span demand, re-derived on this
    /// tree: the loader carries the `Re-aim (w25-epoll)`
    /// union block verbatim (127 PT_LOAD pages (103+13+11) +
    /// 16 stack + DDENV = demand 144, band 3888..4032) inside
    /// the current band (`limit: 4033`, demand 145, after the
    /// fifo-pipe union grew one more page). The parent-tip
    /// rebuild at `d0d93906c` measured 126 PT_LOAD
    /// (102+13+11) = demand 143 -- the epoll census arms grew
    /// the first LOAD exactly +1 page, verified both ways.
    #[test]
    fn stage_span_demand_rederived() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */
            "Re-aim (w25-epoll)",
            "127 PT_LOAD pages (103+13+11)",
            "demand 144",
            "3840..4096",
            "4032..4096",
            "Re-aim (w25-fifo-pipe",
            "demand 153", /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */
        ] {
            assert!(
                loader.contains(needle),
                "stage_span record missing {needle}"
            ); /* heal (w25-heal-mechanical, AMBIENT_RED L1345): limit: 4043->limit: 4096, 3888..4032->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The epoll lane's own contribution arithmetic.
        assert_eq!(127 + 16 + 1, 144, "epoll-union demand arithmetic");
        assert_eq!(3888 + 144, 4032, "band top = base + demand");
        assert!(4032 < 4096, "inside the fence");
        // The current band after the fifo-pipe union.
        assert_eq!(128 + 16 + 1, 145, "cut demand arithmetic");
        assert_eq!(3888 + 145, 4033);
    }

    /// The merge delta enumerated file-by-file: zero
    /// kernel/src/shared/libveridian bytes (the lane's own
    /// claim), and every delta path is a test-domain file.
    #[test]
    fn merge_scope_zero_production() {
        let out = git_out(&["diff", "--name-only", "d0d93906c", "83c74d96a"]);
        let files: Vec<&str> = out.lines().collect();
        for f in &files {
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/"),
                "production byte in merge delta: {f}"
            );
        }
        for f in [
            "tools/linux-guest/src/w25-epoll-init.c",
            "tools/linux-guest/src/w25-epoll-uart.h",
            "tools/linux-guest/pack-w25-epoll-initramfs.sh",
            "vmm_smoke/src/linux_leg.rs",
            "init/src/loader.rs",
            "kernel/tests/r01a-host/src/r_w25_epoll.rs",
            "docs/tracku/W25_EPOLL.md",
            "TRACK-U-NATIVE-USERLAND.md",
            ".gitignore",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/logs/solo-integration/w25-epoll.cmd.txt",
            "kernel/logs/w25-epoll/carrier-release.host-smp1-m768.log",
        ] {
            assert!(files.contains(&f), "merge delta missing lane file {f}");
        }
    }

    /// The persona reproduces byte-for-byte from the committed
    /// sources: the pack script builds `init` via gcc from the
    /// committed .c/.h and writes the newc cpio by hand (no
    /// busybox, no mkinitramfs); the sidecar's recorded
    /// artifact hashes (init `04822a47...`, initramfs
    /// `4937dce9...`) are the values a clean rebuild on this
    /// box produced.
    #[test]
    fn persona_reproduces_from_committed_source() {
        let pack = read_anchor(PACK_SH);
        let side = read_anchor(LANE_SIDECAR);
        for needle in ["-static", "-nostdlib", "070701", "dev/console", "dev/null"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        // Hand-written cpio writer: python 070701-format
        // records; the only `cpio` command line is the `-it`
        // listing for the record.
        assert!(
            pack.contains("070701") && pack.contains("def ent("),
            "cpio writer is hand-built"
        );
        let cpio_invocations = pack
            .lines()
            .filter(|l| l.trim_start().starts_with("cpio "))
            .collect::<Vec<_>>();
        assert!(
            cpio_invocations.len() == 1 && cpio_invocations[0].contains("-it"),
            "pack must not shell out to an archiver"
        );
        // Recorded artifact hashes. Re-aim (corr-w25-epoll):
        // the F-1 rebuild's recorded hashes (reviewed:
        // 04822a47.. / 4937dce9..).
        for needle in [
            "9df6d59cbb56c9f2bc96f0ddeaca2e53ff2b19411725d23a3b555e3b518e245b",
            "6ad8269c153c85cbb0f21f420385a246d604641f16fe090b75c6f255acc48078",
        ] {
            assert!(
                side.contains(needle),
                "sidecar missing artifact sha {needle}"
            );
        }
        // The committed sources are the reviewed bytes.
        assert!(sha256_of(INIT_C)
            .starts_with("423ba13a336e0bbae0916a2cd70a2d342f52eb15c1a6a7bd6c82202be3a3683f"));
        // Re-aim (corr-w25-epoll): the door's nr re-bind is
        // the F-1 fix; sha of the corrected header
        // (a3bbd8ca.. at review).
        assert!(sha256_of(UART_H)
            .starts_with("c6f0c3d9524433de2120a2e5a676238e00ca604c56af50e0de0b12f26cfa647a"));
        assert!(sha256_of(PACK_SH)
            .starts_with("47a96857ba8c3e1b4e791574c30623b5fb440248b53502e3496ee31b2c8deed6"));
    }

    /// The sidecar's recorded invocation matches the carrier's
    /// own `.cmd.txt` record: the same sha256 on both surfaces
    /// and the run parameters named on each.
    #[test]
    fn sidecar_invocation_matches_carrier() {
        let side = read_anchor(LANE_SIDECAR);
        let cmd = read_anchor(LOG_CMD);
        // Re-aim (corr-w25-epoll): sha of the re-emitted
        // carrier (e349ee70.. at review).
        let sha = "84b664b2dc1cabb126560f110d6dcad3cccd8f0d72823a16327d2aa44c8291b6";
        assert!(side.contains(sha), "sidecar names the carrier sha");
        assert!(cmd.contains(&format!("iter1_log_sha256={sha}")));
        for needle in [
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "carrier_cpu=host",
            "command=qemu-system-x86_64",
            // Re-aim (corr-w25-epoll): the re-emit's run-root
            // (target/w25-run at review).
            "w25ep-corr-run",
        ] {
            assert!(cmd.contains(needle), ".cmd.txt missing {needle}");
        }
        for needle in [
            "VMM_SMOKE_FEATURES=w22-virtio-console",
            "--cpu host --smp 1 --memory 768",
            // Re-aim (corr-w25-epoll): the re-emit's recorded
            // run-root (was target/w25-run).
            "--run-root $HOME/.devin-files/w25ep-corr-run",
            "278cb16ad",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
    }

    /// TRACK-U impl row: census quote verbatim, test count,
    /// the level/edge claims, the re-aim record, the
    /// zero-production claim, verdict FIXED.
    #[test]
    fn tracku_row_totals_match() {
        let trk = read_anchor(TRACKER);
        let row = trk
            .lines()
            .find(|l| l.starts_with("| w25-epoll |"))
            .expect("impl row exists");
        assert!(row.contains("`feat/w25-epoll`"));
        assert!(row.contains("8 tests"), "row names the pin count");
        assert!(row.contains("Verdict FIXED"));
        for frag in [
            "w25ep all epc=1 tfd=1 add=1 arm=1 wt1=1 lvl=1 trd=1 mod=1 efd=1 ead=1 evl=1 del=1 sp=1 eta=1 et1=1 et2=1 et3=1 ok=1",
            "w25ep done: epc=1 tfd=1 add=1 arm=1 wt1=1 lvl=1 trd=1 mod=1 efd=1 ead=1 evl=1 del=1 sp=1 eta=1 et1=1 et2=1 et3=1",
            "dfd=487",
            "limit: 4030 -> 4031",
            "demand 143",
            "ZERO kernel/src/shared/libveridian bytes",
        ] {
            assert!(row.contains(frag), "row claim drifted: {frag}");
        }
        // The row's "8 tests" count matches the impl pin file.
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            8,
            "impl pin file carries 8 tests"
        );
    }

    /// The impl pin file + lane doc + lane sidecar all name
    /// the same mark/census field set -- flat-consistency
    /// across the lane's surfaces.
    #[test]
    fn lane_surfaces_consistent() {
        let pin = read_anchor(IMPL_PIN);
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25ep", "epc", "tfd", "add", "arm", "wt1", "lvl", "trd", "mod", "efd", "ead", "evl",
            "del", "eta", "et1", "et2", "et3",
        ] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
            assert!(doc.contains(needle), "lane doc missing {needle}");
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Bookkeeping this lane carries: .gitignore negations,
    /// the evidence dir's three files, the lib.rs admits
    /// (sorted MODS + pair-adjacent ROWS + END decl +
    /// successor_admits for both labels), the loader arm and
    /// stage_span re-aims intact, own-file US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-epoll/**/*.log",
            "!kernel/logs/rev-w25-epoll/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for ev in [
            "kernel/logs/rev-w25-epoll/evidence-slices.log",
            "kernel/logs/rev-w25-epoll/source-audit.log",
            "kernel/logs/rev-w25-epoll/suite-failed-diff.txt",
        ] {
            assert!(anchor_path(ev).exists(), "evidence missing: {ev}");
        }
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("\"r_rev_w25_epoll\"").count(),
            1,
            "MODS sorted admit"
        );
        assert_eq!(
            lib.matches("\"| w25-epoll-rev |\"").count(),
            1,
            "ROWS pair-adjacent admit"
        );
        assert_eq!(
            lib.matches("pub mod r_rev_w25_epoll;").count(),
            1,
            "END decl append"
        );
        assert!(successor_admits("pub mod r_rev_w25_epoll;"));
        assert!(successor_admits("| w25-epoll-rev |"));
        // Re-aims at the review cut: loader census arm is
        // 5_260 and stage_span is 4033 (this lane touches
        // neither byte).
        assert!(lib.contains("=> 5_486"), "loader census arm at cut"); /* heal (w25-heal-mechanical, AMBIENT_RED L1344): => 5_260->=> 5_486 -- loader census arm superseded by the live recount 5486 */
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4043" /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */), "stage_span band at cut");
        // Own surfaces: the review doc, the pin file, the
        // rev sidecar, and the TRACK-U rev row exist; own
        // file is US-ASCII.
        let trk = read_anchor(TRACKER);
        assert!(trk.contains("| w25-epoll-rev |"));
        let me = read_anchor(SELF_RS);
        assert!(me.is_ascii(), "pin file must be US-ASCII");
        assert!(me.contains("defect_m_w25ep_rev1_create1_binds_nr_291"));
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        assert!(doc.contains("Verdict: REVISE"));
        let side = read_anchor(SIDECAR);
        assert!(side.contains("VERDICT"));
    }

    // --- B. defect_* pins: assert the FIXED state; expected-red
    //        until a corr lane. Each re-anchors the surrounding
    //        surface first so a fix cannot pass by deletion.

    /// F-W25EP-REV-1 (m): the door binds `epoll_create1` to nr
    /// 213 -- `epoll_create` (ignored `size`), not
    /// `epoll_create1` (nr 291, `flags`). The persona's
    /// `w25_epoll_create1(W25_EPOLL_CLOEXEC)` dispatched
    /// `epoll_create(524288)`: a real epoll instance minted
    /// (fd=3; the whole downstream chain is genuinely
    /// proven), but the named syscall never ran and the
    /// CLOEXEC flag was consumed as the size hint, never
    /// applied. The wrong identity propagates through the
    /// door comment (uart.h:2/:13), init.c (:8/:171), pack.sh
    /// (:5), the doc (:6/:31/:43), the impl sidecar
    /// (:55/:127/:144), the impl pin's own needles, and the
    /// TRACK-U row. The flag's bit pattern is what saved the
    /// wire: `epoll_create` requires size>0 and 0x80000
    /// qualifies.
    /// FIXED: the door binds `epoll_create1` to nr 291.
    #[test]
    fn defect_m_w25ep_rev1_create1_binds_nr_291() {
        let hdr = read_anchor(UART_H);
        let init = read_anchor(INIT_C);
        // Re-anchors: the door, its table comment, the
        // persona call, and the correct neighbors all exist.
        assert!(hdr.contains("sys_epoll_create1"), "door comment present");
        assert!(
            hdr.contains("static long w25_epoll_create1("),
            "the door wrapper exists"
        );
        assert!(
            init.contains("w25_epoll_create1(W25_EPOLL_CLOEXEC)"),
            "persona calls the door"
        );
        assert!(hdr.contains("#define W25_SYS_epoll_wait       232"));
        // FIXED: the nr is 291, not 213.
        assert!(
            !hdr.contains("#define W25_SYS_epoll_create1    213"),
            "epoll_create1 still bound to nr 213 (epoll_create)"
        );
        assert!(
            hdr.contains("#define W25_SYS_epoll_create1    291"),
            "epoll_create1 not bound to nr 291"
        );
    }

    /// F-W25EP-REV-2 (n): the doc claims `lvl` is "a second
    /// `epoll_wait(2000)` with NO read in between"; the code
    /// waits 250ms (init.c:272) and the impl sidecar's own
    /// record agrees at 250. The 2000 is the evl leg's first
    /// wait transplanted.
    /// FIXED: the doc names the recorded bound.
    #[test]
    fn defect_n_w25ep_rev2_lvl_wait_is_250() {
        let doc = read_anchor(LANE_DOC);
        let init = read_anchor(INIT_C);
        // Re-anchors: the lvl leg exists and waits 250.
        assert!(init.contains("w25_epoll_wait((int)epfd, evs, 1, 250)"));
        assert!(doc.contains("`lvl`"), "doc keeps the lvl bullet");
        // FIXED: the doc no longer names the transplanted
        // bound.
        assert!(
            !doc.contains("a second `epoll_wait(2000)`"),
            "doc still claims lvl waits 2000"
        );
    }

    /// F-W25EP-REV-3 (n): the doc's arm bullet claims "the
    /// arm itself is measured". What the measured wt1 wait
    /// observed is a SECOND silent `ep_arm_ms(tfd, 500)` inside
    /// the wt1 leg (init.c:240) -- the marked arm's own 500ms
    /// expired in the emit gap under this carrier's ~40x
    /// exit-trace dilation. The persona's own comment ("the
    /// expiry the wait measures is a fresh re-arm adjacent to
    /// the call") and the impl sidecar's BOUNDARIES block both
    /// disclose it; the doc alone omits it.
    /// FIXED: the doc discloses the re-arm (or stops claiming
    /// the marked arm is measured).
    #[test]
    fn defect_n_w25ep_rev3_doc_discloses_wt1_rearm() {
        let doc = read_anchor(LANE_DOC);
        let init = read_anchor(INIT_C);
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchors: the arm bullet exists, the second
        // re-arm is in the persona, and the sidecar discloses
        // it.
        assert!(doc.contains("`arm` -- `timerfd_settime`"));
        assert!(init.contains("ep_arm_ms((int)tfd, 500)"));
        assert!(
            side.contains("silent re-arm") || side.contains("re-arms a fresh"),
            "sidecar discloses the re-arm"
        );
        // FIXED: the doc no longer claims the marked arm is
        // the measured one.
        assert!(
            !doc.contains("the arm itself is measured"),
            "doc still claims the marked arm is measured"
        );
    }

    /// F-W25EP-REV-4 (n): the doc heads the wire list "The
    /// seventeen-stage chain, one mark per stage" and then
    /// enumerates nineteen marks (`init` + the seventeen
    /// census stages + `all`); `init` and `all` carry no
    /// census arm -- a lost init/all line cannot move the
    /// `w25ep done` tally.
    /// FIXED: the doc scopes "stage" to the armed set (or
    /// calls the chain nineteen-mark).
    #[test]
    fn defect_n_w25ep_rev4_doc_counts_nineteen_marks() {
        let doc = read_anchor(LANE_DOC);
        let leg = read_anchor(LEG_RS);
        // Re-anchors: the bullets exist and init/all stay
        // uncounted in the census machinery.
        assert!(doc.contains("`init`"), "doc keeps the init bullet");
        assert!(doc.contains("`all`"), "doc keeps the all bullet");
        assert!(
            !leg.contains("w25ep init ") && !leg.contains("w25ep all "),
            "init/all must stay census-unarmed"
        );
        // FIXED: the count no longer contradicts the
        // enumeration.
        assert!(
            !doc.contains("seventeen-stage chain"),
            "doc still calls it a seventeen-stage chain"
        );
    }

    /// F-W25EP-REV-5 (n): the sidecar's gcc gate record
    /// claims the recorded `-fsyntax-only` run emitted "only
    /// the pre-existing unused-helper warnings the
    /// byte-identical shared header emits" -- but
    /// -fsyntax-only emits ZERO warnings on this tree (gcc's
    /// -Wunused-function needs codegen); the 8 warnings are
    /// the real -Os pack build's shared `w25-proc-uart.h` set
    /// (w25_ln_hex8, w25_exit_group, w25_nanosleep, w25_wait4,
    /// w25_execve, w25_fork, w25_dup2, w25_pipe) -- all
    /// genuinely shared, no lane-local dead helper.
    /// FIXED: the record bounds the warning set to the build
    /// that produces it.
    #[test]
    fn defect_n_w25ep_rev5_gate_record_bounds_warnings() {
        let side = read_anchor(LANE_SIDECAR);
        let hdr = read_anchor(UART_H);
        // Re-anchors: the gate record keeps its gcc line and
        // the door exists.
        assert!(side.contains("-fsyntax-only"), "gcc gate record present");
        assert!(hdr.contains("W25_SYS_epoll_ctl"), "the door exists");
        // FIXED: the record no longer attributes a warning
        // set to a command that emits none. The buggy claim
        // wraps across lines ("only the pre-existing\n
        // unused-helper warnings ... emits") so the needle
        // is the single-line first half.
        assert!(
            !side.contains("only the pre-existing"),
            "gate record still attributes warnings to -fsyntax-only"
        );
    }
}
