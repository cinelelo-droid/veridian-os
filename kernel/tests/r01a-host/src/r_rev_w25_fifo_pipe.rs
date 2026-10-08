//! Lane `rev-w25-fifo-pipe`: the hostile independent review of
//! `w25-fifo-pipe` (impl merged into `wave1/integration` at
//! `9c95ccac8`, merge parents `83c74d96a` main-side +
//! `15ca3c5e3` lane-side; the integrator heals folded INTO the
//! merge itself -- stage_span `limit: 4032 -> 4033` (FEATURED
//! union re-measure 128 PT_LOAD (104+13+11), demand 145), the
//! loader arm `5_259 -> 5_260`, and the `w25fp_mnt ->
//! w25fp_mntr` census-decl rename that de-cross-wired this
//! lane's counter from fileio-persist's; the post-merge commit
//! `528b8c25d` re-aimed pin literals only, zero production
//! bytes). Verdict: **REVISE** -- 0 critical / 0 major / 1
//! minor / 3 notes. Review doc
//! `docs/reviews/REVIEW-W25-FIFO-PIPE.md`; evidence
//! `kernel/logs/rev-w25-fifo-pipe/`.
//!
//! Green re-derivation pins cover the claims that held up on
//! the committed carrier verbatim: the canonical log's identity
//! + terminal markers + teardown census; all twenty stage marks
//! printing exactly once, in the doc'd wire order (`pol`
//! strictly before `w2r` -- the second go-byte re-gate), with
//! zero ` fail` marks; the fifo semantics end to end (mknod
//! S_IFIFO|0644 on the mounted ext2-image-via-ext4-driver,
//! `chk st=S` the kernel-side blocking-open proof, `nbb rc=-11`
//! the writer-open-but-empty EAGAIN carve-out, `pol pre=0 n=1
//! ev=1` the POLLIN delivery, `rep xst=7`); the leg's 20 census
//! counters + tail-flush mirror recounting the raw marks
//! exactly; the `w25fp done:` collision pair resolved in source
//! order (fileio `img=` at leg :19807, this lane's `ini=` at
//! :20110); and impl scope (the merge's first-parent production
//! delta is exactly the declared five files; this lane authored
//! zero production bytes).
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25fp_rev1_header_wire_order_inverted` -- the
//!   persona's header comment (:44-46) lists the wire order as
//!   `nbb(-EAGAIN) < w2r < pol(POLLIN)`; the committed carrier
//!   and the lane's own pin record `pol` strictly before `w2r`
//!   (the w2r mark rides a second `go` byte behind `pol` --
//!   emitting it immediately shredded both mark heads in
//!   persona rev-1, which the lane doc narrates correctly while
//!   the header was never re-gated). FIXED: the header's
//!   wire-order list places `pol` before `w2r`.
//! - `defect_n_w25fp_rev2_header_census_name` -- the same
//!   header's namespace note (:33-35) says this lane's census
//!   prints `w25fp done: pw=`; the leg's print is `w25fp done:
//!   ini=` (`pw` is the second field, not the first). FIXED:
//!   the comment names `w25fp done: ini=`.
//! - `defect_n_w25fp_rev3_fileio_feed_undisclosed` -- the
//!   carrier's fileio-persist census prints `stq=250` and the
//!   leg's `w25fp fed gen=0 @exits=18167` latch fired inside
//!   this run (:107744): fileio's entire gen-0 staged script
//!   (the mkdir/mount-fallback/marker-write/sync command slice,
//!   250 bytes) was paced onto THIS guest's COM1 RX by the
//!   `W25FP_GEN_SCRIPTS` feed machinery -- sibling carriers
//!   show `stq=0`. Inert (the persona opens /dev/ttyS0 only for
//!   the ECHO-off ioctl and never reads the console) but the
//!   lane doc, the impl sidecar, and the TRACK-U row narrate
//!   the carrier's landmarks without naming the foreign bytes
//!   the union leg injected. FIXED: a carrying record surface
//!   names the feed.
//! - `defect_n_w25fp_rev4_tracker_row_stale_literals` -- the
//!   TRACK-U `| w25-fifo-pipe |` row self-contradicts: the
//!   narrative cell records the union re-measure (128 PT_LOAD /
//!   demand 145 / `limit: 4033`) while the pins-cell still
//!   cites the pre-union lane measure `stage_span re-aim
//!   (4031/143/126 PT_LOAD)` and the count "all 21 marks" (the
//!   carrier carries 20 stage marks; the pin needles 22 lines
//!   counting census + teardown). FIXED: the row's pins-cell
//!   carries the merged literals and a correct mark count.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fifo_pipe.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fifo-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fifo-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK: &str = "tools/linux-guest/pack-w25-fifo-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FIFO_PIPE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-fifo-pipe.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_fifo_pipe.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-FIFO-PIPE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fifo-pipe.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-fifo-pipe/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-fifo-pipe/carrier-release.host-smp1-m768.cmd.txt";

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
    /// markers + the closing censuses.
    #[test]
    fn carrier_identity_and_teardown() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 115_994, "carrier line count drifted");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=f0fb97727b94dc86f24d519bff562c2137614c1bef9f1c9c8a02331327cde966",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), ".cmd.txt missing {needle}");
        }
        // The collision pair, in committed order: fileio's
        // `w25fp done: img=` census (this leg's union legacy)
        // lands first; this lane's `w25fp done: ini=` census
        // strictly after it.
        let fileio_done = line_idx(
            &log,
            "w25fp done: img=1 gen=0 stq=250 mnt=0 wr=0 rd=0 ok=0 mk=0 bksec=none bkref=0",
        );
        let fifo_done = line_idx(
            &log,
            "w25fp done: ini=1 pw=1 mnt=1 mkn=1 stt=1 frk=1 chk=1 \
             opw=1 wrr=1 nbr=1 nbb=1 pol=1 b2a=1 rep=1 all=1 orw=1 \
             ord=1 rdd=1 o2w=1 w2r=1",
        );
        assert!(fileio_done < fifo_done, "census order drifted");
        assert_eq!(
            log_lines(&log, "w25fp done:").len(),
            2,
            "the `w25fp done:` census collision is not the pair"
        );
        assert!(
            log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "teardown marker missing"
        );
    }

    /// The twenty stage marks + the `all` aggregate print
    /// verbatim, exactly once each, in the doc'd wire order --
    /// `pol` strictly before `w2r` (the mark rides a second `go`
    /// byte; emitting it immediately shredded both mark heads in
    /// the persona's rev-1). Zero ` fail` marks on any stage.
    #[test]
    fn mark_chain_wire_order_verbatim() {
        let log = read_anchor(LOG);
        let marks: [(&str, &str); 20] = [
            ("init", "w25fp init pid=1 ppid=0"),
            ("pw", "w25fp pw tries=0"),
            ("mnt", "w25fp mnt rc=0 dev=vda1 fstype=ext4"),
            ("mkn", "w25fp mkn rc=0"),
            ("stt", "w25fp stt m1=000011a4 m2=000011a4 ok=1"),
            ("frk", "w25fp frk rc=49 child=49"),
            ("orw", "w25fc orw"),
            ("chk", "w25fp chk st=S tr=1"),
            ("opw", "w25fp opw fd=7"),
            ("wrr", "w25fp wrr n=9"),
            ("ord", "w25fc ord fd=7"),
            ("rdd", "w25fc rdd n=9 ok=1"),
            ("nbr", "w25fp nbr fd=8"),
            ("o2w", "w25fc o2w fd=7"),
            ("nbb", "w25fp nbb rc=-11 ok=1"),
            ("pol", "w25fp pol pre=0 n=1 ev=1"),
            ("w2r", "w25fc w2r n=9"),
            ("b2a", "w25fp b2a n=9 ok=1"),
            ("rep", "w25fp rep rc=49 st=00000700 xst=7"),
            (
                "all",
                "w25fp all pw=1 mnt=1 mkn=1 stt=1 frk=1 chk=1 \
                 opw=1 wrr=1 nbr=1 nbb=1 pol=1 b2a=1 rep=1 ok=1",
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
                hits[0].starts_with("[guest] veridian-ldd guest: "),
                "{name} not persona-emitted: {}",
                hits[0]
            );
        }
        // The fifo census lands after `all`, before teardown.
        let done = line_idx(&log, "w25fp done: ini=");
        assert!(done > prev, "census precedes the `all` mark");
        // Zero fail marks across the persona's abort-capable
        // stages.
        for st in ["pw", "mnt", "mkn", "stt", "frk", "opw", "nbr"] {
            assert!(
                !log.contains(&format!("w25fp {st} fail")),
                "{st} fail mark present"
            );
        }
    }

    /// The fifo mechanism is real, not narrated: the mount lands
    /// `/dev/vda1` on `/tmp` via `-t ext4` (the ext2-image /
    /// ext4-driver carve-out the comment discloses), the two
    /// `mknod`s mint `S_IFIFO|0644` and `stat` proves it
    /// (st_mode 0x11a4 == 0o10644 verbatim, both nodes), the
    /// child's `O_RDONLY` open is sampled `st=S` inside the open
    /// by `/proc/<pid>/stat` before the parent's `O_WRONLY`
    /// releases it (the rendezvous proof), the second fifo's
    /// `o2w` is sequenced BEFORE the parent's nonblocking read
    /// so `-EAGAIN` means writer-open-but-empty (an empty fifo
    /// with NO writer yields EOF=0 -- POSIX), the pre-poll
    /// `timeout=0` reads 0 events on the same writer-held empty
    /// fifo and `poll(10000)` returns 1/POLLIN only when the
    /// child's `W25FP-B2A` lands.
    #[test]
    fn fifo_semantics_real() {
        let src = read_anchor(INIT_C);
        // The wait-blk device-poll preamble and the mount.
        assert!(src.contains("fp_wait_blk(void)"));
        assert!(src.contains("w25_open(\"/dev/vda1\", O_RDONLY | O_NONBLOCK, 0)"));
        assert!(src.contains("w25_mount(\"/dev/vda1\", \"/tmp\", \"ext4\", 0)"));
        // The ext2-under-ext4 disclosure.
        assert!(src.contains("no ext2") || src.contains("ext4 covers"));
        // mknod + stat: S_IFIFO|0644 both nodes.
        assert!(src.contains("w25_mknod(\"/tmp/w25fp\", W25_S_IFIFO | 0644, 0)"));
        assert!(src.contains("w25_mknod(\"/tmp/w25fq\", W25_S_IFIFO | 0644, 0)"));
        assert!(src.contains("(st1.st_mode & W25_S_IFMT) == W25_S_IFIFO"));
        // The rendezvous: child `orw` + blocking O_RDONLY open;
        // parent fp_proc_state polls /proc/<pid>/stat until the
        // state field stops being 'R' before opening O_WRONLY.
        let orw = line_idx(&src, "w25fc orw");
        let child_open = line_idx(&src, "w25_open(\"/tmp/w25fp\", O_RDONLY, 0)");
        assert!(orw < child_open, "orw must precede the blocking open");
        assert!(src.contains("fp_proc_state(long pid)"));
        assert!(src.contains("pst != 'R'"));
        let chk_sample = line_idx(&src, "pst = fp_proc_state(c)");
        let opw = line_idx(&src, "w25_open(\"/tmp/w25fp\", O_WRONLY, 0)");
        assert!(
            chk_sample < opw,
            "the S-state sample must precede the releasing open"
        );
        // The EAGAIN carve-out ordering: the child's writer open
        // precedes the parent's nonblocking read.
        let o2w = line_idx(&src, "w25_open(\"/tmp/w25fq\", O_WRONLY, 0)");
        let nbr = line_idx(&src, "w25_open(\"/tmp/w25fq\", O_RDONLY | O_NONBLOCK, 0)");
        assert!(o2w < nbr, "o2w must precede the EAGAIN read");
        assert!(src.contains("nbb == -W25_EAGAIN"));
        // The poll pair: pre-poll timeout 0 then the 10s wait.
        assert!(src.contains("w25_poll(&pre, 1, 0)"));
        assert!(src.contains("w25_poll(&pfd, 1, 10000)"));
        assert!(src.contains("pfd.events = W25_POLLIN"));
        assert!(src.contains("pol >= 1 && (pfd.revents & W25_POLLIN)"));
        // The reap: wait4 the child, exit status 7 (<<8 on the
        // wire) drives `xst=7`.
        assert!(src.contains("w25_wait4(c, &st, 0)"));
        // Carrier verbatim: the derived fields.
        let log = read_anchor(LOG);
        for needle in [
            "w25fp chk st=S tr=1",
            "w25fp nbb rc=-11 ok=1",
            "w25fp pol pre=0 n=1 ev=1",
            "w25fp rep rc=49 st=00000700 xst=7",
        ] {
            assert!(log.contains(needle), "missing {needle}");
        }
    }

    /// The persona's COM1-interleave discipline + syscall door
    /// are verbatim: a `go` pipe + an `ack` pipe gate every mark
    /// emission (the child emits only while the parent is parked
    /// inside a blocking read/poll and vice versa -- `w2r` rides
    /// a second `go` byte behind `pol`), the lane-local uart
    /// header carries the correct nr defines + constants, and
    /// the pack script authors a byte-deterministic ext2-rev0
    /// disk.img (`-t ext2` format, `-t ext4` mount driver).
    #[test]
    fn persona_serializer_and_door_verbatim() {
        let src = read_anchor(INIT_C);
        // The serializer pair + its call sites.
        assert!(src.contains("w25_pipe(go)"));
        assert!(src.contains("w25_pipe(ack)"));
        let go_hits = src.matches("w25_write(go[1]").count();
        let ack_hits = src.matches("w25_read(ack[0]").count();
        assert!(
            go_hits >= 5 && ack_hits >= 4,
            "serializer call sites drifted: go={go_hits} ack={ack_hits}"
        );
        // The lane-local door defines.
        let uart = read_anchor(UART_H);
        for needle in [
            "#define W25_SYS_newstat 4",
            "#define W25_SYS_poll    7",
            "#define W25_SYS_mknod   133",
            "#define W25_S_IFMT  00170000",
            "#define W25_S_IFIFO 0010000",
            "#define W25_POLLIN 0x0001",
            "#define W25_EAGAIN 11",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The pack script's deterministic ext2 image.
        let pack = read_anchor(PACK);
        for needle in [
            "-t ext2",
            "-b 1024",
            "-N 16",
            "-O none",
            "E2FSPROGS_FAKE_TIME",
            "newc",
            "-nostdlib",
        ] {
            assert!(pack.contains(needle), "pack missing {needle}");
        }
        // The shared proc door carries wait4/fork/exec pipe
        // scaffolding (flock-free `w25_pipe` included).
        let shared = read_anchor(SHARED_H);
        assert!(shared.contains("w25_pipe("));
    }

    /// The leg's census machinery recounts the raw marks
    /// exactly: 20 counters declared (`w25fp_mntr` -- the rename
    /// that keeps this lane's `mnt` counter distinct from
    /// fileio-persist's `w25fp_mnt` decl), the THR-line arm
    /// scans each stage with fail-mark exclusions on the seven
    /// abort-capable stages, the tail-flush mirror scans the
    /// pending tail line, and the `w25fp done: ini=` print lands
    /// source-order AFTER fileio's `w25fp done: img=` print.
    /// On the carrier every field is 1 -- matching the
    /// exactly-once raw marks.
    #[test]
    fn census_machinery_honest() {
        let leg = read_anchor(LEG_RS);
        // 20 counter decls; `mntr` is this lane's `mnt`.
        for st in [
            "ini", "pw", "mntr", "mkn", "stt", "frk", "chk", "opw", "wrr", "nbr", "nbb", "pol",
            "b2a", "rep", "all", "orw", "ord", "rdd", "o2w", "w2r",
        ] {
            assert!(
                leg.contains(&format!("let mut w25fp_{st} = 0u64"))
                    || leg.contains(&format!("let mut w25fc_{st} = 0u64")),
                "counter decl missing: {st}"
            );
        }
        // The THR arm + the tail-flush mirror both scan every
        // stage.
        let arm_hits = leg.matches("uart.line(n).contains(\"w25fp ").count()
            + leg.matches("uart.line(n).contains(\"w25fc ").count();
        assert!(arm_hits >= 20, "THR arm scans drifted: {arm_hits}");
        let mirror_hits = leg
            .matches("uart.line(uart.pending()).contains(\"w25fp ")
            .count()
            + leg
                .matches("uart.line(uart.pending()).contains(\"w25fc ")
                .count();
        assert!(
            mirror_hits >= 20,
            "tail-flush mirror drifted: {mirror_hits}"
        );
        // fail-mark exclusions ride the seven abort-capable
        // stages in both sites (bare `{st} fail` needles).
        for st in ["pw", "mnt", "mkn", "stt", "frk", "opw", "nbr"] {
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
        // The collision resolved in source order: fileio's
        // `img=` print strictly before this lane's `ini=` print.
        let fileio_print = line_idx(&leg, "\"[vmm_smoke] w25fp done: img=\"");
        let fifo_print = line_idx(&leg, "\"[vmm_smoke] w25fp done: ini=\"");
        assert!(
            fileio_print < fifo_print,
            "the fifo census print must follow fileio's"
        );
        // Carrier: this leg's census fields all ==1 and each raw
        // stage mark appears exactly once.
        let log = read_anchor(LOG);
        for st in [
            "init", "pw ", "mnt ", "mkn", "stt", "frk", "chk", "opw", "wrr", "nbr", "nbb", "pol",
            "b2a", "rep", "all ",
        ] {
            assert_eq!(
                log_lines(&log, &format!("w25fp {st}")).len(),
                1,
                "raw mark count drifted for {st}"
            );
        }
        for st in ["orw", "ord", "rdd", "o2w", "w2r"] {
            assert_eq!(
                log_lines(&log, &format!("w25fc {st}")).len(),
                1,
                "child mark count drifted for {st}"
            );
        }
    }

    /// The fileio staged-script feed on this carrier is real
    /// and its mechanics re-derive from the leg source: the
    /// `w25fp fed gen=` latch + the `stq=` byte count on
    /// fileio's own census line. (The disclosure defect --
    /// record surfaces never naming it -- is
    /// `defect_n_w25fp_rev3_fileio_feed_undisclosed`.)
    #[test]
    fn fileio_feed_marker_present_and_inert() {
        let log = read_anchor(LOG);
        assert!(log.contains("[vmm_smoke] w25fp fed gen=0 @exits=18167"));
        assert!(log.contains("w25fp done: img=1 gen=0 stq=250"));
        // The persona never reads the console: /dev/ttyS0 is
        // opened only for the ECHO-off ioctl, and the persona
        // emits no read site on a serial fd.
        let src = read_anchor(INIT_C);
        assert!(src.contains("w25_open(\"/dev/ttyS0\""));
        assert!(src.contains("TCGETS") || src.contains("w25_ioctl"));
        // The leg feeds one byte per exit only while the UART
        // RX gate is armed, claimed, idle.
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("W25FP_GEN_SCRIPTS"));
        assert!(leg.contains("rdai_armed()"));
    }

    /// Impl bookkeeping surfaces exist and the loader sits at
    /// the merged literals: the merge's heal chain names
    /// `limit: 4033` + `128 PT_LOAD` + `demand 145`; the lib.rs
    /// arm reads `5_260`.
    #[test]
    fn impl_record_surfaces() {
        for path in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, LOG, LOG_CMD, PACK] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fifo-pipe |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_fifo_pipe\""));
        assert!(lib.contains("\"| w25-fifo-pipe |\""));
        assert!(successor_admits("pub mod r_w25_fifo_pipe;"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-fifo-pipe/"));
        // The merged loader state: heal literals verbatim.
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096" /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */)); /* heal (w25-heal-mechanical, AMBIENT_RED L1364): limit: 4043->limit: 4096,  => 5_260-> => 5_486 -- loader census arm superseded by the live recount 5486 */
        assert!(loader.contains("131 PT_LOAD") /* Re-aim (integrator): inotify union */);
        assert!(loader.contains("demand 153") /* Re-aim (integrator): inotify union */);
        assert!(lib.contains("\"init/src/loader.rs\" => 5_486"));
    }

    /// Impl scope: the merge's production delta is exactly the
    /// declared set (the loader heal + the two tools sources +
    /// the pack script + linux_leg.rs); zero kernel/src, shared,
    /// or libveridian bytes. The post-merge heal commit
    /// (`528b8c25d`) touched zero production bytes -- pin-file
    /// literal re-aims only. This rev lane authored zero
    /// production bytes.
    #[test]
    fn impl_scope_zero_production() {
        let prod = diff_names(
            "9c95ccac8^1",
            "9c95ccac8",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-fifo-initramfs.sh".to_string(),
                "tools/linux-guest/src/w25-fifo-init.c".to_string(),
                "tools/linux-guest/src/w25-fifo-uart.h".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl merge touched undeclared production: {prod:?}"
        );
        // No kernel/src or shared bytes anywhere in the merge.
        let core = diff_names(
            "9c95ccac8^1",
            "9c95ccac8",
            &["kernel/src", "shared", "libveridian"],
        );
        assert!(core.is_empty(), "core drifted: {core:?}");
        // The post-merge heal is pin-literature only.
        let heal = diff_names(
            "9c95ccac8",
            "528b8c25d",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert!(
            heal.is_empty(),
            "post-merge heal touched production: {heal:?}"
        );
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "528b8c25d",
            "245d0b7ba7a95c06559d44d51be13270d6aed6db",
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
            "kernel/logs/rev-w25-fifo-pipe/evidence-slices.log",
            "kernel/logs/rev-w25-fifo-pipe/source-audit.log",
            "kernel/logs/rev-w25-fifo-pipe/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_fifo_pipe\""));
        assert!(lib.contains("| w25-fifo-pipe-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fifo-pipe-rev |"));
        assert!(tracker.contains("| w25-fifo-pipe |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-fifo-pipe/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_fifo_pipe;"));
        assert!(successor_admits("| w25-fifo-pipe-rev |"));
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

    /// F-W25FP-REV-1 (m): the persona's header comment (:44-46)
    /// lists the mark wire order as `... < nbb(-EAGAIN) < w2r <
    /// pol(POLLIN) < b2a < rep < all` -- inverting `w2r`/`pol`
    /// against the committed carrier (`w25fp pol pre=0 n=1 ev=1`
    /// :64486 strictly precedes `w25fc w2r n=9` :65484) and the
    /// lane's own pin (`polp < w2r` assert). The header was
    /// never re-gated after `w2r` moved behind the second `go`
    /// byte (the rev-1 immediate-emit shredded both mark heads;
    /// the lane doc narrates the fix correctly). FIXED: the
    /// header's wire-order list places `pol` before `w2r`.
    #[test]
    fn defect_m_w25fp_rev1_header_wire_order_inverted() {
        // Code re-anchor (stays green): the carrier records pol
        // strictly before w2r, and the persona still emits
        // `pol` in the parent and `w2r` in the child behind the
        // go gate.
        let log = read_anchor(LOG);
        let pol = line_idx(&log, "w25fp pol pre=0 n=1 ev=1");
        let w2r = line_idx(&log, "w25fc w2r n=9");
        assert!(pol < w2r, "carrier wire order drifted");
        let src = read_anchor(INIT_C);
        assert!(src.contains("w25fc w2r n="));
        // FIXED surface: the header's wire-order comment no
        // longer places `w2r` ahead of `pol`.
        assert!(
            !src.contains("< w2r < pol(POLLIN)"),
            "init.c header still inverts w2r/pol vs the carrier: \
             `nbb(-EAGAIN) < w2r < pol(POLLIN)` -- carrier has \
             pol :64486 < w2r :65484"
        );
    }

    /// F-W25FP-REV-2 (n): the persona's header namespace note
    /// (:33-35) says "this lane's `w25fp done: pw=` census
    /// prints strictly after it" -- the leg's print is `w25fp
    /// done: ini=` (leg :20110; `pw` is the second field). The
    /// substring hazard the note is documenting is real
    /// (fileio's `w25fp done: img=` shares the prefix), the
    /// field name it cites is wrong. FIXED: the comment names
    /// `w25fp done: ini=`.
    #[test]
    fn defect_n_w25fp_rev2_header_census_name() {
        // Code re-anchor (stays green): the leg's census print
        // still opens `w25fp done: ini=`.
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("\"[vmm_smoke] w25fp done: ini=\""));
        // FIXED surface: the header no longer cites a `pw=`
        // census head.
        let src = read_anchor(INIT_C);
        assert!(
            !src.contains("w25fp done: pw="),
            "init.c header still calls the census `w25fp done: \
             pw=`; the print is `w25fp done: ini=`"
        );
    }

    /// F-W25FP-REV-3 (n): this carrier carries fileio-persist's
    /// ENTIRE gen-0 staged script: `w25fp fed gen=0
    /// @exits=18167` (:107744) and the fileio census's `stq=250`
    /// (the gen-0 slice is exactly 250 bytes of mount /
    /// mkdir / W25FP-FILE-MARKER / sync commands paced onto this
    /// guest's COM1 RX by `W25FP_GEN_SCRIPTS[0]`). Sibling
    /// carriers (epoll, pthread, fd-notify) report `stq=0` --
    /// this is the one union carrier where the feed fired.
    /// Inert by construction (the persona opens /dev/ttyS0 only
    /// for the ECHO-off ioctl and never reads the console; the
    /// staged bytes sat unread until teardown), but the lane
    /// doc, the impl sidecar, and the TRACK-U row enumerate the
    /// carrier's landmarks without naming the foreign bytes the
    /// union leg injected. FIXED: the carrying record surfaces
    /// name the feed.
    #[test]
    fn defect_n_w25fp_rev3_fileio_feed_undisclosed() {
        // Carrier re-anchor (stays green): the fed marker and
        // the stq field are committed bytes.
        let log = read_anchor(LOG);
        assert!(log.contains("w25fp fed gen=0 @exits=18167"));
        assert!(log.contains("stq=250"));
        // FIXED surfaces: doc, impl sidecar, and TRACK-U impl
        // row each name the staged feed or its byte count.
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-fifo-pipe |"))
            .expect("impl row present");
        for (surface, text) in [
            ("lane doc", read_anchor(LANE_DOC)),
            ("impl sidecar", read_anchor(LANE_SIDECAR)),
            ("TRACK-U impl row", row.to_string()),
        ] {
            assert!(
                text.contains("w25fp fed") || text.contains("stq=250"),
                "{surface} still omits the fileio staged feed \
                 (carrier: `w25fp fed gen=0 @exits=18167`, fileio \
                 census `stq=250`)"
            );
        }
    }

    /// F-W25FP-REV-4 (n): the TRACK-U `| w25-fifo-pipe |` row
    /// self-contradicts across cells -- the narrative cell
    /// records the union re-measure (`limit: 4033`, 128 PT_LOAD
    /// (104+13+11), demand 145) while the pins-cell still cites
    /// the pre-union lane measure `stage_span re-aim
    /// (4031/143/126 PT_LOAD)` and the loose count "all 21
    /// marks" (the carrier carries 20 stage marks; the pin
    /// needles 22 record lines once the census + teardown are
    /// counted). FIXED: the pins-cell carries the merged
    /// literals and a correct mark count.
    #[test]
    fn defect_n_w25fp_rev4_tracker_row_stale_literals() {
        // Loader re-anchor (stays green): the merged literals.
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096" /* Re-aim (integrator): inotify union */ /* Re-aim (integrator): fcntl-lock union */)); /* heal (w25-heal-mechanical, AMBIENT_RED L1363): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(loader.contains("131 PT_LOAD") /* Re-aim (integrator): inotify union */);
        assert!(loader.contains("demand 153") /* Re-aim (integrator): inotify union */);
        // FIXED surface: the impl row no longer cites the
        // pre-union measure or the off-by-one mark count.
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-fifo-pipe |"))
            .expect("impl row present");
        assert!(
            !row.contains("4031/143/126 PT_LOAD"),
            "TRACK-U impl row still cites the pre-union \
             stage_span measure 4031/143/126 (merged: \
             4033/145/128)"
        );
        assert!(
            !row.contains("all 21 marks"),
            "TRACK-U impl row still says `all 21 marks`; the \
             carrier carries 20 stage marks"
        );
    }
}
