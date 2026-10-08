//! W25-BOOT-DEPOSIT lane -- repairs the F-BOOT-1 remediation
//! overshoot that hard-blocked every guest carrier run
//! (docs/tracku/W25_BOOT_DEPOSIT.md); production bytes limited to
//! bootloader/src/main.rs per the dispatch's grant.
//!
//!   The w25-loader-harden lane (d15cb790f) closed F-BOOT-1
//!   fail-closed: the deposit span KERNEL_PHYS_LOAD .. +kernel_pages
//!   is claimed per-page via AllocateType::Address and any unclaimed
//!   page panics `kernel deposit pages pre-owned`. On carrier VMs
//!   the panic fired deterministically at 775/2325 pages, wedging
//!   every carrier leg.
//!
//!   The census (kernel/logs/w25-boot-deposit/deposit-census.log)
//!   falsified the suspected self-collision: kernel_data lands at
//!   ~0x2d7 (AllocateAnyPages serves high), and the pre-owned pages
//!   are FOREIGN firmware structures -- 242 ACPI_NON_VOLATILE at
//!   0x806000..0x900000 plus BOOT_SERVICES_DATA starting at
//!   0x900000. Foreign pages were owned before our image ran, so
//!   no claim ordering can evict them. The kernel's phys base is
//!   link-fixed (kernel/linker.ld KERNEL_LMA = 0x200000 and pmm.rs
//!   kernel_phys_range hardcode), but that only fixes the flat
//!   copy's identity on the kernel side -- the loader-side deposit
//!   base is a parameter already taken by setup_page_tables and
//!   written to boot_info.kernel_phys_start, so the deposit
//!   relocates: KERNEL_PHYS_LOAD stays the preferred candidate and,
//!   when its window carries foreign pages, the lowest free,
//!   2 MiB-aligned contiguous CONVENTIONAL span under the identity
//!   window is claimed instead.
//!
//! Scope: production bytes limited to bootloader/src/main.rs.
//! Everything else is records/test-domain: this pin file, lib.rs
//! x3 admits, TRACK-U END row, lane doc, sidecar, .gitignore
//! negations, evidence under kernel/logs/w25-boot-deposit/.
//!
//! Lane doc `docs/tracku/W25_BOOT_DEPOSIT.md`; sidecar
//! `kernel/logs/solo-integration/w25-boot-deposit.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_boot_deposit.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "6526f98d7040613b51390315ef869eaaf7f7f12f";
    /// The wave1/integration tip this lane branched off.
    const BASE: &str = "8c83c7f95";
    const MAIN_RS: &str = "bootloader/src/main.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_BOOT_DEPOSIT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-boot-deposit.cmd.txt";
    const MARK: &str = "w25-boot-deposit";

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// Byte offset of `needle` inside `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle).expect("needle missing")
    }

    /// `needle`'s brace-balanced body inside `text` (handles nested
    /// fn bodies -- the `\n}\n` idiom undershoots inside impls).
    fn body(text: &str, needle: &str) -> String {
        let start = text
            .find(needle)
            .unwrap_or_else(|| panic!("{needle} missing"));
        let brace = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in text[brace..].char_indices() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return text[start..brace + i + 1].into();
                }
            }
        }
        panic!("unclosed body for {needle}")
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
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths...>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT");
        let range = format!("{BASE}..{LANE_HEAD}");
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

    // === The deposit relocates when the link-fixed window carries
    //        foreign firmware pages; the per-page claim still runs
    //        fail-closed on whatever the map reported free.

    /// The claim is per-page over a map-selected span, precedes the
    /// deposit copy, the pending-reserved push, and the page-table
    /// setup that binds the higher-half map to the same base.
    /// KERNEL_PHYS_LOAD survives as the preferred candidate, not the
    /// destination literal.
    #[test]
    fn deposit_claim_order_and_consumers() {
        let m = read_anchor(MAIN_RS);
        let load = pos(&m, "let kernel_data = load_kernel_file();");
        let claim = pos(&m, "claim_deposit_span(kernel_pages, &mut failed_pages)");
        let shield = pos(&m, "PendingReservedSink::push(deposit_phys");
        let dest = pos(&m, "let dest = deposit_phys as *mut u8;");
        let copy = pos(&m, "copy_nonoverlapping(kernel_data.as_ptr(), dest, kernel_data.len())");
        let pt = pos(
            &m,
            "paging::setup_page_tables(deposit_phys, kernel_size, stack_phys",
        );
        assert!(
            load < claim && claim < shield && shield < dest && dest < copy && copy < pt,
            "deposit claim -> shield -> copy -> page-table ordering broken"
        );
        // The relocated base feeds every consumer that used to
        // hardwire KERNEL_PHYS_LOAD; the constant itself survives
        // only as the preferred candidate + const declaration.
        assert!(
            m.contains("boot_info.kernel_phys_start = deposit_phys;"),
            "boot_info no longer records the actual deposit base"
        );
        assert!(
            m.contains("[BOOT] Kernel deposit: {kernel_pages} pages at {deposit_phys:#x}"),
            "the deposit relocation log line moved"
        );
        assert!(
            m.contains("const KERNEL_PHYS_LOAD: u64 = 0x200000"),
            "the link-fixed preferred-base constant was removed"
        );
        let flat: String = m.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            !flat.contains("KERNEL_PHYS_LOADas*mutu8"),
            "the copy still targets the hardwired window"
        );
        assert!(
            !flat.contains("PendingReservedSink::push(KERNEL_PHYS_LOAD"),
            "the pending-reserved push stopped shielding the real span"
        );
    }

    /// The relocation scan itself: KERNEL_PHYS_LOAD wins only when
    /// its whole window is CONVENTIONAL-free; otherwise the lowest
    /// free, 2 MiB-aligned, contiguous CONVENTIONAL span under the
    /// identity window is claimed.
    #[test]
    fn deposit_relocates_on_foreign_window() {
        let m = read_anchor(MAIN_RS);
        let cds = body(&m, "fn claim_deposit_span(");
        assert!(
            cds.contains("boot::memory_map(MemoryType::LOADER_DATA)"),
            "the scan stopped reading the firmware memory map"
        );
        assert!(
            cds.contains("map_window_free(&map, KERNEL_PHYS_LOAD, span)"),
            "the link-fixed window lost its preferred-candidate check"
        );
        assert!(
            cds.contains("d.ty != MemoryType::CONVENTIONAL"),
            "candidate runs no longer require free pages"
        );
        assert!(
            cds.contains("& !0x1F_FFFF"),
            "the candidate base lost 2 MiB alignment"
        );
        assert!(
            cds.contains("IDENTITY_WINDOW_MAX"),
            "the deposit is unbounded above the identity window"
        );
        // The map scan only *selects* the span; the per-page
        // AllocateType::Address claims are what make it ours, and a
        // rejection is recorded for the census -- never skipped.
        assert!(
            cds.contains("AllocateType::Address(phys)"),
            "the per-page fail-loud claim went away"
        );
        assert!(
            cds.contains("MemoryType::LOADER_DATA"),
            "claims no longer tag LOADER_DATA"
        );
        assert!(
            cds.contains("failed.push(phys)"),
            "claim failures are not collected for the census"
        );
        let mwf = body(&m, "fn map_window_free(");
        assert!(
            mwf.contains("d.ty != MemoryType::CONVENTIONAL"),
            "window-free stopped honoring foreign map types"
        );
    }

    /// F-BOOT-1's security property is preserved end-to-end: a page
    /// that rejects its claim despite a free map entry (drift or a
    /// snapshot lie) refuses the boot; the panic still names the
    /// unclaimed count and carries the census digest -- the
    /// memory-map type of the offending pages.
    #[test]
    fn fail_closed_panic_carries_map_type() {
        let m = read_anchor(MAIN_RS);
        assert!(
            m.contains(
                "[BOOT] {unclaimed}/{kernel_pages} kernel deposit pages pre-owned ({digest})"
            ),
            "the fail-closed panic lost the page count or the map-type digest"
        );
        assert!(
            m.contains("refusing to boot (F-BOOT-1 fail-closed)"),
            "the panic lost the fail-closed marker"
        );
        // The census still runs BEFORE the panic and walks the map.
        let census = pos(&m, "deposit_census(&failed_pages)");
        let panic = pos(&m, "kernel deposit pages pre-owned");
        assert!(census < panic, "panic fires before the census runs");
        let dc = body(&m, "fn deposit_census(");
        assert!(
            dc.contains("boot::memory_map(MemoryType::LOADER_DATA)"),
            "the census stopped walking the firmware memory map"
        );
        assert!(
            dc.contains("type={:?}"),
            "the census no longer prints each page's map type"
        );
        assert!(
            dc.contains("[BOOT-CENSUS] pre-owned run"),
            "the census run print is gone"
        );
        // A refused candidate collects failures; a candidate that
        // claims cleanly is the deposit. No success is returned
        // while any page rejects.
        let cds = body(&m, "fn claim_deposit_span(");
        assert!(
            cds.contains("ok = false") && cds.contains("failed.push(phys)"),
            "a rejected page no longer fails its candidate"
        );
        assert!(
            cds.contains("return Some(base)") && cds.contains("None"),
            "the claim lost its success/refusal arms"
        );
    }

    // === Lane bookkeeping: scope guard, TRACK-U END row, lib.rs x3
    //        admits, lane doc + sidecar, authored surfaces US-ASCII.

    /// Production bytes are limited to the granted surface
    /// (bootloader/src/main.rs only): zero kernel/src, zero init,
    /// zero shared/libveridian/pm/tools/vmm_smoke/crates bytes; the
    /// TRACKER delta adds only this lane's END row; every authored
    /// file sits on a declared surface.
    #[test]
    fn fix_scope_defect_sites_only() {
        let mut ksrc = diff_names(&["kernel/src"]);
        ksrc.sort();
        assert!(
            ksrc.is_empty(),
            "kernel/src delta beyond the grant: {ksrc:?}"
        );
        // Zero production bytes anywhere else; bootloader delta is
        // main.rs only.
        for dir in [
            "shared",
            "libveridian",
            "init",
            "pm",
            "tools",
            "vmm_smoke",
            "crates",
            "kernel/payloads",
        ] {
            let names = diff_names(&[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        let bl = diff_names(&["bootloader"]);
        assert_eq!(
            bl,
            vec![MAIN_RS.to_string()],
            "bootloader delta beyond main.rs: {bl:?}"
        );
        // The TRACKER delta adds only this lane's END row.
        let range = format!("{BASE}..{LANE_HEAD}");
        for l in git(&["diff", "-U0", range.as_str(), "--", TRACKER]).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| w25-boot-deposit |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            MAIN_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
        ];
        for f in diff_names(&["."]) {
            if f.starts_with("kernel/logs/w25-boot-deposit/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    /// The init-side stage_span `base:`/`limit:` mega-line is a
    /// frozen union surface -- the lane window must carry zero
    /// init/src bytes, and the loader.rs diff must not touch it.
    #[test]
    fn stage_span_mega_line_untouched() {
        let diff = git(&[
            "diff",
            &format!("{BASE}..{LANE_HEAD}"),
            "--",
            LOADER_RS,
        ]);
        for line in diff.lines() {
            if line.starts_with('+') || line.starts_with('-') {
                if line.starts_with("+++") || line.starts_with("---") {
                    continue;
                }
                assert!(
                    !line.contains("limit: 4096") && !line.contains("Re-aim (w25-"),
                    "the frozen stage_span union line moved: {line}"
                );
            }
        }
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3
    /// admits (sorted MODS + sorted ROWS + END decl), lane doc +
    /// sidecar authored, .gitignore negations, US-ASCII on authored
    /// surfaces.
    #[test]
    fn fix_bookkeeping() {
        assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-boot-deposit |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-boot-deposit");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_boot_deposit;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_boot_deposit;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_boot_deposit\""), "MODS admit");
        assert!(lib.contains("\"| w25-boot-deposit |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_arch_diag" < "r_fix_boot_deposit"
        // < "r_fix_cap_destroy".
        let mine = line_idx(&lib, "\"r_fix_boot_deposit\"");
        let prev = line_idx(&lib, "\"r_fix_arch_diag\"");
        let next = line_idx(&lib, "\"r_fix_cap_destroy\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-blk-write-path-rev |" <
        // "| w25-boot-deposit |" < "| w25-bpf |".
        let my_row = line_idx(&lib, "\"| w25-boot-deposit |\"");
        let prev_row = line_idx(&lib, "\"| w25-blk-write-path-rev |\"");
        let next_row = line_idx(&lib, "\"| w25-bpf |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in ["F-BOOT-1", MARK] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_boot_deposit") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
