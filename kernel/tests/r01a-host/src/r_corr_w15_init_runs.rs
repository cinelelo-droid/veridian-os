//! CORRECTIVE leg -- lane `corr-w15-init-runs` closing all five
//! findings of the hostile review `rev-w15-init-runs` (verdict
//! REVISE -- 0c/0M/2m/3n,
//! `docs/reviews/REVIEW_W15_INIT_RUNS.md`, review PR #193 of impl
//! lane PR #189). Branched off the review head `a12049c01` and
//! fused with the `wave1/integration` tip `6d89fdd6f`
//! (OURS-additive; the audit-merge-13-w1 row + decl land before
//! this lane's own END decl).
//!
//!   * F-W15IR-REV-1 (m): every doc-side crash literal now quotes
//!     the committed dump -- `0x7ffdcebf8000` (RSP) /
//!     `0x7ffdcebf7ff8` (CR2) -- across the ADR, lane doc, impl
//!     sidecar and TRACK-U; the pre-rebase draw has zero hits.
//!     The review row's finding text is scoped (it names the
//!     `0x7ffe..` family without re-quoting the stale literals),
//!     not falsified.
//!   * F-W15IR-REV-2 (m): the init band widened to
//!     `[0x40_0000, 0x4B_8000)` -- the ELF's PT_LOAD extent ends
//!     `0x4b7268`, the bound is the extent rounded up to a page.
//!     The impl pin's census arm re-aims to the same literal
//!     (tagged), and this lane re-derives coverage by re-parsing
//!     the committed cpio member's program headers.
//!   * F-W15IR-REV-3 (n): scoped, honestly -- no probe log is
//!     committed and a rerun cannot re-derive ASLR-drawn
//!     addresses, so the ADR drops the verbatim sp + hex callsite
//!     literals and flags the stack asserted-not-re-derivable;
//!     the lane doc carries the same provenance note. The
//!     park-site claim keeps its semantic content (state=0x2,
//!     on_cpu=0, ptregs cs=0x0, the named frame chain).
//!   * F-W15IR-REV-4 (n): the census RIP read is
//!     `if let Ok(rip15) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)`
//!     -- a failed read skips the classification arms entirely;
//!     the exit stays counted but nothing is classified and
//!     rip=0 is never synthesized into the user bucket.
//!   * F-W15IR-REV-5 (n): the frame walk is gated
//!     `while on_cpu == 0` -- on a running task `thread.sp` is
//!     the last switch-out frame, stale, and the code + comment
//!     name it so.
//!
//! `defect_*_w15ir_rev*` pins flip green via the artifact fixes
//! -- zero edits to the review file's defect tests or the
//! review doc's findings (a corrective addendum marks each
//! CLOSED). Lane doc `docs/tracku/W15_CORR_INIT_RUNS.md`; sidecar
//! `kernel/logs/solo-integration/corr-w15-init-runs.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const PAYLOAD: &str = "kernel/payloads/linux/initramfs.cpio";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ADR: &str = "docs/adr/W15_INIT_RUNS.md";
    const LANE_DOC: &str = "docs/tracku/W15_INIT_RUNS.md";
    const CORR_DOC: &str = "docs/tracku/W15_CORR_INIT_RUNS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR_IMPL: &str = "kernel/logs/solo-integration/w15-init-runs.cmd.txt";
    const CANON_LOG: &str = "kernel/logs/w15-init-runs/carrier-release.host-smp1-m768.log";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w15_init_runs.rs";
    const IMPL_PINS: &str = "kernel/tests/r01a-host/src/r_w15_init_runs.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W15_INIT_RUNS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w15-init-runs.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w15_init_runs.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Parse the newc archive (same walk the impl pin carries --
    /// uncompressed; the kernel accepts concatenated archives and
    /// the parser stops at the trailer).
    fn parse_newc(data: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut p = 0usize;
        while p + 110 <= data.len() {
            if &data[p..p + 6] != b"070701" {
                break;
            }
            let h = |off: usize| -> u64 {
                u64::from_str_radix(
                    std::str::from_utf8(&data[p + off..p + off + 8]).unwrap(),
                    16,
                )
                .unwrap()
            };
            let filesize = h(54) as usize;
            let namesize = h(94) as usize;
            let name = std::str::from_utf8(&data[p + 110..p + 110 + namesize - 1])
                .unwrap()
                .to_string();
            let hdr_end = (p + 110 + namesize + 3) & !3;
            let blob = data[hdr_end..hdr_end + filesize].to_vec();
            let end = (hdr_end + filesize + 3) & !3;
            let trailer = name == "TRAILER!!!";
            out.push((name, blob));
            if trailer {
                break;
            }
            p = end;
        }
        out
    }

    /// The init ELF's PT_LOAD extent, re-derived: for each
    /// PT_LOAD program header the segment spans
    /// `[p_vaddr, p_vaddr + p_memsz)`; the extent's end is the
    /// max over segments. ELF64 phdr fields: p_type@0 (u32),
    /// p_flags@4, p_offset@8, p_vaddr@16, p_paddr@24,
    /// p_filesz@32, p_memsz@40 -- all u64, little-endian.
    fn init_ptload_extent() -> (u64, u64) {
        let cpio = std::fs::read(anchor_path(PAYLOAD)).unwrap();
        let entries = parse_newc(&cpio);
        let init = entries
            .iter()
            .find(|e| e.0 == "init")
            .expect("init in the committed cpio");
        let elf = &init.1;
        assert_eq!(&elf[0..4], b"\x7fELF", "init is ELF");
        assert_eq!(elf[4], 2, "ELF64");
        let le64 =
            |off: usize| -> u64 { u64::from_le_bytes(elf[off..off + 8].try_into().unwrap()) };
        let le32 =
            |off: usize| -> u32 { u32::from_le_bytes(elf[off..off + 4].try_into().unwrap()) };
        let le16 =
            |off: usize| -> u16 { u16::from_le_bytes(elf[off..off + 2].try_into().unwrap()) };
        let phoff = le64(32) as usize;
        let phentsize = le16(54) as usize;
        let phnum = le16(56) as usize;
        let mut lo = u64::MAX;
        let mut hi = 0u64;
        for i in 0..phnum {
            let ph = phoff + i * phentsize;
            if le32(ph) != 1 {
                continue; // PT_LOAD only
            }
            let vaddr = le64(ph + 16);
            let memsz = le64(ph + 40);
            lo = lo.min(vaddr);
            hi = hi.max(vaddr + memsz);
        }
        assert!(lo < hi, "at least one PT_LOAD");
        (lo, hi)
    }

    // === F-W15IR-REV-1 (m): crash literals quote the committed dump ===

    /// The pre-rebase `0x7ffe..` draw is gone from every doc the
    /// finding names, and each now quotes the values re-parsed
    /// from the committed log's #DF dump itself (RSP / CR2 lines,
    /// not trusted strings).
    #[test]
    fn corr_rev1_crash_literals_match_committed_log() {
        let log = read_anchor(CANON_LOG);
        let rsp_line = log
            .lines()
            .find(|l| l.contains("RSP: 0010:"))
            .expect("the committed RSP dump line");
        let cr2_line = log
            .lines()
            .find(|l| l.contains("CR2: "))
            .expect("the committed CR2 dump line");
        let rsp = rsp_line
            .split_whitespace()
            .find_map(|t| t.strip_prefix("0010:"))
            .expect("RSP hex field")
            .to_lowercase();
        let cr2 = cr2_line
            .split_whitespace()
            .skip_while(|t| !t.starts_with("CR2:"))
            .nth(1)
            .expect("CR2 hex field")
            .to_lowercase();
        assert_eq!(rsp, "00007ffdcebf8000", "committed RSP draw");
        assert_eq!(cr2, "00007ffdcebf7ff8", "committed CR2 = RSP-8");
        // Every file the finding swept: the stale draw is absent
        // and the committed values are present.
        for path in [ADR, LANE_DOC, SIDECAR_IMPL, TRACKER] {
            let s = read_anchor(path);
            assert!(
                !s.contains("7ffe65d"),
                "{path} still quotes the pre-rebase draw"
            );
            assert!(
                s.contains("7ffdcebf8000") && s.contains("7ffdcebf7ff8"),
                "{path} must quote the committed dump values"
            );
        }
    }

    // === F-W15IR-REV-2 (m): the band covers the whole extent ===

    /// The committed init ELF's PT_LOAD extent is re-parsed here
    /// (ends 0x4b7268); the widened band `[0x40_0000, 0x4B_8000)`
    /// contains all of it, and the leg + impl pin + docs carry
    /// the widened literal.
    #[test]
    fn corr_rev2_band_covers_ptload_extent_rederived() {
        let (lo, hi) = init_ptload_extent();
        assert_eq!(hi, 0x4b7268, "extent end re-derived (F-2)");
        let band = 0x40_0000..0x4B_8000u64;
        assert!(band.contains(&lo) || lo == 0x40_0000);
        assert!(band.contains(&(hi - 1)), "extent tail inside band");
        assert!(lo >= 0x40_0000 && hi <= 0x4B_8000);
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("0x40_0000..0x4B_8000"),
            "leg band literal widened"
        );
        let pins = read_anchor(IMPL_PINS);
        assert!(
            pins.contains("\"0x40_0000..0x4B_8000\""),
            "impl pin census arm re-aimed"
        );
        assert!(
            pins.contains("Re-aim (corr-w15-init-runs)"),
            "the re-aim is tagged to this lane"
        );
        for path in [ADR, LANE_DOC, SIDECAR_IMPL, TRACKER] {
            let s = read_anchor(path);
            assert!(s.contains("0x4B_8000"), "{path} carries the widened bound");
        }
    }

    // === F-W15IR-REV-3 (n): probe-run claim scoped, not asserted verbatim ===

    /// No probe log is committed (re-listing the log dir here),
    /// so the verbatim numbers cannot re-derive: the ADR drops
    /// the ASLR-drawn sp + callsite literals and flags the stack
    /// asserted-not-re-derivable; the lane doc carries the same
    /// provenance. The semantic park claim (state/on_cpu/cs=0x0,
    /// named frames) survives.
    #[test]
    fn corr_rev3_probe_claim_scoped_unrederivable() {
        let logs = std::fs::read_dir(anchor_path("kernel/logs/w15-init-runs"))
            .expect("log dir lists")
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".log"))
            .count();
        assert_eq!(logs, 1, "only the canonical log is committed");
        let adr = read_anchor(ADR);
        assert!(
            !adr.contains("0xffffc9000000bd48"),
            "the uncommitted sp literal is gone"
        );
        assert!(
            !adr.contains("0x824c87c8") && !adr.contains("0x8113fca5"),
            "the uncommitted callsite literals are gone"
        );
        assert!(
            adr.contains("not re-derivable"),
            "the ADR flags the probe stack as asserted"
        );
        let lane = read_anchor(LANE_DOC);
        assert!(
            lane.contains("NOT committed") && lane.contains("not\nre-derivable"),
            "the lane doc carries the provenance flag"
        );
        assert!(
            lane.contains("state=0x2") && lane.contains("on_cpu=0"),
            "the semantic park claim survives"
        );
    }

    // === F-W15IR-REV-4 (n): a failed RIP read skips the census arms ===

    /// The `unwrap_or(0)` is gone: the census arms run only under
    /// `if let Ok(rip15)`, so a failed read classifies nothing and
    /// never lands rip=0 in the user bucket. Every census arm the
    /// latch/discipline relies on is still present.
    #[test]
    fn corr_rev4_rip_read_never_fabricates() {
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP).unwrap_or(0)"),
            "the fabricating unwrap_or is gone"
        );
        assert!(
            leg.contains("if let Ok(rip15) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP) {"),
            "the honest error arm"
        );
        // The census discipline survives inside the if-let.
        for needle in [
            "let mut w15_kernel_hi = false;",
            "let mut w15_user_exits = 0u64;",
            "let mut w15_init_exits = 0u64;",
            "rip15 >= 0xFFFF_8000_0000_0000",
            "w15_kernel_hi = true;",
            "} else if w15_kernel_hi {",
            "w15_post_streak = 0;",
            "w15_user_exits += 1;",
            "w15_init_exits += 1;",
            "w15_post_streak >= 8192",
            "w15 done: kernel_hi=",
        ] {
            assert!(leg.contains(needle), "leg missing census arm {needle}");
        }
        // decl < latch < arm ordering is preserved.
        let decl = leg.find("let mut w15_kernel_hi").expect("decl");
        let latch = leg.find("w15_kernel_hi = true;").expect("latch");
        let arm = leg.find("} else if w15_kernel_hi {").expect("gated arm");
        assert!(decl < latch && latch < arm, "ordering decl<latch<arm");
    }

    // === F-W15IR-REV-5 (n): the frame walk is gated on blocked tasks ===

    /// `while on_cpu == 0` gates the `[thread.sp, stack_top)` scan:
    /// on a running task `thread.sp` is the last switch-out frame
    /// -- stale -- and the code names it so. The `unwrap_or(MAX)`
    /// on the on_cpu read also lands under the gate (MAX != 0).
    #[test]
    fn corr_rev5_frame_walk_gated_on_blocked() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("while on_cpu == 0"),
            "the frame walk is gated on the blocked case"
        );
        assert!(leg.contains("stale"), "the staleness is named at the walk");
        // The gate wraps the whole scan loop, not just the print.
        let flat_leg = flat(&leg);
        assert!(
            flat_leg.contains("whileon_cpu==0&&tw<48"),
            "on_cpu gates the loop head"
        );
    }

    // === defect pins verbatim ===

    /// The review file's five defect pins assert the correct
    /// state and flip green only through this lane's fixes --
    /// the pin names exist verbatim, zero edits; the review doc's
    /// findings stay byte-stable and the corrective addendum
    /// marks each CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_m_w15ir_rev1_stale_crash_addresses",
            "defect_m_w15ir_rev2_init_band_covers_full_extent",
            "defect_n_w15ir_rev3_probe_park_evidence_committed",
            "defect_n_w15ir_rev4_rip_read_error_skips_census",
            "defect_n_w15ir_rev5_running_sp_scan_gated",
        ] {
            assert!(rev.contains(name), "missing defect pin {name}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W15IR-REV-{n}")),
                "missing finding F-W15IR-REV-{n}"
            );
        }
        let addendum = doc
            .split("Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(addendum.matches("CLOSED").count(), 5);
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the corr
    /// doc, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w15-init-runs |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w15-init-runs |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w15_init_runs;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w15_init_runs;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w15_init_runs\""), "MODS admit");
        assert!(lib.contains("\"| corr-w15-init-runs |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=5 {
            assert!(
                corr.contains(&format!("F-W15IR-REV-{n}")),
                "corr doc missing F-W15IR-REV-{n}"
            );
        }
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }
}
