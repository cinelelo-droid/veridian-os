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

    /// The whole image/BSS window is claimed before being reserved,
    /// copied, mapped, and recorded at the selected physical base.
    #[test]
    fn deposit_claim_order_and_consumers() {
        let m = read_anchor(MAIN_RS);
        let load = pos(&m, "let kernel_data = load_kernel_file();");
        let window = pos(&m, "KernelWindow::for_image(kernel_size)");
        let claim = pos(&m, "claim_kernel_window(kernel_window)");
        let extent = pos(&m, "kernel_window.range_at(kernel_phys).unwrap()");
        let shield = pos(&m, "PendingReservedSink::push(kernel_phys, kernel_end)");
        let dest = pos(&m, "let dest = kernel_phys as *mut u8;");
        let copy = pos(
            &m,
            "copy_nonoverlapping(kernel_data.as_ptr(), dest, kernel_data.len())",
        );
        let pt = pos(&m, "paging::setup_page_tables(kernel_phys, kernel_window)");
        let boot_info = pos(&m, "boot_info.kernel_phys_start = kernel_phys;");
        assert!(
            load < window
                && window < claim
                && claim < extent
                && extent < shield
                && shield < dest
                && dest < copy
                && copy < pt
                && pt < boot_info,
            "window sizing/claim -> reserve -> copy/map -> BootInfo ordering broken"
        );
        let flat: String = m.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            !flat.contains("PendingReservedSink::push(KERNEL_PHYS_LOAD"),
            "the pending-reserved push stopped shielding the selected range"
        );
    }

    /// A single firmware allocation claims every page in the window;
    /// relocation candidates must fit wholly inside a conventional
    /// descriptor and the preferred base is tried first.
    #[test]
    fn deposit_relocates_on_foreign_window() {
        let m = read_anchor(MAIN_RS);
        let cds = body(&m, "fn claim_kernel_window(");
        assert!(
            cds.contains("boot::memory_map(MemoryType::LOADER_DATA)"),
            "the scan stopped reading the firmware memory map"
        );
        assert!(
            cds.contains("claim(KERNEL_PHYS_LOAD)"),
            "the link-fixed window lost its preferred-candidate check"
        );
        assert!(
            cds.contains("desc.ty != MemoryType::CONVENTIONAL"),
            "candidate runs no longer require free pages"
        );
        assert!(
            cds.contains("window.candidate_in(desc.phys_start, size)"),
            "candidates are no longer bounded by the full window"
        );
        // One UEFI request claims the complete extent, so a failed
        // candidate cannot leave a prefix allocated by this loop.
        assert!(
            cds.contains("AllocateType::Address(base)"),
            "the selected base is not claimed"
        );
        assert!(
            cds.contains("window.page_count()"),
            "the claim no longer covers every window page"
        );
        assert!(
            cds.matches("boot::allocate_pages(").count() == 1,
            "a candidate is claimed by more than one firmware allocation"
        );
        assert!(
            !cds.contains("free_pages") && !cds.contains("for p in"),
            "claim failure can leave a partial candidate allocated"
        );
    }

    /// If no descriptor can provide a complete window, boot fails
    /// closed instead of continuing with an unclaimed image range.
    #[test]
    fn no_contiguous_kernel_window_fails_closed() {
        let m = read_anchor(MAIN_RS);
        assert!(
            m.contains("claim_kernel_window(kernel_window)")
                && m.contains("No contiguous firmware-owned kernel window available"),
            "missing kernel-window claim or fail-closed boot path"
        );
        let claim = body(&m, "fn claim_kernel_window(");
        assert!(
            claim.contains("window.page_count()") && claim.contains("None"),
            "failure does not refuse the whole-window claim"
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
        let diff = git(&["diff", &format!("{BASE}..{LANE_HEAD}"), "--", LOADER_RS]);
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
