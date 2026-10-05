//! Pins for lane `rev-w25-chroot-pivot` -- the hostile
//! independent review of `feat/w25-chroot-pivot` (merged at
//! `9e1be955a183581e7a6842991a51ee0fde870a1a`, review cut
//! `d55eb9a6bea0754ba803eeac7f3a125ed81b28e7`;
//! report `docs/reviews/REVIEW-W25-CHROOT-PIVOT.md`,
//! verdict **REVISE** -- 0c/0M/2m/2n + one integrator-window
//! union-loss). Every claim re-derived from the committed
//! carrier and source, independently of the impl lane's own
//! `r_w25_chroot_pivot` table.
//!
//!   * canonical log re-derived -- 89,942 lines, sha256
//!     c1126ff47d7eb9c8150889f917e106838e7ae36cb76375b2d164739c
//!     ba02ecf5, the whole `w25ch <stage>` mark chain verbatim
//!     at its own line numbers (:33239 -> :89932), the census
//!     fields all honest ones, zero `w25ch fail`, zero
//!     panic/BUG/Oops.
//!   * nr table re-derived -- uart.h binds 79 getcwd /
//!     80 chdir / 81 fchdir / 83 mkdir / 155 pivot_root /
//!     161 chroot / 166 umount / 217 getdents64, all verbatim
//!     vs the x86_64 uapi table; the kallsyms check on the
//!     committed bzImage's decompressed vmlinux holds (all
//!     `__x64_sys_*` present; `__x64_sys_umount2` absent --
//!     umount IS the flags-taking door on x86_64).
//!   * emit-after-check re-audited -- every `<stage>_ok`
//!     assignment precedes its `ch_stage_head` call in the
//!     persona (ini 361->363 ... umo 619->621); the `fail `
//!     token sits between prefix and stage so no stage
//!     needle can alias an abort mark.
//!   * field-exactness re-derived vs kernel semantics --
//!     `pvt self=-16 wit=-22 intra=0 oroot=1 wex=6`:
//!     self-pivot -EBUSY (new_root == caller's root mount),
//!     witness -EINVAL (the initramfs rootfs has no parent
//!     mount -- the switch_root-on-initramfs bound), the
//!     intra-jail pivot on the second tmpfs rc=0; `umo
//!     f0=0 det=-22 gone=-2`: post-pivot chroot_fs_refs moved
//!     every ref off the peeled jail tmpfs so flags-0 frees
//!     it outright, and MNT_DETACH on the already-unmounted
//!     path answers -EINVAL.
//!   * stage_span prov re-measured at the lane's own merge
//!     `9e1be955a` -- FEATURED union ELF (agent.ld-linked,
//!     readelf per-segment page-span + 16 stack + DDENV):
//!     146 PT_LOAD pages (120+15+11) = demand 163, band
//!     3888..4051 HELD -- reproduces the clause verbatim.
//!   * F-W25CP-REV-1 (m) -- pivot-actor misattribution:
//!     four surfaces narrate "the still-old-rooted witness
//!     performs the legal pivot" -- the carrier records the
//!     witness's pivot refused -EINVAL; the legal pivot is
//!     the PARENT's intra-jail pivot_root("/newroot",
//!     "/newroot/oldroot") rc=0 (the pin's own test comment
//!     at :296 states this correctly).
//!   * F-W25CP-REV-2 (m) -- umo verdict misnarration: five
//!     surfaces narrate "flags-0 refuses -EBUSY ... /
//!     MNT_DETACH frees the whole subtree" (with invented
//!     devtmpfs/proc children) -- the carrier records
//!     f0=0 det=-22: flag-0 freed cleanly, MNT_DETACH on the
//!     freed path refused -EINVAL.
//!   * F-W25CP-REV-3 (n) -- the TRACK-U row quotes the leg
//!     tail as `w4 run done exits=15764` -- the carrier
//!     verbatim is `w4 run done: exits=15764`; every sibling
//!     quote in the tracker keeps the colon.
//!   * F-W25CP-REV-4 (n) -- the lane sidecar's glossary says
//!     the persona's bytes were copied "to /jail/init" --
//!     the persona copies to `/jail/bin/init`
//!     (ch_cp("/init","/jail/bin/init",0755)).
//!   * F-W25CP-REV-5 (m, integrator-window union-loss) --
//!     the review cut `d55eb9a6b` does NOT build: the
//!     w25-fanotify merge resolution dropped 26 `}` closers
//!     across the two w25fn census scan sites (THR-fed arm
//!     :17031+:13, tail-flush mirror :22052+:13);
//!     `origin/feat/w25-fanotify` HEAD is balanced. The
//!     tip's stage_span prov can no longer be re-derived and
//!     every subsequent guest leg is build-blocked.
//!     Integrator-owned; reported with evidence, not fixed.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_chroot_pivot.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-chroot-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-chroot-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-chroot-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_CHROOT_PIVOT.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-chroot-pivot.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_chroot_pivot.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-CHROOT-PIVOT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-chroot-pivot.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-chroot-pivot/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-chroot-pivot/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-chroot-pivot/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-chroot-pivot/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-chroot-pivot/suite-failed-diff.txt";
    /// The impl merge on wave1/integration -- the tree the
    /// lane's own stage_span prov was measured on.
    const MERGE: &str = "9e1be955a183581e7a6842991a51ee0fde870a1a";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The 1-based line at `n` (empty string out of range).
    fn line_at(text: &str, n: usize) -> &str {
        text.lines().nth(n - 1).unwrap_or("")
    }

    /// Parse a signed `key=value` (the bound legs' rc fields
    /// carry the verbatim negatives).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// sha256 of a repo file via `git hash-object` on the
    /// working bytes -- the pin runs against the checked-out
    /// tree, which IS the reviewed commit at review time.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// The live `limit: N` out of the loader's stage_span
    /// mega-line (anchored on the `base: 3888` row -- the
    /// `stage_span: SlotSpan` phrase also sits in the
    /// struct declaration).
    fn live_stage_span_limit(loader: &str) -> u64 {
        let base = line_idx(loader, "base: 3888");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .and_then(|n| n.trim().parse().ok())
            })
            .next()
            .expect("no limit row after base: 3888")
    }

    // --- A. green re-derivation pins: every claim the
    //        review VERIFIED holds at the cut.

    /// The carrier log's identity and cleanliness re-derived
    /// from the committed bytes themselves.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 89_942, "carrier line count drifted");
        // The run's own provenance fields.
        for needle in ["exiting; teardown via SYS_PROCESS_EXIT"] {
            assert!(find(&log, needle) >= 1, "carrier missing {needle}");
        }
        // Negative space: no abort marks, no kernel faults.
        for bad in ["w25ch fail", "Kernel panic", "BUG:", "Oops"] {
            assert_eq!(find(&log, bad), 0, "carrier carries {bad}");
        }
        // The carrier sidecar records the invocation + the
        // iter-marker provenance.
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "mode=linux-guest-carrier",
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=c1126ff47d7eb9c8150889f917e106838e7ae36cb76375b2d164739cba02ecf5",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "carrier cmd missing {needle}");
        }
    }

    /// Every `w25ch <stage>` mark sits verbatim at the
    /// carrier line the TRACK-U row claims, in the persona's
    /// emit order: ini<set<chr<cwd<esc<prc<pvt<umo<all<census.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        for (line, frag) in [
            (33239usize, "w25ch ini mk=0 mnt=0 cpy=14632 ok=1"),
            (34348, "w25ch set pre=3 wit=374 ok=1"),
            (35340, "w25ch chr rc=0 cd=0 ok=1"),
            (36596, "w25ch cwd gcw=/ jonly=1 init=-2 ok=1"),
            (
                38292,
                "w25ch esc fd=0 gcw=(unreachable)/ saw=1 rel=4 dd=-2 ok=1",
            ),
            (39767, "w25ch prc wi=1 wj=0 wl=1 ki=0 kj=1 kb=1 ok=1"),
            (
                41397,
                "w25ch pvt self=-16 wit=-22 intra=0 oroot=1 wex=6 ok=1",
            ),
            (42631, "w25ch umo f0=0 det=-22 gone=-2 ok=1"),
            (44459, "w25ch all ini=1"),
            (89932, "w25ch done: ini=1"),
        ] {
            assert!(
                line_at(&log, line).contains(frag),
                "carrier :{line} does not carry {frag:?} verbatim"
            );
        }
        // Singletons: exactly one of each stage mark.
        for mark in [
            "w25ch ini ",
            "w25ch set ",
            "w25ch chr ",
            "w25ch cwd ",
            "w25ch esc ",
            "w25ch prc ",
            "w25ch pvt ",
            "w25ch umo ",
            "w25ch all ",
            "w25ch done: ",
        ] {
            assert_eq!(find(&log, mark), 1, "marker count wrong: {mark}");
        }
        // Wire order IS the causal proof -- byte positions
        // strictly ascending.
        let order = [
            "w25ch ini mk=",
            "w25ch set pre=",
            "w25ch chr rc=",
            "w25ch cwd gcw=",
            "w25ch esc fd=",
            "w25ch prc wi=",
            "w25ch pvt self=",
            "w25ch umo f0=",
            "w25ch all ini=",
            "w25ch done: ini=",
        ];
        let mut prev = 0usize;
        for needle in order {
            let pos = log.find(needle).expect("mark missing");
            assert!(pos > prev, "wire order broken at {needle}");
            prev = pos;
        }
    }

    /// The persona's emit-after-check discipline audited in
    /// source: every stage computes `<stage>_ok` BEFORE its
    /// `ch_stage_head` call, and the helper inserts `fail `
    /// between the prefix and the stage name -- an abort mark
    /// can never alias a stage needle, so the leg needs zero
    /// fail guards and none exist.
    #[test]
    fn emit_after_check_audit() {
        let init = read_anchor(INIT_C);
        // The helper's fail token sits between prefix and
        // stage.
        let helper = init.find("ch_stage_head(struct w25_ln").unwrap();
        let body = &init[helper..helper + 400];
        assert!(
            body.contains("\"fail \""),
            "ch_stage_head does not emit the fail token"
        );
        // Each stage: the verdict's own assignment precedes
        // its head call (the `{stage}_ok = <rhs>` verdict
        // lines, not the `= 0` decl block).
        for (stage, rhs) in [
            ("ini", "mk1"),
            ("set", "pre_fd"),
            ("chr", "rc"),
            ("cwd", "gcw"),
            ("esc", "e1"),
            ("prc", "g1"),
            ("pvt", "self"),
            ("umo", "gone"),
        ] {
            let ok_assign = init
                .find(&format!("{stage}_ok = {rhs}"))
                .unwrap_or_else(|| panic!("{stage}_ok verdict missing"));
            let head = init
                .find(&format!("ch_stage_head(&ln, {stage}_ok, \"{stage}\")"))
                .unwrap_or_else(|| panic!("{stage} head call missing"));
            assert!(ok_assign < head, "{stage}: emit precedes the verdict");
        }
        // The aggregate derives every field from a stage ok
        // -- no literal ok=1.
        let all = init.find("ini_ok && set_ok").unwrap();
        assert!(
            all < init.find("veridian-ldd guest: w25ch all ini=").unwrap(),
            "all line composes before the marks"
        );
        // Leg-side: zero fail-exclusion guards anywhere.
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("contains(\"w25ch fail").count(),
            0,
            "a w25ch fail guard would be dead code"
        );
    }

    /// The lane-local uart header binds exactly the x86_64
    /// uapi numbers: 79/80/81/83/155/161/166/217 -- and 166 is
    /// umount(2), the flags-taking door (x86_64 has no
    /// __NR_umount2 entry point: the payload vmlinux carries
    /// __x64_sys_umount, not __x64_sys_umount2 -- evidence
    /// log).
    #[test]
    fn nr_table_uapi_verbatim() {
        let uart = read_anchor(UART_H);
        for (name, nr) in [
            ("W25_SYS_getcwd", "79"),
            ("W25_SYS_chdir", "80"),
            ("W25_SYS_fchdir", "81"),
            ("W25_SYS_mkdir", "83"),
            ("W25_SYS_pivot_root", "155"),
            ("W25_SYS_chroot", "161"),
            ("W25_SYS_umount", "166"),
            ("W25_SYS_getdents64", "217"),
        ] {
            assert!(
                uart.lines()
                    .any(|l| l.contains(name) && l.trim_end().ends_with(nr)),
                "uart header missing {name} {nr}"
            );
        }
        // The shared door is byte-frozen and carries none of
        // this lane's nrs.
        let shared = read_anchor(SHARED_H);
        for absent in [
            "W25_SYS_chroot",
            "W25_SYS_pivot_root",
            "W25_SYS_getcwd",
            "W25_SYS_fchdir",
            "W25_SYS_getdents64",
        ] {
            assert!(
                !shared.contains(absent),
                "shared door must not carry {absent}"
            );
        }
    }

    /// Field-exactness: the pivot verdicts and the umount
    /// verdicts decode to the kernel's real semantics --
    /// self-pivot -EBUSY, witness -EINVAL (no parent mount on
    /// initramfs), intra-jail rc=0; flags-0 frees rc=0,
    /// MNT_DETACH on the freed path -EINVAL, post-umount
    /// opens -ENOENT.
    #[test]
    fn pivot_umount_verdicts_decode() {
        let log = read_anchor(LOG);
        let pvt = log
            .lines()
            .find(|l| l.contains("w25ch pvt self="))
            .unwrap_or("");
        assert_eq!(sfield(pvt, "self="), -16, "self-pivot not -EBUSY: {pvt}");
        assert_eq!(sfield(pvt, "wit="), -22, "witness pivot not -EINVAL: {pvt}");
        assert_eq!(sfield(pvt, "intra="), 0, "intra-jail pivot not 0: {pvt}");
        assert_eq!(sfield(pvt, "oroot="), 1, "old root invisible: {pvt}");
        assert_eq!(sfield(pvt, "wex="), 6, "witness exit mark wrong: {pvt}");
        let umo = log
            .lines()
            .find(|l| l.contains("w25ch umo f0="))
            .unwrap_or("");
        assert_eq!(sfield(umo, "f0="), 0, "flag-0 umount not rc=0: {umo}");
        assert_eq!(sfield(umo, "det="), -22, "MNT_DETACH not -EINVAL: {umo}");
        assert_eq!(sfield(umo, "gone="), -2, "old root not gone: {umo}");
        // The aggregate: every stage verdict held.
        let all = log
            .lines()
            .find(|l| l.contains("w25ch all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "set=", "chr=", "cwd=", "esc=", "prc=", "pvt=", "umo=", "ok=",
        ] {
            assert_eq!(sfield(all, name), 1, "all field {name} != 1: {all}");
        }
    }

    /// The `w25ch done` census fields all parse to 1 -- the
    /// honest per-stage tally matching the raw mark counts --
    /// and the done line rides after `w25sd done` in the leg
    /// print order.
    #[test]
    fn census_discipline_honest() {
        let log = read_anchor(LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25ch done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "set=", "chr=", "cwd=", "esc=", "prc=", "pvt=", "umo=", "all=",
        ] {
            assert_eq!(sfield(line, name), 1, "census {name} != 1: {line}");
        }
        // Both counting arms exist in the leg (THR-fed +
        // tail-flush mirror), nine scans each.
        let leg = read_anchor(LEG_RS);
        for counter in [
            "w25ch_ini += 1",
            "w25ch_set += 1",
            "w25ch_chr += 1",
            "w25ch_cwd += 1",
            "w25ch_esc += 1",
            "w25ch_prc += 1",
            "w25ch_pvt += 1",
            "w25ch_umo += 1",
            "w25ch_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        assert!(
            leg.find("w25sd done:").unwrap() < leg.find("w25ch done:").unwrap(),
            "w25ch done print must ride after w25sd"
        );
    }

    /// The stage_span prov entry: the w25-chroot-pivot clause
    /// sits in the loader's mega-line and names the measured
    /// demand this review re-derived at `9e1be955a` -- 146
    /// PT_LOAD (120+15+11) + 16 stack + DDENV = 163, band
    /// 3888..4051 HELD. The live limit literal is >= 4051:
    /// sanctioned re-aim supersessions may only grow the armed
    /// band (w25-timerfd's re-aim moved it to 4052), never
    /// below this lane's claim. (At the review cut the
    /// tip-level union was unbuildable -- F-W25CP-REV-5; the
    /// timerfd landing restored the braces and its own prov
    /// clause discloses the repair.)
    #[test]
    fn stage_span_band_holds() {
        let loader = read_anchor(LOADER_RS);
        let at = loader
            .find("Re-aim (w25-chroot-pivot")
            .expect("w25-chroot-pivot prov clause missing");
        let clause = &loader[at..at + 600];
        for needle in [
            "146 PT_LOAD pages (120+15+11)",
            "demand 163",
            "band 3888..4051 HELD",
            "fence headroom 4051..4096",
        ] {
            assert!(clause.contains(needle), "prov clause missing {needle}");
        }
        assert!(
            live_stage_span_limit(&loader) >= 4051,
            "live limit regressed below the chroot band"
        );
    }

    /// The impl lane's surfaces all exist and carry the
    /// claimed fields: pin module with the nine tests, the
    /// doc's mechanism terms, the sidecar's invocation, the
    /// pack script's newc cpio framing, and the persona's
    /// syscall/skeleton wiring.
    #[test]
    fn impl_surface_intact() {
        let pins = read_anchor(IMPL_PIN);
        for needle in [
            "machinery_intact_at_tip",
            "guest_init_wired",
            "carrier_log_chroot_pivot_proof",
            "census_honest",
            "stage_span_reaimed",
            "docs_hold_mechanism",
            "sidecar_holds_invocation",
            "lane_bookkeeping",
            "scope_zero_frozen_bytes",
        ] {
            assert!(pins.contains(needle), "impl pin missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25ch all",
            "switch_root",
            "MNT_DETACH",
            "(unreachable)",
            "f0=0",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let cmd = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-chroot-pivot",
            "run-w3-linux-guest-r2.sh",
            "carrier-release.host-smp1-m768.log",
            "VERDICT",
        ] {
            assert!(cmd.contains(needle), "sidecar missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-chroot-initramfs", "070701", "TRAILER!!!", "-nostdlib"] {
            assert!(pack.contains(needle), "pack missing {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_chroot(\"/jail\")",
            "w25_pivot_root(\"/\", \"/oldroot\")",
            "w25_pivot_root(\"/jail\", \"/jail/oldroot\")",
            "w25_pivot_root(\"/newroot\", \"/newroot/oldroot\")",
            "w25_umount(\"/oldroot\", 0)",
            "w25_umount(\"/oldroot\", W25_MNT_DETACH)",
            "ch_cp(\"/init\", \"/jail/bin/init\"",
            "w25_exit_group(6)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
    }

    /// Merge scope: the lane's production delta touched
    /// exactly the declared surface set -- zero kernel/src,
    /// shared, libveridian bytes; init only at the loader.rs
    /// prov line; the leg census arms under the vmm_smoke
    /// test domain.
    #[test]
    fn impl_merge_scope() {
        let touched = git_out(&["diff", "--name-only", &format!("{MERGE}^1..{MERGE}")]);
        let allowed = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_CHROOT_PIVOT.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-chroot-pivot.cmd.txt",
            "kernel/logs/w25-chroot-pivot/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-chroot-pivot/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_chroot_pivot.rs",
            "tools/linux-guest/pack-w25-chroot-initramfs.sh",
            "tools/linux-guest/src/w25-chroot-init.c",
            "tools/linux-guest/src/w25-chroot-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let mut files: Vec<&str> = touched.lines().collect();
        files.sort_unstable();
        let mut want: Vec<&str> = allowed.to_vec();
        want.sort_unstable();
        assert_eq!(
            files, want,
            "merge scope drifted from the declared surface set"
        );
    }

    /// Lane bookkeeping at tip: TRACK-U impl row singleton,
    /// lib.rs carries all three admits, gitignore negation
    /// pair singletons, carrier + cmd + sidecar + doc exist
    /// and are US-ASCII.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        let rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-chroot-pivot |"))
            .collect();
        assert_eq!(rows.len(), 1, "impl row not singleton");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_chroot_pivot\"",
            "\"| w25-chroot-pivot |\"",
            "pub mod r_w25_chroot_pivot;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        assert_eq!(
            gi.matches("!kernel/logs/w25-chroot-pivot/**/*.log").count(),
            1
        );
        assert_eq!(
            gi.matches("!kernel/logs/w25-chroot-pivot/**/*.txt").count(),
            1
        );
        for f in [
            IMPL_PIN,
            LANE_DOC,
            LANE_SIDECAR,
            LOG,
            LOG_CMD,
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(anchor_path(f).exists(), "missing {f}");
        }
        for f in [IMPL_PIN, LANE_DOC, LANE_SIDECAR, INIT_C, UART_H, PACK_SH] {
            let p = anchor_path(f);
            let bytes = std::fs::read(&p).expect("read");
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-US-ASCII byte in {f}"
            );
        }
    }

    /// Review bookkeeping: this pin module's own admits --
    /// the END decl (or its successor hatch), the sorted
    /// MODS insert, the pair-adjacent ROWS insert, the
    /// singleton TRACK-U rev row after the impl row, the
    /// gitignore negations, US-ASCII on every authored file,
    /// and the evidence files on disk.
    #[test]
    fn review_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_chroot_pivot;"
                || successor_admits(last_mod.trim()),
            "r_rev_w25_chroot_pivot must be the lib.rs END decl \
             or a successor"
        );
        assert!(lib.contains("\"r_rev_w25_chroot_pivot\""));
        assert!(lib.contains("\"| w25-chroot-pivot-rev |\""));
        let tracker = read_anchor(TRACKER);
        let rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-chroot-pivot-rev |"))
            .collect();
        assert_eq!(rows.len(), 1, "rev row not singleton");
        let rev_pos = tracker.find("| w25-chroot-pivot-rev |").unwrap();
        let impl_pos = tracker.find("| w25-chroot-pivot |").unwrap();
        assert!(rev_pos > impl_pos, "rev row must follow the impl row");
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-chroot-pivot/**/*.log"),
            "gitignore missing .log negation"
        );
        assert!(
            gi.contains("!kernel/logs/rev-w25-chroot-pivot/**/*.txt"),
            "gitignore missing .txt negation"
        );
        for f in [SELF_RS, REVIEW_DOC, SIDECAR, EVIDENCE, AUDIT, DIFF] {
            let p = anchor_path(f);
            assert!(p.exists(), "missing authored file {f}");
            let bytes = std::fs::read(&p).expect("read authored file");
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-US-ASCII byte in {f}"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25CP-REV-1",
            "F-W25CP-REV-2",
            "F-W25CP-REV-3",
            "F-W25CP-REV-4",
            "F-W25CP-REV-5",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // --- B. defect pins: assert the FIXED states.
    //        Expected-red until corr/integrator heals land.

    /// F-W25CP-REV-1 (m): the narrative surfaces misattribute
    /// the legal pivot to the still-old-rooted witness --
    /// `init.c`'s protocol comment ("'p' performs the legal
    /// pivot"), the impl pin's header ("the still-old-rooted
    /// witness performs the legal pivot on the SHARED mount
    /// namespace (the switch_root shape)") + test comment
    /// ("the witness's legal pivot second"), and the leg's
    /// census comment ("the still-old-rooted witness's legal
    /// pivot"). The carrier records `wit=-22` -- the
    /// witness's pivot_root("/jail","/jail/oldroot") was
    /// REFUSED -EINVAL (initramfs rootfs has no parent
    /// mount); the pivot that succeeded is the PARENT's
    /// intra-jail pivot_root("/newroot","/newroot/oldroot")
    /// rc=0. The pin file itself already names the true
    /// actor at :296 -- the narrations contradict their own
    /// assertions. FIXED: no surface calls the witness's
    /// pivot legal; the parent owns the rc=0.
    #[test]
    fn defect_m_w25cp_rev1_pivot_actor() {
        let init = read_anchor(INIT_C);
        assert!(
            !init.contains("performs the legal pivot"),
            "init.c still calls the witness's refused pivot legal"
        );
        let pins = read_anchor(IMPL_PIN);
        assert!(
            !pins.contains("still-old-rooted witness performs the"),
            "pin header still calls the witness's pivot legal"
        );
        assert!(
            !pins.contains("witness's legal pivot second"),
            "pin test comment still calls the witness's pivot legal"
        );
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("witness's legal pivot"),
            "leg census comment still calls the witness's pivot legal"
        );
        // Re-anchor: the truth the fix must preserve -- the
        // witness's pivot is the -EINVAL refusal, the
        // parent's intra-jail pivot is the rc=0.
        assert!(init.contains("w25_pivot_root(\"/jail\", \"/jail/oldroot\")"));
        assert!(init.contains("w25_pivot_root(\"/newroot\", \"/newroot/oldroot\")"));
    }

    /// F-W25CP-REV-2 (m): the narrative surfaces mis-state
    /// the umount verdicts -- pin header ("flags-0 refuses
    /// -EBUSY verbatim (the peeled rootfs still carries
    /// devtmpfs/proc children), MNT_DETACH frees the whole
    /// subtree"), init.c header ("EBUSY where the peeled
    /// tree still carries children; MNT_DETACH frees the
    /// subtree") + stage comment ("flags-0 verbatim
    /// refusal"), uart.h table ("EBUSY while the peeled
    /// tree still carries children); MNT_DETACH frees the
    /// whole subtree"), leg comment ("the flag-0 refusal
    /// plus the MNT_DETACH free"). The carrier records
    /// `umo f0=0 det=-22`: flags-0 freed the peeled jail
    /// tmpfs outright (post-pivot chroot_fs_refs left zero
    /// refs and the tree carried no mounted children -- the
    /// /jail/proc entry was a bare mountpoint dir), and
    /// MNT_DETACH on the already-unmounted path answered
    /// -EINVAL. The devtmpfs/proc "children" were never
    /// mounted in the jail. FIXED: no surface narrates the
    /// flag-0 -EBUSY refusal or the MNT_DETACH free.
    #[test]
    fn defect_m_w25cp_rev2_umo_narration() {
        let pins = read_anchor(IMPL_PIN);
        assert!(
            !pins.contains("flags-0 refuses -EBUSY"),
            "pin header still narrates the flag-0 -EBUSY refusal"
        );
        assert!(
            !pins.contains("devtmpfs/proc children"),
            "pin header still invents devtmpfs/proc children"
        );
        let init = read_anchor(INIT_C);
        assert!(
            !init.contains("EBUSY where the peeled tree still carries"),
            "init.c header still narrates the flag-0 -EBUSY case"
        );
        assert!(
            !init.contains("MNT_DETACH frees the subtree"),
            "init.c header still claims MNT_DETACH freed the tree"
        );
        assert!(
            !init.contains("flags-0 verbatim refusal"),
            "init.c stage comment still calls flag-0 a refusal"
        );
        let uart = read_anchor(UART_H);
        assert!(
            !uart.contains("EBUSY while the peeled tree"),
            "uart table still narrates the flag-0 -EBUSY case"
        );
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("flag-0 refusal plus the"),
            "leg census comment still calls flag-0 a refusal"
        );
        // Re-anchor: the recorded truth the fix must not
        // touch -- f0=0 det=-22 gone=-2 verbatim in the
        // carrier.
        let log = read_anchor(LOG);
        assert!(
            line_at(&log, 42631).contains("w25ch umo f0=0 det=-22 gone=-2 ok=1"),
            "carrier umo line drifted"
        );
    }

    /// F-W25CP-REV-3 (n): the TRACK-U `| w25-chroot-pivot |`
    /// row quotes the leg's tail mark as `w4 run done
    /// exits=15764` -- the carrier prints `w4 run done:
    /// exits=15764` verbatim (:89857), and every sibling
    /// `w4 run done` quote in the tracker carries the colon.
    /// FIXED: the row's quote restores the colon.
    #[test]
    fn defect_n_w25cp_rev3_tracku_run_done_colon() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.trim_start().starts_with("| w25-chroot-pivot |"))
            .expect("impl row");
        assert!(
            !row.contains("`w4 run done exits=15764`"),
            "TRACK-U row still drops the verbatim colon"
        );
        assert!(
            row.contains("`w4 run done: exits=15764`"),
            "TRACK-U row must quote the carrier verbatim (with colon)"
        );
        // Re-anchor: the carrier's own spelling.
        let log = read_anchor(LOG);
        assert!(line_at(&log, 89857).contains("w4 run done: exits=15764"));
    }

    /// F-W25CP-REV-4 (n): the lane sidecar's glossary says
    /// "the persona's own bytes copied to /jail/init" -- the
    /// persona copies to `/jail/bin/init`
    /// (ch_cp("/init","/jail/bin/init",0755); `/jail/bin` is
    /// one of the skeleton mkdirs). FIXED: the sidecar names
    /// the real destination.
    #[test]
    fn defect_n_w25cp_rev4_sidecar_jail_path() {
        let cmd = read_anchor(LANE_SIDECAR);
        assert!(
            !cmd.contains("to /jail/init"),
            "sidecar still names /jail/init as the copy target"
        );
        assert!(
            cmd.contains("/jail/bin/init"),
            "sidecar must name the real /jail/bin/init target"
        );
        // Re-anchor: the persona's own copy call.
        let init = read_anchor(INIT_C);
        assert!(init.contains("ch_cp(\"/init\", \"/jail/bin/init\""));
    }

    /// F-W25CP-REV-5 (m, integrator-window union-loss): the
    /// review cut `d55eb9a6b` does not compile -- the
    /// w25-fanotify merge resolution dropped the `}` closer
    /// on every `if uart.line(...).contains("w25fn <stage> ")`
    /// arm in BOTH scan sites (13 open braces each at the
    /// THR-fed arm ~:17031 and the tail-flush mirror
    /// ~:22052; `cargo build -p vmm_smoke` reports "unclosed
    /// delimiter"; `origin/feat/w25-fanotify` HEAD is
    /// brace-balanced, so the lane authored it correctly and
    /// the merge ate the closers). The consequence is
    /// structural: the tip cannot produce the FEATURED union
    /// ELF, so the two newest stage_span prov clauses
    /// ("re-measured on this tree") are unverifiable at the
    /// cut and every subsequent guest leg is build-blocked.
    /// FIXED: every w25fn arm closes -- the post-fix shape
    /// mirrors the w25ch blocks: `<ctr> += 1;` followed by a
    /// `}` at the arm's own indent before the next `if`.
    /// POST-MERGE NOTE: healed in the integration window by
    /// w25-timerfd's landing (its prov clause discloses the
    /// resolve-side repair verbatim), so this pin reads green
    /// on the merged tree -- it was red at the review cut.
    #[test]
    fn defect_m_w25cp_rev5_w25fn_arm_braces() {
        let leg = read_anchor(LEG_RS);
        // THR-fed arm (40-col indent) and tail-flush mirror
        // (8-col indent): each of the thirteen `w25fn_* += 1`
        // statements is followed by a `}` line at the arm's
        // indent in the FIXED state.
        for ctr in [
            "w25fn_ini",
            "w25fn_fni",
            "w25fn_eno",
            "w25fn_fil",
            "w25fn_inv",
            "w25fn_mrk",
            "w25fn_wr",
            "w25fn_rd",
            "w25fn_ign",
            "w25fn_rmv",
            "w25fn_unq",
            "w25fn_ega",
            "w25fn_all",
        ] {
            let thr = format!("{} += 1;\n                                        }}", ctr);
            let tail = format!("{} += 1;\n        }}", ctr);
            assert!(
                leg.contains(&thr) || leg.contains(&tail),
                "w25fn arm {ctr} still missing its closing brace"
            );
        }
        // Re-anchor: the counters themselves still exist at
        // both sites (the fix must not delete the arms).
        assert_eq!(leg.matches("w25fn_all += 1").count(), 2);
    }
}
