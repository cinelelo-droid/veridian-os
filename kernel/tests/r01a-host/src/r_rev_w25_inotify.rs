//! Lane `rev-w25-inotify`: the hostile independent review of
//! `w25-inotify` (impl merged into `wave1/integration` at
//! `4c43367c9`, merge parents `5ec8ba0fb` main-side + `f9ae6c133`
//! lane-side over recorded base `436673d2b`; the integrator heals
//! folded INTO the merge commit itself -- stage_span
//! `limit: 4034 -> 4036` (FEATURED union re-measure 131 PT_LOAD,
//! demand 148), loader arm `5_260 held`, and the eleven pin-file
//! literal re-aims listed in the merge message). Review cut at
//! the merge tip itself: `4c43367c9` is also the live
//! `origin/wave1/integration` tip. Verdict: **REVISE** --
//! 0 critical / 0 major / 1 minor / 3 notes. Review doc
//! `docs/reviews/REVIEW-W25-INOTIFY.md`; evidence
//! `kernel/logs/rev-w25-inotify/`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! committed carrier verbatim: the canonical log's identity +
//! sha256 (via its committed `.cmd.txt` record) + the terminal
//! teardown; all fifteen persona marks printing exactly once, in
//! wire order, persona-emitted, with zero ` fail` marks; the
//! inotify door (`inotify_init1` nr 294, `inotify_add_watch` nr
//! 254, `inotify_rm_watch` nr 255 on x86_64 -- verified against
//! the system syscall table, unlike the epoll lane's nr-213
//! defect) plus the packed `{wd s32, mask u32, cookie u32, len
//! u32, name[len]}` record layout and the `off += 16 + ev->len`
//! stride; the event semantics themselves (IN_CREATE on O_CREAT,
//! IN_MODIFY on write, IN_ATTRIB on chmod, the rename's
//! MOVED_FROM->MOVED_TO pair under one nonzero cookie, IN_DELETE
//! on unlink, bare -EAGAIN on the drained NONBLOCK queue,
//! IN_IGNORED queued by rm_watch, and post-removal suppression);
//! the leg's 15 census counters + THR-arm scans + tail-flush
//! mirror recounting the raw marks exactly; impl scope (the
//! merge's first-parent production delta is exactly the declared
//! five files; this lane authored zero production bytes); and
//! the rev-lane bookkeeping surfaces.
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25in_rev1_diskimg_nondeterministic` -- the pack
//!   header comment, the lane doc, the impl sidecar, and the
//!   TRACK-U impl row all claim a "byte-deterministic disk.img"
//!   from `E2FSPROGS_FAKE_TIME=0` + fixed UUID. Re-derivation
//!   disproves it: `E2FSPROGS_FAKE_TIME=0` is the FALSY value
//!   (mke2fs treats 0 as unset -- inode timestamps land wall
//!   clock; `=1` would pin epoch 1, `=<epoch>` pins that epoch),
//!   and mke2fs always fills `s_hash_seed` (16 bytes at sb
//!   offset 0xEC) with fresh randomness. Two same-box repacks of
//!   the committed script differ in exactly 30 bytes (16 seed +
//!   ~14 timestamp bytes across the inode table). The recorded
//!   initramfs sha256 `302eeb37...` is a one-draw value; the
//!   init binary DID rebuild byte-identical
//!   (`cdd6642591...` matched). The same claim rides the sibling
//!   pack scripts (fifo/fileio/flock/fmmap) -- a shared class,
//!   flagged out of scope here. FIXED: either the pack produces
//!   byte-identical disk.img (a pinned faketime epoch AND a
//!   pinned/zeroized hash seed) or the surfaces stop claiming
//!   determinism and scope the recorded hash to this build.
//! - `defect_n_w25in_rev2_timeout_records_300` -- the impl
//!   sidecar's REVIEW-invocation block names `--timeout 3600`,
//!   but the carrier's own committed `.cmd.txt` records
//!   `timeout_s=300` (the runner's default; the sibling lanes'
//!   carriers record 3600 matching their sidecars). The recorded
//!   invocation is not the run that produced the committed log.
//!   FIXED: the invocation block names the recorded flag (300)
//!   or drops the literal.
//! - `defect_n_w25in_rev3_six_exclusions_five_marks` -- the lane
//!   doc says "the five abort-capable stages carry `<stage>
//!   fail` exclusions"; the impl sidecar + TRACK-U row name all
//!   six arms "abort-capable ... incl. init"; the code carries
//!   SIX `!contains("<stage> fail")` guards at both scan sites
//!   but the persona emits only FIVE fail marks -- there is no
//!   `w25in init fail` mark, so the init guard is dead. Three
//!   surfaces disagree with the code and with each other.
//!   FIXED: the records state the real set -- six exclusion
//!   sites guarding the five real fail marks.
//! - `defect_n_w25in_rev4_record_fields_ungated` -- the doc's
//!   "every event ... drained and verified" and its `{wd, mask,
//!   cookie, len, name}` enumeration overstate the drain:
//!   `in_drain` never reads `ev->wd` (no ok bit binds an event's
//!   wd to the add_watch wd=1) and never stores `ev->len`
//!   separately (it only bounds the name copy); `cookie` is
//!   captured for the first two records but printed/gated only
//!   on the `mov` pair; and `mod`/`att` print `nm=` verbatim but
//!   leave the name OUT of their ok bits (cre/mov/del gate
//!   `in_nm_eq`). FIXED: the persona binds `ev->wd` and bounds
//!   `cookie`/`len`/names uniformly, or the doc scopes
//!   "verified" to the gated fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_inotify.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-inotify-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-inotify-uart.h";
    const PACK: &str = "tools/linux-guest/pack-w25-inotify-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_INOTIFY.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-inotify.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_inotify.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-INOTIFY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-inotify.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-inotify/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-inotify/carrier-release.host-smp1-m768.cmd.txt";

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

    /// Extract the pack script's `mke2fs` invocation as one
    /// logical line (`\`-continuations joined), with the fs image
    /// path substituted for `img`. None if the pack no longer
    /// calls mke2fs outside a comment.
    fn mke2fs_line(pack: &str, img: &str) -> Option<String> {
        let lines: Vec<&str> = pack.lines().collect();
        let start = lines.iter().position(|l| {
            let t = l.trim_start();
            !t.starts_with('#') && t.contains("mke2fs")
        })?;
        let mut cmd = String::new();
        for raw in &lines[start..] {
            let line = raw.trim();
            let cont = line.ends_with('\\');
            if !cmd.is_empty() {
                cmd.push(' ');
            }
            cmd.push_str(line.trim_end_matches('\\').trim());
            if !cont {
                break;
            }
        }
        let cmd = cmd.replace("\"$fs_img\"", img).replace("$fs_img", img);
        let cmd = cmd.replace(">/dev/null 2>&1", "");
        Some(cmd)
    }

    /// Run the pack's own mke2fs invocation twice into two temp
    /// images; true iff the images are byte-identical (the
    /// "byte-deterministic" claim re-derived behaviorally).
    fn mke2fs_invocation_deterministic(pack: &str) -> bool {
        let tmp = std::env::temp_dir();
        let a = tmp.join("w25in_rev_fs_a.img");
        let b = tmp.join("w25in_rev_fs_b.img");
        let cmd_a = mke2fs_line(pack, a.to_str().unwrap());
        let cmd_b = mke2fs_line(pack, b.to_str().unwrap());
        let (Some(cmd_a), Some(cmd_b)) = (cmd_a, cmd_b) else {
            return false;
        };
        for (img, cmd) in [(&a, cmd_a), (&b, cmd_b)] {
            let _ = std::fs::remove_file(img);
            // The pack does `: > "$fs_img"` first -- mke2fs -F
            // needs the file to exist.
            if std::fs::write(img, b"").is_err() {
                return false;
            }
            let ok = Command::new("bash")
                .args(["-c", &cmd])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if !ok {
                return false;
            }
        }
        match (std::fs::read(&a), std::fs::read(&b)) {
            (Ok(x), Ok(y)) => x == y,
            _ => false,
        }
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: the canonical log's line count + sha256
    /// (via its committed `.cmd.txt` record) + the terminal
    /// census + teardown.
    #[test]
    fn carrier_identity_and_teardown() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 114_271, "carrier line count drifted");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=d2844843578377c5ebf07c50592c1920eb143430ab5aad6647b9c0dcac0e4325",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), ".cmd.txt missing {needle}");
        }
        // The leg-side closing census + the teardown line are the
        // last things the carrier carries.
        assert!(log.contains(
            "[vmm_smoke] w25in done: ini=1 pw=1 mnt=1 mkd=1 ino=1 \
             adw=1 cre=1 mod=1 att=1 mov=1 del=1 ega=1 rmw=1 sup=1 \
             all=1"
        ));
        assert!(
            log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "teardown marker missing"
        );
        // The census lands strictly after w25-fifo-pipe's own
        // `w25fp done: ini=` block -- the recorded source order.
        assert!(
            line_idx(&log, "w25fp done: ini=") < line_idx(&log, "w25in done:"),
            "census order drifted"
        );
    }

    /// The fifteen stage marks (init/pw/mnt/mkd/ino/adw/cre/mod/
    /// att/mov/del/ega/rmw/sup/all) print verbatim, exactly once
    /// each, in wire order; every line is persona-emitted and no
    /// stage ever prints its ` fail` mark.
    #[test]
    fn mark_chain_wire_order_verbatim() {
        let log = read_anchor(LOG);
        let marks: [(&str, &str); 15] = [
            ("init", "w25in init pid=1 ppid=0"),
            ("pw", "w25in pw tries=0"),
            ("mnt", "w25in mnt rc=0 dev=vda1 fstype=ext4"),
            ("mkd", "w25in mkd rc=0"),
            ("ino", "w25in ino fd=3"),
            ("adw", "w25in adw wd=1 mask=000083c6"),
            ("cre", "w25in cre n=1 ev=00000100 nm=w25ina ok=1"),
            ("mod", "w25in mod n=1 ev=00000002 nm=w25ina ok=1"),
            ("att", "w25in att n=1 ev=00000004 nm=w25ina ok=1"),
            (
                "mov",
                "w25in mov n=2 f=00000040 t=00000080 ck=00000001 eq=1 ok=1",
            ),
            ("del", "w25in del n=1 ev=00000200 nm=w25inb ok=1"),
            ("ega", "w25in ega rc=-11 ok=1"),
            ("rmw", "w25in rmw rc=0 n=1 ev=00008000 ok=1"),
            ("sup", "w25in sup rc=-11 ok=1"),
            (
                "all",
                "w25in all pw=1 mnt=1 mkd=1 ino=1 adw=1 cre=1 mod=1 \
                      att=1 mov=1 del=1 ega=1 rmw=1 sup=1 ok=1",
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
        // The census lands after `all`, before teardown.
        let done = line_idx(&log, "w25in done:");
        assert!(done > prev, "census precedes the `all` mark");
        // Zero fail marks across the persona's five abort-capable
        // stages (there is no `init fail` mark -- see
        // defect_n_w25in_rev3).
        for st in ["init", "pw", "mnt", "mkd", "ino", "adw"] {
            assert!(
                !log.contains(&format!("w25in {st} fail")),
                "{st} fail mark present"
            );
        }
        // The hush marks ride the uncounted `w25iz` prefix.
        assert!(log.contains("w25iz "), "hush marks missing");
        assert!(
            !log.contains("w25iz fail"),
            "hush prefix carries a fail mark"
        );
    }

    /// The fsnotify event semantics are real on the wire: the
    /// child O_CREAT open posts IN_CREATE named w25ina; write
    /// posts IN_MODIFY; chmod posts IN_ATTRIB; unlink posts
    /// IN_DELETE named w25inb; the drained NONBLOCK queue answers
    /// -EAGAIN bare. Each drain ok gates the op's own rc plus the
    /// event count and the first record's mask.
    #[test]
    fn inotify_event_semantics_real() {
        let src = read_anchor(INIT_C);
        // Each drain is one read loop bounded by record stride.
        assert_eq!(
            src.matches("in_drain((int)ifd, &a)").count(),
            6,
            "drain callsites drifted (cre/mod/att/mov/del/rmw)"
        );
        // cre/mov/del bind the drained NAME into ok; the op rc is
        // gated on mov/del (rrc/urc) -- cre derives failure from
        // an empty queue instead.
        assert!(src.contains(
            "cre_ok = a.n == 1 && a.ev1 == W25_IN_CREATE &&\n             in_nm_eq(a.nm1, \"w25ina\")"
        ));
        assert!(src.contains(
            "del_ok = urc == 0 && a.n == 1 && a.ev1 == W25_IN_DELETE &&\n             in_nm_eq(a.nm1, \"w25inb\")"
        ));
        // The bare -EAGAIN reads: NONBLOCK queue, empty.
        assert!(src.contains("ega_ok = suprc == -W25_EAGAIN"));
        assert!(src.contains("sup_ok = supfd >= 0 && suprc == -W25_EAGAIN"));
        // Carrier verbatim: mask/name/rc fields per stage.
        let log = read_anchor(LOG);
        for needle in [
            "w25in cre n=1 ev=00000100 nm=w25ina ok=1",
            "w25in mod n=1 ev=00000002 nm=w25ina ok=1",
            "w25in att n=1 ev=00000004 nm=w25ina ok=1",
            "w25in del n=1 ev=00000200 nm=w25inb ok=1",
            "w25in ega rc=-11 ok=1",
            "w25in sup rc=-11 ok=1",
        ] {
            assert!(log.contains(needle), "missing {needle}");
        }
    }

    /// The MOVED cookie pairing is genuinely proven: the rename
    /// posts IN_MOVED_FROM + IN_MOVED_TO under ONE nonzero cookie
    /// (`eq` demands n==2, ck1!=0, ck1==ck2) and both names are
    /// bound into `mov_ok`; the carrier prints `n=2 f=00000040
    /// t=00000080 ck=00000001 eq=1 ok=1` verbatim.
    #[test]
    fn moved_cookie_pairing_real() {
        let src = read_anchor(INIT_C);
        assert!(src.contains("eq = a.n == 2 && a.ck1 != 0 && a.ck1 == a.ck2"));
        assert!(src.contains(
            "mov_ok = rrc == 0 && eq &&\n             a.ev1 == W25_IN_MOVED_FROM &&\n             a.ev2 == W25_IN_MOVED_TO &&\n             in_nm_eq(a.nm1, \"w25ina\") && in_nm_eq(a.nm2, \"w25inb\")"
        ));
        // The drain captures the cookie per record.
        assert!(src.contains("a->ck1 = ev->cookie;"));
        assert!(src.contains("a->ck2 = ev->cookie;"));
        let log = read_anchor(LOG);
        assert!(log.contains("w25in mov n=2 f=00000040 t=00000080 ck=00000001 eq=1 ok=1"));
    }

    /// rm_watch suppression is genuinely proven: the removal
    /// returns 0 AND queues IN_IGNORED (0x8000) on the instance;
    /// a create inside the dir after the watch is gone queues
    /// NOTHING -- the next read still comes back -EAGAIN.
    #[test]
    fn rm_watch_suppression_real() {
        let src = read_anchor(INIT_C);
        assert!(src.contains("rmw_ok = rmc == 0 && a.n == 1 && a.ev1 == W25_IN_IGNORED"));
        assert!(src.contains("sup_ok = supfd >= 0 && suprc == -W25_EAGAIN"));
        let log = read_anchor(LOG);
        assert!(log.contains("w25in rmw rc=0 n=1 ev=00008000 ok=1"));
        assert!(log.contains("w25in sup rc=-11 ok=1"));
    }

    /// The inotify syscall door is verbatim: the correct nr
    /// defines for the instance ops (inotify_init1 294 /
    /// inotify_add_watch 254 / inotify_rm_watch 255 on x86_64 --
    /// verified against the system table; unlike the epoll lane's
    /// nr-213 defect, the named call is the call that ran) plus
    /// the file-op nrs (rename 82, mkdir 83, unlink 87, chmod
    /// 90), the IN_* mask constants, O_CREAT=0100 octal,
    /// NONBLOCK/CLOEXEC/EAGAIN, and the packed record layout
    /// matching the kernel's `struct inotify_event`.
    #[test]
    fn persona_door_verbatim() {
        let uart = read_anchor(UART_H);
        for needle in [
            "#define W25_SYS_inotify_init1     294",
            "#define W25_SYS_inotify_add_watch 254",
            "#define W25_SYS_inotify_rm_watch  255",
            "#define W25_SYS_rename            82",
            "#define W25_SYS_mkdir             83",
            "#define W25_SYS_unlink            87",
            "#define W25_SYS_chmod             90",
            "#define W25_IN_NONBLOCK  0x00000800",
            "#define W25_IN_CLOEXEC   0x00080000",
            "#define W25_IN_MODIFY     0x00000002",
            "#define W25_IN_ATTRIB     0x00000004",
            "#define W25_IN_MOVED_FROM 0x00000040",
            "#define W25_IN_MOVED_TO   0x00000080",
            "#define W25_IN_CREATE     0x00000100",
            "#define W25_IN_DELETE     0x00000200",
            "#define W25_IN_IGNORED    0x00008000",
            "#define W25_IN_WATCH_MASK 0x000083c6",
            "#define W25_EAGAIN 11",
            "#define W25_O_CREAT      00000100",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The packed record layout: {s32 wd, u32 mask, u32
        // cookie, u32 len, char name[]} -- the kernel's wire
        // shape; the drain strides `off += 16 + ev->len`.
        assert!(uart.contains("struct w25_inotify_event"));
        let src = read_anchor(INIT_C);
        assert!(src.contains("off += 16 + ev->len"));
        for needle in [
            "w25_inotify_init1(W25_IN_NONBLOCK | W25_IN_CLOEXEC)",
            "w25_inotify_add_watch((int)ifd, \"/tmp/w25in\"",
            "w25_inotify_rm_watch((int)ifd, (unsigned long)wd)",
            "w25_rename(\"/tmp/w25in/w25ina\", \"/tmp/w25in/w25inb\")",
            "w25_unlink(\"/tmp/w25in/w25inb\")",
            "w25_chmod(\"/tmp/w25in/w25ina\", 0600)",
            "w25_mkdir(\"/tmp/w25in\", 0755)",
            "w25_mount(\"/dev/vda1\", \"/tmp\", \"ext4\", 0)",
        ] {
            assert!(src.contains(needle), "persona missing {needle}");
        }
        // The -nostdlib static pack + the newc initramfs.
        let pack = read_anchor(PACK);
        assert!(pack.contains("-nostdlib"));
        assert!(pack.contains("newc"));
    }

    /// The leg's census machinery recounts the raw marks
    /// exactly: 15 counters declared, the THR-line arm scans each
    /// stage (six `<stage> fail` exclusions -- the `init` guard
    /// is dead, see defect_n_w25in_rev3), the tail-flush mirror
    /// scans the pending tail line, and the single `w25in done`
    /// print lands at teardown strictly after w25-fifo-pipe's
    /// `w25fp done: ini=` print.
    #[test]
    fn census_machinery_honest() {
        let leg = read_anchor(LEG_RS);
        for st in [
            "ini", "pw", "mnt", "mkd", "ino", "adw", "cre", "mod", "att", "mov", "del", "ega",
            "rmw", "sup", "all",
        ] {
            assert!(
                leg.contains(&format!("let mut w25in_{st} = 0u64")),
                "counter decl missing: w25in_{st}"
            );
        }
        // The THR arm + the mirror both scan every stage.
        let arm_hits = leg.matches("uart.line(n).contains(\"w25in ").count();
        assert!(arm_hits >= 15, "THR arm scans drifted: {arm_hits}");
        let mirror_hits = leg
            .matches("uart.line(uart.pending()).contains(\"w25in ")
            .count();
        assert!(
            mirror_hits >= 15,
            "tail-flush mirror drifted: {mirror_hits}"
        );
        // Six fail-mark exclusions at both sites (init/pw/mnt/
        // mkd/ino/adw -- only five marks exist; see defect_3).
        for st in ["init", "pw", "mnt", "mkd", "ino", "adw"] {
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
        // The one census print site, strictly after the fifo
        // census print.
        assert_eq!(leg.matches("w25in done:").count(), 1);
        assert!(
            line_idx(&leg, "w25fp done: ini=") < line_idx(&leg, "w25in done:"),
            "census print order drifted"
        );
        // Raw-mark recount == census: every stage exactly once.
        let log = read_anchor(LOG);
        for st in [
            "init", "pw", "mnt", "mkd", "ino", "adw", "cre", "mod", "att", "mov", "del", "ega",
            "rmw", "sup",
        ] {
            assert_eq!(
                log_lines(&log, &format!("w25in {st} ")).len(),
                1,
                "raw mark count drifted for {st}"
            );
        }
    }

    /// Impl bookkeeping surfaces exist and the loader arm/stage
    /// span sit at the merged (healed) literals: the merge's own
    /// heal chain in loader.rs names `limit: 4036` + `131
    /// PT_LOAD` + `demand 148`; the arm reads `5_260`.
    #[test]
    fn impl_record_surfaces() {
        for path in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, LOG, LOG_CMD, PACK] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-inotify |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_inotify\""));
        assert!(lib.contains("\"| w25-inotify |\""));
        assert!(successor_admits("pub mod r_w25_inotify;"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-inotify/"));
        // The merged loader state: heal literals verbatim.
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096")); /* heal (w25-heal-mechanical, AMBIENT_RED L1377): limit: 4036->limit: 4096,  => 5_260-> => 5_486 -- loader census arm superseded by the live recount 5486 */
        assert!(loader.contains("131 PT_LOAD"));
        assert!(loader.contains("demand 148"));
        assert!(lib.contains("\"init/src/loader.rs\" => 5_486"));
        // The recorded initramfs/init hashes are carried.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("cdd66425915ad37d5b63d4e30faebb75f1316e7b1305e409c9eb356440357b4e")
        );
        assert!(
            sidecar.contains("302eeb378a38291248c2efcde57a7aee4928b993ce0e569c609c87153176715f")
        );
    }

    /// Impl scope: the merge's production delta is exactly the
    /// declared set (the loader heal + the two tools sources +
    /// the pack script + linux_leg.rs); zero kernel/src, shared,
    /// or libveridian bytes. This rev lane authored zero
    /// production bytes.
    #[test]
    fn impl_scope_zero_production() {
        let prod = diff_names(
            "4c43367c9^1",
            "4c43367c9",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-inotify-initramfs.sh".to_string(),
                "tools/linux-guest/src/w25-inotify-init.c".to_string(),
                "tools/linux-guest/src/w25-inotify-uart.h".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl merge touched undeclared production: {prod:?}"
        );
        // No kernel/src or shared bytes anywhere in the merge.
        let core = diff_names(
            "4c43367c9^1",
            "4c43367c9",
            &["kernel/src", "shared", "libveridian"],
        );
        assert!(core.is_empty(), "core drifted: {core:?}");
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "4c43367c9",
            "51be454b169f519276f4e04ec8da69057c6a9d34",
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
            "kernel/logs/rev-w25-inotify/evidence-slices.log",
            "kernel/logs/rev-w25-inotify/source-audit.log",
            "kernel/logs/rev-w25-inotify/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_inotify\""));
        assert!(lib.contains("| w25-inotify-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-inotify-rev |"));
        assert!(tracker.contains("| w25-inotify |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-inotify/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_inotify;"));
        assert!(successor_admits("| w25-inotify-rev |"));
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

    /// F-W25IN-REV-1 (m): the pack header comment, lane doc :31,
    /// impl sidecar :122, and the TRACK-U impl row all claim a
    /// "byte-deterministic disk.img" from `E2FSPROGS_FAKE_TIME=0`
    /// + fixed UUID. Re-derivation disproves it: the env var's
    /// `0` is the falsy value (mke2fs lands wall-clock inode
    /// timestamps) and mke2fs always randomizes the 16-byte
    /// `s_hash_seed` (sb offset 0xEC) -- two same-box repacks of
    /// the committed script differ in exactly 30 bytes. The
    /// recorded initramfs sha is a one-draw value. FIXED: either
    /// the pack's own mke2fs invocation produces byte-identical
    /// images twice in a row (a pinned faketime AND a pinned
    /// seed), or no surface claims determinism.
    #[test]
    fn defect_m_w25in_rev1_diskimg_nondeterministic() {
        // Code re-anchor (stays green): the pack still builds the
        // image with mke2fs and the sidecar still records the
        // initramfs hash.
        let pack = read_anchor(PACK);
        assert!(pack.contains("mke2fs"), "pack no longer runs mke2fs");
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("initramfs sha256"));
        // The buggy state today: falsy faketime, no seed pin.
        assert!(pack.contains("E2FSPROGS_FAKE_TIME=0"));
        assert!(!pack.contains("hash_seed"));
        // FIXED surface: either every carrying surface drops the
        // determinism claim, or the pack's OWN mke2fs invocation
        // (verbatim, continuations joined) produces byte-
        // identical images on two runs.
        let doc = read_anchor(LANE_DOC);
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-inotify |"))
            .expect("impl row present");
        let claims = doc.contains("byte-deterministic")
            || sidecar.contains("byte-deterministic")
            || row.contains("byte-deterministic")
            || pack.contains("byte-deterministic");
        let proven = mke2fs_invocation_deterministic(&pack);
        assert!(
            !claims || proven,
            "disk.img still claimed byte-deterministic while the \
             pack's own mke2fs invocation is nondeterministic \
             (E2FSPROGS_FAKE_TIME=0 is falsy -> wall-clock inode \
             timestamps; s_hash_seed randomized)"
        );
    }

    /// F-W25IN-REV-2 (n): the impl sidecar's invocation block
    /// names `--timeout 3600` (:141); the carrier's committed
    /// `.cmd.txt` records `timeout_s=300` -- the runner's default
    /// (sibling carriers record 3600). The recorded invocation is
    /// not the run that produced the committed log. FIXED: the
    /// invocation names the recorded flag or drops the literal.
    #[test]
    fn defect_n_w25in_rev2_timeout_records_300() {
        // Code re-anchor (stays green): the run record is
        // immutable -- the committed carrier .cmd.txt still
        // carries timeout_s=300.
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains("timeout_s=300"));
        // FIXED surface: the sidecar's invocation block no longer
        // claims a flag the run record contradicts.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("--timeout 3600"),
            "sidecar invocation still names --timeout 3600 while \
             the carrier .cmd.txt records timeout_s=300"
        );
    }

    /// F-W25IN-REV-3 (n): the exclusion record disagrees with the
    /// code on three surfaces -- the doc counts "the five
    /// abort-capable stages" carrying exclusions (six guards
    /// exist at both scan sites), while the sidecar and TRACK-U
    /// row name all six arms "abort-capable ... incl. init" (the
    /// persona emits five fail marks; there is no `w25in init
    /// fail`). FIXED: the records state the real set -- six
    /// exclusion sites on the five real fail marks.
    #[test]
    fn defect_n_w25in_rev3_six_exclusions_five_marks() {
        // Code re-anchor (stays green): six guards at BOTH scan
        // sites (the `<st> fail` needles are shared across
        // personas, so count them only inside each `w25in` arm
        // block), five real fail marks in the persona.
        let leg = read_anchor(LEG_RS);
        let lines: Vec<&str> = leg.lines().collect();
        let inits: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains("\"w25in init \""))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(inits.len(), 2, "w25in arm sites drifted");
        for start in inits {
            let end = lines[start..]
                .iter()
                .position(|l| l.contains("\"w25in all \""))
                .map(|p| start + p)
                .expect("w25in all arm follows init arm");
            let block = &lines[start..=end];
            let guards = block
                .iter()
                .filter(|l| {
                    [
                        "init fail",
                        "pw fail",
                        "mnt fail",
                        "mkd fail",
                        "ino fail",
                        "adw fail",
                    ]
                    .iter()
                    .any(|n| l.contains(n))
                })
                .count();
            assert_eq!(guards, 6, "w25in arm exclusion count drifted");
        }
        let src = read_anchor(INIT_C);
        assert_eq!(
            src.matches("w25_mark(\"veridian-ldd guest: w25in ").count(),
            5,
            "persona fail-mark count drifted"
        );
        assert!(!src.contains("w25in init fail"));
        // FIXED surfaces: the doc states six exclusion sites (or
        // stops claiming five carry them); the sidecar + TRACK-U
        // row stop listing `init` among the abort-capable stages.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("six")
                || (!doc.contains("five abort-capable") && !doc.contains("five\nabort-capable")),
            "lane doc still under-counts the exclusion sites"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("abort-capable stages (init/pw/mnt/mkd/ino/adw)"),
            "sidecar still names init abort-capable"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-inotify |"))
            .expect("impl row present");
        assert!(
            !row.contains("abort-capable stages incl. init"),
            "TRACK-U impl row still names init abort-capable"
        );
    }

    /// F-W25IN-REV-4 (n): the doc's "every event the fs layer
    /// posts is drained and verified" + `{wd, mask, cookie, len,
    /// name}` enumeration overstate the drain: `in_drain` never
    /// reads `ev->wd` (no ok bit binds an event's wd to the
    /// add_watch wd=1), `ev->len` only bounds the name copy,
    /// `cookie` is captured for the first two records but
    /// printed/gated only on the mov pair, and `mod`/`att` print
    /// `nm=` verbatim while leaving the name out of their ok
    /// bits. FIXED: the persona gates the full record (wd bound,
    /// cookie bounded off the pair, names gated on mod/att), or
    /// the doc scopes the claim to the gated fields.
    #[test]
    fn defect_n_w25in_rev4_record_fields_ungated() {
        // Code re-anchor (stays green under either fix path):
        // the drain still walks packed records at the 16-byte
        // stride. (Observed at the merge tip: `ev->wd` is never
        // read anywhere, and `mod`/`att` leave the name out of
        // their ok bits.)
        let src = read_anchor(INIT_C);
        assert!(src.contains("off += 16 + ev->len"));
        // FIXED surface: either the persona binds the full
        // record (wd read + bound into ok) or the doc scopes the
        // "drained and verified" claim to the gated fields.
        let doc = read_anchor(LANE_DOC);
        let code_gates = src.contains("ev->wd");
        assert!(
            code_gates || !doc.contains("drained and verified"),
            "doc still claims every posted event is drained and \
             verified while in_drain never reads ev->wd and \
             mod/att leave the name ungated"
        );
    }
}
