//! Lane `rev-w19-probe-wedge`: the hostile independent review
//! of `w19-probe-wedge` (PR #265 -> `wave1/integration`; lane
//! head `c2c9096fc5b463d95031a0e1426faa66fe67904d` merged at
//! `4a02bf5764e47293b451cbcaa7b28e00e1df97ac` over first parent
//! `8c47187e5b38c522c88566f3b657ca53a8a8c9ee` -- the w19-rng-bind
//! tip). Verdict: **REVISE** -- 0c/1M/2m/2n. Review doc
//! `docs/review/REVIEW-W19-PROBE-WEDGE.md`; evidence doc
//! `docs/review/REVIEW-W19-PROBE-WEDGE-EVIDENCE.md`; verbatim
//! slices `kernel/logs/rev-w19-probe-wedge/*.log`.
//!
//! Green re-derivation pins cover what held up: both canonical
//! logs' integrity (post-fix 100,583 lines sha256
//! `a511a46e...f8`; wedged 84,691 lines sha256 `9f2d4291...6b`),
//! the verbatim wedge signature and its post-fix inversion (bar3
//! x3, `io=57,113`/`io=21,34`, `b1=0x10000000`, `dok=1`/`bell=1`,
//! `w17r done: reqs=0`, `exits=16293`, `SYS_PROCESS_EXIT`), the
//! committed e820 Reserved span the old `_CRS` window overlapped,
//! the `CRS_MEM_WIN_MIN_OFF=137`/`CRS_MEM_WIN_LEN_OFF=149`
//! constants re-derived by walking the 155-byte AML template, the
//! real emit path producing `[ram_size,0x3FFFFFFF]` via `_LEN`,
//! and the union's single emission path (`emit_dsdt` reachable
//! only through `emit_all`; exactly two call sites, both
//! `plan.ram_size`; no path can emit the rng template's
//! `[0x40000000,0xEFFFFFFF]` to a guest).
//!
//! Five `defect_*` pins assert the fixed shapes (each RED until
//! a corr leg lands -- expected-red class):
//!
//! - `defect_M_w19pw_rev1_template_equality_unreachable` -- the
//!   union makes `&dsdt[36..] == &acpi::DSDT_AML` unreachable at
//!   ANY floor (LEN is always `0x40000000 - floor`, never the
//!   template's `0xB0000000`), yet `r_w19_probe_wedge` and
//!   `r30_3` still assert it after emitting at `0x10_0000`: +2
//!   newly-red pins at the merge tip against the sidecar's
//!   committed "6/6 GREEN" claim, with no classification
//!   committed anywhere. Fixed shape: decode-semantics asserts,
//!   not template equality.
//! - `defect_m_w19pw_rev2_w17r_misattributed` -- the lane doc
//!   attributes `w17r done: reqs=0` to the wedged tip twice; that
//!   log carries zero `w17r` census lines (the run parked at the
//!   w4 halt). The line exists only in the post-fix canonical.
//! - `defect_m_w19pw_rev3_guest_line_uncommitted` -- the
//!   headline `ignoring host bridge window ...` guest-ring line
//!   appears in no committed `.log` artifact anywhere under
//!   `kernel/logs/` (only in lane prose + the uncommitted w19p
//!   diag run). Corroborated by the committed e820 Reserved span
//!   (byte-identical inside the quote) -- not proven.
//! - `defect_n_w19pw_rev4_emitted_max_inconsistent` -- the union
//!   emits `_MIN`=floor, `_LEN`=`0x40000000-floor`, but the stored
//!   `_MAX` keeps rng's `0xEFFFFFFF`: `_MIN+_LEN-1` is 0x3FFFFFFF
//!   for every floor, never equal to `_MAX`. Linux decodes via
//!   `_LEN` (behavior verified correct); the bytes still lie.
//! - `defect_n_w19pw_rev5_inj_count_miscited` -- the doc cites
//!   `w16 inj v=0xe` x8 against the wedged tip; the committed log
//!   carries 48 (56 `w16 inj` total incl. the 8 v=0x40 defers the
//!   count was probably taken from). `w16 ref` zero as claimed.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use crate::vmm_boot::acpi;
    use std::process::Command;

    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOG_POSTFIX: &str = "kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log";
    const LOG_WEDGED: &str = "kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W19_PROBE_WEDGE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w19-probe-wedge.cmd.txt";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w19_probe_wedge.rs";
    const R30_3: &str = "kernel/tests/r01a-host/src/r30_3.rs";
    const REVIEW_DOC: &str = "docs/review/REVIEW-W19-PROBE-WEDGE.md";
    const EVIDENCE_DOC: &str = "docs/review/REVIEW-W19-PROBE-WEDGE-EVIDENCE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w19-probe-wedge.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Strip whitespace for shape needles.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Count lines containing a needle.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// sha256 hex of a repo file (first 64 hex chars).
    fn sha256(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(anchor_path(path))
            .output()
            .expect("sha256sum");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    // === A. Canonical logs re-derived ===========================

    /// The post-fix canonical: integrity (line count + sha256),
    /// the verbatim un-wedged signature, and the evidence chain
    /// order (bar3 commits -> pci census -> datapath census ->
    /// run done -> teardown).
    #[test]
    fn postfix_log_integrity() {
        let log = read_anchor(LOG_POSTFIX);
        assert_eq!(log.lines().count(), 100_583, "post-fix line count");
        assert!(
            sha256(LOG_POSTFIX)
                .starts_with("a511a46e20ee130bd07682a80d81cccdc6825cc998ef07b371b1df94330cd4f8"),
            "post-fix log sha drifted"
        );
        // The wedge signature inverted, verbatim.
        for needle in [
            "w11 bar3 committed gpa=0x10003000 (internal=0x10000000)",
            "w12 bar3 committed gpa=0x10004000 (internal=0x10001000)",
            "w13 bar3 committed gpa=0x10006000 (internal=0x10002000)",
            "w4 run done: exits=16293 guest_bytes=1713",
            "w13 pci done: cf8_wr=908 cf8_rd=2 cfc_wr=109 cfc_rd=796 hb=85 blk=237 net=268 rng=223",
            "w15net done: cfg=228,40 io=57,113",
            "b0=0x1400 b1=0x10000000 cmd=0x7",
            "w17 blk done: cfg=209,28 io=21,34 dfeat=12 acc=4 st=14 dok=1 fok=2 qpgm=19 qen=1 vecw=4 isr=0 dcfg=2 bell=1",
            "w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0 defer=0 refused=0",
            "w19sb done: resets=0 stage=none",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "post-fix log missing {needle}");
        }
        // First-boot census is also present (the :5197 emit path).
        assert!(
            log.contains("w13 pci done: cf8_wr=855 cf8_rd=2 cfc_wr=91 cfc_rd=761"),
            "first-boot census missing"
        );
        // Order: bar3s -> w4 run done -> final pci census ->
        // w15net/w17 census -> w17r -> teardown.
        let mut at = 0usize;
        for needle in [
            "w11 bar3 committed gpa=0x10003000",
            "w13 bar3 committed gpa=0x10006000",
            "w4 run done: exits=16293",
            "w13 pci done: cf8_wr=908",
            "w15net done: cfg=228,40 io=57,113",
            "w17 blk done: cfg=209,28 io=21,34",
            "w17r done: reqs=0",
            "exiting; teardown",
        ] {
            let pos = log[at..]
                .find(needle)
                .unwrap_or_else(|| panic!("needle missing/out of order: {needle}"));
            at += pos + needle.len();
        }
        // Exactly three bar3 commits (one per virtio fn).
        assert_eq!(count_lines(&log, "bar3 committed"), 3);
        // The post-fix run never drops the window (correctly --
        // the fix worked).
        assert!(
            !log.contains("ignoring host bridge window"),
            "post-fix log carries a window-drop line"
        );
    }

    /// The wedged pre-fix canonical: integrity + the verbatim
    /// wedge signature + the committed e820 Reserved span the old
    /// `_CRS` window overlapped -- and the lines that are NOT
    /// there (zero bar3, zero w17r, zero "ignoring host bridge").
    #[test]
    fn wedged_log_integrity() {
        let log = read_anchor(LOG_WEDGED);
        assert_eq!(log.lines().count(), 84_691, "wedged line count");
        assert!(
            sha256(LOG_WEDGED)
                .starts_with("9f2d4291247f74af96903c6ff131c81ca3358db8ea1d637bab4e48836944896b"),
            "wedged log sha drifted"
        );
        for needle in [
            "[guest] [    0.000000] BIOS-e820: [mem 0x0000000000000000-0x00000000000effff]  System RAM",
            "[guest] [    0.000000] BIOS-e820: [mem 0x00000000000f0000-0x0000000000ed2fff]  device reserved",
            "[guest] [    0.000000] BIOS-e820: [mem 0x0000000000ed3000-0x000000000fdfffff]  System RAM",
            "[guest] [    0.000000] BIOS-e820: [mem 0x000000000fe00000-0x000000000fffffff]  device reserved",
            "[vmm_smoke] w4 guest halt after exits=4809",
            "w13 pci done: cf8_wr=750 cf8_rd=2 cfc_wr=72 cfc_rd=675",
            "w15net done: cfg=172,18 io=0,0",
            "w17 blk done: cfg=173,18 io=0,0",
            "w17 rng done: cfg=172,18 io=0,0",
            "b0=0x1400 b1=0x0 cmd=0x1",
            "[guest] veridian-ldd guest: w16 pfprobe continued",
            "[vmm_smoke] w4 plan: ram=0x10000000 kernel=[0x100000,0xed3000) initrd=[0xfe00000,0x10000000)",
        ] {
            assert!(log.contains(needle), "wedged log missing {needle}");
        }
        // Vec-14 delivery re-derived: 48 contract injects + 8
        // probe-arm defers (the count the doc miscited as the
        // inject count -- F-W19PW-REV-5), zero ref fallbacks.
        assert_eq!(count_lines(&log, "w16 inj v=0xe"), 48);
        assert_eq!(count_lines(&log, "w16 inject defer vec=0x40"), 8);
        assert_eq!(count_lines(&log, "w16 inj"), 56);
        assert_eq!(count_lines(&log, "w16 ref"), 0);
        // The wedge's zeroes, re-grepped: no BAR3 commit, no w17r
        // census line, and NO committed "ignoring host bridge"
        // guest line (F-W19PW-REV-3's hole -- the claim's span is
        // corroborated by the e820 Reserved line above, not by a
        // committed copy of the drop line itself).
        assert_eq!(count_lines(&log, "bar3 committed"), 0);
        assert_eq!(count_lines(&log, "w17r"), 0);
        assert!(
            !log.contains("ignoring host bridge"),
            "wedged log unexpectedly carries the drop line"
        );
    }

    // === B. Fix correctness -- offsets re-derived from the AML ==

    /// Walk `DSDT_AML` as AML and re-derive which absolute byte
    /// offsets carry the last DWordMemory descriptor's `_MIN` /
    /// `_MAX` / `_LEN` -- then check the patcher constants land on
    /// them and that the union template's stored fields decode to
    /// rng's `[0x40000000,0xEFFFFFFF]` self-consistently
    /// (`MIN+LEN-1 == MAX`).
    #[test]
    fn descriptor_offsets_rederived() {
        let aml: &[u8] = &acpi::DSDT_AML;
        assert_eq!(
            aml.len(),
            168, /* Re-aim (w25-acpi-poweroff): 155 -> 168 -- the
                  root-scope `\_S5_`{5,0} package tail the lane's
                  S5 door needs */
            "DSDT_AML size drifted"
        );
        // Locate the last large-item DWordSpace descriptor
        // (lead 0x87, len 23) anywhere in the blob.
        let mut desc_at = None;
        for i in 0..aml.len() - 26 {
            if aml[i] == 0x87 && u16::from_le_bytes([aml[i + 1], aml[i + 2]]) == 23 {
                desc_at = Some(i);
            }
        }
        let at = desc_at.expect("no DWordSpace descriptor");
        assert_eq!(at, 127, "last DWordMemory must sit at 127");
        // Payload starts 3 bytes past the lead: res-type, gen
        // flags, type flags, then _GRA/_MIN/_MAX/_TRA/_LEN u32s.
        let p = &aml[at + 3..at + 26];
        assert_eq!(p[0], 0x00, "resource type must be memory (0)");
        let min_off = at + 3 + 7; // 3 hdr + 3 flags + 4 GRA
        let max_off = at + 3 + 11;
        let len_off = at + 3 + 19;
        assert_eq!(min_off, 137, "MIN must land at 137");
        assert_eq!(max_off, 141, "MAX must land at 141");
        assert_eq!(len_off, 149, "LEN must land at 149");
        // The patcher constants are those very offsets, verbatim
        // in source (they are private -- the parse above is the
        // independent derivation).
        let src = flat(&read_anchor(ACPI_RS));
        for needle in [
            "constCRS_MEM_WIN_MIN_OFF:usize=137;",
            "constCRS_MEM_WIN_LEN_OFF:usize=149;",
            "constCRS_MEM_WIN_MAX:u64=0x3FFF_FFFF;",
            "pubfnemit_dsdt(out:&mut[u8;DSDT_LEN],crs_mem_min:u64)",
            "put_u32(body,CRS_MEM_WIN_MIN_OFF,crs_mem_minasu32);",
            "(CRS_MEM_WIN_MAX+1).saturating_sub(crs_mem_min)asu32,",
        ] {
            assert!(src.contains(needle), "acpi.rs lost {needle}");
        }
        // The union template stores rng's static window
        // [0x40000000,0xEFFFFFFF] -- self-consistent bytes.
        let u32at = |o: usize| u32::from_le_bytes([aml[o], aml[o + 1], aml[o + 2], aml[o + 3]]);
        assert_eq!(u32at(137), 0x4000_0000, "template _MIN drifted");
        assert_eq!(u32at(141), 0xEFFF_FFFF, "template _MAX drifted");
        assert_eq!(u32at(149), 0xB000_0000, "template _LEN drifted");
        assert_eq!(
            u32at(137) as u64 + u32at(149) as u64 - 1,
            u32at(141) as u64,
            "template itself must be self-consistent (MIN+LEN-1==MAX)"
        );
    }

    /// The real emit path: `emit_dsdt` at this profile's
    /// `ram_size` floor produces `_MIN`=0x10000000,
    /// `_LEN`=0x30000000 -- decoded end `_MIN+_LEN-1` =
    /// 0x3FFFFFFF, the wedge-intended aperture. And at ANY floor
    /// the emitted body differs from the template (round-trip is
    /// unreachable under the union -- F-W19PW-REV-1's mechanism).
    #[test]
    fn emitted_window_decoded() {
        let mut d = [0u8; acpi::DSDT_LEN];
        acpi::emit_dsdt(&mut d, 0x1000_0000);
        let body = &d[36..36 + acpi::DSDT_AML.len()];
        let u32at = |o: usize| -> u64 {
            u32::from_le_bytes([body[o], body[o + 1], body[o + 2], body[o + 3]]) as u64
        };
        assert_eq!(u32at(137), 0x1000_0000, "emitted _MIN");
        assert_eq!(u32at(149), 0x3000_0000, "emitted _LEN");
        assert_eq!(
            u32at(137) + u32at(149) - 1,
            0x3FFF_FFFF,
            "decoded window end via _LEN must be 0x3FFFFFFF"
        );
        // The window sits above every committed e820 Reserved
        // span (wedged map tops out at 0xed2fff / 0xfffffff, and
        // no Reserved band reaches ram_size=0x10000000).
        // Round-trip unreachable: for every floor the emitted
        // _LEN is 0x40000000-floor, never the template's
        // 0xB0000000 -- so the body can never equal DSDT_AML.
        for floor in [0x10_0000u64, 0x1000_0000, 0x4000_0000, 0] {
            acpi::emit_dsdt(&mut d, floor);
            let body = &d[36..36 + acpi::DSDT_AML.len()];
            assert_ne!(
                body,
                &acpi::DSDT_AML[..],
                "floor {floor:#x} unexpectedly round-trips the template"
            );
        }
    }

    // === C. Union coherence -- one emission path ===============

    /// No production path emits the DSDT without the patcher:
    /// `emit_dsdt` is called only inside `emit_all`, `emit_all`
    /// has exactly two call sites and both pass `plan.ram_size`,
    /// and nothing outside `acpi.rs` touches `DSDT_AML`.
    #[test]
    fn union_single_emission_path() {
        let leg = read_anchor(LEG_RS);
        let sites: Vec<usize> = leg
            .match_indices("acpi::emit_all(")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(sites.len(), 2, "emit_all call-site count drifted");
        for s in sites {
            let body = &leg[s..(s + 400).min(leg.len())];
            let call = &body[..body.find(')').unwrap_or(400).min(400)];
            assert!(
                call.contains("plan.ram_size"),
                "emit_all site does not pass plan.ram_size"
            );
        }
        // The leg never calls emit_dsdt or reads the raw template.
        assert!(!leg.contains("emit_dsdt"), "leg calls emit_dsdt directly");
        assert!(!leg.contains("DSDT_AML"), "leg reads the raw template");
        // Inside acpi.rs emit_dsdt has exactly one caller:
        // emit_all.
        let acpi_src = read_anchor(ACPI_RS);
        assert_eq!(
            acpi_src.matches("emit_dsdt(").count(),
            2, // the fn decl + the emit_all call
            "emit_dsdt gained a second caller"
        );
        // The reserves stay (load-bearing for clean reboot).
        for needle in [
            "fn w17r_reserve_payload(",
            "put(2, KERNEL_GPA as u64, kernel_end_gpa - KERNEL_GPA as u64);",
            "put(3, initrd_gpa, initrd_end_gpa - initrd_gpa);",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    // === D. Findings -- defect_* pins assert the fixed shape ====
    //    (each is RED until a corr leg lands; classified
    //    EXPECTED-RED in the sidecar)

    /// F-W19PW-REV-1 (M): the union makes `&dsdt[36..] ==
    /// &acpi::DSDT_AML` unreachable at ANY floor (LEN is always
    /// `0x40000000 - floor`), yet both `r_w19_probe_wedge` and
    /// `r30_3` still assert it at floor `0x10_0000` -- the +2
    /// newly-red pins vs the sidecar's committed "6/6 GREEN".
    /// Fixed shape: both files assert decode semantics instead of
    /// template equality (the `,&acpi::DSDT_AML` assert argument
    /// disappears from both).
    #[test]
    fn defect_M_w19pw_rev1_template_equality_unreachable() {
        for (path, name) in [(LANE_PINS, "r_w19_probe_wedge"), (R30_3, "r30_3")] {
            let src = flat(&read_anchor(path));
            assert!(
                !src.contains(",&acpi::DSDT_AML"),
                "F-W19PW-REV-1: {name} still asserts byte-equality \
                 against DSDT_AML -- unreachable at the union for \
                 every floor (needs corr re-aim to decode semantics)"
            );
        }
    }

    /// F-W19PW-REV-2 (m): the lane doc attributes `w17r done:
    /// reqs=0` to the wedged tip twice, but the wedged log
    /// carries zero `w17r` census lines (see
    /// `wedged_log_integrity`). Fixed shape: both attributions
    /// corrected (the doc stops citing `reqs=0` against the
    /// wedged log).
    #[test]
    fn defect_m_w19pw_rev2_w17r_misattributed() {
        let doc = flat(&read_anchor(LANE_DOC));
        assert!(
            !doc.contains("wedgelogrecords`w17rdone:reqs=0`"),
            "F-W19PW-REV-2: doc still claims the wedge log records \
             `w17r done: reqs=0` (needs corr)"
        );
        let at = doc.find("(`kernel/logs/w19-net-traffic/`)");
        assert!(at.is_some(), "wedged-tip citation anchor missing");
        let after = &doc[at.unwrap()..(at.unwrap() + 240).min(doc.len())];
        assert!(
            !after.contains("reqs=0"),
            "F-W19PW-REV-2: doc still cites `w17r done: reqs=0` in \
             the vs-the-wedged-tip comparison (needs corr)"
        );
    }

    /// F-W19PW-REV-3 (m): the headline guest-ring line is quoted
    /// verbatim but lives in no committed `.log` artifact under
    /// `kernel/logs/` -- only in lane prose and the uncommitted
    /// w19p diag run. Fixed shape: a committed `.log` carries the
    /// line, or the doc drops the "observed verbatim" claim.
    #[test]
    fn defect_m_w19pw_rev3_guest_line_uncommitted() {
        let mut found_in_log = false;
        let logs_dir = repo_root().join("kernel/logs");
        let mut stack = vec![logs_dir];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("read_dir") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().map(|e| e == "log").unwrap_or(false) {
                    let content = std::fs::read_to_string(&path).unwrap_or_default();
                    if content.contains("ignoring host bridge window") {
                        found_in_log = true;
                    }
                }
            }
        }
        let doc = read_anchor(LANE_DOC);
        let claim_gone = !doc.contains("observed verbatim in the guest ring");
        assert!(
            found_in_log || claim_gone,
            "F-W19PW-REV-3: the `ignoring host bridge window` guest \
             line is still uncommitted evidence -- no .log under \
             kernel/logs/ carries it and the doc still claims the \
             verbatim observation (needs corr)"
        );
    }

    /// F-W19PW-REV-4 (n): the emitted descriptor's stored `_MAX`
    /// (rng template's 0xEFFFFFFF, never patched) contradicts
    /// `_MIN+_LEN-1` (0x3FFFFFFF) for EVERY floor. Linux decodes
    /// via `_LEN` so behavior is verified correct, but the bytes
    /// lie. Fixed shape: `emit_dsdt` patches `_MAX` too (the
    /// emitted descriptor becomes self-consistent).
    #[test]
    fn defect_n_w19pw_rev4_emitted_max_inconsistent() {
        let mut d = [0u8; acpi::DSDT_LEN];
        acpi::emit_dsdt(&mut d, 0x1000_0000);
        let body = &d[36..36 + acpi::DSDT_AML.len()];
        let u32at = |o: usize| -> u64 {
            u32::from_le_bytes([body[o], body[o + 1], body[o + 2], body[o + 3]]) as u64
        };
        assert_eq!(
            u32at(137) + u32at(149) - 1,
            u32at(141),
            "F-W19PW-REV-4: emitted descriptor still contradicts \
             itself -- _MIN+_LEN-1 ({:#x}) != stored _MAX ({:#x}) \
             (needs corr)",
            u32at(137) + u32at(149) - 1,
            u32at(141)
        );
    }

    /// F-W19PW-REV-5 (n): the doc cites `w16 inj v=0xe` x8 against
    /// the wedged tip; the committed log carries 48 (the x8 is the
    /// v=0x40 defer count). Fixed shape: the doc cites the real
    /// count or none.
    #[test]
    fn defect_n_w19pw_rev5_inj_count_miscited() {
        let doc = flat(&read_anchor(LANE_DOC));
        assert!(
            !doc.contains("`w16injv=0xe`x8") && !doc.contains("v=0xe`x8"),
            "F-W19PW-REV-5: doc still cites `w16 inj v=0xe` x8 -- \
             committed count is x48 (x8 is the v=0x40 defer count) \
             (needs corr)"
        );
    }

    // === E. Review-lane bookkeeping =============================

    /// Review-lane bookkeeping: both docs present + US-ASCII +
    /// verdict/finding ids, the evidence slice logs, TRACK-U END
    /// row, lib.rs x3 admits, .gitignore negation, sidecar, the
    /// impl sidecar's stale "6/6 GREEN" claim still quoted for the
    /// record, and this lane's read-only scope.
    #[test]
    fn review_bookkeeping() {
        for path in [REVIEW_DOC, EVIDENCE_DOC] {
            let doc = read_anchor(path);
            for needle in ["REVISE", "F-W19PW-REV-1", "F-W19PW-REV-5"] {
                assert!(doc.contains(needle), "{path} missing {needle}");
            }
            assert!(doc.is_ascii(), "{path} must be US-ASCII");
            assert!(doc.contains("4a02bf576"), "{path} missing merge sha");
        }
        // Verbatim evidence slices committed under the negated dir.
        for slice in [
            "kernel/logs/rev-w19-probe-wedge/wedged-census-tail.log",
            "kernel/logs/rev-w19-probe-wedge/wedged-e820-map.log",
            "kernel/logs/rev-w19-probe-wedge/postfix-bar3-commits.log",
            "kernel/logs/rev-w19-probe-wedge/postfix-census-tail.log",
            "kernel/logs/rev-w19-probe-wedge/postfix-firstboot-census.log",
        ] {
            let s = read_anchor(slice);
            assert!(!s.is_empty(), "{slice} empty");
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w19-probe-wedge-rev |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w19_probe_wedge\"",
            "\"| w19-probe-wedge-rev |\"",
            "pub mod r_rev_w19_probe_wedge;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w19-probe-wedge", "RUNNER", "VERDICT", "EXPECTED-RED"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w19-probe-wedge/**/*.log"),
            "gitignore negation missing"
        );
        // The impl sidecar's stale claim is what it is -- the pin
        // binds the string's presence for the record, and REV-1's
        // defect pin binds its falsity separately.
        let lane_sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            lane_sidecar.contains("6/6 GREEN"),
            "impl sidecar's 6/6 claim moved -- re-classify"
        );
        assert!(successor_admits("pub mod r_rev_w19_probe_wedge;"));
        assert!(successor_admits("| w19-probe-wedge-rev |"));
        // Read-only scope: no production byte modified in the
        // working tree relative to HEAD.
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
                    || line.starts_with("vmm_smoke/")),
                "working tree carries a production byte: {line}"
            );
        }
    }
}
