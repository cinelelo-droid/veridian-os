//! Lane `rev-w24-boot-gen3`: the hostile independent review of
//! `w24-boot-gen3` (impl merged into `wave1/integration` at
//! `f5f18b371`; impl merge-base `b297aeee9`). Verdict: **REVISE**
//! -- 0 critical / 0 major / 1 minor / 2 notes. Review doc
//! `docs/reviews/REVIEW-W24-BOOT-GEN3.md`; evidence
//! `kernel/logs/rev-w24-boot-gen3/`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! committed carriers verbatim: gen-3 genuinely reaches userspace
//! end-to-end (4x kernel banner, 4x per-generation
//! `w15 userspace:` ring-3 latch prints -- the last inside gen-3's
//! own window at `@exit=160011` after commit 3's `@154846` -- 4x
//! `conprobe done`, 4x per-generation `w24 m fed gen=` marks, the
//! staged stream fully queued, and the second
//! `reboot: Restarting system` printk), all three resets composed
//! real door requests with real commits (cf9 `rd`/`wr 0x2`/`wr
//! 0xe`; kbd `rd`/`wr 0xfe`; `w19 dlvry v=0xd -> triple` -- each
//! followed by `SYS_VM_RESET gen=N` + `w17r reset commit n=N`),
//! gen-3's own reboot request composed a real FOURTH door request
//! that the three-cap bound refused (`w19 dlvry v=0xd -> triple`
//! :1126097 -> `w19 bound: triple past reset door` :1126098), the
//! boot counter increments once per commit (single
//! `w17r_commit += 1` site; `reqs=3 commit=3 gen=3`), no gen-3
//! marker can be stale gen-2 state (every feed latch re-arms in
//! the commit block; `w15_first_user_rip = u64::MAX` per commit;
//! every `gen=` print reads the live counter), the per-generation
//! census is distinct (gen-2's devmem marker `nz=4` at `rampre
//! g3 0x50000` wiped to `rampost nz=0`; `disksec s=8 nz=0` at all
//! three commits; `vstate` `st=0xf` at commits 1-2 vs `st=0x0`
//! at commit 3 -- orderly kernel shutdown vs raw door writes),
//! and all three bound logs re-derive verbatim (write-bound
//! `reqs=2/commit=2` + `wsec=0`; read-bound `reqs=3/commit=3` +
//! `w24 park: ... s17=90`; rx-bound `w15 park bound ... if=1`).
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w24bg3_rev1_conprobe_bound_underpins` -- the
//!   impl pin's `carrier_gen3_completes_init` asserts
//!   `conprobe done` count `>= 3` while the lane doc and the
//!   pin's own docstring claim the init probe pass on EVERY
//!   generation (the carrier carries exactly 4). A carrier
//!   missing gen-3's own `conprobe done` still passes the pin:
//!   the bound under-pins the claim it names. FIXED: the pin
//!   asserts `>= 4` (or per-generation positional windows).
//! - `defect_n_w24bg3_rev2_write_bound_cmdtxt_missing` --
//!   `carrier-release.gen2-write-bound.log` is the only one of
//!   four carriers with no committed `.cmd.txt` run header, so
//!   its sha256 `681c18be...` cannot be cross-verified the way
//!   the other three are. FIXED: commit
//!   `carrier-release.gen2-write-bound.cmd.txt`.
//! - `defect_n_w24bg3_rev3_exec_sh_evidence_unscoped` -- the
//!   lane doc and TRACK-U row enumerate `exec /bin/sh` among
//!   gen-3's observed userspace evidence, but no contiguous
//!   `exec`/`/bin/sh` line exists for gen-3 (or for any
//!   generation -- the only literal `/bin/sh` line in the
//!   carrier is gen-0's `can't access` error). The shell's
//!   presence is transitively proven (the staged stream was
//!   consumed and `reboot -f` executed) -- the enumeration reads
//!   as if directly observed. FIXED: doc + row name the
//!   evidence class.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_boot_gen3.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_BOOT_GEN3.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-boot-gen3.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_boot_gen3.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-BOOT-GEN3.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-boot-gen3.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w24-boot-gen3/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w24-boot-gen3/carrier-release.host-smp1-m768.cmd.txt";
    const WB_LOG: &str = "kernel/logs/w24-boot-gen3/carrier-release.gen2-write-bound.log";
    const WB_CMD: &str = "kernel/logs/w24-boot-gen3/carrier-release.gen2-write-bound.cmd.txt";
    const BR_LOG: &str = "kernel/logs/w24-boot-gen3/carrier-release.gen3-blk-read-bound.log";
    const BR_CMD: &str = "kernel/logs/w24-boot-gen3/carrier-release.gen3-blk-read-bound.cmd.txt";
    const RX_LOG: &str = "kernel/logs/w24-boot-gen3/carrier-release.gen3-rx-bound.log";
    const RX_CMD: &str = "kernel/logs/w24-boot-gen3/carrier-release.gen3-rx-bound.cmd.txt";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// Line-numbered (0-based) matches of `needle` in `src`.
    fn line_hits(src: &str, needle: &str) -> Vec<usize> {
        src.lines()
            .enumerate()
            .filter(|(_, l)| l.contains(needle))
            .map(|(i, _)| i)
            .collect()
    }

    /// `@exit=`/`@exits=` field of a census line as u64.
    fn exit_field(line: &str) -> Option<u64> {
        for tok in line.split_whitespace() {
            if let Some(v) = tok
                .strip_prefix("@exits=")
                .or_else(|| tok.strip_prefix("@exit="))
            {
                return v.parse::<u64>().ok();
            }
        }
        None
    }

    /// Pull `key=value` field out of one census line.
    fn census_field_u64(line: &str, want: &str) -> Option<u64> {
        for tok in line.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                if k == want {
                    return v.split(',').next()?.parse::<u64>().ok();
                }
            }
        }
        None
    }

    /// COM1 byte stream: every `[guest]` payload concatenated.
    fn com1_stream(log: &str) -> String {
        let mut s = String::new();
        for l in log.lines() {
            if let Some(i) = l.find("[guest] ") {
                s.push_str(&l[i + 8..]);
                s.push('\n');
            }
        }
        s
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

    /// The TRACK-U row text for `label` (single-line rows).
    fn tracku_row<'a>(tracker: &'a str, label: &str) -> &'a str {
        tracker.lines().find(|l| l.starts_with(label)).unwrap_or("")
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: the canonical log's line count + sha256
    /// (via the committed `.cmd.txt` record) + exit census + the
    /// four boot-generation banners.
    #[test]
    fn carrier_identity_and_censuses() {
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().count(),
            1_126_144,
            "canonical carrier line count drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(
            cmd.contains("52935f8dfff0fe95a3fa98218cf1186236bea1d22126c1d7fba636d4a720dff6"),
            "canonical cmd.txt missing its log sha256"
        );
        assert_eq!(
            log_lines(&log, "Linux version 7.1.13").len(),
            4,
            "banner census drifted -- four boot generations claimed"
        );
        assert!(
            log.contains("w4 run done: exits=204639"),
            "canonical exit census drifted"
        );
        assert!(
            log.contains(
                "w17r done: reqs=3 kbd=1 cf9=1 triple=1 commit=3 defer=2 refused=0 gen=3 pending=0 script=90/90"
            ),
            "final w17r census drifted"
        );
    }

    /// The central claim: gen-3 reaches userspace end-to-end on
    /// the SAME evidence class gen-2 earned (per-generation
    /// ring-3 latch, init probe pass, staged stream consumed,
    /// reboot driver executed) -- plus a stronger class gen-2
    /// never got: `w15 userspace: rip=0x40216f @exit=160011`
    /// inside gen-3's own window (the latch re-arms to u64::MAX
    /// at every commit, so the fourth print is gen-3's own).
    #[test]
    fn gen3_userspace_same_evidence_class() {
        let log = read_anchor(LOG);
        let userspace = log_lines(&log, "w15 userspace:");
        assert_eq!(userspace.len(), 4, "per-generation ring-3 latch census");
        // Each print carries the generation's own exit ordinal;
        // gen-3's sits after commit 3's @154846.
        let last = userspace[3];
        assert!(
            last.contains("rip=0x40216f"),
            "gen-3 first user rip drifted"
        );
        assert_eq!(exit_field(last), Some(160_011), "gen-3 ring-3 exit ordinal");
        let com1 = com1_stream(&log);
        assert_eq!(
            com1.matches("conprobe done").count(),
            4,
            "per-generation init probe pass census"
        );
        assert_eq!(
            com1.matches("reboot: Restarting system").count(),
            2,
            "reboot driver census -- gen-2 AND gen-3 each executed reboot -f"
        );
        // Positional: gen-3's own evidence sits after commit 3.
        let commit3 = *line_hits(&log, "w17r reset commit n=3")
            .last()
            .expect("commit 3 print missing");
        for needle in [
            "w24 m fed gen=3",
            "w24 s17 fed gen=3",
            "w15 userspace: rip=0x40216f @exit=160011",
        ] {
            let pos = line_hits(&log, needle)
                .into_iter()
                .find(|&i| i > commit3)
                .unwrap_or_else(|| panic!("{needle} not inside gen-3's window"));
            assert!(pos > commit3);
        }
    }

    /// Both in-flight resets -- and gen-2's -- composed real
    /// door requests with real commits, verbatim on the wire:
    /// commit 1 cf9 `rd @55615` -> `wr v=0x2 @55622` -> `wr
    /// v=0xe @55624` -> `w17r reset req cf9 v=14` -> `SYS_VM_RESET
    /// gen=1` + `commit n=1`; commit 2 kbd `rd @105678` -> `wr
    /// v=0xfe @105680` -> `req kbd v=254` -> `SYS_VM_RESET gen=2`
    /// + `commit n=2`; commit 3 `w19 dlvry v=0xd -> triple` ->
    /// `req triple @154846` -> `SYS_VM_RESET gen=3` + `commit
    /// n=3`.
    #[test]
    fn resets_composed_real_door_requests() {
        let log = read_anchor(LOG);
        for needle in [
            "w21rst door p=0xcf9 rd @exit=55615",
            "w21rst door p=0xcf9 wr v=0x2 @exit=55622",
            "w21rst door p=0xcf9 wr v=0xe @exit=55624",
            "w17r reset req cf9 v=14 @exits=55624",
            "w17r reset commit n=1 @exits=55625 gen=1",
            "w21rst door p=0x64 rd @exit=105678",
            "w21rst door p=0x64 wr v=0xfe @exit=105680",
            "w17r reset req kbd v=254 @exits=105680",
            "w17r reset commit n=2 @exits=105681 gen=2",
            "w17r reset req triple @exits=154846",
            "w17r reset commit n=3 @exits=154846 gen=3",
        ] {
            assert!(log.contains(needle), "door chain needle missing: {needle}");
        }
        // Every commit is adjacent to its SYS_VM_RESET and the
        // door-request line precedes both.
        for (req, sys) in [
            ("w17r reset req cf9", "SYS_VM_RESET gen=1"),
            ("w17r reset req kbd", "SYS_VM_RESET gen=2"),
            ("w17r reset req triple", "SYS_VM_RESET gen=3"),
        ] {
            let r = *line_hits(&log, req).last().expect("request line");
            let s = *line_hits(&log, sys).last().expect("SYS_VM_RESET line");
            assert!(r < s, "{req} must precede {sys}");
        }
        // gen-2's request came from the guest's own reboot path:
        // the first `reboot: Restarting system` printk precedes
        // the triple delivery.
        let rb = line_hits(&log, "reboot: Restarting system");
        let dlv = line_hits(&log, "w19 dlvry v=0xd -> triple");
        assert_eq!(rb.len(), 2);
        assert_eq!(dlv.len(), 2);
        assert!(rb[0] < dlv[0] && dlv[0] < rb[1] && rb[1] < dlv[1]);
    }

    /// The FOURTH request is real: gen-3's own `reboot -f`
    /// composed `w19 dlvry v=0xd -> triple` :1126097 -- the same
    /// request shape as the three committed ones -- and the
    /// three-cap bound answered `w19 bound: triple past reset
    /// door` :1126098. Teardown followed (`w4 run done`
    /// exits=204639, `w17r done: reqs=3 commit=3 gen=3`,
    /// `exiting; teardown via SYS_PROCESS_EXIT`).
    #[test]
    fn fourth_request_composed_and_refused() {
        let log = read_anchor(LOG);
        let dlv = line_hits(&log, "w19 dlvry v=0xd -> triple");
        let bound = line_hits(&log, "w19 bound: triple past reset door");
        assert_eq!(bound.len(), 1, "the bound fired exactly once");
        // The refused delivery is gen-3's own -- after commit 3.
        let commit3 = *line_hits(&log, "w17r reset commit n=3")
            .last()
            .expect("commit 3");
        assert!(dlv[0] < commit3 && commit3 < dlv[1]);
        assert!(dlv[1] + 1 == bound[0], "bound answers the 4th request");
        let done = *line_hits(&log, "w4 run done:").last().expect("run done");
        assert!(bound[0] < done);
    }

    /// The boot counter honestly increments: `w17r_commit` has
    /// exactly one `+= 1` site inside the commit branch, the
    /// commit prints n=1/2/3 in ascending order each adjacent to
    /// its `SYS_VM_RESET gen=N`, and the final census reads
    /// `commit=3 gen=3`. `w17r_commit` is incremented BEFORE the
    /// generation's census prints, so every `gen=N` marker is the
    /// live counter, not a cached copy.
    #[test]
    fn boot_counter_honest_increment() {
        let src = read_anchor(LEG_RS);
        assert_eq!(
            src.matches("w17r_commit += 1").count(),
            1,
            "the commit counter must have exactly one increment site"
        );
        let log = read_anchor(LOG);
        let commits = log_lines(&log, "w17r reset commit n=");
        assert_eq!(commits.len(), 3);
        for (i, l) in commits.iter().enumerate() {
            assert!(
                l.contains(&format!("n={} ", i + 1)),
                "commit {i} ordinal drifted"
            );
            assert!(
                l.contains(&format!("gen={}", i + 1)),
                "commit {i} gen drifted"
            );
        }
        let exits: Vec<u64> = commits.iter().filter_map(|l| exit_field(l)).collect();
        assert_eq!(exits, vec![55_625, 105_681, 154_846]);
    }

    /// Gen-3 markers cannot be stale gen-2 state: the commit
    /// block re-arms `w15_first_user_rip = u64::MAX` and clears
    /// the feed latches (`w24_m_fed`, `w24_door_fed`,
    /// `w24_s17_fed`), and every `gen=` print reads the live
    /// `w17r_commit` -- so a marker inside gen-3's window is
    /// gen-3's own. The log agrees: `w24 m fed gen=N` prints sit
    /// after commit N's line with monotone exit ordinals.
    #[test]
    fn markers_cannot_be_stale() {
        let src = read_anchor(LEG_RS);
        assert!(
            src.contains("w15_first_user_rip = u64::MAX"),
            "the ring-3 latch must re-arm at commit"
        );
        for latch in [
            "w24_m_fed = false",
            "w24_door_fed = false",
            "w24_s17_fed = false",
        ] {
            assert!(src.contains(latch), "feed latch re-arm missing: {latch}");
        }
        // `w24 m fed gen=` prints the live counter.
        assert!(src.contains("w24 m fed gen="));
        let fed_idx = src.find("w24 m fed gen=").unwrap();
        let window = &src[fed_idx..fed_idx + 400];
        assert!(
            window.contains("w17r_commit"),
            "the m-fed latch must print the live commit counter"
        );
        let log = read_anchor(LOG);
        let commits = line_hits(&log, "w17r reset commit n=");
        let mfed = line_hits(&log, "w24 m fed gen=");
        assert_eq!(mfed.len(), 4);
        for (g, &pos) in mfed.iter().enumerate() {
            let line = log.lines().nth(pos).unwrap_or("");
            assert!(
                line.contains(&format!("gen={g}")),
                "m fed gen ordinal drifted"
            );
            if g > 0 {
                assert!(pos > commits[g - 1], "m fed gen={g} must follow commit {g}");
            }
        }
    }

    /// Per-generation census is distinct -- the state-survival
    /// ledger re-derives verbatim: gen-2's devmem marker
    /// `0x5747324d` (head `0x4d:0x32:0x47:0x57`) present at
    /// `rampre g3 0x50000 nz=4`, wiped `rampost nz=0`; the
    /// authored spans keep parity (`0x100000 nz=1718`,
    /// `0x400000 nz=4084`, initrd `nz=997` both sides); the disk
    /// marker sector stays `nz=0` at all three commits; and
    /// `vstate` reads `st=0xf` at commits 1-2 vs `st=0x0` at
    /// commit 3 -- gen-2's orderly `reboot -f` kernel shutdown
    /// cleared the virtio transports, which the raw door writes
    /// of gens 0/1 never did.
    #[test]
    fn per_generation_state_census() {
        let log = read_anchor(LOG);
        for needle in [
            "w24g3 rampre g3 gpa=0x0x50000 nz=4 head=0x4d:0x32:0x47:0x57",
            "w24g3 rampost g3 gpa=0x0x50000 nz=0",
            "w24g3 rampre g3 gpa=0x0x100000 nz=1718",
            "w24g3 rampost g3 gpa=0x0x100000 nz=1718",
            "w24g3 rampre g3 gpa=0x0x400000 nz=4084",
            "w24g3 rampost g3 gpa=0x0x400000 nz=4084",
            "w24g3 rampre g3 gpa=0x0xfc00000(initrd) nz=997",
            "w24g3 rampost g3 gpa=0x0xfc00000(initrd) nz=997",
            "w24g3 vstate g1 blk st=0x0xf",
            "w24g3 vstate g2 blk st=0x0xf",
            "w24g3 vstate g3 blk st=0x0x0 feat=0x0x0 net st=0x0x0 feat=0x0x0 rng st=0x0x0",
        ] {
            assert!(
                log.contains(needle),
                "state-ledger needle missing: {needle}"
            );
        }
        // disksec s=8 nz=0 at every commit.
        let disksec = log_lines(&log, "w24g3 disksec");
        assert_eq!(disksec.len(), 3);
        for l in disksec {
            assert!(l.contains("s=8 nz=0"), "disksec census drifted");
        }
    }

    /// The three honest PARTIAL bounds re-derive verbatim off
    /// their own committed carriers:
    /// - write-bound (855,726 lines): `reqs=2 commit=2 gen=2`,
    ///   `w15 park bound`, w14 census `rsec=32 wsec=0`, and
    ///   `disksec g2 s=8 nz=0` AFTER the gen-2 dd attempt fed --
    ///   the write never reached the VMM-private backing.
    /// - blk-read-bound (1,126,788 lines): `reqs=3 commit=3
    ///   gen=3`, gen-3 ring-3 latch `@exit=160087`, `w24 park:
    ///   ... s17=90` (reboot -f fully fed, never executed).
    /// - rx-bound (1,128,442 lines): `reqs=3 commit=3 gen=3`,
    ///   `w15 park bound: 2048 polls without a deliverable
    ///   vector if=1`.
    /// Two carry committed `.cmd.txt` headers whose sha256
    /// matches their log (write-bound's is missing -- F-2).
    #[test]
    fn bound_logs_verbatim() {
        let wb = read_anchor(WB_LOG);
        assert_eq!(wb.lines().count(), 855_726, "write-bound line count");
        assert!(
            wb.contains("w17r done: reqs=2 kbd=1 cf9=1 triple=0 commit=2 defer=2 refused=0 gen=2"),
            "write-bound census drifted -- gen-3 never committed"
        );
        assert!(wb.contains("w15 park bound:"), "write-bound bound line");
        let wdone = log_lines(&wb, "w14 done:");
        assert!(
            wdone
                .iter()
                .any(|l| l.contains("wsec=0") && l.contains("rsec=32")),
            "write-bound w14 census -- writes attempted, none landed"
        );
        // The dd's sector-8 marker never reached VMM backing.
        let d = log_lines(&wb, "w24g3 disksec g2");
        assert_eq!(d.len(), 1);
        assert!(d[0].contains("nz=0"));

        let br = read_anchor(BR_LOG);
        assert_eq!(br.lines().count(), 1_126_788, "blk-read-bound line count");
        assert!(
            br.contains("w17r done: reqs=3 kbd=1 cf9=1 triple=1 commit=3 defer=2 refused=0 gen=3"),
            "read-bound census drifted"
        );
        assert!(
            br.contains("w15 userspace: rip=0x40216f @exit=160087"),
            "gen-3 ring-3 in the read-bound run"
        );
        let park = log_lines(&br, "w24 park:");
        assert!(
            park.iter().any(|l| l.contains("s17=90")),
            "s17 fully fed, never executed"
        );
        assert!(br.contains("w15 park bound:"), "read-bound terminal bound");

        let rx = read_anchor(RX_LOG);
        assert_eq!(rx.lines().count(), 1_128_442, "rx-bound line count");
        assert!(
            rx.contains("w17r done: reqs=3 kbd=1 cf9=1 triple=1 commit=3 defer=2 refused=0 gen=3"),
            "rx-bound census drifted"
        );
        assert!(
            rx.contains("w15 park bound: 2048 polls without a deliverable vector if=1"),
            "rx-bound bound line"
        );

        // The two committed run headers cross-verify their logs.
        for (cmd, sha) in [
            (
                BR_CMD,
                "e73b40626256fe17be6ceb43913d20ace943e06de02dbe5674284de5abd22326",
            ),
            (
                RX_CMD,
                "3e89e2fb8a60f77b11821857f92965a0c9337a25e41415a9d33fc5496d23b580",
            ),
        ] {
            let c = read_anchor(cmd);
            assert!(c.contains(sha), "{cmd} missing its log sha256");
        }
    }

    /// Source audit -- no fabrication vector: `W24_GEN_SCRIPTS`
    /// is a real 4-element byte table; the feed arms sit in fixed
    /// positional order (w24 ahead of the door arm ahead of
    /// w17r) and every arm gates `wire_pending() == 0` (one
    /// staged byte per service pass, so the printed FIFO order
    /// w13 -> w15 -> w20 -> w24 -> door -> w17 -> w14 is real);
    /// the `w24g3` helpers read guest RAM via `W11_GVA_BASE +
    /// gpa`, the disk backing via `W11_DISK_VA`, and the virtio
    /// transports via `device_status()`/`features_accepted()` --
    /// no canned strings.
    #[test]
    fn source_audit_no_fabrication() {
        let src = read_anchor(LEG_RS);
        assert!(src.contains("W24_GEN_SCRIPTS"));
        let w24_arm = src.find("w24_script_off < w24_script.len()").unwrap();
        let door_arm = src.find("w21_script_off < w21_script.len()").unwrap();
        let w17r_arm = src.find("w17r_script_off < W17_SCRIPT.len()").unwrap();
        assert!(
            w24_arm < door_arm && door_arm < w17r_arm,
            "feed-arm positional order drifted"
        );
        // The door gate carries the w24-done clause the doc names.
        let door_window = &src[door_arm..door_arm + 500];
        assert!(door_window.contains("w24_script_off == w24_script.len()"));
        // w24g3 census helpers read real state, not constants.
        assert!(src.contains("fn w24g3_page_census(gpa: u64)"));
        assert!(src.contains("W11_GVA_BASE + gpa"));
        assert!(src.contains("W11_DISK_VA + 8 * 512"));
        assert!(src.contains("device_status()"));
        assert!(src.contains("features_accepted()"));
    }

    /// Impl-lane scope + bookkeeping re-derive: the first-parent
    /// merge diff touches production only in
    /// `vmm_smoke/src/linux_leg.rs` (zero kernel/src/shared/init/
    /// tools bytes), the TRACK-U row + lib.rs admits + .gitignore
    /// negation + lane doc + sidecar + impl pin are committed,
    /// and this rev lane authored zero production bytes off its
    /// own base.
    #[test]
    fn impl_scope_and_lane_bookkeeping() {
        let prod = diff_names(
            "f5f18b371^1",
            "f5f18b371",
            &["kernel/src", "shared", "init", "vmm_smoke/src", "tools"],
        );
        assert_eq!(
            prod,
            vec!["vmm_smoke/src/linux_leg.rs".to_string()],
            "impl merge touched production outside linux_leg.rs: {prod:?}"
        );
        for path in [
            LANE_DOC,
            LANE_SIDECAR,
            IMPL_PIN,
            LOG,
            LOG_CMD,
            WB_LOG,
            BR_LOG,
            BR_CMD,
            RX_LOG,
            RX_CMD,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-boot-gen3 |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w24_boot_gen3\""));
        assert!(lib.contains("| w24-boot-gen3 |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w24-boot-gen3/"));
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "46efd095a",
            "401740b86cffa5eebde683f3d02f84f06a57e820",
            &["kernel/src", "shared", "init", "vmm_smoke/src", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negation, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w24-boot-gen3/evidence-slices.log",
            "kernel/logs/rev-w24-boot-gen3/source-audit.log",
            "kernel/logs/rev-w24-boot-gen3/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_boot_gen3\""));
        assert!(lib.contains("| w24-boot-gen3-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-boot-gen3-rev |"));
        assert!(tracker.contains("| w24-boot-gen3 |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w24-boot-gen3/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w24_boot_gen3;"));
        assert!(successor_admits("| w24-boot-gen3-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W24BG3-REV-1 (m): the impl pin's
    /// `carrier_gen3_completes_init` asserts `conprobe done`
    /// count `>= 3` while the lane doc and the pin's own
    /// docstring claim the init probe pass on EVERY generation
    /// -- and the carrier carries exactly 4. A carrier missing
    /// gen-3's own `conprobe done` (3 hits) still passes the
    /// pin: the bound under-pins the claim it names. FIXED: the
    /// pin asserts the full census (`>= 4` / `== 4` or per-
    /// generation positional windows).
    #[test]
    fn defect_m_w24bg3_rev1_conprobe_bound_underpins() {
        // Carrier re-anchor (stays green): 4 probe passes exist.
        let com1 = com1_stream(&read_anchor(LOG));
        assert_eq!(
            com1.matches("conprobe done").count(),
            4,
            "canonical conprobe census drifted"
        );
        // FIXED surface: the impl pin's bound must cover all
        // four generations.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("conprobe done\").count() >= 4")
                || pin.contains("conprobe done\").count() == 4"),
            "impl pin still under-asserts `conprobe done` at >= 3 -- \
             a carrier missing gen-3's own probe pass would stay green"
        );
    }

    /// F-W24BG3-REV-2 (n): `carrier-release.gen2-write-bound.log`
    /// is the only one of four carriers with no committed
    /// `.cmd.txt` run header -- its sha256 cannot be
    /// cross-verified the way the canonical + two gen-3-bound
    /// logs are. FIXED: the run header is committed at
    /// `kernel/logs/w24-boot-gen3/carrier-release.gen2-write-
    /// bound.cmd.txt` (or the sha is recorded in the lane doc).
    #[test]
    fn defect_n_w24bg3_rev2_write_bound_cmdtxt_missing() {
        // Carrier re-anchor (stays green): the log itself.
        let wb = read_anchor(WB_LOG);
        assert_eq!(wb.lines().count(), 855_726, "write-bound carrier drifted");
        // FIXED surface: a committed run header for this log.
        assert!(
            repo_root().join(WB_CMD).exists() || read_anchor(LANE_DOC).contains("681c18be"),
            "gen2-write-bound carrier still has no committed .cmd.txt \
             run header -- its sha256 cannot be cross-verified"
        );
    }

    /// F-W24BG3-REV-3 (n): the lane doc and TRACK-U row
    /// enumerate `exec /bin/sh` among gen-3's observed userspace
    /// evidence, but the contiguous literal exists zero times in
    /// the carrier for any generation (the only `/bin/sh` line
    /// is gen-0's `can't access` error); the shell's presence is
    /// transitively proven by the consumed staged stream and the
    /// executed `reboot -f`. FIXED: doc + row name the evidence
    /// class instead of listing it as observed.
    #[test]
    fn defect_n_w24bg3_rev3_exec_sh_evidence_unscoped() {
        // Carrier re-anchor (stays green): no contiguous
        // `exec /bin/sh`/`/bin/sh` marker exists inside gen-3's
        // window -- the transitive proof is the consumed stream.
        let log = read_anchor(LOG);
        let commit3 = *line_hits(&log, "w17r reset commit n=3")
            .last()
            .expect("commit 3");
        let gen3 = log
            .lines()
            .skip(commit3 + 1)
            .filter(|l| l.contains("[guest] "))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !gen3.contains("exec /bin/sh") && !gen3.contains("/bin/sh:"),
            "a contiguous gen-3 exec/sh marker appeared -- revisit the scope note"
        );
        // FIXED surfaces: the lane doc names the evidence class
        // and the TRACK-U row no longer presents it bare.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("transitively") || doc.contains("transitive"),
            "lane doc still lists `exec /bin/sh` without naming the \
             transitive evidence class (consumed staged stream + \
             executed reboot -f)"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracku_row(&tracker, "| w24-boot-gen3 |");
        assert!(
            !row.contains("exec /bin/sh") || row.contains("transitiv"),
            "TRACK-U row still enumerates `exec /bin/sh` as observed \
             evidence without scoping"
        );
    }
}
