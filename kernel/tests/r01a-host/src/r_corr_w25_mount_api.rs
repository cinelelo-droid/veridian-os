//! CORRECTIVE leg -- lane `corr-w25-mount-api` closing
//! the five findings of the hostile review
//! `rev-w25-mount-api` (verdict REVISE -- 0C/0M/0m/5nn,
//! report `docs/tracku/reviews/w25-mount-api.md`; this
//! lane branched off `origin/wave1/integration` tip
//! `04632c341` -- the review's own merge `0a408d618`
//! already sits on it). The `defect_n_w25ma_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_mount_api.rs`
//! assert the corrected states; this module re-derives the
//! healed states host-side. Zero edits to the review pin
//! file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum
//! (corr-w25-mount-api)` section closes the report).
//!
//! Findings + closures:
//!  F-W25MA-REV-1 (nn) -- the TRACK-U `| w25-mount-api |`
//!      impl row's stage_span clause recorded the LANE-tip
//!      measure (154 PT_LOAD / demand 171 / band 3888..4059,
//!      sha 7a879fdb) under a "on this merged tip" label;
//!      the merged-tip truth is the union clause's 156 /
//!      173 / 3888..4061 / sha 559838ce (the review rebuilt
//!      that ELF byte-exact). CLOSED: the row's stage_span
//!      and Re-aim clauses now record the merged-tip
//!      numbers verbatim and the lane-tip numbers ride an
//!      explicit lane-tip label.
//!  F-W25MA-REV-2 (nn) -- `W25MA_MOVE_MOUNT__MASK`
//!      declared the pre-6.8 value `0x00000177` (and the
//!      sidecar repeated it as `MOVE_MOUNT__MASK=0x177`)
//!      under a "re-checked against linux/mount.h" claim.
//!      The uapi value is `0x00000377` since linux 6.8
//!      (MOVE_MOUNT_SET_GROUP 0x100 + MOVE_MOUNT_BENEATH
//!      0x200 joined the mask); the staged kernel is
//!      7.1.13. CLOSED: the declared constant and the
//!      sidecar literal now carry 0x377.
//!  F-W25MA-REV-3 (nn) -- `w25ma_statfs.f_fsid` was
//!      declared `long long [2]` (16 B) where uapi
//!      `__kernel_fsid_t` is `int val[2]` (8 B): every
//!      later field's offset stood 8 B high (sizeof 128 vs
//!      the real 120). Every consumed field precedes
//!      f_fsid so the wire bytes were unaffected -- the
//!      declared layout itself was the falsity. CLOSED:
//!      `int f_fsid[2]`, sizeof 120, offsets uapi-exact
//!      (gcc offsetof probe-verified).
//!  F-W25MA-REV-4 (nn) -- the sidecar glossed the ini
//!      mark's `clk=0` as a clock reading/epoch. The field
//!      prints `crc` -- the clock_gettime SYSCALL's return
//!      code (0 = success), bound at init.c :154
//!      `w25ma_clock_mono(&t0)` and emitted at :160-161.
//!      CLOSED: the gloss names clk the syscall's rc.
//!  F-W25MA-REV-5 (nn) -- init.c :369-370 commented the
//!      open_tree fallback as cloning "the empty
//!      /w25ma-src dir"; /w25ma-src is seeded with
//!      tag.txt at :176-183 (dir stage tg=2 wire-verified)
//!      and the fallback's witness stat consumes exactly
//!      that seed. CLOSED: the comment now says the dir is
//!      seeded.
//!
//! All five fixes are record-surface wording -- the
//! committed carrier
//! (`kernel/logs/w25-mount-api/carrier-release.host-smp1-m768.log`)
//! already carries the truth and stays the runtime
//! evidence under the frozen pins; no corrective carrier
//! re-run is owed. The persona rebuild (gcc, pack script)
//! still yields a 10,984-byte init whose recorded marks
//! reproduce byte-identically -- every field the persona
//! prints precedes f_fsid in the wire struct.
//!
//! Corr doc `docs/tracku/CORR_W25_MOUNT_API.md`;
//! sidecar `kernel/logs/solo-integration/corr-w25-mount-api.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-mount-api/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_mount_api.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_mount_api.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_mount_api.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-mount-api.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MOUNT_API.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-mount-api.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-mount-api.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_MOUNT_API.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-mount-api/carrier-release.host-smp1-m768.log";
    const EVIDENCE: &str = "kernel/logs/w25-mount-api/w25ma-evidence.log";
    const INIT_C: &str = "tools/linux-guest/src/w25-mount-api-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mount-api-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mount-api-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const DIFF: &str = "kernel/logs/corr-w25-mount-api/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-mount-api/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-mount-api/head-failed.txt";
    const MARK: &str = "corr-w25-mount-api";

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Lines containing `needle`.
    fn hits(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The lane's own window is pinned literally:
    /// `git merge-base HEAD origin/wave1/integration` resolves
    /// to HEAD itself once this corr branch is merged, which
    /// would empty every `base..HEAD` delta these guards
    /// re-derive (integrator re-anchor, head-relative class).
    /// Base = the integration tip this branch was cut from
    /// (`04632c341`); head = this lane's own branch tip
    /// `83b7b65c7` as merged.
    const LANE_HEAD: &str = "83b7b65c7f2b147fa826b6c5437f432cc59f1571";
    fn merge_base() -> String {
        "04632c341d932aa46b4a28d86803e0c69c82a84a".to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// u64 `name=` field out of a census/mark line.
    fn field(line: &str, name: &str) -> u64 {
        line.split_whitespace()
            .find_map(|t| t.strip_prefix(name).and_then(|v| v.parse().ok()))
            .unwrap_or_else(|| panic!("field {name} missing in {line:?}"))
    }

    // === F-W25MA-REV-1 (nn): the impl row's stage_span and
    //        Re-aim clauses record the merged-tip measure
    //        verbatim; the lane-tip numbers ride an explicit
    //        lane-tip label.

    /// Re-derived from `init/src/loader.rs`: the prov chain
    /// carries BOTH clauses -- the lane clause `Re-aim
    /// (w25-mount-api)` records the lane-tip measure
    /// (154 PT_LOAD pages 128+15+11, demand 171, band
    /// 3888..4059, ELF sha 7a879fdb) and the union clause
    /// `Re-aim (union w25-mount-api, ...)` records the
    /// merged-tip measure (156 PT_LOAD pages 130+15+11,
    /// demand 173, band 3888..4061, ELF sha 559838ce). The
    /// TRACK-U impl row now carries the union clause's
    /// figures under its merged-tip label, and every
    /// lane-tip figure sits after the row's explicit
    /// "lane-tip" marker -- the falsified juxtapositions
    /// ("merged tip (128+15+11=154", "merged tip, ELF sha
    /// 7a879fdb") are gone.
    #[test]
    fn corr_rev1_tracku_stagespan_measure() {
        let loader = read_anchor(LOADER_RS);
        for n in [
            "Re-aim (union w25-mount-api, FEATURED re-measure on this merged tree)",
            "156 PT_LOAD pages (130+15+11)",
            "demand 173",
            "3888..4061",
            "559838ce",
        ] {
            assert!(loader.contains(n), "union clause missing {n}");
        }
        for n in [
            "Re-aim (w25-mount-api):",
            "154 PT_LOAD pages (128+15+11)",
            "demand 171",
            "3888..4059",
            "7a879fdb",
        ] {
            assert!(loader.contains(n), "lane clause missing {n}");
        }
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-mount-api");
        assert!(!row.is_empty(), "the impl row is missing");
        // The merged-tip figures the union clause records.
        for n in ["156 PT_LOAD", "demand 173", "3888..4061", "559838ce"] {
            assert!(row.contains(n), "row does not record the merged-tip {n}");
        }
        // The falsified juxtapositions are gone.
        for bad in ["merged tip (128+15+11=154", "merged tip, ELF sha 7a879fdb"] {
            assert!(
                !row.contains(bad),
                "the stale merged-tip labeling survives: {bad}"
            );
        }
        // Every lane-tip figure sits after the row's own
        // "lane-tip" label -- nothing before that marker may
        // carry the lane-tip numbers.
        let i = row.find("lane-tip").expect("lane-tip label missing");
        let merged_part = &row[..i];
        assert!(
            !merged_part.contains("=154") && !merged_part.contains("7a879fdb"),
            "lane-tip figures still ride the merged-tip clause"
        );
        let lane_part = &row[i..];
        assert!(
            lane_part.contains("=154/171/3888..4059") && lane_part.contains("7a879fdb"),
            "the lane-tip figures are not recorded verbatim"
        );
    }

    // === F-W25MA-REV-2 (nn): the declared MOVE_MOUNT__MASK
    //        equals the uapi value recomputed off a linux
    //        6.8+ header (the class that defines
    //        MOVE_MOUNT_BENEATH).

    /// Parse a uapi mount.h: (OR of every MOVE_MOUNT_* flag
    /// bit, the declared MOVE_MOUNT__MASK, whether
    /// MOVE_MOUNT_BENEATH is defined -- i.e. >= linux 6.8).
    fn mount_header_mask(path: &Path) -> (u64, u64, bool) {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
        let (mut or, mut mask, mut beneath) = (0u64, 0u64, false);
        for l in text.lines().map(|l| l.trim()) {
            let Some(rest) = l.strip_prefix("#define") else {
                continue;
            };
            let mut it = rest.split_whitespace();
            let (Some(name), Some(v)) = (it.next(), it.next()) else {
                continue;
            };
            let Some(hex) = v.strip_prefix("0x") else {
                continue;
            };
            let Ok(val) = u64::from_str_radix(hex, 16) else {
                continue;
            };
            if name == "MOVE_MOUNT__MASK" {
                mask = val;
            } else if name.starts_with("MOVE_MOUNT_") {
                or |= val;
                beneath |= name == "MOVE_MOUNT_BENEATH";
            }
        }
        (or, mask, beneath)
    }

    /// Re-derived: the newest uapi mount.h on this box that
    /// defines MOVE_MOUNT_BENEATH (the >= 6.8 class --
    /// `/usr/src/linux-aws-6.8-headers-*/include/uapi/linux/
    /// mount.h` is what the review itself audited) ORs its
    /// flag bits to the same value its MOVE_MOUNT__MASK
    /// declares: 0x00000377 (the pre-6.8 headers carry no
    /// BENEATH and mask 0x177 -- they are not the oracle).
    /// The persona's `W25MA_MOVE_MOUNT__MASK` now declares
    /// that value, and the sidecar literal reads 0x377.
    #[test]
    fn corr_rev2_move_mount_mask_uapi() {
        let out = Command::new("sh")
            .args([
                "-c",
                "ls /usr/src/linux-*headers*/include/uapi/linux/mount.h \
                 /usr/include/linux/mount.h 2>/dev/null",
            ])
            .output()
            .expect("ls runs");
        let mut oracle = None;
        for p in String::from_utf8_lossy(&out.stdout).lines() {
            let (or, mask, beneath) = mount_header_mask(Path::new(p));
            if !beneath {
                continue; // a pre-6.8 header -- not the oracle
            }
            assert_eq!(or, mask, "uapi mount.h {p} declares a mask != its flag OR");
            assert_eq!(mask, 0x377, "uapi mount.h {p} mask != 0x377");
            oracle = Some(mask);
        }
        let uapi = oracle.expect("no linux 6.8+ uapi mount.h oracle on this box");
        let h = read_anchor(UART_H);
        let line = h
            .lines()
            .find(|l| l.contains("W25MA_MOVE_MOUNT__MASK"))
            .expect("MOVE_MOUNT__MASK decl missing");
        let decl = line
            .trim()
            .trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
        let val = decl
            .rsplit(|c: char| c == ' ' || c == '\t')
            .next()
            .and_then(|v| v.strip_prefix("0x"))
            .and_then(|v| u64::from_str_radix(v, 16).ok())
            .expect("decl value parses");
        assert_eq!(val, uapi, "W25MA_MOVE_MOUNT__MASK != uapi");
        let s = read_anchor(LANE_SIDECAR);
        assert!(
            s.contains("MOVE_MOUNT__MASK=0x377"),
            "the sidecar literal is not healed"
        );
        assert!(
            !s.contains("MOVE_MOUNT__MASK=0x177"),
            "the stale sidecar literal survives"
        );
    }

    // === F-W25MA-REV-3 (nn): the w25ma_statfs layout is
    //        uapi-exact -- `int f_fsid[2]` = 8 B, the same
    //        `__kernel_fsid_t` the syscall fills; every
    //        offset and sizeof probe-verified with gcc.

    /// Re-derived by compiling the persona header with
    /// static_asserts on every field offset and the total
    /// size (the same -nostdlib -ffreestanding invocation
    /// the pack script gates on), and independently
    /// against the libc `struct statfs` layout (which the
    /// uapi defines: fsid @56 8 B, namelen @64, frsize @72,
    /// flags @80, sizeof 120). The declared member is
    /// `int f_fsid[2]`.
    #[test]
    fn corr_rev3_statfs_layout_uapi() {
        let dir = std::env::temp_dir().join("corr-w25ma-statfs-probe");
        std::fs::create_dir_all(&dir).expect("probe dir");
        let probe = r#"
#include <stddef.h>
#include "w25-mount-api-uart.h"
_Static_assert(offsetof(struct w25ma_statfs, f_type) == 0, "t");
_Static_assert(offsetof(struct w25ma_statfs, f_bsize) == 8, "b");
_Static_assert(offsetof(struct w25ma_statfs, f_blocks) == 16, "blk");
_Static_assert(offsetof(struct w25ma_statfs, f_fsid) == 56, "fsid off");
_Static_assert(sizeof(((struct w25ma_statfs *)0)->f_fsid) == 8, "fsid sz");
_Static_assert(offsetof(struct w25ma_statfs, f_namelen) == 64, "nl");
_Static_assert(offsetof(struct w25ma_statfs, f_frsize) == 72, "fr");
_Static_assert(offsetof(struct w25ma_statfs, f_flags) == 80, "fl");
_Static_assert(offsetof(struct w25ma_statfs, f_spare) == 88, "sp");
_Static_assert(sizeof(struct w25ma_statfs) == 120, "sz");
"#;
        let uapi_probe = r#"
#include <stddef.h>
#include <sys/vfs.h>
_Static_assert(offsetof(struct statfs, f_blocks) == 16, "uapi blocks");
_Static_assert(offsetof(struct statfs, f_fsid) == 56, "uapi fsid off");
_Static_assert(sizeof(((struct statfs *)0)->f_fsid) == 8, "uapi fsid sz");
_Static_assert(offsetof(struct statfs, f_namelen) == 64, "uapi namelen");
_Static_assert(offsetof(struct statfs, f_frsize) == 72, "uapi frsize");
_Static_assert(offsetof(struct statfs, f_flags) == 80, "uapi flags");
_Static_assert(sizeof(struct statfs) == 120, "uapi sizeof");
"#;
        let pc = dir.join("probe.c");
        let uc = dir.join("uapi.c");
        std::fs::write(&pc, probe).expect("write probe");
        std::fs::write(&uc, uapi_probe).expect("write uapi probe");
        let inc = repo_root().join("tools/linux-guest/src");
        for (src, inc_arg) in [(&pc, Some(inc.as_path())), (&uc, None)] {
            let mut cmd = Command::new("gcc");
            cmd.arg("-fsyntax-only")
                .arg("-nostdlib")
                .arg("-ffreestanding")
                .arg("-fno-stack-protector")
                .arg("-fno-pie")
                .arg("-no-pie")
                .arg("-Os")
                .arg("-Wall")
                .arg("-Wextra");
            if let Some(i) = inc_arg {
                cmd.arg("-I").arg(i);
            }
            let st = cmd.arg(src).output().expect("gcc runs");
            assert!(
                st.status.success(),
                "statfs layout probe failed for {src:?}: {}",
                String::from_utf8_lossy(&st.stderr)
            );
        }
        let h = read_anchor(UART_H);
        let line = h
            .lines()
            .find(|l| l.contains("f_fsid["))
            .expect("fsid member missing");
        assert!(
            line.contains("int f_fsid[2]"),
            "fsid member not the uapi 8-byte layout: {line}"
        );
        assert!(
            !h.contains("long long f_fsid[2]"),
            "the 16-byte decl survives"
        );
    }

    // === F-W25MA-REV-4 (nn): the sidecar's ini gloss names
    //        clk the clock_gettime syscall's return code --
    //        matching the init.c emit chain it prints.

    /// Re-derived from `w25-mount-api-init.c`: `crc` is
    /// bound once from the clock helper at :154
    /// (`long crc = w25ma_clock_mono(&t0);`, the helper a
    /// SYS_clock_gettime wrapper) and emitted once as the
    /// ` clk=` field at :160-161 -- the :152 comment itself
    /// says "a CLOCK_MONOTONIC read rc". The wire's ini
    /// mark `w25ma ini pid=1 ppid=0 clk=0` is a singleton in
    /// the frozen carrier (rc 0 = success). The sidecar
    /// gloss now names clk the syscall's return code and
    /// the stale clock-reading phrasing is gone.
    #[test]
    fn corr_rev4_sidecar_clk_gloss() {
        let c = read_anchor(INIT_C);
        assert!(
            c.contains("a CLOCK_MONOTONIC read rc"),
            "the ini comment dropped its rc gloss"
        );
        assert_eq!(
            hits(&c, "w25ma_clock_mono(&t0)"),
            1,
            "the clock read is not a singleton bind"
        );
        // The helper is the clock_gettime syscall wrapper.
        let h = read_anchor(UART_H);
        assert!(
            h.contains("w25ma_clock_mono")
                && h.contains("W25MA_SYS_clock_gettime")
                && h.contains("W25MA_CLOCK_MONOTONIC"),
            "the clock helper lost its syscall wrapper"
        );
        let emit = c
            .lines()
            .position(|l| l.contains("\" clk=\""))
            .map(|i| i + 1)
            .expect("the clk= emit is missing");
        let next_code = c
            .lines()
            .skip(emit)
            .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('*'))
            .expect("the emit's value line");
        assert!(
            next_code.contains("crc"),
            "the clk= field does not print crc: {next_code}"
        );
        let log = read_anchor(LOG);
        assert_eq!(
            hits(&log, "w25ma ini pid=1 ppid=0 clk=0"),
            1,
            "the ini mark is not a singleton"
        );
        let s = read_anchor(LANE_SIDECAR);
        assert!(
            s.contains("the syscall's return code"),
            "the healed gloss does not name clk the rc"
        );
        assert!(
            !s.contains("monotonic clock epoch") && !s.contains("reads 0 ms"),
            "the stale clock-reading gloss survives"
        );
    }

    // === F-W25MA-REV-5 (nn): the open_tree fallback comment
    //        says /w25ma-src is seeded -- the dir stage
    //        really does seed it, and the fallback's witness
    //        stat consumes that seed.

    /// Re-derived from `w25-mount-api-init.c`: the dir stage
    /// creates /w25ma-src AND writes tag.txt ("TG", 2 bytes)
    /// inside it -- the dir mark's `tg=2` field is that
    /// write's rc, wire-verified in the frozen carrier
    /// (`w25ma dir t=0 c=0 s=0 tg=2 ok=1` singleton). The
    /// open_tree fallback's witness stat consumes
    /// /w25ma-cln/tag.txt exactly when the fallback fired.
    /// The :369-371 comment now says the dir is seeded and
    /// its tag.txt rides the clone as the witness inode; no
    /// "empty" wording remains.
    #[test]
    fn corr_rev5_src_comment_seeded() {
        let c = read_anchor(INIT_C);
        assert!(
            c.contains("falls back to cloning the seeded"),
            "the fallback comment does not record the seed"
        );
        assert!(
            !c.contains("cloning the empty") && !c.contains("empty /w25ma-src"),
            "the empty-dir claim survives"
        );
        // The seed chain is real: mkdir + tag.txt create +
        // the 2-byte write whose rc is the dir mark's tg=.
        assert_eq!(
            hits(&c, "w25ma_mkdir(\"/w25ma-src\""),
            1,
            "the src mkdir moved"
        );
        assert_eq!(hits(&c, "\"/w25ma-src/tag.txt\""), 1, "the seed path moved");
        assert!(c.contains("\"TG\", 2"), "the seed write moved");
        assert_eq!(
            hits(&c, "\"/w25ma-cln/tag.txt\""),
            1,
            "the fallback witness path moved"
        );
        // The wire verified the seed landed: the dir mark
        // is a singleton carrying tg=2.
        let log = read_anchor(LOG);
        assert_eq!(hits(&log, "w25ma dir "), 1, "the dir mark moved");
        let dir = log
            .lines()
            .find(|l| l.contains("w25ma dir "))
            .expect("dir mark");
        assert_eq!(field(dir, "tg="), 2, "the seed write's rc moved");
    }

    // === The five defect pins + finding ids are intact;
    //        the append-only addendum closes exactly the
    //        five findings.

    /// The five `defect_n_w25ma_rev*` pin names exist
    /// verbatim in the frozen review pin file, the review
    /// doc's own finding headings stand, and the
    /// append-only corrective addendum names the
    /// F-W25MA-REV-* ids and marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25ma_rev1_tracku_stagespan_measure",
            "defect_n_w25ma_rev2_move_mount_mask_stale",
            "defect_n_w25ma_rev3_statfs_fsid_wide",
            "defect_n_w25ma_rev4_sidecar_clk_gloss",
            "defect_n_w25ma_rev5_src_comment_empty",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25MA-REV-1",
            "F-W25MA-REV-2",
            "F-W25MA-REV-3",
            "F-W25MA-REV-4",
            "F-W25MA-REV-5",
        ] {
            assert!(doc.contains(id), "finding id {id} absent");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-mount-api)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25MA-REV-1",
            "F-W25MA-REV-2",
            "F-W25MA-REV-3",
            "F-W25MA-REV-4",
            "F-W25MA-REV-5",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "the addendum must close exactly the five findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes beyond the two sanctioned
    //        persona sources; the frozen pins + the
    //        evidence untouched; the review doc
    //        append-only; the TRACKER delta row-confined;
    //        the impl sidecar delta is the fix sites alone.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, `init`, or `pm` bytes; the `tools`
    /// delta is exactly the two persona sources carrying
    /// the pinned source-of-truth literals (uart.h mask +
    /// statfs decl, init.c comment); the frozen review +
    /// impl pin files, the carrier + evidence logs, the
    /// pack script, and both `kernel/logs/{w25,rev-w25}-
    /// mount-api/` evidence dirs are byte-identical; the
    /// review doc delta is append-only; the TRACKER delta
    /// is confined to the impl row's corrected clauses and
    /// the new `| corr-w25-mount-api |` END row; the impl
    /// sidecar's delta is exactly the stale gloss lines
    /// this lane replaced; everything else sits on
    /// declared record surfaces.
    #[test]
    fn corr_scope_record_surfaces_only() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "init",
            "pm",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // The tools delta is exactly the two sanctioned
        // persona sources.
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            vec![INIT_C.to_string(), UART_H.to_string()],
            "tools delta beyond the persona sources: {tools:?}"
        );
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            IMPL_PIN,
            LOG,
            EVIDENCE,
            PACK_SH,
            LANE_DOC,
            "kernel/logs/w25-mount-api",
            "kernel/logs/rev-w25-mount-api",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only over the
        // merge base -- the findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The TRACKER delta touches only the corrected impl
        // row, the new corr END row, and the blank
        // separator lines the END-append carries.
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| w25-mount-api |") || body.starts_with("| corr-w25-mount-api |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // The impl sidecar's delta is exactly the stale
        // gloss/mask lines this lane replaced; no added
        // line carries a stale literal back.
        let dsc = diff_text(&base, LANE_SIDECAR);
        let mut removed = Vec::new();
        for l in dsc.lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") {
                    removed.push(b.trim().to_string());
                }
            } else if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") {
                    assert!(
                        !b.contains("monotonic clock epoch")
                            && !b.contains("reads 0 ms")
                            && !b.contains("MOVE_MOUNT__MASK=0x177"),
                        "sidecar add keeps a stale literal: {b:?}"
                    );
                }
            }
        }
        let expected: Vec<String> = [
            "clock_gettime(CLOCK_MONOTONIC) reads 0 ms at wire",
            "time (clk=0 -- guest monotonic clock epoch; recorded,",
            "never asserted).",
            "MOVE_MOUNT_F_EMPTY_PATH=0x4, MOVE_MOUNT__MASK=0x177,",
            "OPEN_TREE_CLONE=1, OPEN_TREE_CLOEXEC=002000000",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            removed, expected,
            "sidecar delta exceeded the fix sites: {removed:?}"
        );
        // The uart.h delta's removed lines are exactly the
        // stale constant, the 16-byte fsid decl, and the
        // two comment lines re-worded around them.
        let dh = diff_text(&base, UART_H);
        let mut hremoved = Vec::new();
        for l in dh.lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") {
                    hremoved.push(b.trim().to_string());
                }
            }
        }
        assert_eq!(
            hremoved.len(),
            4,
            "uart.h delta beyond the fix sites: {hremoved:?}"
        );
        assert!(
            hremoved
                .iter()
                .any(|l| l.contains("0x00000177") && l.contains("W25MA_MOVE_MOUNT__MASK")),
            "the stale mask decl is not in the removed set"
        );
        assert!(
            hremoved.iter().any(|l| l.contains("long long f_fsid[2]")),
            "the 16-byte fsid decl is not in the removed set"
        );
        // The init.c delta's removed lines are exactly the
        // empty-dir comment the finding pinned.
        let dc = diff_text(&base, INIT_C);
        let mut cremoved = Vec::new();
        for l in dc.lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") {
                    cremoved.push(b.trim().to_string());
                }
            }
        }
        let cexpected: Vec<String> = [
            "* userns bound) falls back to cloning the empty",
            "* /w25ma-src dir and records both rc's verbatim. */",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            cremoved, cexpected,
            "init.c delta exceeded the fix site: {cremoved:?}"
        );
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LIB_RS,
            SELF_RS,
            INIT_C,
            UART_H,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-mount-api/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files
    /// exist, US-ASCII authored surfaces, the review
    /// addendum marked, and the `.gitignore` negations
    /// for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-mount-api |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-mount-api");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-mount-api").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_mount_api;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_mount_api;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_mount_api\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-mount-api |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_mmap_fault <
        // r_corr_w25_mount_api < r_corr_w25_mount_fs.
        let mine = line_idx(&lib, "\"r_corr_w25_mount_api\"");
        let prev = line_idx(&lib, "\"r_corr_w25_mmap_fault\"");
        let next = line_idx(&lib, "\"r_corr_w25_mount_fs\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-mount-api-rev |.
        let rev_row = line_idx(&lib, "\"| w25-mount-api-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-mount-api |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25MA-REV-1",
            "F-W25MA-REV-2",
            "F-W25MA-REV-3",
            "F-W25MA-REV-4",
            "F-W25MA-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            INIT_C,
            UART_H,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_mount_api") || l.contains("corr-w25-mount-api"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-mount-api/ -- the
        // .gitignore negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-mount-api/**/*.log",
            "!kernel/logs/corr-w25-mount-api/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
