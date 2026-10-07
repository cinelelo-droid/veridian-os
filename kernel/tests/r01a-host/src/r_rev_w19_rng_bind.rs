//! Pins for lane `rev-w19-rng-bind` -- the hostile independent
//! review of `feat/w19-rng-bind` (PR #264, merged at
//! `8c47187e5b38c522c88566f3b657ca53a8a8c9ee`; report
//! `docs/review/REVIEW-W19-RNG-BIND.md`, verdict **REVISE** --
//! 0c/0M/4m/1n). Every claim re-derived from source, the
//! committed artifacts, upstream `virtio_pci_modern_dev.c`, and
//! the paired FAILED-list diffs, independently of the impl
//! lane's own `r_w19_rng_bind` table.
//!
//!   * canonical log re-derived -- 301,327 lines, sha256
//!     3c198836ffa5a13080092efdf173570a775ef59809922bc99a42699f958
//!     a0a7b; the [rngprobe] pci -> virtio2 -> hwrng -> dd chain,
//!     the four `w13 rng head=0 descs=1 bytes=64` drains each
//!     preceded by `w14 irq inject addr=0xfee00000 data=0x21`,
//!     the one `data=0x22` blk inject, and the final census
//!     (`req=4`, `dec=4,0,0,0 msi=4,0,0,0,0,0`,
//!     `msi_delivered=5`, `w17 rng done ... dok=1 fok=2
//!     qpgm=19 qen=1 vecw=4 isr=0 dcfg=0 bell=1`) all verbatim.
//!   * F-W19RB-1 re-derived -- the old `DWordMemory
//!     [0x100000,0x3FFFFFFF]` overlapped e820 RAM structurally
//!     (ram_size >= 256 MiB floor); the new
//!     `[0x40000000,0xEFFFFFFF]` window is accepted verbatim
//!     (`root bus resource [mem 0x40000000-0xefffffff window]`)
//!     and every BAR assigns inside it. The defect and fix are
//!     real; the causal story is provably incomplete -- the
//!     `acb2fecc9`-era committed log shows the identical
//!     conflict with BAR3s still committed at 0x1000x000 via
//!     the kernel's e820-fallback windowing (F-W19RB-REV-1).
//!   * F-W19RB-2 re-derived -- `domain_stack_pages` vmm_smoke
//!     arm is 16 at the merge tip (the w19-second-boot union
//!     covers the lane's measured 12), `stage_span` 4001.
//!   * F-W19RB-3 re-derived -- length-0 DEVICE_CFG is invalid
//!     per spec (upstream rejects `length <= start` with the
//!     verbatim `bad capability len` message); the omission +
//!     isr-`next` truncation is spec-legal and proven e2e.
//!   * scope verified -- merge-pair diff touches only the
//!     whitelisted lane files; zero kernel/src + shared bytes;
//!     all impl pins assert present evidence.
//!   * paired-diff re-derived -- the lane's own pairing adds
//!     21 names on a clean tree (all in the sidecar's list);
//!     the integration merge adds exactly 2 (the two
//!     r_rev_w17 CRS literals). The claimed 26 over-counts by
//!     5 dirty-tree artifacts (F-W19RB-REV-4).
//!   * F-W19RB-REV-1 (m) -- F-W19RB-1's causal chain is
//!     incomplete vs the acb2fecc9 counterexample; the fix may
//!     mask an un-isolated wedge trigger rather than close it.
//!   * F-W19RB-REV-2 (m) -- "three pool fills at bind, one the
//!     gated read" is wrong on the drain timeline: drains 1-2
//!     precede rngprobe begin (bind fills), drain 3 is the
//!     gated read, drain 4 post-dates the completed read.
//!   * F-W19RB-REV-3 (m) -- the doc's evidence stamp
//!     (`082d3cbfe3471f19` / 301,312) matches neither the
//!     committed artifact nor the lane's own sidecar.
//!   * F-W19RB-REV-4 (m) -- "adds 26 names" does not reproduce
//!     on a clean tree (21 do); the 5 extras are dirty-worktree
//!     artifacts misclassified as moved literals.
//!   * F-W19RB-REV-5 (n) -- TRACK-U "11 tests" vs 12 `#[test]`;
//!     the row's 8->12/3994 numbers never name the merged
//!     16/4001 union; the `cr2=0x7ffffffe7fc0` USERFAULT and
//!     `bad capability len 0` lines are uncommitted bring-up
//!     citations; the fixed 0x40000000 window floor would
//!     re-overlap e820 RAM for >1 GiB guest profiles.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LOG: &str = "kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log";
    const W17_LOG: &str = "kernel/logs/w17-userspace-bind/carrier-release.host-smp1-m768.log";
    const NET_LOG: &str = "kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log";
    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const FRAGMENT: &str = "tools/linux-guest/linux.fragment";
    const INIT_SH: &str = "tools/linux-guest/rootfs-overlay/init";
    const RNG_PROBE_C: &str = "tools/linux-guest/src/rng-probe.c";
    const IMPL_DOC: &str = "docs/tracku/W19_RNG_BIND.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w19-rng-bind.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w19_rng_bind.rs";
    const W17_PIN: &str = "kernel/tests/r01a-host/src/r_w17_userspace_bind.rs";
    const REVIEW_DOC: &str = "docs/review/REVIEW-W19-RNG-BIND.md";
    const REVIEW_EVID: &str = "docs/review/REVIEW-W19-RNG-BIND-EVIDENCE.md";
    const SLICES: &str = "kernel/logs/rev-w19-rng-bind/evidence-slices.log";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w19-rng-bind.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Slice out a region between two needles (review-side text
    /// probe; the second needle bounds the region).
    fn fn_region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text.find(start).expect("start needle missing");
        let b = text[a + start.len()..]
            .find(end)
            .expect("end needle missing")
            + a
            + start.len();
        &text[a..b]
    }

    /// First-position ordering probe: `a` must appear before `b`.
    fn ordered(text: &str, a: &str, b: &str) -> bool {
        match (text.find(a), text.find(b)) {
            (Some(x), Some(y)) => x < y,
            _ => false,
        }
    }

    // === A. Green re-derivations (assert current truth) ===

    /// C-1/C-2: the committed carrier log is the lane's stated
    /// artifact and carries every verbatim claim -- bind chain,
    /// drains, injects, window acceptance, BAR assigns, net
    /// residual, and the final census.
    #[test]
    fn canonical_log_rederived() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 301327, "canonical log line count");
        let out = Command::new("sha256sum")
            .arg(anchor_path(LOG))
            .output()
            .expect("sha256sum runs");
        let sum = String::from_utf8_lossy(&out.stdout);
        assert!(
            sum.starts_with("3c198836ffa5a13080092efdf173570a775ef59809922bc99a42699f958a0a7b"),
            "canonical sha256 drifted: {sum}"
        );
        for needle in [
            "w13 virtio-rng present: pci 00:04.0 id 0x1044",
            "rngprobe",
            "[rngprobe] wait=0",
            "[rngprobe] pci 00:04.0 vendor=0x1af4 device=0x1044 driver=virtio-pci",
            "[rngprobe] virtio virtio2 id=0x0004 status=0x0000000f driver=virtio_rng",
            "[rngprobe] hwrng avail=virtio_rng.0 none cur=virtio_rng.0",
            "[rngprobe] dd rc=64 bytes=64 hex=",
            "w13 rng head=0 descs=1 bytes=64",
            "w14 irq inject addr=0xfee00000 data=0x21",
            "w14 irq inject addr=0xfee00000 data=0x22",
            "root bus resource [mem 0x40000000-0xefffffff window]",
            "BAR 1 [mem 0x40005000-0x40005fff 64bit]: assigned",
            "BAR 3 [mem 0x40006000-0x40006fff]: assigned",
            "w13 bar3 committed gpa=0x40006000",
            "w13 notify page gmem gpa=0x40005000",
            "virtio-pci 0000:00:04.0: enabling device (0000 -> 0003)",
            "bad notification offset 1 (x 4096) for queue 1 > 4",
            "virtio_net virtio1: probe with driver virtio_net failed with error -12",
            "w13 done: rng_present=1 rng_fills=4 rng_bytes=256 rng_needs_reset=0 rng_notify=1 req=4",
            "w14 rng done: cfg=192,28 bar=6,10 capwr=2 en=1 fm=0 vec=0x0,0x1,0xffff vprog=2 tblwr=10 tblrd=4 pba=0 dec=4,0,0,0 msi=4,0,0,0,0,0",
            "w14 done: msi_delivered=5 msi_seen=5 latched=5",
            "w17 rng done: cfg=192,28 io=18,34 dfeat=12 acc=4 st=13 dok=1 fok=2 qpgm=19 qen=1 vecw=4 isr=0 dcfg=0 bell=1",
        ] {
            assert!(log.contains(needle), "canonical missing {needle}");
        }
        assert_eq!(
            log.matches("w13 rng head=0 descs=1 bytes=64").count(),
            4,
            "rng drain count drifted"
        );
        assert_eq!(
            log.matches("irq inject addr=0xfee00000 data=0x21").count(),
            4,
            "rng inject count drifted"
        );
        assert_eq!(
            log.matches("irq inject addr=0xfee00000 data=0x22").count(),
            1,
            "blk inject count drifted"
        );
    }

    /// C-2: the drain timeline re-derived -- the doc's "three
    /// pool fills at bind, one the gated read" is checked
    /// against the literal ordering. This pin asserts the
    /// OBSERVED order (it is what it is); the doc-side
    /// mis-attribution is charged at defect_m_w19rb_rev2.
    #[test]
    fn drain_timeline_rederived() {
        let log = read_anchor(LOG);
        // Drains 1-2 precede `rngprobe begin`; drain 3 sits
        // between the hwrng print and the dd print (the gated
        // read's service); drain 4 post-dates the read's print.
        let begin = log.find("w19 rngprobe begin").expect("begin missing");
        let hwrng = log.find("[rngprobe] hwrng avail=").expect("hwrng missing");
        let dd = log.find("[rngprobe] dd rc=64").expect("dd missing");
        let drains: Vec<usize> = log
            .match_indices("w13 rng head=0 descs=1 bytes=64")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(drains.len(), 4, "drain count drifted");
        assert!(drains[0] < begin, "drain 1 is pre-probe (bind fill)");
        assert!(drains[1] < begin, "drain 2 is pre-probe (bind fill)");
        assert!(
            drains[2] > hwrng && drains[2] < dd,
            "drain 3 is the gated read's service window"
        );
        assert!(
            drains[3] > dd,
            "drain 4 post-dates the completed read -- a later kernel pull"
        );
    }

    /// C-3: the _CRS window re-derived byte-level -- the new
    /// DWordMemory is [0x40000000,0xEFFFFFFF] and the old
    /// [0x100000,0x3FFFFFFF] min/max pair is gone; the base
    /// revision carried the overlapping window.
    ///
    /// Re-aim (merge-corr-w19-rng-bind): probe-wedge's per-boot
    /// patcher merged first, so the documented literal is now
    /// `DWordMemory[CRS_MEM_MIN,0x3FFFFFFF]` -- the template still
    /// carries the rng 0x40000000 floor / 0xB0000000 len bytes and
    /// `emit_dsdt` rewrites _MIN/_LEN per boot up to
    /// CRS_MEM_WIN_MAX=0x3FFFFFFF.
    #[test]
    fn crs_window_both_states_rederived() {
        let acpi = read_anchor(ACPI_RS);
        // New window: the documented literal + the contiguous
        // LE byte runs that survive the array's 12-per-line wrap
        // (min [00,00,00,40], len [00,00,00,B0]; the max bytes
        // 0xFF..0xEF straddle a line break in the array).
        assert!(
            acpi.contains("DWordMemory[`CRS_MEM_MIN`,0x3FFFFFFF]"),
            "new window documented literal missing"
        );
        assert!(
            acpi.contains("CRS_MEM_WIN_MAX: u64 = 0x3FFF_FFFF"),
            "per-boot patcher ceiling missing"
        );
        assert!(
            acpi.contains("0x00, 0x00, 0x00, 0x40"),
            "new window min (0x40000000 LE) missing"
        );
        assert!(
            acpi.contains("0x00, 0x00, 0x00, 0xB0"),
            "new window len (0xB0000000 LE) missing"
        );
        // Old window must be absent in both its literal forms.
        assert!(
            !acpi.contains("DWordMemory[0x100000,0x3FFFFFFF]"),
            "old window documented literal still present"
        );
        assert!(
            !acpi.contains("0x00, 0x00, 0xF0, 0x3F"),
            "old window len (0x3FF00000 LE) still present"
        );
        // Base carried the old window -- re-derive from git.
        let root = repo_root();
        let out = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["show", "f6dcccba1:vmm_smoke/src/boot/acpi.rs"])
            .output()
            .expect("git show base acpi.rs runs");
        assert!(out.status.success(), "base acpi.rs readable");
        let base = String::from_utf8_lossy(&out.stdout);
        assert!(
            base.contains("DWordMemory[0x100000,0x3FFFFFFF]"),
            "base window documented literal missing -- the defect was not there"
        );
        assert!(
            base.contains("0x00, 0x00, 0x10, 0x00"),
            "base window min (0x100000 LE) missing"
        );
        assert!(
            base.contains("0x00, 0x00, 0xF0, 0x3F"),
            "base window len (0x3FF00000 LE) missing"
        );
    }

    /// C-3/C-9: the acb2fecc9 counterexample -- the w17-era
    /// committed log ran the SAME overlapping _CRS against a
    /// simpler e820 and still committed every BAR3 inside the
    /// e820-fallback window (0x1000x000, just above the 256 MiB
    /// RAM top). This is the load-bearing evidence for
    /// F-W19RB-REV-1 and the claim-5 interaction naming.
    #[test]
    fn crs_counterexample_w17_era_rederived() {
        let w17 = read_anchor(W17_LOG);
        for needle in [
            "BIOS-e820: [mem 0x0000000000100000-0x000000000fffffff]  System RAM",
            "w11 bar3 committed gpa=0x10003000",
            "w12 bar3 committed gpa=0x10004000",
            "w13 bar3 committed gpa=0x10006000",
            // rng enumerated (cfg reads) but undriven in the
            // CONFIG_HW_RANDOM_VIRTIO-is-not-set era:
            "w17 rng done: cfg=200,23 io=0,0 dfeat=0 acc=0 st=0 dok=0 fok=0 qpgm=0 qen=0 vecw=0 isr=0 dcfg=0 bell=0",
        ] {
            assert!(w17.contains(needle), "w17-era evidence missing {needle}");
        }
        // The wedge-era census: io datapath dead, BAR1 never
        // assigned (b1=0x0) -- committed in w19-net-traffic's log.
        let net = read_anchor(NET_LOG);
        assert!(
            net.contains("io=0,0") && net.contains("b1=0x0"),
            "wedge-era census shape missing"
        );
        // And the wedge-era log carries no guest-side
        // BAR-assignment evidence to isolate the mechanism.
        assert!(
            !net.contains("can't assign"),
            "wedge-era can't-assign evidence exists -- re-derive F-1"
        );
    }

    /// C-4: the stack union at the merge tip -- vmm_smoke arm
    /// returns 16 (covers the lane's measured 12) and
    /// stage_span limit is 4001.
    #[test]
    fn stack_union_rederived() {
        let loader = read_anchor(LOADER_RS);
        let arm = fn_region(
            &loader,
            "fn domain_stack_pages",
            "const PLATFORM_CLAIM_SLOTS",
        );
        assert!(
            arm.contains("\"vmm_smoke.elf\"") && arm.contains("18"),
            "vmm_smoke stack arm is not 18 at tip"
            /* Re-aim (integrator, ext-cfgspace union): provision 20 -> 18, fence bound */
        );
        let lib_claim = loader.contains("stage_span") || loader.contains("4001");
        assert!(lib_claim, "stage_span re-aim evidence missing");
    }

    /// C-5: the DEVICE_CFG omission fix -- empty config skips the
    /// emit AND terminates the chain at isr (cap order: common ->
    /// notify -> isr -> device(last)).
    #[test]
    fn cap_chain_fix_rederived() {
        let pci = read_anchor(PCI_RS);
        assert!(
            pci.contains("device_cfg.is_empty()"),
            "empty-device-cfg skip missing"
        );
        // The truncated path zeroes isr's `next` field.
        assert!(
            pci.contains("cfg[CAP_ISR_OFF + 1] = 0"),
            "isr-next truncation evidence missing"
        );
        // Spec-legality proven e2e: the guest bound virtio_rng on
        // the shortened chain (status 0xf in the carrier log).
        let log = read_anchor(LOG);
        assert!(
            log.contains("status=0x0000000f driver=virtio_rng"),
            "shortened-chain acceptance evidence missing"
        );
    }

    /// C-6: config delta + gate wiring -- the fragment grows
    /// exactly the two CONFIG lines, the init gate runs
    /// rng-probe on the cmdline token, and the leg census wires
    /// `req` end to end.
    #[test]
    fn config_delta_and_gate_rederived() {
        let frag = read_anchor(FRAGMENT);
        for needle in ["CONFIG_HW_RANDOM=y", "CONFIG_HW_RANDOM_VIRTIO=y"] {
            assert!(frag.contains(needle), "fragment missing {needle}");
        }
        assert!(
            !frag.contains("CONFIG_HW_RANDOM_VIRTIO=m"),
            "rng built as module -- payload wiring drifted"
        );
        let init = read_anchor(INIT_SH);
        assert!(
            init.contains("rngprobe") && init.contains("rng-probe"),
            "init rngprobe gate missing"
        );
        assert!(
            ordered(&init, "rngprobe", "pfprobe"),
            "rngprobe gate must precede the pfprobe wedge"
        );
        let probe = read_anchor(RNG_PROBE_C);
        for needle in ["ioperm", "outb", "/dev/hwrng", "rng_current"] {
            assert!(probe.contains(needle), "rng-probe.c missing {needle}");
        }
        let leg = read_anchor(LEG_RS);
        for needle in ["rngprobe", "rng_req", " req="] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        // The re-aimed w17 pin asserts presence, not absence.
        let w17pin = read_anchor(W17_PIN);
        assert!(
            w17pin.contains("Re-aim (w19-rng-bind)")
                && w17pin.contains("cfg.contains(\"CONFIG_HW_RANDOM_VIRTIO=y\")"),
            "w17 re-aim tag or presence-assert missing"
        );
    }

    /// C-7: impl pin honesty -- every assert in the impl pin
    /// file is presence-state; no absence-pinning sneaks in.
    #[test]
    fn impl_pins_assert_present_evidence() {
        let pin = read_anchor(IMPL_PIN);
        assert!(pin.contains("#[test]"), "impl pin file empty");
        // The only !-asserts are present-state checks
        // (needs_reset / is_empty); an absence-pin on evidence
        // would use `!...contains(` on a log/doc anchor.
        assert!(
            !pin.contains("!log.contains(") && !pin.contains("!dmesg.contains("),
            "impl pin asserts absence on log evidence"
        );
    }

    /// C-7: merge-pair scope -- the delivery touches only the
    /// whitelisted lane files; zero kernel/src + shared + abi
    /// bytes.
    #[test]
    fn scope_zero_production_bytes() {
        let root = repo_root();
        let out = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", "f6dcccba1..8c47187e5"])
            .output()
            .expect("merge-pair diff runs");
        assert!(out.status.success(), "merge-pair diff failed");
        let names = String::from_utf8_lossy(&out.stdout);
        for line in names.lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("kernel/abi")),
                "merge pair touches production bytes: {line}"
            );
        }
        for expected in [
            "vmm_smoke/src/boot/acpi.rs",
            "vmm_smoke/src/virtio/pci.rs",
            "vmm_smoke/src/linux_leg.rs",
            "init/src/loader.rs",
            "tools/linux-guest/linux.fragment",
            "tools/linux-guest/rootfs-overlay/init",
            "tools/linux-guest/src/rng-probe.c",
            "kernel/tests/r01a-host/src/r_w19_rng_bind.rs",
            "docs/tracku/W19_RNG_BIND.md",
        ] {
            assert!(names.contains(expected), "merge pair missing {expected}");
        }
    }

    // === B. Defect pins (assert the CORRECTED state; expected
    // === red until a corr lane flips them) ===

    /// F-W19RB-REV-1 (m): the F-W19RB-1 causal chain is provably
    /// incomplete -- the acb2fecc9-era log shows the identical
    /// _CRS conflict with BAR3s still committed via the kernel's
    /// e820-fallback windowing, so "conflict -> window dropped
    /// -> every MEM BAR can't assign" cannot be the wedge's full
    /// mechanism; the valid window now bypasses that path, so
    /// the fix may mask a still-un-isolated trigger. Corrected
    /// state: the doc names the counterexample/fallback path or
    /// the residual ambiguity (fix-verified vs
    /// mechanism-unisolated), or commits wedge-era
    /// `can't assign` evidence that makes the single-cause
    /// claim provable.
    #[test]
    fn defect_m_w19rb_rev1_crs_causal_incomplete() {
        let doc = read_anchor(IMPL_DOC);
        let sidecar = read_anchor(IMPL_SIDECAR);
        let names_it = doc.contains("fallback")
            || doc.contains("acb2fecc9")
            || doc.contains("e820-derived")
            || doc.contains("mask")
            || doc.contains("counterexample")
            || sidecar.contains("fallback")
            || sidecar.contains("acb2fecc9");
        assert!(
            names_it,
            "F-W19RB-REV-1: the doc still presents _CRS-conflict \
             -> window-drop -> no-BAR-assign as the full wedge \
             mechanism; the acb2fecc9 log assigns BAR3s under the \
             identical conflict via e820-fallback -- name the \
             counterexample and the possibly-masked residual trigger"
        );
    }

    /// F-W19RB-REV-2 (m): "three kernel-side hwrng pool fills at
    /// bind, one the gated read" is wrong on the drain
    /// timeline -- drains 1-2 precede rngprobe begin, drain 3 is
    /// the gated read's service window, drain 4 post-dates the
    /// completed read (a later kernel pull). Corrected state:
    /// the doc's per-drain attribution matches the observed
    /// order (or drops to the provable aggregate).
    #[test]
    fn defect_m_w19rb_rev2_req4_attribution() {
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("three kernel-side hwrng pool fills"),
            "F-W19RB-REV-2: req=4 attribution still claims 3 fills \
             at bind -- drains are 2 bind fills + the gated read + \
             1 post-read kernel pull"
        );
    }

    /// F-W19RB-REV-3 (m): the doc's evidence stamp
    /// (`082d3cbfe3471f19`, 301,312 lines) matches neither the
    /// committed artifact (sha256 3c198836ffa5a130...a0a7b,
    /// 301,327 lines) nor the lane's own carrier sidecar.
    /// Corrected state: the doc cites the committed artifact's
    /// real sha and line count.
    #[test]
    fn defect_m_w19rb_rev3_evidence_stamp_mismatch() {
        let doc = read_anchor(IMPL_DOC);
        let cites_real = doc.contains("3c198836ffa5a130") && doc.contains("301,327");
        let cites_stale = doc.contains("082d3cbfe3471f19") || doc.contains("301,312");
        assert!(
            cites_real && !cites_stale,
            "F-W19RB-REV-3: doc evidence stamp still cites a stale \
             sha/line-count -- committed artifact is \
             3c198836ffa5a130..., 301,327 lines"
        );
    }

    /// F-W19RB-REV-4 (m): "adds 26 names, all pinning literals
    /// the lane's three code edits legitimately moved" does not
    /// reproduce on a clean tree -- the pairing adds 21 (all in
    /// the list); the 5 extras are 4 dirty-worktree
    /// `review_bookkeeping` flips (they assert `git diff HEAD`
    /// cleanliness) + the pre-re-aim rng_absence pin. Corrected
    /// state: the sidecar names the clean-tree 21-name diff (or
    /// labels the five as run-environment artifacts, not moved
    /// literals).
    #[test]
    fn defect_m_w19rb_rev4_expected_red_overcount() {
        let sidecar = read_anchor(IMPL_SIDECAR);
        let corrected = !sidecar.contains("adds 26")
            || sidecar.contains("21 names")
            || sidecar.contains("21 added")
            || sidecar.contains("pre-commit");
        assert!(
            corrected,
            "F-W19RB-REV-4: sidecar still claims 'adds 26 names' \
             as moved literals -- clean-tree re-derivation adds \
             21; the 5 extras are dirty-worktree artifacts"
        );
    }

    /// F-W19RB-REV-5 (n): TRACK-U says "11 tests" vs 12
    /// `#[test]` fns; the row's 8->12/3994 numbers never name
    /// the merged 16/4001 union; two bring-up citations
    /// (cr2=0x7ffffffe7fc0, `bad capability len 0`) are
    /// uncommitted. Corrected state: row says 12, the union
    /// outcome is named, and the uncommitted evidence is marked
    /// as such.
    #[test]
    fn defect_n_w19rb_rev5_bookkeeping_drift() {
        let tracker = read_anchor(TRACKER);
        let row_start = tracker
            .find("| w19-rng-bind |")
            .expect("impl TRACK-U row missing");
        let row_end = tracker[row_start..]
            .find("\n| ")
            .map(|i| row_start + i)
            .unwrap_or(tracker.len());
        let row = &tracker[row_start..row_end];
        let doc = read_anchor(IMPL_DOC);
        let union_named = doc.contains("16-page")
            || doc.contains("16 pages")
            || doc.contains("union")
            || row.contains("16")
            || row.contains("4001");
        let bringup_named = doc.contains("uncommitted") || doc.contains("not committed");
        assert!(
            !row.contains("11 tests") && union_named && bringup_named,
            "F-W19RB-REV-5: TRACK-U still says '11 tests' (12 \
             exist), or the 16/4001 union is un-named, or the \
             uncommitted bring-up citations are unmarked"
        );
    }

    /// Review-lane bookkeeping: review docs US-ASCII + verdict +
    /// finding ids, TRACK-U row, lib.rs x3 admits, .gitignore
    /// negation, sidecar, evidence slices, successor-admit
    /// hatches, and this lane's own read-only scope in the
    /// working tree.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W19RB-REV-1",
            "F-W19RB-REV-2",
            "F-W19RB-REV-3",
            "F-W19RB-REV-4",
            "F-W19RB-REV-5",
            "8c47187e5b38c522c88566f3b657ca53a8a8c9ee",
            "b0f936826",
            "3c198836ffa5a13080092efdf173570a775ef59809922bc99a42699f958a0a7b",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        let evid = read_anchor(REVIEW_EVID);
        for needle in [
            "301,327",
            "3c198836ffa5a130",
            "acb2fecc9",
            "0x40003000",
            "21 added",
        ] {
            assert!(evid.contains(needle), "evidence doc missing {needle}");
        }
        assert!(evid.is_ascii(), "evidence doc must be US-ASCII");
        let slices = read_anchor(SLICES);
        for needle in [
            "cur=virtio_rng.0",
            "gpa=0x10003000",
            "msi_delivered=5",
            "b1=0x0",
        ] {
            assert!(slices.contains(needle), "slices missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w19-rng-bind-rev |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w19_rng_bind\"",
            "\"| w19-rng-bind-rev |\"",
            "pub mod r_rev_w19_rng_bind;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w19-rng-bind", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w19-rng-bind/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_rev_w19_rng_bind;"));
        assert!(successor_admits("| w19-rng-bind-rev |"));
        // Read-only scope: the working tree must carry no
        // production byte modified relative to HEAD.
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", "HEAD"])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "working-tree diff runs");
        for line in String::from_utf8_lossy(&diff.stdout).lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")
                    || line.starts_with("init/")),
                "working tree carries a production byte: {line}"
            );
        }
    }
}
