//! r_w25_audit_boot_handoff2 -- lane w25-audit-boot-handoff2
//! (branch w25-audit-boot-handoff2): the record-only deep static
//! audit of the boot->kernel handoff pinned at the lane's frozen
//! base `518bbb28e76019568d74edc9d7b8cde8e99a052c` (the
//! wave1/integration SHA pinned at dispatch; the audited SHA is the
//! pinned base itself, the window above it is records-only).
//!
//!   * Scope: bootloader/src/main.rs (681 loc) +
//!     bootloader/src/paging.rs (126) + shared/src/boot_info.rs (235)
//!     -- 1,042 lines deep-walked; kernel early BootInfo consumers
//!     (main `_start`, mm::{mod,pmm,vmm} reservation/direct-map
//!     setup) read as read-only supporting traces.
//!   * Verdicts: 0c / 1M / 1m / 4n new + 1 reclassification --
//!     F-BH2-1 (M) the deposit tail of the mapped kernel window is
//!     always unclaimed/unreserved (claim covers file pages only);
//!     PMM double-ownership only where tail bytes are `Usable` and
//!     outside the stale `[2MiB,44MiB]` reserve; F-BH2-2 (n)
//!     `kernel_phys_range` hardcodes 0x200000 so a relocated image
//!     is a surplus/deficit vs a relocated base (may overlap real
//!     image); F-BH2-3 is a DEDUP of canonical
//!     A-BOOT-1-3 (leaf PTEs `WRITABLE` no-NX, pd_extra alias,
//!     min(512), PT_FRAMES stash, +64MiB slack) kept as a dedup
//!     seat; n-class F-BH2-4 (`claim_deposit_span` leaks
//!     claimed-but-failed LOADER_DATA -> Reserved), F-BH2-5
//!     (`BootloaderReclaimable` is never reclaimed), F-BH2-6
//!     (`load_file` preallocates on firmware size), F-BH2-7 (m)
//!     `&mut BootInfo` over uninitialized LOADER_DATA pages is
//!     producer-side UB (enum/Option discriminants).
//!   * Findings F-BH2-1..7 in
//!     `docs/tracku/reviews/w25-audit-boot-handoff2.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-boot-handoff2`;
//!     `| audit-w25-boot-handoff2 |` is the TRACK-U END row; the
//!     contract sidecar
//!     `kernel/logs/solo-integration/audit-w25-boot-handoff2.cmd.txt`
//!     rides the lane window. The seven expected-red defect_bh2* test
//!     fns pin each finding's healed shape; the defect-site needle
//!     appears only inside them plus the census counter below.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/reviews/w25-audit-boot-handoff2.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_audit_boot_handoff2.rs";
    const BL_MAIN: &str = "bootloader/src/main.rs";
    const BL_PAGING: &str = "bootloader/src/paging.rs";
    const SH_BI: &str = "shared/src/boot_info.rs";
    const K_MAIN: &str = "kernel/src/main.rs";
    const K_MM: &str = "kernel/src/mm/mod.rs";
    const K_PMM: &str = "kernel/src/mm/pmm.rs";
    const K_VMM: &str = "kernel/src/mm/vmm.rs";
    const BASE: &str = "518bbb28e76019568d74edc9d7b8cde8e99a052c";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "4cfcf62df6a6580b4d312c96cd99e0c08b297910";
    const MERGE_HEAD: &str = "bb7daf1032064b209908796766d8f81af72bd78b";
    const CONTENT_HEAD: &str = "d77da65d5d0ba47a8738684436977503b348c599";

    /// The deep-walk census set (3 scope files) -- the recount runs
    /// over exactly this list, so the doc's totals are re-derivable
    /// and the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[BL_MAIN, BL_PAGING, SH_BI];

    fn historical_output(args: &[&str]) -> String {
        let output = Command::new("git")
            .args(args)
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .current_dir(repo_root())
            .output()
            .expect("read historical census");
        assert!(output.status.success(), "git {args:?}: {:?}", output.stderr);
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-boot-handoff2",
            "518bbb28",
            "0c / 1M / 1m / 4n",
            "F-BH2-1",
            "F-BH2-7",
            "Honest negatives",
            "Function coverage matrix",
            "1,042",
            "## Gates",
        ] {
            assert!(d.contains(needle), "review doc missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all seven rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-boot-handoff2"),
            "AUDIT_FINDINGS missing ### w25-audit-boot-handoff2"
        );
        let sec = f.find("### w25-audit-boot-handoff2").expect("section");
        let tail = &f[sec..];
        for n in 1..=7 {
            let row = format!("| F-BH2-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            let want = "| OPEN |";
            assert!(
                line.ends_with(want) || line.ends_with("| MERGED |"),
                "F-BH2-{n} row not {want}/MERGED: {line}"
            );
        }
    }

    /// Recount the audited revision; live ownership checks below cover successors.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|path| {
            let out = Command::new("git")
                .args(["show", &format!("{BASE}:{path}")])
                .current_dir(repo_root())
                .output()
                .expect("git show audited source");
            assert!(out.status.success(), "audited source missing: {BASE}:{path}");
            let text = String::from_utf8_lossy(&out.stdout);
            text.matches('\n').count() as u64
                + u64::from(!text.is_empty() && !text.ends_with('\n'))
        }).sum();
        assert_eq!(SCOPE.len(), 3, "scope file count drifted");
        assert_eq!(total, 1_042, "scope line census drifted");
    }

    /// F-BH2-1 (M): the mapped-window tail is unclaimed and unreserved --
    /// only the `[__bss_start,__bss_end)` subrange is BSS-active
    /// (live-zeroed pre-PMM); the rest is still `Usable`-imported
    /// free and writable-aliased in the adopted boot-PT window.
    /// the deposit `PendingReservedSink::push` covers only
    /// `kernel_pages` (file bytes) while `setup_page_tables` maps
    /// `kernel_size + KERNEL_STACK_SIZE + 64MiB` of phys; `_start`'s
    /// BSS-zero then writes to CONVENTIONAL pages the PMM imports
    /// free. Healed shape: the claimed/reserved deposit span covers
    /// the whole mapped window (or the claim is sized to the full
    /// virtual image incl. `.bss`) -- the file-bytes-only span is
    /// gone.
    #[test]
    fn defect_bh2_1_bss_tail_unclaimed_unreserved() {
        let s = read_anchor(BL_MAIN);
        assert!(
            !s.contains("deposit_phys + kernel_pages as u64 * 4096"),
            "F-BH2-1 healed: the deposit reserved span covers the whole mapped window"
        );
    }

    /// F-BH2-2 (n): `kernel_phys_range` hardcodes
    /// `kernel_start_phys = 0x200000` -- the reserve is
    /// `[2MiB, 2MiB + link-span)`, a surplus/deficit vs a relocated
    /// base (may overlap real image bytes), plus a false log.
    /// Healed shape: the base derives from
    /// `boot_info.kernel_phys_start` (no literal base remains).
    #[test]
    fn defect_bh2_2_kernel_phys_range_stale_base() {
        let s = read_anchor(K_MM);
        assert!(
            s.contains("KernelWindow::for_image(boot_info.kernel_size)")
                && s.contains("range_at(boot_info.kernel_phys_start)")
                && s.contains("reserved[rc] = kernel_range;"),
            "F-BH2-2 healed: PMM reserves the complete window at BootInfo's actual base"
        );
        let pmm = read_anchor(K_PMM);
        assert!(
            !pmm.contains("fn kernel_phys_range")
                && !pmm.contains("let kernel_start_phys = 0x200000u64;"),
            "PMM retained the obsolete link-fixed kernel base"
        );
    }

    /// F-BH2-3: DEDUP seat of canonical A-BOOT-1-3
    /// (AUDIT-REPORT-BOOT-1.md:661-678) -- leaf boot-table PTEs are
    /// `PRESENT | WRITABLE | HUGE_PAGE` with no `NO_EXECUTE`
    /// anywhere (upper entries carry WRITABLE only); the adopted
    /// CR3 keeps kernel `.text` writable+executable and 0..1GiB a
    /// W+X identity alias; the kernel's own `map_page_install`
    /// would panic on that shape. Healed shape: NX (bit 63) on
    /// writable mappings / WRITABLE dropped from executable pages.
    #[test]
    fn defect_bh2_3_boot_tables_writable_executable() {
        let s = read_anchor(BL_PAGING);
        assert!(
            s.contains("NO_EXECUTE")
                || s.contains("EXECUTE_DISABLE")
                || s.contains("1u64 << 63")
                || s.contains("1 << 63"),
            "A-BOOT-1-3 (dup F-BH2-3) healed: boot page tables set NX on writable mappings"
        );
    }

    /// F-BH2-4 (n): the former per-page loop could leak a prefix
    /// when a later page claim failed. A single request now claims
    /// the entire candidate window atomically.
    #[test]
    fn defect_bh2_4_claim_leaks_partial_candidate() {
        let s = read_anchor(BL_MAIN);
        let w = kernel_claim_body(&s);
        assert!(
            w.contains("AllocateType::Address(base)")
                && w.contains("window.page_count()")
                && w.matches("boot::allocate_pages(").count() == 1,
            "F-BH2-4 healed: each candidate is one full-window firmware allocation"
        );
        assert!(
            !w.contains("for p in") && !w.contains("free_pages"),
            "candidate claims must not be split into partially retained pages"
        );
    }

    /// F-BH2-5 (n): `BootloaderReclaimable` regions are pushed into
    /// reservations like `Reserved` and never imported into the free
    /// pool -- every BOOT_SERVICES_* page is withheld for the
    /// kernel's lifetime. Healed shape: a reclaim pass imports the
    /// reclaimable windows after the direct map is live.
    #[test]
    fn defect_bh2_5_reclaimable_never_reclaimed() {
        let p = read_anchor(K_PMM);
        assert!(
            p.contains("reclaim_boot"),
            "F-BH2-5 healed: a reclaim pass imports BootloaderReclaimable windows"
        );
    }

    /// F-BH2-6 (n): `load_file` preallocates `vec![0u8; file_size]`
    /// straight from firmware-reported SFS metadata with no sanity
    /// bound. Healed shape: `file_size` is bounded before the
    /// preallocation (cap or streaming read).
    /// F-BH2-6 classifier (lexical, source-order): the `vec![0u8;
    /// file_size]` prealloc is guarded iff a bound on `file_size`
    /// appears BEFORE it in the same `fn load_file` window --
    /// `file_size >`, `file_size >=`, `file_size.min(`, or
    /// `min(file_size`. An absent literal or a bound preceding the
    /// alloc counts as healed; a bound after the alloc does not.
    /// Limitations: lexical only, no semantic/dynamic proof.
    const FILE_BOUND_TOKENS: [&str; 4] = [
        "file_size >",
        "file_size >=",
        "file_size.min(",
        "min(file_size",
    ];

    fn unbounded_prealloc(src: &str) -> bool {
        let stripped = strip_comments(src);
        let f = stripped.find("fn load_file").expect("fn drifted");
        let w = &stripped[f..stripped.len().min(f + 4_000)];
        match w.find("vec![0u8; file_size]") {
            None => false,
            Some(at) => !FILE_BOUND_TOKENS.iter().any(|t| w[..at].contains(t)),
        }
    }

    #[test]
    fn defect_bh2_6_load_file_unbounded_prealloc() {
        let s = strip_comments(&read_anchor(BL_MAIN));
        let w = s
            .split_once("fn load_file(")
            .expect("load_file drifted")
            .1
            .split_once("fn get_framebuffer_info(")
            .expect("load_file boundary drifted")
            .0;
        let checked = w
            .find("checked_file_len(info.file_size(), kind.max_bytes())")
            .expect("missing checked file length");
        let reserve = w
            .find("data.try_reserve_exact(file_size)")
            .expect("missing fallible reservation");
        let resize = w
            .find("data.resize(file_size, 0)")
            .expect("missing bounded resize");
        let exact = w
            .find("if let Err(error) = read_exact(&mut data, |buffer| file.read(buffer).ok())")
            .expect("missing exact read error gate");
        let accept = w.find("return Ok(data)").expect("missing accepted file");
        assert!(
            checked < reserve && reserve < resize && resize < exact && exact < accept,
            "F-BH2-6: validate, reserve, resize and exact-read must precede acceptance"
        );
        for (failure, needle) in [
            (&w[checked..reserve], "LoadFileError::InvalidSize(error)"),
            (&w[reserve..resize], "LoadFileError::AllocationFailed"),
            (&w[exact..accept], "LoadFileError::Read(error)"),
        ] {
            assert!(
                failure.contains(needle) && failure.contains("continue;"),
                "F-BH2-6: failure must reject the candidate: {needle}"
            );
        }
        assert!(!unbounded_prealloc(&s));
        assert!(w.contains("for handle in handles.iter()"));
        assert!(w.contains("let mut info_buf = [0u8; 256]"));
        for call in [
            "load_file(KERNEL_PATH, BootFileKind::Kernel)",
            "load_file(INITRD_PATH, BootFileKind::Initrd)",
            "load_file(INITRAMFS_PATH, BootFileKind::Initramfs)",
        ] {
            assert!(s.contains(call), "missing per-file limit: {call}");
        }

        let helper = strip_comments(&read_anchor("shared/src/boot_file.rs"));
        let read = helper
            .split_once("pub fn read_exact(")
            .expect("exact-read helper missing")
            .1
            .split_once("#[cfg(test)]")
            .expect("helper tests missing")
            .0;
        let mut after = 0;
        for step in [
            "while filled < buffer.len()",
            "read(remaining).ok_or(ExactReadError::Io)?",
            "return Err(ExactReadError::ShortRead",
            "return Err(ExactReadError::InvalidReadCount",
            "filled += count;",
            "let mut probe = [0u8; 1];",
            "let requested = probe.len();",
            "read(&mut probe).ok_or(ExactReadError::Io)?",
            "if count > requested",
            "return Err(ExactReadError::InvalidReadCount",
            "if count != 0",
            "return Err(ExactReadError::FileGrew",
            "Ok(())",
        ] {
            after += read[after..]
                .find(step)
                .unwrap_or_else(|| panic!("F-BH2-6: missing or reordered exact-read/EOF gate: {step}"))
                + step.len();
        }
    }

    /// F-BH2-6 classifier fixtures -- green today (they pin the
    /// classifier, not production): bare prealloc rejected,
    /// bound-before-prealloc accepted, bound-after rejected.
    #[test]
    fn bh2_6_classifier_fixtures() {
        let bare = "fn load_file() { let mut v = vec![0u8; file_size]; }";
        assert!(unbounded_prealloc(bare), "bare prealloc accepted");
        let bounded = "fn load_file() { if file_size > MAX { return None; } let mut v = vec![0u8; file_size]; }";
        assert!(
            !unbounded_prealloc(bounded),
            "bound-before-prealloc rejected"
        );
        let after = "fn load_file() { let mut v = vec![0u8; file_size]; if file_size > MAX { v.clear(); } }";
        assert!(unbounded_prealloc(after), "bound-after accepted");
    }

    fn kernel_claim_body(src: &str) -> &str {
        let start = src
            .find("fn claim_kernel_window(")
            .expect("claim_kernel_window drifted");
        let rest = &src[start..];
        let end = rest
            .find("\nfn load_kernel_file(")
            .expect("claim_kernel_window boundary drifted");
        &rest[..end]
    }

    /// Keep the changed window contract and still-open audit findings
    /// pinned against their current production sources.
    #[test]
    fn window_claim_healing_and_remaining_findings_are_pinned() {
        let m = read_anchor(BL_MAIN);
        assert!(m.contains("PendingReservedSink::push(kernel_phys, kernel_end)"));
        let w = kernel_claim_body(&m);
        assert!(
            w.contains("AllocateType::Address(base)") && w.contains("window.page_count()"),
            "kernel window is not claimed at its full extent"
        );
        assert_eq!(w.matches("boot::allocate_pages(").count(), 1);
        assert!(!w.contains("for p in") && !w.contains("free_pages"));
        let l = m.find("fn load_file").expect("load_file drifted");
        let wl = m[l..]
            .split_once("\nfn get_framebuffer_info(")
            .expect("load_file boundary drifted")
            .0;
        assert!(
            wl.contains("checked_file_len(info.file_size(), kind.max_bytes())")
                && wl.contains("data.try_reserve_exact(file_size)")
                && wl.contains("if let Err(error) = read_exact(&mut data, |buffer| file.read(buffer).ok())")
                && wl.contains("LoadFileError::Read(error)"),
            "file acceptance must retain bounded allocation and the exact-read/EOF error gate"
        );
        let p = read_anchor(BL_PAGING);
        assert!(p.contains("phys_addr | PRESENT | WRITABLE | HUGE_PAGE"));
        assert!(
            !p.contains("NO_EXECUTE"),
            "the independent NX finding changed"
        );
        let mm = read_anchor(K_MM);
        assert!(
            mm.contains("range_at(boot_info.kernel_phys_start)")
                && mm.contains("reserved[rc] = kernel_range;"),
            "PMM init no longer reserves the real kernel window"
        );
        let pmm = read_anchor(K_PMM);
        assert!(!pmm.contains("let kernel_start_phys = 0x200000u64;"));
        assert!(pmm.contains("r.kind != veridian_shared::boot_info::MemoryRegionKind::Usable"));
    }

    /// Verified-clean surfaces pinned green -- if a future lane moves
    /// any of these the honest-negative list in the doc must move too.
    #[test]
    fn honest_negatives_hold() {
        let m = read_anchor(BL_MAIN);
        for n in [
            "fn claim_kernel_window",
            "AllocateType::Address(base)",
            "window.page_count()",
            "window.candidate_in(desc.phys_start, size)",
            "for handle in handles.iter()",
            "checked_file_len(info.file_size(), kind.max_bytes())",
            "data.try_reserve_exact(file_size)",
            "if let Err(error) = read_exact(&mut data, |buffer| file.read(buffer).ok())",
            "< MAX_MEMORY_MAP_ENTRIES",
            "saturating_sub(4096)",
            "MemoryType::BOOT_SERVICES_CODE",
            "PendingReservedSink::push",
            "boot_info.add_reserved",
        ] {
            assert!(m.contains(n), "honest-negative drifted: {n}");
        }
        let p = read_anchor(BL_PAGING);
        for n in [
            "PT_FRAMES",
            "core::ptr::write_bytes",
            "fn setup_page_tables",
        ] {
            assert!(p.contains(n), "honest-negative drifted: {n}");
        }
        let b = read_anchor(SH_BI);
        for n in [
            "core::cmp::min",
            "pub fn regions",
            "pub fn add_region",
            "pub fn add_reserved",
            "pub fn is_valid",
            "MAX_MEMORY_MAP_ENTRIES",
        ] {
            assert!(b.contains(n), "honest-negative drifted: {n}");
        }
        let pmm = read_anchor(K_PMM);
        for n in [
            "fn collect_reservations",
            "fn verify_reservations",
            "fn import_above_identity_window",
            "checked_add",
        ] {
            assert!(pmm.contains(n), "honest-negative drifted: {n}");
        }
        let v = read_anchor(K_VMM);
        for n in [
            "DIRECT_MAP_PHYS_EXTENT",
            "fn setup_direct_map",
            "fn init_from_current",
        ] {
            assert!(v.contains(n), "honest-negative drifted: {n}");
        }
        let k = read_anchor(K_MAIN);
        for n in [
            "finalize_identity_teardown",
            "__bss_start",
            "DIRECT_MAP_OFFSET",
        ] {
            assert!(k.contains(n), "honest-negative drifted: {n}");
        }
    }

    // These counts belong to the lane's last census revision, not future source.
    #[test]
    fn census_re_derived_at_pin_point() {
        const PIN: &str = "79a269cc62190c9c7aae93da66fc5dac5a1bb35a";
        let tracker = historical_output(&["show", &format!("{PIN}:{TRACKER}")]);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_284,
            "TRACK-U row census"
        );
        let lib = historical_output(&["show", &format!("{PIN}:{LIB}")]);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_498,
            "pub mod decl census"
        );
        let files = historical_output(&[
            "ls-tree",
            "--name-only",
            &format!("{PIN}:kernel/tests/r01a-host/src"),
        ]);
        let sites: usize = files
            .lines()
            .filter(|name| name.ends_with(".rs"))
            .map(|name| {
                historical_output(&["show", &format!("{PIN}:kernel/tests/r01a-host/src/{name}")])
                    .matches("fn defect_")
                    .count()
            })
            .sum();
        let mine = historical_output(&["show", &format!("{PIN}:{SELF_RS}")])
            .matches("fn defect_")
            .count();
        assert_eq!(mine, 9, "7 defect pins + 2 self-referential needles");
        assert_eq!(sites, 1_690 + mine, "defect-site census drifted");
        let files = historical_output(&["ls-tree", "-r", "--name-only", PIN, "--", "kernel/src"]);
        let loc: usize = files
            .lines()
            .filter(|name| name.ends_with(".rs"))
            .map(|name| {
                let text = historical_output(&["show", &format!("{PIN}:{name}")]);
                text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
            })
            .sum();
        assert_eq!(loc, 175_890, "kernel/src total loc");
    }

    /// Lexical source-order classifier (comments stripped): a
    /// `&mut *(` ... `*mut BootInfo)` reference-forming site is
    /// "init-guarded" iff an init token appears earlier in the same
    /// enclosing function window -- `write_bytes`, `MaybeUninit`,
    /// `&raw mut`, `addr_of_mut`, `ptr::write`, or a `.write(` /
    /// `write(BootInfo` raw store. Any initless site keeps the
    /// defect open. Limitations: lexical only, no borrow-model or
    /// dynamic proof; a rename without init still counts.
    fn strip_comments(src: &str) -> String {
        let mut out = String::with_capacity(src.len());
        let mut chars = src.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '/' if chars.peek() == Some(&'/') => {
                    for c2 in chars.by_ref() {
                        if c2 == '\n' {
                            out.push('\n');
                            break;
                        }
                    }
                }
                '/' if chars.peek() == Some(&'*') => {
                    chars.next();
                    let mut prev = ' ';
                    for c2 in chars.by_ref() {
                        if prev == '*' && c2 == '/' {
                            break;
                        }
                        prev = c2;
                    }
                }
                _ => out.push(c),
            }
        }
        out
    }

    fn fn_windows(src: &str) -> Vec<&str> {
        let mut wins = Vec::new();
        let mut off = 0usize;
        while let Some(f) = src[off..].find("fn ") {
            let start = off + f;
            let end = src[start..]
                .find("\n}")
                .map(|e| start + e)
                .unwrap_or(src.len());
            wins.push(&src[start..end]);
            off = end;
        }
        wins
    }

    const INIT_TOKENS: [&str; 6] = [
        "write_bytes",
        "MaybeUninit",
        "&raw mut",
        "addr_of_mut",
        "ptr::write",
        "write(BootInfo",
    ];

    fn uninit_boot_info_refs(src: &str) -> usize {
        let stripped = strip_comments(src);
        let mut bad = 0usize;
        for w in fn_windows(&stripped) {
            let mut at = 0usize;
            while let Some(m) = w[at..].find("*mut BootInfo)") {
                let site = at + m;
                let head = &w[..site];
                // find the `&mut *(` that opens this ref formation
                let open = head.rfind("&mut *(").unwrap_or(site);
                let guarded = INIT_TOKENS.iter().any(|t| head[..open].contains(t))
                    || w[..open].contains(".write(");
                if !guarded {
                    bad += 1;
                }
                at = site + 1;
            }
        }
        bad
    }

    /// F-BH2-7 (m): `&mut BootInfo` over uninitialized LOADER_DATA
    /// pages is UB (enum/Option discriminants). Healed shape: every
    /// `*mut BootInfo` ref formation is init-guarded in source order
    /// -- MaybeUninit/addr_of_mut field-by-field, `.write(BootInfo
    /// {..})`, or zeroing `write_bytes` before the literal.
    #[test]
    fn defect_bh2_7_boot_info_uninit_ref() {
        let s = read_anchor(BL_MAIN);
        assert_eq!(
            uninit_boot_info_refs(&s),
            0,
            "F-BH2-7 healed: BootInfo initialized via MaybeUninit/zeroing before &mut"
        );
    }

    /// Classifier fixtures -- green today by construction (they pin
    /// the classifier, not production): raw &mut rejected,
    /// zero-init accepted, MaybeUninit/raw-write accepted,
    /// rename-without-init rejected.
    #[test]
    fn bh2_7_classifier_fixtures() {
        let bad = "fn f() { let b = unsafe { &mut *(p as *mut BootInfo) }; }";
        assert_eq!(uninit_boot_info_refs(bad), 1, "raw ref accepted");
        let zeroed = "fn f() { unsafe { core::ptr::write_bytes(p as *mut u8, 0, 4096) }; let b = unsafe { &mut *(p as *mut BootInfo) }; }";
        assert_eq!(uninit_boot_info_refs(zeroed), 0, "zero-init rejected");
        let mu = "fn f() { let b = unsafe { (*(&raw mut *(p as *mut BootInfo))).write(BootInfo::default()) }; }";
        assert_eq!(
            uninit_boot_info_refs(mu),
            0,
            "MaybeUninit/raw-write rejected"
        );
        let renamed = "fn f() { let q = p; let b = unsafe { &mut *(q as *mut BootInfo) }; }";
        assert_eq!(uninit_boot_info_refs(renamed), 1, "rename accepted");
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-w25-boot-handoff2/")
                    || line == "kernel/logs/solo-integration/audit-w25-boot-handoff2.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Post-review amendment window: the merge commit
    /// MERGE_HEAD..CONTENT_HEAD carries only this lane's own record
    /// surfaces (same whitelist as the BASE..LANE_HEAD window);
    /// foreign rows/mods may be edited by union resolution but no
    /// production byte may drift in. CONTENT_HEAD is frozen by a
    /// follow-up const-only commit once the content commit lands.
    #[test]
    fn content_window_is_records_only() {
        assert_ne!(
            CONTENT_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "content commit must fill CONTENT_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", MERGE_HEAD, CONTENT_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-w25-boot-handoff2/")
                    || line == "kernel/logs/solo-integration/audit-w25-boot-handoff2.cmd.txt",
                "production byte drifted into the amendment window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-w25-boot-handoff2 |"),
            "TRACK-U missing | audit-w25-boot-handoff2 | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_w25_audit_boot_handoff2\""),
            "lib.rs MODS missing r_w25_audit_boot_handoff2"
        );
        assert!(
            lib.contains("pub mod r_w25_audit_boot_handoff2;"),
            "lib.rs missing END decl pub mod r_w25_audit_boot_handoff2;"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .map(|l| {
                l.trim() == "pub mod r_w25_audit_boot_handoff2;" || crate::successor_admits(l)
            });
        assert_eq!(
            last_decl,
            Some(true),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/audit-w25-boot-handoff2/**/*.{log,txt}",
            "!kernel/logs/audit-w25-boot-handoff2/**/*.log",
            "!kernel/logs/audit-w25-boot-handoff2/**/*.txt",
            "!kernel/logs/solo-integration/audit-w25-boot-handoff2.cmd.txt",
        ] {
            assert!(gi.contains(n), ".gitignore missing {n}");
        }
        let ev = anchor_path("kernel/logs/audit-w25-boot-handoff2");
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("suite.log").exists());
        assert!(
            anchor_path("kernel/logs/solo-integration/audit-w25-boot-handoff2.cmd.txt").exists(),
            "sidecar missing"
        );
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-w25-boot-handoff2/census.txt",
            "kernel/logs/audit-w25-boot-handoff2/sites.txt",
            "kernel/logs/audit-w25-boot-handoff2/suite.log",
            "kernel/logs/solo-integration/audit-w25-boot-handoff2.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
