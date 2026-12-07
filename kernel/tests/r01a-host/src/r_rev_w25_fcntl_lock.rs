//! Lane `rev-w25-fcntl-lock`: the hostile independent review of
//! `w25-fcntl-lock` (impl merged into `wave1/integration` at
//! `9c304e991`, merge parents `f0fadda6c` main-side + `97a3ba52d`
//! lane-side; post-merge heal `5ec8ba0fb` re-aimed the stage_span
//! literals to the fcntl FEATURED-union re-measure
//! `limit: 4035` / 130 PT_LOAD / demand 147, and the later
//! `4c43367c9` w25-inotify merge re-aimed the live literals to
//! `limit: 4036` / 131 PT_LOAD / demand 148 -- the fcntl
//! provenance block itself survives verbatim in the loader
//! comment chain). Verdict: **SOUND** -- 0 critical / 0 major /
//! 0 minor / 5 notes. Review doc
//! `docs/reviews/REVIEW-W25-FCNTL-LOCK.md`; evidence
//! `kernel/logs/rev-w25-fcntl-lock/`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! committed carrier verbatim: the canonical log's identity +
//! terminal marker + teardown census; all nineteen stage marks
//! printing exactly once, in the doc'd wire order, with zero
//! ` fail` marks and the `w25lcz`/`w25lz` hush/garble lines
//! uncensused by construction; the POSIX fork semantics (the
//! child's own-description `F_SETLK` conflicts -EAGAIN, its
//! `F_GETLK` reports the parent owner `typ=1 ls=0 ll=8 pid=1`);
//! the blocking-wait mechanism (`lkw` bare mark -> go3 ack ->
//! parent's `/proc/<pid>/stat` poll reading `st=S tr=1` before
//! `unl`, child's `wkw rc=0` after `unl` -- the go/ack
//! serializer makes the S sample provably inside `F_SETLKW`'s
//! wait queue); the split/merge probes (partial `F_UNLCK`
//! [3,5) reads hole F_UNLCK / edges F_WRLCK len-3 owner=49;
//! re-lock merges to one [0,8) lock); the OFD flavor
//! (cross-description -EAGAIN `s2=-11` in the same process,
//! `l_pid=-1` owner report `gp=-1`, self-probe `gv=2`,
//! idempotent re-set `s3=0`, release `ux=0`); the leg's 19
//! census arms + tail-flush mirror recounting the raw marks
//! exactly; the persona's fcntl door (nr 72, F_GETLK/SETLK/
//! SETLKW=5/6/7, F_OFD_*=36/37/38, 32-byte `struct w25_flock`)
//! byte-verbatim; and impl scope (the merge's first-parent
//! production delta is exactly the declared five files; this
//! lane authored zero production bytes).
//!
//! Five `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_n_w25lk_rev1_cnf_fd_provenance` -- the TRACK-U impl
//!   row and the impl sidecar's `cnf =` gloss both say the
//!   child's conflicting `F_SETLK` rode "the inherited fd"; the
//!   persona opens a FRESH description (`fd = w25_open(
//!   "/tmp/w25lkf", O_RDWR, 0)` inside `child_run`, commented
//!   "The child's OWN open file description") and the lane doc +
//!   impl pin say `own-fd` correctly. Record locks are
//!   per-description and not inherited across fork either way,
//!   so the verdict and the `-EAGAIN` result stand; the two
//!   surfaces misstate which fd carried the conflict. FIXED:
//!   both surfaces stop attributing the conflict attempt to the
//!   inherited fd.
//! - `defect_n_w25lk_rev2_opn_gloss_flags` -- the impl sidecar's
//!   `opn =` gloss calls the parent open `O_CREAT|O_TRUNC|
//!   O_WRONLY`; the code passes `O_RDWR | W25_O_CREAT |
//!   W25_O_TRUNC` (w25-flock-init.c). The fd is the right fd;
//!   the gloss mis-records the access-mode bits. FIXED: the
//!   gloss names `O_RDWR`.
//! - `defect_n_w25lk_rev3_chk_poll_bound` -- the lane doc claims
//!   the `chk` stat-poll is "Bound 40 polls"; the loop's
//!   `++tries > 40` break condition permits 41 R-state samples
//!   before giving up, so `tr=` can legitimately reach 41. The
//!   carrier's `tr=1` is inside either bound; the doc
//!   understates the escape bound by one. FIXED: the doc's
//!   bound figure matches the code's 41.
//! - `defect_n_w25lk_rev4_pack_vda_major` -- the pack script's
//!   static /dev fallback packs `dev/vda`/`dev/vda1` block nodes
//!   at major 254 only while its comment claims coverage "where
//!   devtmpfs is slow (vda majors 254/253 seen across kernels)";
//!   the committed kernel's virtio-blk major is 253 (the
//!   mount-fs lane's own carrier reads `dev=253:1`), so the
//!   fallback cannot resolve the device on the kernel this pack
//!   actually ships. `mnt rc=0` proves devtmpfs published the
//!   real node, so the carrier is unaffected. FIXED: the static
//!   fallback carries a 253-major vda1 node.
//! - `defect_n_w25lk_rev5_sidecar_space_claim` -- the impl
//!   sidecar's `w25lcz` parenthetical claims "`w25lc ` arms take
//!   a trailing space", false for the `lkw` arm whose census
//!   needle is bare (`contains("w25lc lkw")`) -- a fact the same
//!   sidecar states correctly further down. The stated
//!   universal is wrong for 1-of-6 arms; the safety conclusion
//!   (`w25lcz` matches no census needle) still holds because the
//!   garbled byte is `z`, not space. FIXED: the parenthetical
//!   accounts for the bare `lkw` needle.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fcntl_lock.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-flock-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-flock-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK: &str = "tools/linux-guest/pack-w25-flock-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FCNTL_LOCK.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-fcntl-lock.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_fcntl_lock.rs";
    const MOUNT_FS_DOC: &str = "docs/tracku/W25_MOUNT_FS.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-FCNTL-LOCK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fcntl-lock.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-fcntl-lock/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-fcntl-lock/carrier-release.host-smp1-m768.cmd.txt";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: the canonical log's line count + sha256
    /// (via its committed `.cmd.txt` record) + the terminal
    /// markers + the closing census.
    #[test]
    fn carrier_identity_and_teardown() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 117_840, "carrier line count drifted");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=2574e7dde9ef82dbf5a17e698fe4469ecd50c4b9292d7aaec6fc8382b4a74178",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), ".cmd.txt missing {needle}");
        }
        // The leg-side closing census + the teardown line are the
        // last things the carrier carries.
        assert!(log.contains(
            "[vmm_smoke] w25lk done: ini=1 pw=1 mnt=1 opn=1 lk1=1 \
             frk=1 chk=1 unl=1 spl=1 mrg=1 ofd=1 rep=1 all=1 \
             cnf=1 own=1 lkw=1 wkw=1 spx=1 mgx=1"
        ));
        assert!(
            log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "teardown marker missing"
        );
    }

    /// The nineteen stage marks + the `all` aggregate print
    /// verbatim, exactly once each, in the doc'd wire order
    /// (child marks interleave the parent's at the go/ack gates:
    /// `cnf`/`own`/`lkw` before `chk`, `wkw` after `unl`, `spx`
    /// before `spl`, `mgx` before `mrg`); no stage ever prints
    /// its ` fail` mark; the `w25lcz` hush-line garble and the
    /// `w25lz` marks are present verbatim and match no census
    /// needle.
    #[test]
    fn mark_chain_wire_order_verbatim() {
        let log = read_anchor(LOG);
        let marks: [(&str, &str); 19] = [
            ("init", "w25lk init pid=1 ppid=0"),
            ("pw", "w25lk pw tries=0"),
            ("mnt", "w25lk mnt rc=0 dev=vda1 fstype=ext4"),
            ("opn", "w25lk opn fd=3 wrt=32"),
            ("lk1", "w25lk lk1 rc=0"),
            ("frk", "w25lk frk rc=49 child=49"),
            ("cnf", "w25lc cnf rc=-11 ok=1"),
            ("own", "w25lc own typ=1 ls=0 ll=8 pid=1 ok=1"),
            ("lkw", "w25lc lkw"),
            ("chk", "w25lk chk st=S tr=1"),
            ("unl", "w25lk unl rc=0"),
            ("wkw", "w25lc wkw rc=0 ok=1"),
            ("spx", "w25lc spx rc=0 ok=1"),
            (
                "spl",
                "w25lk spl mt=2 lt=1 ls=0 ll=3 lp=49 ht=1 hs=5 hl=3 hp=49 ok=1",
            ),
            ("mgx", "w25lc mgx rc=0 ok=1"),
            ("mrg", "w25lk mrg typ=1 ls=0 ll=8 pid=49 ok=1"),
            (
                "ofd",
                "w25lk ofd s1=0 s2=-11 gt=1 gp=-1 gv=2 s3=0 ux=0 ok=1",
            ),
            ("rep", "w25lk rep rc=49 st=00000700 xst=7"),
            (
                "all",
                "w25lk all pw=1 mnt=1 opn=1 lk1=1 frk=1 chk=1 unl=1 \
                      spl=1 mrg=1 ofd=1 rep=1 ok=1",
            ),
        ];
        let mut prev = 0usize;
        for (name, needle) in marks {
            let hits = log_lines(&log, needle);
            assert_eq!(
                hits.len(),
                1,
                "stage mark {name} printed {} times",
                hits.len()
            );
            let idx = line_idx(&log, needle);
            assert!(
                idx > prev,
                "wire order broken: {name} at {idx} precedes {prev}"
            );
            prev = idx;
            assert!(
                hits[0].starts_with("[guest]"),
                "{name} not persona-emitted: {}",
                hits[0]
            );
        }
        // The census lands after `all`, before teardown, and
        // strictly after w25-fifo-pipe's `w25fp done:` pair.
        let done = line_idx(&log, "w25lk done:");
        assert!(done > prev, "census precedes the `all` mark");
        let fifo_ini = line_idx(&log, "[vmm_smoke] w25fp done: ini=");
        assert!(done > fifo_ini, "w25lk census precedes fifo's");
        // Zero ` fail` marks across every abort-capable stage the
        // persona can emit (including the uncounted `pipe` leg).
        for st in ["pw", "mnt", "opn", "lk1", "pipe", "frk"] {
            assert!(
                !log.contains(&format!("w25lk {st} fail")),
                "{st} fail mark present"
            );
        }
        // The hush/garble marks exist verbatim and stayed
        // uncensused (the census fields all read 1 already).
        assert!(log.contains("w25lcz prhintk-omute"));
        assert!(log.contains("w25lz echo-off rc=0"));
        assert!(log.contains("w25lz mounts=0"));
    }

    /// POSIX fork lock isolation is real: the child opens its
    /// OWN description (the code comment says so verbatim),
    /// `F_SETLK` on the parent's held [0,8) returns -EAGAIN
    /// (raw `rc=-11`, not a restated errno), and `F_GETLK`
    /// reports the blocking lock's owner verbatim --
    /// `typ=1 ls=0 ll=8 pid=1` (the parent, init's pid 1).
    #[test]
    fn fork_lock_isolation_real() {
        let src = read_anchor(INIT_C);
        // The child opens a fresh description; the code comment
        // itself states the semantics.
        assert!(src.contains("The child's OWN open file description"));
        let open = line_idx(&src, "fd = w25_open(\"/tmp/w25lkf\", O_RDWR, 0)");
        let cnf_call = line_idx(&src, "w25_fcntl((int)fd, W25_F_SETLK, &fl)");
        assert!(
            open < cnf_call,
            "child's own-fd open no longer precedes cnf"
        );
        // The verdict demands the raw -EAGAIN and the owner
        // fields off the wire.
        assert!(src.contains("cnf_ok = rc == -W25_EAGAIN"));
        assert!(src.contains("pid == 1"));
        // Carrier verbatim.
        let log = read_anchor(LOG);
        assert!(log.contains("w25lc cnf rc=-11 ok=1"));
        assert!(log.contains("w25lc own typ=1 ls=0 ll=8 pid=1 ok=1"));
    }

    /// The F_SETLKW blocking wait is provably inside the kernel's
    /// lock wait queue: the child emits bare `lkw`, writes the
    /// go3 ack, then enters `w25_fcntl(F_SETLKW)` with no
    /// intervening call that can sleep; the parent's `chk` polls
    /// `/proc/<child>/stat` until the state char leaves R (max 41
    /// R-samples on the `++tries > 40` guard) and prints `st=S`
    /// -- while the parent still holds [0,8). `chk` at :58135
    /// precedes `unl` at :59154, which precedes the child's
    /// `wkw rc=0` wake at :60315.
    #[test]
    fn setlkw_block_wake_real() {
        let src = read_anchor(INIT_C);
        // Child side: lkw emit -> ack write -> F_SETLKW, nothing
        // blockable between the ack and the syscall.
        let lkw_emit = src.find("w25lc lkw\\n\")").expect("lkw emit");
        // The ack AFTER the lkw emit is the go3 handoff; it must
        // sit between the emit and the blocking call.
        let ack = src[lkw_emit..]
            .find("w25_write(ack_w, \"a\", 1);")
            .map(|i| lkw_emit + i)
            .expect("lkw ack");
        let setlkw = src
            .find("w25_fcntl((int)fd, W25_F_SETLKW, &fl)")
            .expect("F_SETLKW call");
        assert!(
            lkw_emit < ack && ack < setlkw,
            "child lkw -> ack -> F_SETLKW order drifted"
        );
        // Parent side: go write -> ack read -> stat poll loop
        // with the 41-sample guard.
        assert!(src.contains(
            "w25_write(go[1], \"g\", 1);\n    w25_read(ack[0], &ch, 1);\n    tries = 0;"
        ));
        assert!(src.contains("pst != 'R' || ++tries > 40"));
        assert!(src.contains("chk_ok = pst == 'S'"));
        // Carrier: order lkw < chk < unl < wkw, fields verbatim.
        let log = read_anchor(LOG);
        let lkw = line_idx(&log, "w25lc lkw");
        let chk = line_idx(&log, "w25lk chk st=S tr=1");
        let unl = line_idx(&log, "w25lk unl rc=0");
        let wkw = line_idx(&log, "w25lc wkw rc=0 ok=1");
        assert!(
            lkw < chk && chk < unl && unl < wkw,
            "lkw/chk/unl/wkw order drifted"
        );
        // The child's pid in the rep mark cross-checks frk.
        assert!(log.contains("w25lk frk rc=49 child=49"));
        assert!(log.contains("w25lk rep rc=49 st=00000700 xst=7"));
    }

    /// Split + merge are kernel-real: the child's partial
    /// `F_UNLCK [3,5)` splits its held [0,8); the parent's three
    /// `F_GETLK` probes on its own fd read the hole as F_UNLCK
    /// (`mt=2`) and both edges as F_WRLCK len-3 owned by the
    /// child (`lp=49`, `hp=49`); the child's re-lock `mgx rc=0`
    /// merges the range back and the parent's re-probe reads one
    /// `F_WRLCK [0,8) pid=49` lock (`mrg typ=1 ls=0 ll=8`).
    #[test]
    fn split_merge_probes_real() {
        let src = read_anchor(INIT_C);
        // Child: F_UNLCK [3,5) then F_SETLK re-lock of the hole,
        // each gated on its own go byte.
        assert!(src.contains("fl.l_start = 3"));
        assert!(src.contains("fl.l_len = 2"));
        assert!(src.contains("spx_ok = rc == 0"));
        assert!(src.contains("mgx_ok = rc == 0"));
        // Parent probes: mid [3,5), low edge [0,3), high edge
        // [5,8) via lk_getlk on the parent's fd.
        assert!(src.contains("lk_getlk((int)ofd, W25_F_GETLK, 3, 2"));
        assert!(src.contains("lk_getlk((int)ofd, W25_F_GETLK, 0, 3"));
        assert!(src.contains("lk_getlk((int)ofd, W25_F_GETLK, 5, 8"));
        // Merge re-probe asks the whole [0,8).
        assert!(src.contains("lk_getlk((int)ofd, W25_F_GETLK, 0, 8"));
        // Carrier verbatim: the probe fields.
        let log = read_anchor(LOG);
        assert!(log.contains("w25lc spx rc=0 ok=1"));
        assert!(log.contains("w25lk spl mt=2 lt=1 ls=0 ll=3 lp=49 ht=1 hs=5 hl=3 hp=49 ok=1"));
        assert!(log.contains("w25lc mgx rc=0 ok=1"));
        assert!(log.contains("w25lk mrg typ=1 ls=0 ll=8 pid=49 ok=1"));
    }

    /// The OFD flavor is real on the parent's own fd2/fd3 -- two
    /// open descriptions of the same file in the SAME process:
    /// `F_OFD_SETLK` lands on fd2 (`s1=0`) and conflicts on fd3
    /// (`s2=-11`, per-description ownership), fd3's
    /// `F_OFD_GETLK` reports the blocking lock WRLCK with
    /// `l_pid=-1` (`gt=1 gp=-1` -- OFD locks carry no pid), fd2's
    /// own probe reads F_UNLCK (`gv=2` -- a description never
    /// conflicts itself), the idempotent re-set returns 0
    /// (`s3=0`), the release 0 (`ux=0`). The OFD range [16,24)
    /// is disjoint from the POSIX [0,8) by construction.
    #[test]
    fn ofd_cross_description_real() {
        let src = read_anchor(INIT_C);
        // Two fresh opens of the same file in the parent.
        assert!(
            src.matches("w25_open(\"/tmp/w25lkf\", O_RDWR, 0)").count() >= 2,
            "the OFD leg's second parent-side open drifted"
        );
        // The OFD verbs on the wire.
        for needle in ["W25_F_OFD_SETLK", "W25_F_OFD_GETLK"] {
            assert!(src.contains(needle), "persona missing {needle}");
        }
        // The disjoint range literal.
        assert!(src.contains("fl.l_start = 16"));
        assert!(src.contains("fl.l_len = 8"));
        // Carrier verbatim: every field.
        let log = read_anchor(LOG);
        assert!(log.contains("w25lk ofd s1=0 s2=-11 gt=1 gp=-1 gv=2 s3=0 ux=0 ok=1"));
    }

    /// The leg's census machinery recounts the raw marks
    /// exactly: 19 counters declared beside the w25fc block, the
    /// THR-line arm + the tail-flush mirror each scan all 19
    /// (fail-mark exclusions on the six abort-capable stages
    /// init/pw/mnt/opn/lk1/frk), the `w25lc lkw` needle is bare
    /// (no trailing space) at both sites, and the single
    /// `w25lk done` print lands after fifo's `w25fp done: ini=`
    /// in source order. On the carrier every field is 1 --
    /// matching the exactly-once raw marks.
    #[test]
    fn census_machinery_honest() {
        let leg = read_anchor(LEG_RS);
        for st in [
            "ini", "pw", "mnt", "opn", "lk1", "frk", "chk", "unl", "spl", "mrg", "ofd", "rep",
            "all",
        ] {
            assert!(
                leg.contains(&format!("let mut w25lk_{st} = 0u64")),
                "counter decl missing: w25lk_{st}"
            );
        }
        for st in ["cnf", "own", "lkw", "wkw", "spx", "mgx"] {
            assert!(
                leg.contains(&format!("let mut w25lc_{st} = 0u64")),
                "counter decl missing: w25lc_{st}"
            );
        }
        // THR arm + mirror both scan every stage.
        let arm_hits = leg.matches("uart.line(n).contains(\"w25lk ").count()
            + leg.matches("uart.line(n).contains(\"w25lc ").count()
            + leg.matches("uart.line(n).contains(\"w25lc lkw\")").count();
        assert!(arm_hits >= 19, "THR arm scans drifted: {arm_hits}");
        let mirror_hits = leg
            .matches("uart.line(uart.pending()).contains(\"w25lk ")
            .count()
            + leg
                .matches("uart.line(uart.pending()).contains(\"w25lc ")
                .count()
            + leg
                .matches("uart.line(uart.pending()).contains(\"w25lc lkw\")")
                .count();
        assert!(
            mirror_hits >= 19,
            "tail-flush mirror drifted: {mirror_hits}"
        );
        // The lkw needle is bare at both sites -- the `w25lc `
        // (space-terminated) family covers the other five.
        assert_eq!(
            leg.matches("uart.line(n).contains(\"w25lc lkw\")").count(),
            1
        );
        assert_eq!(
            leg.matches("uart.line(uart.pending()).contains(\"w25lc lkw\")")
                .count(),
            1
        );
        // fail-mark exclusions ride the six abort-capable stages
        // in both sites (init's guard is dead code -- the
        // persona emits no `init fail` -- but it is present).
        for st in ["init", "pw", "mnt", "opn", "lk1", "frk"] {
            assert!(
                leg.matches(&format!("!uart.line(n).contains(\"{st} fail\")"))
                    .count()
                    >= 1
                    && leg
                        .matches(&format!(
                            "!uart.line(uart.pending()).contains(\"{st} fail\")"
                        ))
                        .count()
                        >= 1,
                "fail exclusion missing for {st}"
            );
        }
        // The one census print site, after fifo's ini= block in
        // source order.
        assert_eq!(
            leg.matches("w25lk done:").count(),
            1,
            "the census print is not unique"
        );
        let fifo_print = line_idx(&leg, "\"[vmm_smoke] w25fp done: ini=\"");
        let lk_print = line_idx(&leg, "\"[vmm_smoke] w25lk done: ini=\"");
        assert!(fifo_print < lk_print, "census print order vs fifo drifted");
        // Raw-mark recount == census: every stage exactly once.
        let log = read_anchor(LOG);
        for st in [
            "init", "pw", "mnt", "opn", "lk1", "frk", "chk", "unl", "spl", "mrg", "ofd", "rep",
            "all",
        ] {
            assert_eq!(
                log_lines(&log, &format!("w25lk {st} ")).len(),
                1,
                "raw mark count drifted for w25lk {st}"
            );
        }
        assert_eq!(log_lines(&log, "w25lc lkw").len(), 1);
        for st in ["cnf", "own", "wkw", "spx", "mgx"] {
            assert_eq!(
                log_lines(&log, &format!("w25lc {st} ")).len(),
                1,
                "raw mark count drifted for w25lc {st}"
            );
        }
    }

    /// The persona's syscall door is verbatim: fcntl nr 72, the
    /// F_GETLK/F_SETLK/F_SETLKW + F_OFD_* + F_WRLCK/F_UNLCK +
    /// EAGAIN defines, the 32-byte `struct w25_flock` layout,
    /// the go/ack pipe serializer, and the pack script producing
    /// a -nostdlib static newc initramfs + byte-deterministic
    /// disk.img.
    #[test]
    fn persona_syscall_door_verbatim() {
        let uart = read_anchor(UART_H);
        for needle in [
            "#define W25_SYS_fcntl 72",
            "#define W25_F_GETLK      5",
            "#define W25_F_SETLK      6",
            "#define W25_F_SETLKW     7",
            "#define W25_F_OFD_GETLK  36",
            "#define W25_F_OFD_SETLK  37",
            "#define W25_F_OFD_SETLKW 38",
            "#define W25_F_WRLCK 1",
            "#define W25_F_UNLCK 2",
            "#define W25_EAGAIN 11",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The 32-byte flock layout fields.
        assert!(uart.contains("struct w25_flock"));
        assert!(uart.contains("l_type") && uart.contains("l_pid"));
        // The shared proc door provides fork/wait4/pipe/nanosleep.
        let shared = read_anchor(SHARED_H);
        for needle in ["#define W25_SYS_fork", "#define W25_SYS_nanosleep"] {
            assert!(shared.contains(needle), "shared door missing {needle}");
        }
        let pack = read_anchor(PACK);
        for needle in ["-nostdlib", "newc", "mke2fs"] {
            assert!(pack.contains(needle), "pack missing {needle}");
        }
        let src = read_anchor(INIT_C);
        for needle in [
            "w25_fcntl(",
            "w25_fork()",
            "w25_mount(",
            "w25_open(",
            "w25_read(",
            "w25_write(",
            "w25_wait4(",
            "lk_proc_state",
            "w25_mark(",
        ] {
            assert!(src.contains(needle), "persona missing {needle}");
        }
    }

    /// Impl bookkeeping surfaces exist and the loader arm/stage
    /// span sit at the merged literals: the live state is the
    /// inotify merge's `limit: 4036` + `131 PT_LOAD` + `demand
    /// 148`; the fcntl lane's own provenance block (130 PT_LOAD /
    /// demand 147 -> 4035) survives verbatim in the same comment
    /// chain; the loader arm reads `5_260`.
    #[test]
    fn impl_record_surfaces() {
        for path in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, LOG, LOG_CMD, PACK] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fcntl-lock |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_fcntl_lock\""));
        assert!(lib.contains("\"| w25-fcntl-lock |\""));
        assert!(successor_admits("pub mod r_w25_fcntl_lock;"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-fcntl-lock/"));
        // The merged loader state: live literals + the lane's own
        // provenance block intact in the chain.
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096")); /* heal (w25-heal-mechanical, AMBIENT_RED L1358): limit: 4036->limit: 4096,  => 5_260-> => 5_486 -- loader census arm superseded by the live recount 5486 */
        assert!(loader.contains("131 PT_LOAD"));
        assert!(loader.contains("demand 148"));
        assert!(loader.contains("130 PT_LOAD pages (105+14+11)"));
        assert!(loader.contains("demand 147"));
        assert!(lib.contains("\"init/src/loader.rs\" => 5_497")); /* Re-aim (s06-r01a-fcntl): 5_486 -> 5_497 -- later loader merges re-aimed the arm (corr-e2e-plt6/w25-loader-harden/heal rows in lib.rs) */
    }

    /// Impl scope: the merge's production delta is exactly the
    /// declared set (loader heal + the two persona sources + the
    /// pack script + linux_leg.rs); zero kernel/src, shared, or
    /// libveridian bytes. This rev lane authored zero production
    /// bytes.
    #[test]
    fn impl_scope_zero_production() {
        let prod = diff_names(
            "9c304e991^1",
            "9c304e991",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-flock-initramfs.sh".to_string(),
                "tools/linux-guest/src/w25-flock-init.c".to_string(),
                "tools/linux-guest/src/w25-flock-uart.h".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl merge touched undeclared production: {prod:?}"
        );
        // No kernel/src or shared bytes anywhere in the merge.
        let core = diff_names(
            "9c304e991^1",
            "9c304e991",
            &["kernel/src", "shared", "libveridian"],
        );
        assert!(core.is_empty(), "core drifted: {core:?}");
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "4c43367c9",
            "d8032395e4654ad3f30c4cc3c5175f3626546ed8",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: deliverables exist, lib.rs x3
    /// admits, TRACK-U rows pair, .gitignore negation, sidecar
    /// result line, US-ASCII, zero production bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-fcntl-lock/evidence-slices.log",
            "kernel/logs/rev-w25-fcntl-lock/source-audit.log",
            "kernel/logs/rev-w25-fcntl-lock/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_fcntl_lock\""));
        assert!(lib.contains("| w25-fcntl-lock-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fcntl-lock-rev |"));
        assert!(tracker.contains("| w25-fcntl-lock |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-fcntl-lock/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_fcntl_lock;"));
        assert!(successor_admits("| w25-fcntl-lock-rev |"));
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result:"),
            "rev sidecar missing the committed suite result"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W25LK-REV-1 (n): the TRACK-U `| w25-fcntl-lock |` row
    /// and the impl sidecar's `cnf =` gloss both claim the
    /// child's conflicting `F_SETLK` ran on "the inherited fd".
    /// `child_run` opens a FRESH description
    /// (`fd = w25_open("/tmp/w25lkf", O_RDWR, 0)`), and the
    /// persona's own comment names it "The child's OWN open file
    /// description"; the lane doc and the impl pin docstring say
    /// `own-fd` correctly. The POSIX verdict is untouched (locks
    /// are per-description, not inherited, either way) -- the two
    /// surfaces misstate which fd carried the attempt. FIXED:
    /// both surfaces stop attributing the conflict to the
    /// inherited fd.
    #[test]
    fn defect_n_w25lk_rev1_cnf_fd_provenance() {
        // Code re-anchor (stays green): the child's own open.
        let src = read_anchor(INIT_C);
        let open = line_idx(&src, "fd = w25_open(\"/tmp/w25lkf\", O_RDWR, 0)");
        let cnf_call = line_idx(&src, "w25_fcntl((int)fd, W25_F_SETLK, &fl)");
        assert!(open < cnf_call, "persona's own-fd open drifted");
        // Correct surfaces (the reference record).
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("own-fd"), "lane doc lost the own-fd record");
        let pin = read_anchor(IMPL_PIN);
        assert!(pin.contains("own-fd"), "impl pin lost the own-fd record");
        // Carrier re-anchor: the conflict mark itself.
        let log = read_anchor(LOG);
        assert!(log.contains("w25lc cnf rc=-11 ok=1"));
        // FIXED surfaces: the TRACK-U impl row and the sidecar
        // `cnf =` gloss stop claiming the child's F_SETLK rode
        // the inherited fd.
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-fcntl-lock |"))
            .expect("impl row present");
        assert!(row.contains("F_SETLK"), "impl row lost the cnf stage");
        assert!(
            !row.contains("inherited fd"),
            "TRACK-U impl row still claims the child's F_SETLK ran \
             on the inherited fd -- child_run opens a fresh \
             description (own-fd)"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        let gloss = sidecar
            .lines()
            .find(|l| l.contains("cnf  ="))
            .expect("sidecar glosses cnf");
        assert!(
            !gloss.contains("inherited fd"),
            "sidecar `cnf =` gloss still says `on ITS inherited \
             fd` -- the child opened its own fd"
        );
    }

    /// F-W25LK-REV-2 (n): the impl sidecar's `opn =` gloss calls
    /// the parent's open `open("/tmp/w25lkf", O_CREAT|O_TRUNC|
    /// O_WRONLY, 0644)`; the code passes `O_RDWR | W25_O_CREAT |
    /// W25_O_TRUNC`. fd=3 and the 32-byte write are right; the
    /// access-mode bits are mis-recorded. FIXED: the gloss names
    /// `O_RDWR`.
    #[test]
    fn defect_n_w25lk_rev2_opn_gloss_flags() {
        // Code re-anchor (stays green): the open's real flags.
        let src = read_anchor(INIT_C);
        assert!(src.contains("O_RDWR | W25_O_CREAT | W25_O_TRUNC"));
        // Carrier re-anchor: the open mark.
        let log = read_anchor(LOG);
        assert!(log.contains("w25lk opn fd=3 wrt=32"));
        // FIXED surface: the sidecar's `opn =` gloss names the
        // RDWR mode.
        let sidecar = read_anchor(LANE_SIDECAR);
        let gloss = sidecar
            .lines()
            .find(|l| l.contains("opn  ="))
            .expect("sidecar glosses opn");
        assert!(
            gloss.contains("O_RDWR") && !gloss.contains("O_WRONLY"),
            "sidecar `opn =` gloss still says O_WRONLY -- the \
             code opens O_RDWR | O_CREAT | O_TRUNC"
        );
    }

    /// F-W25LK-REV-3 (n): the lane doc claims the `chk` stat-poll
    /// is "Bound 40 polls"; the loop's `++tries > 40` break
    /// condition permits 41 R-state samples before giving up
    /// (the `tr=` field can legitimately reach 41 -- the
    /// carrier's `tr=1` is inside either bound). FIXED: the
    /// doc's bound figure matches the code's 41.
    #[test]
    fn defect_n_w25lk_rev3_chk_poll_bound() {
        // Code re-anchor (stays green): the guard itself.
        let src = read_anchor(INIT_C);
        assert!(src.contains("++tries > 40"), "chk poll guard drifted");
        // Carrier re-anchor.
        let log = read_anchor(LOG);
        assert!(log.contains("w25lk chk st=S tr=1"));
        // FIXED surface: the doc's bound matches the code's
        // 41-sample ceiling.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("Bound 40")
                && (doc.contains("Bound 41")
                    || doc.contains("bound 41")
                    || doc.contains("41 polls")
                    || doc.contains("41 R-samples")
                    || doc.contains("41 samples")),
            "lane doc still bounds the chk stat-poll at 40 -- \
             `++tries > 40` permits 41 R-samples"
        );
    }

    /// F-W25LK-REV-4 (n): the pack script's static /dev fallback
    /// packs `dev/vda`/`dev/vda1` block nodes at major 254 only,
    /// under a comment claiming coverage "where devtmpfs is slow
    /// (vda majors 254/253 seen across kernels)". The committed
    /// kernel's virtio-blk major is 253 -- the mount-fs lane's
    /// own carrier reads `dev=253:1` -- so the fallback cannot
    /// resolve the device on the kernel this pack ships. The
    /// carrier is unaffected (`mnt rc=0` proves devtmpfs
    /// published the real node). FIXED: the static fallback
    /// carries a 253-major vda1 node.
    #[test]
    fn defect_n_w25lk_rev4_pack_vda_major() {
        // Code re-anchor (stays green): the static nodes exist
        // and the sibling lane's record of the real major.
        let pack = read_anchor(PACK);
        assert!(pack.contains("dev/vda1"), "pack lost the vda1 node");
        let mf = read_anchor(MOUNT_FS_DOC);
        assert!(
            mf.contains("dev=253:1"),
            "the committed kernel's 253-major evidence drifted"
        );
        // FIXED surface: a static vda node at the committed
        // kernel's major 253.
        assert!(
            pack.lines()
                .any(|l| l.contains("vda") && l.contains(", 253,")),
            "pack still packs only 254-major vda nodes -- the \
             committed kernel's virtio-blk major is 253"
        );
    }

    /// F-W25LK-REV-5 (n): the impl sidecar's `w25lcz`
    /// parenthetical claims "`w25lc ` arms take a trailing
    /// space" -- false for the `lkw` arm, whose census needle is
    /// bare (`contains("w25lc lkw")`) at both scan sites; the
    /// same sidecar documents the bare needle correctly further
    /// down. The safety conclusion (`w25lcz` matches no census
    /// needle) still holds -- the garbled byte is `z`, not
    /// space. FIXED: the parenthetical no longer asserts the
    /// false universal.
    #[test]
    fn defect_n_w25lk_rev5_sidecar_space_claim() {
        // Code re-anchor (stays green): the needles as wired.
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("contains(\"w25lc lkw\")"),
            "lkw bare needle drifted"
        );
        assert!(
            leg.contains("contains(\"w25lc cnf \")"),
            "cnf needle drifted"
        );
        // The sidecar's own correct lkw disclosure stays.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("carries no trailing space"),
            "sidecar lost its own lkw disclosure"
        );
        // FIXED surface: the `w25lcz` parenthetical stops
        // claiming every w25lc arm is space-terminated.
        assert!(
            !sidecar.contains("`w25lc ` arms take a"),
            "sidecar still claims `w25lc ` arms take a trailing \
             space -- the `lkw` needle is bare"
        );
    }
}
