//! Lane `rev-w24-blk-persist-verify`: the hostile independent
//! review of `w24-blk-persist-verify` (non-merge landing
//! `162de50d6` on `wave1/integration`, parent `f968a81f9`).
//! Verdict: **SOUND** -- 0 critical / 0 major / 0 minor /
//! 1 note. Review doc `docs/reviews/
//! REVIEW-W24-BLK-PERSIST-VERIFY.md`; evidence `kernel/logs/
//! rev-w24-blk-persist-verify/`.
//!
//! Green re-derivation pins cover the claims that held up:
//! the committed carrier's identity (sha256 + 198,710 lines
//! byte-exact vs the `.cmd.txt` and sidecar records); the
//! boot-1 write path ordered verbatim (att=0 -> pre zeros ->
//! wr -> wratt -> fsync -> rd/match -> boot=1 -> cf9 door ->
//! `w17r reset commit n=1 gen=1` -> frozen `w22 b1` census
//! field-exact); the boot-2 read-back chain ordered verbatim
//! (userspace @exit=19303, rebind, `att` ledger `W22GEN`+1,
//! `pre` pattern head `W22PRST`, `boot=2 persist=1`,
//! `imgdelta=1`, `blkinit done`); the host writeback dump
//! byte-exact (9 sectors, 0x10..0x17 `W22PRST` slices + 0x18
//! `W22GEN`+1); the per-generation census honest AND
//! independently corroborated by the guest's own
//! `/sys/block/vda/stat` fields (4/25 then 3/17); the storm
//! classes absent (`0.48` = 0, `w4 ept repeat bound` = 0) with
//! the frozen w22 baseline carrying them verbatim; machinery
//! present at tip; zero production bytes both lanes.
//!
//! One `defect_*` pin asserts the corrected state and stays
//! expected-red until a corr lane heals it:
//!
//! - `defect_n_w24bpv_rev1_imgdelta_nine_sector_scope` -- the
//!   doc's `imgdelta=1` bullet ends "(the 9 written sectors)"
//!   while imgdelta's compare is window-scoped to
//!   `PROBE_LEN` (4096 = 8 sectors) at `PROBE_SEC` (16): the
//!   ninth written sector is the 0x18 ledger, proven by the
//!   `att` read-back and the host `w22 img wb` dump, not by
//!   the window compare. FIXED: the bullet scopes the
//!   detection to the window's eight sectors (or drops the
//!   sector-count attribution) instead of crediting imgdelta
//!   with all nine.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_blk_persist_verify.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w22-blk-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-blkpersist-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W24_BLK_PERSIST_VERIFY.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-blk-persist-verify.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_blk_persist_verify.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-BLK-PERSIST-VERIFY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-blk-persist-verify.cmd.txt";
    const CARRIER_LOG: &str =
        "kernel/logs/w24-blk-persist-verify/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str =
        "kernel/logs/w24-blk-persist-verify/carrier-release.host-smp1-m768.cmd.txt";
    const FROZEN_LOG: &str = "kernel/logs/w22-blk-persist/carrier-release.host-smp1-m768.log";
    const MERGE_TIP: &str = "162de50d6";
    const MERGE_PARENT1: &str = "f968a81f9";
    const CARRIER_SHA: &str = "d25e335f85a0bdd70aa1a909af11beacaf582d27cb15ad68148da991d8a04e9e";

    /// Parse `key=value` from a census line (first comma
    /// element of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// The guest's COM1 byte stream: every `[guest] ` relay
    /// line's payload concatenated -- markers pinned as ordered
    /// subsequences (the shared UART interleaves writers
    /// mid-line, the rng lane's convention).
    fn com1_stream(log: &str) -> String {
        let mut out = String::new();
        for l in log.lines() {
            if let Some(i) = l.find("[guest] ") {
                out.push_str(&l[i + 8..]);
                out.push('\n');
            }
        }
        out
    }

    /// `needle` appears in `hay` as an ordered subsequence.
    fn subseq_of(hay: &str, needle: &str) -> bool {
        let mut pos = 0usize;
        'outer: for c in needle.chars() {
            for h in hay[pos..].chars() {
                pos += h.len_utf8();
                if h == c {
                    continue 'outer;
                }
            }
            return false;
        }
        true
    }

    /// `sha256sum <path>` of a committed file, recomputed live.
    fn live_sha256(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(rel)
            .current_dir(repo_root())
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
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

    /// `git log --first-parent --no-merges --name-only --format= <from>..HEAD`
    /// -> files touched by lane-authored non-merge commits only.
    fn lane_authored_names(from: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{from}..HEAD");
        let mut args = vec![
            "log",
            "--first-parent",
            "--no-merges",
            "--name-only",
            "--format=",
            range.as_str(),
            "--",
        ];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git log runs");
        assert!(out.status.success(), "git log {from}..HEAD failed");
        let mut names: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// `git merge-base --is-ancestor <a> <b>` -> exit status.
    fn is_ancestor(anc: &str, desc: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", anc, desc])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs")
            .status
            .success()
    }

    /// Whitespace-flattened view of a doc (line wraps are not
    /// load-bearing).
    fn flat(rel: &str) -> String {
        read_anchor(rel)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: live sha256 + line count byte-exact
    /// against the committed `.cmd.txt` and sidecar records.
    #[test]
    fn carrier_identity_verbatim() {
        let sha = live_sha256(CARRIER_LOG);
        assert_eq!(sha, CARRIER_SHA, "carrier sha drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains(&sha), "cmd.txt lost canonical sha");
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains(&sha), "sidecar lost canonical sha");
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 198_710, "canonical line count drifted");
    }

    /// WRITE PATH: boot-1's guest marks ordered on the COM1
    /// stream -- att ledger zero, pre zeros, wr, wratt, fsync,
    /// rd/match read-back, boot=1 crash=req, cf9 ioperm -- then
    /// the host door prints (`w17r reset req cf9 v=6` -> `reset
    /// commit n=1 gen=1`) and the commit-frozen `w22 b1`
    /// census field-exact. The run-total `w17r done` carries
    /// reqs=1 cf9=1 commit=1 refused=0 script=90/90.
    #[test]
    fn write_path_ordered_and_committed() {
        let com1 = com1_stream(&read_anchor(CARRIER_LOG));
        assert!(subseq_of(
            &com1,
            "w22 blkinit att sec=24 rc=512 first=0000000000000000 att=0\n\
             veridian-ldd guest: w22 blkinit pre sec=16 n=4096 rc=4096 first=0000000000000000\n\
             veridian-ldd guest: w22 blkinit wr sec=16 n=4096 rc=4096 errno=0\n\
             veridian-ldd guest: w22 blkinit wratt sec=24 rc=512 errno=0\n\
             veridian-ldd guest: w22 blkinit fsync rc=0 errno=0\n\
             veridian-ldd guest: w22 blkinit rd sec=16 n=4096 rc=4096 first=5732325052535447\n\
             veridian-ldd guest: w22 blkinit match=1\n"
        ));
        assert!(subseq_of(
            &com1,
            "w22 blkinit boot=1 crash=req\n\
             veridian-ldd guest: w22 blkinit cf9 ioperm rc=0\n"
        ));
        let log = read_anchor(CARRIER_LOG);
        let mut pos = 0usize;
        for needle in [
            "w17r reset req cf9 v=6",
            "w17r reset commit n=1 @exits=14087 gen=1",
        ] {
            let at = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("ordered door walk lost {needle}"));
            pos += at + needle.len();
        }
        let b1 = last_census(&log, "w22 b1 ");
        assert_eq!(field(b1, "out="), 2);
        assert_eq!(field(b1, "wsec="), 9);
        assert_eq!(field(b1, "flush="), 1);
        assert_eq!(field(b1, "in="), 4);
        assert_eq!(field(b1, "rsec="), 25);
        assert_eq!(field(b1, "dsc="), 27);
        assert_eq!(field(b1, "chains="), 7);
        let w17r = last_census(&log, "w17r done:");
        assert_eq!(field(w17r, "reqs="), 1);
        assert_eq!(field(w17r, "cf9="), 1);
        assert_eq!(field(w17r, "commit="), 1);
        assert_eq!(field(w17r, "refused="), 0);
        assert_eq!(field(w17r, "gen="), 1);
        assert!(w17r.contains("script=90/90"));
    }

    /// BOOT-2 READ-BACK: gen-2 reaches `w15 userspace`
    /// @exit=19303 (w22's run died at `stage=console`), the
    /// init re-runs, rebinds vda, and the ordered marks carry
    /// the ledger (`att` first=57323247454e0100 = `W22GEN` +
    /// u32-LE 1) and the window (`pre` first=5732325052535447
    /// = `W22PRST` + 0x47) read back off the virtio-blk
    /// device, then `boot=2 persist=1`, `imgdelta=1`,
    /// `blkinit done`. The two first8 values re-decode
    /// byte-exact against the source literals.
    #[test]
    fn boot2_readback_chain_verified() {
        let log = read_anchor(CARRIER_LOG);
        assert!(log.contains("w15 userspace: rip=0x402960 @exit=19303"));
        let com1 = com1_stream(&log);
        assert!(subseq_of(
            &com1,
            "w22 blkinit begin\n\
             veridian-ldd guest: w22 blkinit pci2 driver=virtio-pci\n\
             veridian-ldd guest: w22 blkinit blk=vda\n\
             veridian-ldd guest: w22 blkinit vda dev=253:0 size=2048 ro=0\n\
             veridian-ldd guest: w22 blkinit img size=1048576 rc=4096\n\
             veridian-ldd guest: w22 blkinit open od=1\n\
             veridian-ldd guest: w22 blkinit cap bytes=1048576 blksz=512\n\
             veridian-ldd guest: w22 blkinit att sec=24 rc=512 first=57323247454e0100 att=1\n\
             veridian-ldd guest: w22 blkinit pre sec=16 n=4096 rc=4096 first=5732325052535447\n\
             veridian-ldd guest: w22 blkinit boot=2 persist=1\n\
             veridian-ldd guest: w22 blkinit imgdelta=1\n\
             veridian-ldd guest: w22 blkinit done\n"
        ));
        // The first8 literals re-decoded byte-exact:
        // 57 32 32 47 45 4e = "W22GEN", then 01 00 = gen 1 LE.
        let ledger: Vec<u8> = (0..16)
            .step_by(2)
            .map(|i| u8::from_str_radix(&"57323247454e0100"[i..i + 2], 16).unwrap())
            .collect();
        assert_eq!(&ledger[..6], b"W22GEN");
        assert_eq!(&ledger[6..8], &[1u8, 0u8]);
        // 57 32 32 50 52 53 54 = "W22PRST", then 0x47 =
        // 0x40 + (7 & 0x3f) -- the pattern head at i=7.
        let head: Vec<u8> = (0..16)
            .step_by(2)
            .map(|i| u8::from_str_radix(&"5732325052535447"[i..i + 2], 16).unwrap())
            .collect();
        assert_eq!(&head[..7], b"W22PRST");
        assert_eq!(head[7], 0x40 + (7u8 & 0x3f));
        // The source's own shape: PROBE/ATTEMPT layout.
        let init = read_anchor(INIT_C);
        for needle in [
            "#define PROBE_SEC 16",
            "#define PROBE_LEN 4096",
            "#define ATTEMPT_SEC 24",
            "#define PATTERN_TAG \"W22PRST\"",
            "#define ATTEMPT_TAG \"W22GEN\"",
            "int persist = (rc == PROBE_LEN)",
            "&& memcmp(rbuf, wbuf, PROBE_LEN) == 0;",
        ] {
            assert!(init.contains(needle), "w22-blk-init.c lost {needle}");
        }
    }

    /// WRITEBACK: `w22 img delta_sectors=9 dumped=9` with nine
    /// `w22 img wb sec=` dumps covering exactly 0x10..0x18;
    /// 0x10's head is the `W22PRST` tag + position tail
    /// (0x40-wrap at i=64 visible), 0x18 is `W22GEN` + u32-LE
    /// 1 + zeros. Sector contents re-derived off the dumps,
    /// not the doc.
    #[test]
    fn writeback_dump_byte_exact() {
        let log = read_anchor(CARRIER_LOG);
        assert!(log.contains("w22 img delta_sectors=9 dumped=9"));
        let wb: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("w22 img wb sec="))
            .collect();
        assert_eq!(wb.len(), 9, "wb dump line count drifted");
        for (i, l) in wb.iter().enumerate() {
            let tag = format!("w22 img wb sec=0x{:x} ", 0x10 + i);
            assert!(l.contains(&tag), "wb line {i} sector tag drifted");
        }
        // Sector 0x10: first bytes are the W22PRST tag, and the
        // 0x40+(i&0x3f) tail wraps 0x7f -> 0x40 mid-sector.
        assert!(wb[0].contains("w22 img wb sec=0x10 5732325052535447"));
        assert!(wb[0].contains("7e7f404142"), "pattern wrap lost");
        // Sector 0x18: W22GEN + u32-LE 1 + all-zero tail.
        let tail18 = wb[8]
            .split("w22 img wb sec=0x18 ")
            .nth(1)
            .expect("0x18 hex");
        assert!(
            tail18.starts_with("57323247454e0100"),
            "ledger head drifted"
        );
        assert!(
            tail18[16..].chars().all(|c| c == '0'),
            "ledger tail not all-zero"
        );
        assert_eq!(tail18.len(), 1024, "0x18 dump not a full sector");
    }

    /// CENSUS HONESTY: the values rev-w22-blk-persist charged
    /// as fabricated projections are the measured truth -- and
    /// independently corroborated by the guest's own
    /// `/sys/block/vda/stat` dump on a channel that does not
    /// share the host's virtqueue counters. `w22 done:` fields
    /// all match; the post-commit `w14 done` carries the
    /// summed slice (in=7 = 4+3, rsec=42 = 25+17).
    #[test]
    fn census_honest_and_guest_corroborated() {
        let log = read_anchor(CARRIER_LOG);
        let b2 = last_census(&log, "w22 b2 ");
        assert_eq!(field(b2, "in="), 3);
        assert_eq!(field(b2, "rsec="), 17);
        assert_eq!(field(b2, "dsc="), 12);
        assert_eq!(field(b2, "chains="), 3);
        let done = last_census(&log, "w22 done:");
        for kv in [
            "img=1",
            "sectors=2048",
            "b1_out=2",
            "b1_wsec=9",
            "b1_flush=1",
            "b2_in=3",
            "b2_rsec=17",
        ] {
            assert!(done.contains(kv), "w22 done lost {kv}");
        }
        let w14 = last_census(&log, "w14 done: q_live");
        assert_eq!(field(w14, "in="), 7);
        assert_eq!(field(w14, "out="), 2);
        assert_eq!(field(w14, "flush="), 1);
        assert_eq!(field(w14, "rsec="), 42);
        assert_eq!(field(w14, "wsec="), 9);
        assert_eq!(field(w14, "serr="), 1);
        // Guest-side stat fields (sysfs block stat layout):
        // [0]=reads, [2]=sectors read, [4]=writes,
        // [6]=sectors written. Boot-1: 4/25/3/9; boot-2:
        // 3/17/0/0 -- field-exact against the host census.
        let stats: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("w22 blkinit stat"))
            .collect();
        assert_eq!(stats.len(), 2, "stat dump count drifted");
        let f: Vec<Vec<u64>> = stats
            .iter()
            .map(|l| {
                l.split("blkinit stat")
                    .nth(1)
                    .unwrap()
                    .split_whitespace()
                    .map(|s| s.parse().unwrap_or(u64::MAX))
                    .collect()
            })
            .collect();
        assert_eq!((f[0][0], f[0][2], f[0][4], f[0][6]), (4, 25, 3, 9));
        assert_eq!((f[1][0], f[1][2], f[1][4], f[1][6]), (3, 17, 0, 0));
    }

    /// STORM ABSENT / RESIDUALS NAMED: `No irq handler for
    /// 0.48` and `w4 ept repeat bound` are 0-hit on this
    /// carrier yet verbatim-present on the frozen w22 baseline
    /// (the honest dead-boot-2 control); the two `No irq
    /// handler` lines that remain are the w23 named keeps and
    /// both precede the commit; `w16intx`/`w23` ledgers carry
    /// `vec30=0` + `noirq=2`; the reset generation reports
    /// `stage=userspace`; the run ends at the honest
    /// `w15 post-userspace bound: 8192`.
    #[test]
    fn storm_absent_residuals_named() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(
            log.matches("No irq handler for 0.48").count(),
            0,
            "the 0.48 storm recurred"
        );
        assert_eq!(
            log.matches("w4 ept repeat bound").count(),
            0,
            "the ept repeat bound recurred"
        );
        let frozen = read_anchor(FROZEN_LOG);
        assert!(frozen.contains("No irq handler for 0.48"));
        assert!(frozen.contains("w4 ept repeat bound"));
        assert!(frozen.contains("w22 b2 in=0 rsec=0"));
        // The residual keeps: exactly two `No irq handler`
        // lines, both boot-1 (before the commit print).
        let commit_at = log.find("w17r reset commit n=1").expect("commit lost");
        let noirq: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("No irq handler"))
            .collect();
        assert_eq!(noirq.len(), 2, "residual noirq count drifted");
        for l in &noirq {
            let off = log.find(l).expect("residual lost");
            assert!(off < commit_at, "residual irq printed post-commit");
        }
        assert!(noirq[0].contains("0.64") && noirq[1].contains("0.32"));
        let w16 = last_census(&log, "w16intx done:");
        assert_eq!(field(w16, "vec30="), 0);
        assert_eq!(field(w16, "noirq="), 2);
        let w23 = last_census(&log, "w23 done:");
        assert_eq!(field(w23, "vec30="), 0);
        let sb = last_census(&log, "w19sb done:");
        assert!(sb.contains("stage=userspace"));
        assert_eq!(field(sb, "resets="), 1);
        assert!(log.contains("w15 post-userspace bound: 8192 kernel exits"));
        assert!(log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"));
    }

    /// MACHINERY AT TIP: the merged sources still carry every
    /// load-bearing mechanism the carrier's lines trace to --
    /// the initramfs `disk.img` staging into W11_DISK_VA, the
    /// pristine member reference, the commit-frozen b1 census,
    /// the authored-GPA-only restage, the wb dump loop, the
    /// guest init's persist branch + cf9 door, the
    /// deterministic pack script, and the loader's stage_span
    /// band (union 126 >= measured 125 -- the doc's
    /// no-re-aim claim).
    #[test]
    fn machinery_present_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W11_DISK_VA",
            "w22_img_ref_va",
            "w22_b1_in",
            "w22 img wb sec=",
            "w22 img delta_sectors=",
            "w22 b2 in=",
            "authored_gpas",
            "w17r reset commit n=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in [
            "#define VERIDIAN_RCR_PORT 0xCF9",
            "#define VERIDIAN_RCR_FULL_RST 0x06",
            "ioperm(VERIDIAN_RCR_PORT",
            "outb(VERIDIAN_RCR_FULL_RST, VERIDIAN_RCR_PORT)",
            "open(\"/disk.img\", O_RDONLY)",
            "memcmp(ibuf, rbuf, PROBE_LEN)",
            "imgdelta=%d",
            "persist=%d",
            "crash=req",
            "fsync(fd)",
        ] {
            assert!(init.contains(needle), "w22-blk-init.c lost {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w22-blk-init.c",
            "disk.img",
            "1024 * 1024",
            "0x55",
            "VERIDIAN-W22-BLKIMG",
        ] {
            assert!(pack.contains(needle), "pack script lost {needle}");
        }
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("base: 3840"));
        assert!(loader.contains("limit: 4096")); /* heal (w25-heal-mechanical, AMBIENT_RED L1312): limit: 4014->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
    }

    /// Impl + rev scope: the landing's production surface is
    /// empty (zero kernel/src/shared/init/libveridian/tools/
    /// vmm_smoke bytes in the parent->tip diff); this lane
    /// authors zero production bytes by first-parent
    /// non-merge walk.
    #[test]
    fn impl_and_rev_zero_production_bytes() {
        for root in [
            "kernel/src",
            "shared",
            "init",
            "libveridian",
            "tools",
            "vmm_smoke/src",
        ] {
            let prod = diff_names(MERGE_PARENT1, MERGE_TIP, &[root]);
            assert!(prod.is_empty(), "impl touched {root}: {prod:?}");
        }
        let rev = lane_authored_names(
            MERGE_TIP,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Docs + records hold the claimed mechanisms and
    /// identities: the landing sits in this lane's ancestry,
    /// doc + sidecar needles, the impl pin's 8-test count,
    /// the lane gate artifacts.
    #[test]
    fn docs_sidecar_records_hold() {
        assert!(is_ancestor(MERGE_TIP, "HEAD"), "merge tip not in ancestry");
        let doc = flat(LANE_DOC);
        for needle in [
            "boot=2 persist=1",
            "imgdelta=1",
            "57323247454e0100",
            "5732325052535447",
            "w22 b2 in=3 rsec=17",
            "delta_sectors=9 dumped=9",
            "stage=userspace",
            "post-userspace bound: 8192",
            "W22PRST",
            "W22GEN",
            "in=4 rsec=25",
            "blkinit done",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        for needle in [CARRIER_SHA, "198,710", "b2_in=3", "b2_rsec=17"] {
            assert!(side.contains(needle), "sidecar lost {needle}");
        }
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            8,
            "impl pin test count drifted"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence dir, sidecar,
    /// TRACK-U END row, lib.rs x3 admits, .gitignore negation,
    /// US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w24-blk-persist-verify/evidence-slices.log",
            "kernel/logs/rev-w24-blk-persist-verify/source-audit.log",
            "kernel/logs/rev-w24-blk-persist-verify/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
            FROZEN_LOG,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_blk_persist_verify\""));
        assert!(lib.contains("| w24-blk-persist-verify-rev |"));
        assert!(lib.contains("pub mod r_rev_w24_blk_persist_verify;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-blk-persist-verify-rev |"));
        assert!(tracker.contains("| w24-blk-persist-verify |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w24-blk-persist-verify/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w24_blk_persist_verify;"));
        assert!(successor_admits("| w24-blk-persist-verify-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W24BPV-REV-1 (n): the doc's `imgdelta=1` bullet ends
    /// "detected the delta (the 9 written sectors)" while
    /// imgdelta's compare is window-scoped to PROBE_LEN (4096
    /// = 8 sectors) at PROBE_SEC (16): sectors 0x10..0x17.
    /// The ninth written sector is the 0x18 `W22GEN` ledger
    /// whose divergence is proven by the `att` read-back and
    /// the host `w22 img wb sec=0x18` dump -- not by the
    /// window compare. FIXED: the bullet scopes the detection
    /// to the window's eight sectors (or otherwise stops
    /// crediting imgdelta with all nine).
    #[test]
    fn defect_n_w24bpv_rev1_imgdelta_nine_sector_scope() {
        // Re-derived ground: the compare's real scope.
        let init = read_anchor(INIT_C);
        assert!(init.contains("#define PROBE_LEN 4096"));
        assert!(init.contains("#define PROBE_SEC 16"));
        assert!(init.contains("pread(f, ibuf, PROBE_LEN"));
        assert!(init.contains("memcmp(ibuf, rbuf, PROBE_LEN)"));
        let log = read_anchor(CARRIER_LOG);
        assert!(log.contains("w22 blkinit imgdelta=1"));
        assert!(log.contains("w22 img wb sec=0x18 57323247454e0100"));
        assert!(log.contains("w22 img delta_sectors=9 dumped=9"));
        // FIXED surface: the imgdelta bullet no longer credits
        // the window compare with all nine written sectors --
        // the parenthetical misattribution is gone and the
        // bullet carries an honest scope (names the window's
        // eight, or the ledger's separate proof).
        let doc = flat(LANE_DOC);
        assert!(doc.contains("imgdelta"), "imgdelta bullet lost");
        assert!(
            !doc.contains("the 9 written sectors"),
            "imgdelta still credited with all nine written sectors"
        );
        assert!(
            doc.contains("8 of the 9")
                || doc.contains("eight of the nine")
                || doc.contains("probe window")
                || doc.contains("window-scoped")
                || doc.contains("8-sector"),
            "imgdelta bullet never scoped the compare"
        );
    }
}
