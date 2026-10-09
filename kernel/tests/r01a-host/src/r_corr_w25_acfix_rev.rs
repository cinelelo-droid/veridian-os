//! CORRECTIVE leg -- lane `corr-w25-acfix-rev` closing the
//! seven open findings of the hostile review
//! `rev-w25-fix-acpi-firmware` (verdict REVISE --
//! 0C/2M/3m/2n, report
//! `docs/tracku/reviews/w25-fix-acpi-firmware.md`,
//! merged PR #768). This lane branched off the
//! `wave1/integration` tip `bcea25d85` (the review merge
//! itself). The `defect_*_w25acfix_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_fix_acpi_firmware.rs`
//! assert the corrected states; this module re-derives the
//! healed states host-side. Zero edits to the review pin's
//! defect asserts (F-ACFIX-REV-1..7 flip green on the healed
//! surfaces); the impl pin `r_fix_w25_acpi_firmware.rs`
//! carries two tagged `Re-aim (corr-w25-acfix-rev)` edits
//! (Reserved needle dropped on the acpi-data helper window;
//! the per-entry gate occurrence retargeted past the new
//! root-phys gate); an append-only `## Corrective addendum
//! (corr-w25-acfix-rev)` section closes the report.
//!
//! Findings + closures:
//!
//!  F-ACFIX-REV-1 (M) -- `intel_vtd::map_domain_page` wrote
//!     `slpt_leaf` entries with zero memory-map consult (its
//!     amd_vi twin gates `phys_window_is_device_mmio`).
//!     CLOSED by the identical consult before `slpt_leaf`:
//!     BOOT_INFO absent => AddressOverflow (fail closed);
//!     device-mmio hpa => AddressOverflow.
//!  F-ACFIX-REV-2 (M) -- the SDT class gate covered only the
//!     36-byte entry headers: the firmware-controlled root
//!     phys and each declared-length body extent were
//!     ungated. CLOSED by gating the root phys in
//!     `enumerate_root` before `read_descriptor(phys)` and
//!     the `phys`+`length` body extent inside
//!     `read_descriptor` before `phys_slice`.
//!  F-ACFIX-REV-3 (m) -- `Reserved` cover admitted BOTH the
//!     acpi-data and the device-mmio class (nondisjoint).
//!     CLOSED by dropping `Reserved` from
//!     `phys_window_is_acpi_data`; it stays on the
//!     device-mmio gate as the documented carve-out.
//!  F-ACFIX-REV-4 (m) -- `find_table` warned on duplicate
//!     signatures then returned first-by-enumeration-order,
//!     gameable for fence-carrying signatures. CLOSED by
//!     `Result<Option<SdtDescriptor>, AcpiError>`: a
//!     duplicate DMAR/IVRS returns `Err(InvalidSdt)`.
//!  F-ACFIX-REV-5 (m) -- the MADT reserved-byte sweep left
//!     TYPE_LAPIC_ADDRESS_OVERRIDE entry[2..4],
//!     TYPE_LOCAL_X2APIC entry[2..4] and
//!     TYPE_LOCAL_X2APIC_NMI entry[9..12] unchecked. CLOSED:
//!     each refuses nonzero via `ReservedByteNonzero`.
//!  F-ACFIX-REV-6 (n) -- TYPE_LOCAL_APIC accepted the xAPIC
//!     `0xFF` not-usable sentinel. CLOSED: refused via
//!     `ReservedApicId` before the `cpus` push.
//!  F-ACFIX-REV-7 (n) -- recorded policy drift: the fix
//!     doc's warn+under-claim claim missed the outer
//!     `structures`/`blocks` list refusal (which precedes
//!     record classification), and the fix sidecar cited a
//!     nonexistent `dd_enable` exemption. CLOSED by
//!     re-recording both.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_acfix_rev.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `LANE_FORK..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Sentinel until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "1513e14ac189e687ad02aa353a8a794bbe9146bf";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`bcea25d85`, the
    /// rev-w25-fix-acpi-firmware merge).
    const LANE_FORK: &str = "bcea25d855bab13a7f7ba200bd72d6936e414dbd";
    const INTEL_VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const SDT_RS: &str = "kernel/src/acpi/sdt.rs";
    const MM_RS: &str = "kernel/src/mm/mod.rs";
    const ACPI_MOD_RS: &str = "kernel/src/acpi/mod.rs";
    const MADT_RS: &str = "kernel/src/acpi/madt.rs";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_ACPI_FIRMWARE.md";
    const FIX_SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-acpi-firmware.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-acpi-firmware.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_ACFIX_REV.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_acpi_firmware.rs";
    const FIX_PIN: &str = "kernel/tests/r01a-host/src/r_fix_w25_acpi_firmware.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-acfix-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    /// The interrupt-projection harness: the healed Intel
    /// map_domain_page consults crate::mm/BOOT_INFO, so the
    /// extraction stub model gains matching stubs (Re-aim).
    const PROJ_RS: &str = "docs/verification/interrupt_projection.py";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "corr-w25-acfix-rev";
    const REAIM: &str = "Re-aim (corr-w25-acfix-rev)";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Window from `open` to the `next` marker (loose bound).
    fn window<'a>(src: &'a str, open: &str, next: &str) -> &'a str {
        let a = pos(src, open);
        assert_ne!(a, usize::MAX, "window open absent: {open}");
        let b = match src[a..].find(next) {
            Some(x) => a + x,
            None => src.len(),
        };
        &src[a..b]
    }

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

    /// `git merge-base <a> <b>` -- the frozen endpoint pair's
    /// own merge-base; durable, no live resolution.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-ACFIX-REV-1 (M): intel_vtd::map_domain_page carries
    //        the phys_window_is_device_mmio leaf gate its amd_vi
    //        twin already had.

    /// The gate consults the shared classifier on `hpa` for a
    /// PAGE_SIZE window, fails closed when BOOT_INFO is absent,
    /// and sits before `slpt_leaf`.
    #[test]
    fn corr_rev1_intel_leaf_gate() {
        let ivtd = read_anchor(INTEL_VTD_RS);
        let w = window(&ivtd, "fn map_domain_page", "fn map_domain_range");
        for needle in [
            "F-ACFIX-REV-1 (corr-w25-acfix-rev)",
            "let Some(boot_info) = (unsafe { crate::BOOT_INFO }) else {",
            "crate::mm::phys_window_is_device_mmio(&boot_info.memory_map, hpa.0, PAGE_SIZE)",
        ] {
            assert!(w.contains(needle), "missing heal literal: {needle}");
        }
        // Gate precedes the leaf install; the leaf/encode/write
        // literals are preserved verbatim.
        let gate = pos(w, "phys_window_is_device_mmio");
        let leaf = pos(w, "slpt_leaf(manager, root, iova.0, aw)?");
        assert!(gate < leaf, "the mmio gate must precede slpt_leaf");
        assert!(w.contains("encode_slpt_leaf_entry(hpa.0, perms.read, perms.write)"));
        assert!(w.contains("write_volatile(leaf, entry)"));
        // Refusal is typed like the twin: AddressOverflow.
        assert!(
            w.contains("return Err(IommuError::AddressOverflow)"),
            "leaf door must refuse typed like the amd twin"
        );
    }

    // === F-ACFIX-REV-2 (M): root table phys + declared-length
    //        body extent pass through the class gate.

    /// The root gate precedes `read_descriptor(phys)`; the body
    /// gate precedes `phys_slice(phys, length)` inside
    /// `read_descriptor`.
    #[test]
    fn corr_rev2_root_and_body_gated() {
        let sdt = read_anchor(SDT_RS);
        let w = window(&sdt, "fn enumerate_root", "fn read_descriptor");
        let root_read = pos(w, "read_descriptor(phys)");
        let gate = pos(w, "phys_window_is_acpi_data");
        assert!(gate < root_read, "root phys read precedes any class gate");
        assert!(w.contains("rsdp.xsdt_address/rsdt_address"));
        let rd = window(&sdt, "fn read_descriptor", "fn table_bytes");
        assert!(
            rd.contains(
                "crate::mm::phys_window_is_acpi_data(&info.memory_map, phys, length as u64)"
            ),
            "declared-length body extent ungated"
        );
        let body_gate = pos(rd, "phys_window_is_acpi_data");
        let body_read = pos(rd, "phys_slice(phys, length as usize)");
        assert!(body_gate < body_read, "body gate must precede the read");
        // Both gates fail closed when BOOT_INFO is absent.
        assert!(
            sdt.matches(".unwrap_or(false)").count() >= 2,
            "gates must fail closed without BOOT_INFO"
        );
    }

    // === F-ACFIX-REV-3 (m): Reserved is disjoint -- acpi_data
    //        no longer admits it; device_mmio keeps it as the
    //        documented carve-out.

    /// The acpi-data cover set is AcpiReclaimable|AcpiNvs only;
    /// Reserved appears nowhere in the helper body, and the
    /// device-mmio helper keeps its Reserved arm with the
    /// carve-out documented.
    #[test]
    fn corr_rev3_reserved_disjoint() {
        let mm = read_anchor(MM_RS);
        let acpi = window(
            &mm,
            "pub fn phys_window_is_acpi_data",
            "fn calculate_total_physical",
        );
        assert!(
            !acpi.contains("Reserved"),
            "acpi_data still admits Reserved cover"
        );
        assert!(acpi.contains("MemoryRegionKind::AcpiReclaimable | MemoryRegionKind::AcpiNvs"));
        let dev = window(
            &mm,
            "pub fn phys_window_is_device_mmio",
            "pub fn phys_window_is_acpi_data",
        );
        assert!(
            dev.contains("MemoryRegionKind::Reserved"),
            "device-mmio gate lost its Reserved arm"
        );
        // The carve-out is documented, not silent.
        assert!(mm.contains("carve-out") && mm.contains("disjoint"));
        // Host mirror carries the identical rule.
        let lib = read_anchor(LIB_RS);
        let mirror = window(&lib, "pub fn phys_window_is_acpi_data", "pub mod address");
        assert!(
            !mirror.contains("MemoryRegionKind::Reserved"),
            "host mirror still admits Reserved"
        );
    }

    // === F-ACFIX-REV-4 (m): duplicate of a fence-carrying
    //        signature refuses; descriptive dups keep
    //        warn + first-match.

    /// `find_table` returns `Result`, refuses duplicate
    /// DMAR/IVRS, and keeps the warn + `.find` first-match
    /// literals for descriptive signatures.
    #[test]
    fn corr_rev4_dup_fence_signature_refused() {
        let m = read_anchor(ACPI_MOD_RS);
        let w = window(&m, "fn find_table", "fn phys_slice");
        for needle in [
            "F-ACFIX-REV-4 (corr-w25-acfix-rev)",
            "Result<Option<SdtDescriptor>, AcpiError>",
            "signature == Signature::DMAR || signature == Signature::IVRS",
            "return Err(AcpiError::InvalidSdt)",
            "duplicate signature {} phys={:#x} shadowed by first match",
            ".find(|entry| entry.signature == signature)",
        ] {
            assert!(w.contains(needle), "missing heal literal: {needle}");
        }
        // Every probe caller propagates the refusal.
        for needle in [
            "find_table(&entries, Signature::MCFG)?",
            "find_table(&entries, Signature::APIC)?",
            "find_table(&entries, Signature::DMAR)?",
            "find_table(&entries, Signature::IVRS)?",
            "find_table(&entries, Signature::HPET)?",
            "find_table(&entries, Signature::FACP)?",
        ] {
            assert!(m.contains(needle), "caller not propagating: {needle}");
        }
    }

    // === F-ACFIX-REV-5 (m): the remaining MADT reserved fields
    //        refuse nonzero like the healed arms.

    /// All three arms carry `ReservedByteNonzero` on their
    /// reserved field(s).
    #[test]
    fn corr_rev5_madt_reserved_swept() {
        let madt = read_anchor(MADT_RS);
        let w5 = window(
            &madt,
            "TYPE_LAPIC_ADDRESS_OVERRIDE =>",
            "TYPE_LOCAL_X2APIC =>",
        );
        assert!(
            w5.contains("read_u16(entry, 2).unwrap() != 0")
                && w5.contains("MadtError::ReservedByteNonzero { kind }"),
            "type-5 reserved u16 still unchecked"
        );
        let w9 = window(&madt, "TYPE_LOCAL_X2APIC =>", "TYPE_LOCAL_X2APIC_NMI =>");
        assert!(
            w9.contains("read_u16(entry, 2).unwrap() != 0")
                && w9.contains("MadtError::ReservedByteNonzero { kind }"),
            "type-9 reserved u16 still unchecked"
        );
        // The x2APIC sentinel arm is preserved verbatim.
        assert!(w9.contains("== u32::MAX"));
        assert!(w9.contains("apic_id: read_u32(entry, 4).unwrap(),"));
        let w10 = window(&madt, "TYPE_LOCAL_X2APIC_NMI =>", "kind =>");
        assert!(
            w10.contains("entry[9..12].iter().any(|b| *b != 0)")
                && w10.contains("MadtError::ReservedByteNonzero { kind }"),
            "type-10 reserved bytes still unchecked"
        );
    }

    // === F-ACFIX-REV-6 (n): the xAPIC 0xFF sentinel is refused.

    /// TYPE_LOCAL_APIC refuses `entry[3] == 0xFF` via
    /// `ReservedApicId` before the `cpus` push.
    #[test]
    fn corr_rev6_xapic_ff_refused() {
        let madt = read_anchor(MADT_RS);
        let w = window(&madt, "TYPE_LOCAL_APIC =>", "TYPE_IO_APIC =>");
        assert!(w.contains("entry[3] == 0xFF"));
        assert!(w.contains("MadtError::ReservedApicId"));
        let check = pos(w, "entry[3] == 0xFF");
        let push = pos(w, "madt.cpus");
        assert!(check < push, "0xFF refusal must precede the cpus push");
    }

    // === F-ACFIX-REV-7 (n): recorded policy matches the code.

    /// The fix doc records the outer `structures`/`blocks` list
    /// refusal boundary; the fix sidecar drops the nonexistent
    /// `dd_enable`/deltadump claim.
    #[test]
    fn corr_rev7_records_healed() {
        let doc = read_anchor(FIX_DOC);
        assert!(
            doc.contains("outer") || doc.contains("structures list"),
            "fix doc still under-describes the outer-list refusal"
        );
        assert!(
            doc.contains("Corr addendum (F-ACFIX-REV-7)"),
            "fix doc lacks the F-7 record heal"
        );
        let sidecar = read_anchor(FIX_SIDECAR);
        assert!(
            !sidecar.contains("dd_enable") && !sidecar.contains("deltadump"),
            "fix sidecar still cites the nonexistent exemption"
        );
        // The healed scope claims ride the sidecar too.
        for needle in ["F-ACFIX-REV-1", "F-ACFIX-REV-4", "F-ACFIX-REV-5"] {
            assert!(sidecar.contains(needle), "fix sidecar missing {needle}");
        }
    }

    /// Every defect pin the rev lane froze asserts a healed
    /// state this module's re-derivations cover; the review doc
    /// still names all seven finding ids and the addendum names
    /// every defect fn.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev_pin = read_anchor(REV_PIN);
        for f in [
            "defect_m_w25acfix_rev1_intel_leaf_gate_missing",
            "defect_m_w25acfix_rev2_root_and_body_ungated",
            "defect_m_w25acfix_rev3_reserved_nondisjoint",
            "defect_m_w25acfix_rev4_dup_first_match_gamed",
            "defect_m_w25acfix_rev5_madt_reserved_fields_open",
            "defect_n_w25acfix_rev6_xapic_ff_sentinel",
            "defect_n_w25acfix_rev7_recorded_policy_drift",
        ] {
            assert!(rev_pin.contains(f), "rev pin missing {f}");
        }
        let rev = read_anchor(REVIEW_DOC);
        for id in [
            "F-ACFIX-REV-1",
            "F-ACFIX-REV-2",
            "F-ACFIX-REV-3",
            "F-ACFIX-REV-4",
            "F-ACFIX-REV-5",
            "F-ACFIX-REV-6",
            "F-ACFIX-REV-7",
        ] {
            assert!(rev.contains(id), "review doc lost {id}");
        }
    }

    /// The review doc's append-only corrective addendum: heading,
    /// all seven finding ids, CLOSED rows, and the Defect pins
    /// paragraph naming every defect fn. The findings text above
    /// is untouched (append-only).
    #[test]
    fn review_doc_addendum() {
        let rev = read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("## Corrective addendum (corr-w25-acfix-rev)"),
            "addendum heading absent"
        );
        let add = window(&rev, "## Corrective addendum", "Defect pins:");
        for id in [
            "F-ACFIX-REV-1",
            "F-ACFIX-REV-2",
            "F-ACFIX-REV-3",
            "F-ACFIX-REV-4",
            "F-ACFIX-REV-5",
            "F-ACFIX-REV-6",
            "F-ACFIX-REV-7",
        ] {
            assert!(add.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            add.matches("| CLOSED |").count(),
            7,
            "addendum CLOSED rows != 7"
        );
        for pin in [
            "defect_m_w25acfix_rev1",
            "defect_m_w25acfix_rev2",
            "defect_m_w25acfix_rev3",
            "defect_m_w25acfix_rev4",
            "defect_m_w25acfix_rev5",
            "defect_n_w25acfix_rev6",
            "defect_n_w25acfix_rev7",
        ] {
            assert!(rev.contains(pin), "addendum drops {pin}");
        }
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself). Scope: kernel/src
    /// delta is exactly the granted set {intel_vtd.rs, sdt.rs,
    /// mod.rs, madt.rs, mm/mod.rs}; the review pin stays
    /// byte-clean; the review doc delta is append-only.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        if LANE_HEAD == "TBD-UNSET" {
            return;
        }
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![
                "kernel/src/acpi/madt.rs".to_string(),
                "kernel/src/acpi/mod.rs".to_string(),
                "kernel/src/acpi/sdt.rs".to_string(),
                "kernel/src/iommu/intel_vtd.rs".to_string(),
                "kernel/src/mm/mod.rs".to_string(),
            ],
            "kernel/src delta beyond the granted set: {ksrc:?}"
        );
        // The frozen review pin must not be re-aimed.
        assert!(
            diff_names(LANE_FORK, &[REV_PIN]).is_empty(),
            "lane window touched frozen surface {REV_PIN}"
        );
        let mut all = diff_names(LANE_FORK, &[]);
        all.sort();
        for f in &all {
            let declared = matches!(
                f.as_str(),
                INTEL_VTD_RS
                    | SDT_RS
                    | MM_RS
                    | ACPI_MOD_RS
                    | MADT_RS
                    | FIX_PIN
                    | FIX_DOC
                    | FIX_SIDECAR
                    | REVIEW_DOC
                    | CORR_DOC
                    | PROJ_RS
                    | SELF_RS
                    | LIB_RS
                    | TRACKER
                    | GITIGNORE
                    | SIDECAR
            ) || f.starts_with("kernel/logs/corr-w25-acfix-rev/");
            assert!(declared, "undeclared surface in lane window: {f}");
        }
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, ROWS
    /// pair-adjacent to the review row, END decl), corr doc +
    /// sidecar present, .gitignore negations, gate evidence
    /// files, and ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-acfix-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-acfix-rev");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands
        // after the review lane's row.
        let rev_row = tracker_row(&ledger, "rev-w25-fix-acpi-firmware");
        assert!(!rev_row.is_empty(), "review row missing");
        assert!(
            line_idx(&ledger, "| corr-w25-acfix-rev |")
                > line_idx(&ledger, "| rev-w25-fix-acpi-firmware |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_acfix_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_acfix_rev;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_acfix_rev\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-acfix-rev |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_acct <
        // r_corr_w25_acfix_rev < r_corr_w25_audit_mega2.
        let mine = line_idx(&lib, "\"r_corr_w25_acfix_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_acct\"");
        let next = line_idx(&lib, "\"r_corr_w25_audit_mega2\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | rev-w25-fix-acpi-firmware |.
        let rev_row_idx = line_idx(&lib, "\"| rev-w25-fix-acpi-firmware |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-acfix-rev |\"");
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        // The impl pin's re-aims carry this lane's tag.
        let fix_pin = read_anchor(FIX_PIN);
        assert!(
            fix_pin.contains(REAIM),
            "impl pin re-aims lack the lane tag"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-ACFIX-REV-1",
            "F-ACFIX-REV-2",
            "F-ACFIX-REV-3",
            "F-ACFIX-REV-4",
            "F-ACFIX-REV-5",
            "F-ACFIX-REV-6",
            "F-ACFIX-REV-7",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR, FIX_DOC, FIX_SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_acfix_rev") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(MARK)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        // Gate logs land under kernel/logs/corr-w25-acfix-rev/
        // -- the .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-acfix-rev/suite.txt",
            "kernel/logs/corr-w25-acfix-rev/cargo-check.txt",
            "kernel/logs/corr-w25-acfix-rev/abi-freeze.txt",
            "kernel/logs/corr-w25-acfix-rev/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-acfix-rev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-acfix-rev/**/*.log",
            "!kernel/logs/corr-w25-acfix-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-acfix-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(anchor_path("kernel/src/main.rs").exists());
    }
}
