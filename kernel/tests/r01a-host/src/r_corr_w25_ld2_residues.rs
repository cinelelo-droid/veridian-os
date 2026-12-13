//! CORRECTIVE leg -- lane `corr-w25-ld2-residues` closing the
//! three `n` OPEN findings of the second-wave hostile audit of
//! `kernel/src/loader/` (verdict 0c/0M/2m/3n, report
//! `docs/tracku/reviews/w25-audit-loader.md`, merged PR #830).
//! This lane branched off the `wave1-integration` tip
//! `bed02437b`, which already carries the audit merge, the
//! sibling corrective lane (corr-w25-ld2-bootinfo, PR #834) and
//! every interim lane. The armed defect pins
//! `r_audit_loader2::defect_ld2_2`, `defect_ld2_4` and
//! `defect_ld2_5` assert the healed state; this module
//! re-derives the healed literals host-side. Zero edits to the
//! review pin's defect asserts and zero edits to the review
//! doc's findings (an append-only
//! `## Corrective addendum (corr-w25-ld2-residues)` section
//! closes the report). The two `m` findings (F-LD2-1/3) stand
//! healed+merged by the sibling lane.
//!
//! Findings + closures:
//!
//!  F-LD2-2 (n) -- every `load_elf` vaddr gate was upper-only:
//!     `start_vaddr >= USER_SPACE_LIMIT`, `end_vaddr >`
//!     and `e_entry` ceiling checks with a reserved-window
//!     consult covering only high bands, so a PT_LOAD at
//!     `p_vaddr = 0` mapped the user NULL page and an
//!     `e_entry = 0` inside a PF_X byte range passed every
//!     gate. CLOSED by `MIN_USER_VA = 0x400000`
//!     (loader/elf.rs) -- the user-VA floor every shipped
//!     userland image links at (`*.ld` `. = 0x400000`) --
//!     joined to BOTH gates: a PT_LOAD start below it
//!     refuses, and an `e_entry` below it refuses even
//!     inside a surviving PF_X byte range.
//!
//!  F-LD2-4 (n) -- the `install_booted_components` refusal
//!     arm printed `"[CM] component registry install
//!     refused"` and DROPPED the returned BootSet: every
//!     spawned component stayed scheduled+armed but
//!     unreachable via the registry (partial-init residue,
//!     no teardown on the arm). CLOSED by routing the
//!     returned set through the shared unwind: the
//!     `Err(returned)` arm now calls
//!     `consumer::rollback_spawned(&returned)` -- the same
//!     per-component `teardown_booted_component` loop the
//!     other consume paths ride, promoted `pub(crate)` for
//!     the arm -- before printing the refusal.
//!
//!  F-LD2-5 (n) -- `find_file` compared only the ustar name
//!     field `header[0..name_len]` against the needle and
//!     never consulted the prefix field `header[345..500]`:
//!     a member stored as `sub/manifest.vcmf` matched a
//!     top-level `"manifest.vcmf"` lookup, and a true
//!     top-level twin then made the archive ambiguous.
//!     CLOSED by consulting the prefix field inside the
//!     name-match arm: `prefix_len == 0` is required for a
//!     match, so a prefix-bearing member can neither alias
//!     nor duplicate-count against a bare-name lookup.
//!
//! Own pins: per-finding healed-literal + behavioral
//! re-derivation, defect-pin verbatim, window identity,
//! declared-surfaces scope, live census cells, bookkeeping.
//! This file carries ZERO defect-site text (the census
//! needle is assembled) and mints zero defect_* pins.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// This lane's pin file.
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_ld2_residues.rs";
    /// The corr lane's own records head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or
    /// a merge-base. Sentinel until the records commit lands,
    /// then frozen to its sha.
    const LANE_HEAD: &str = "434f161e3f8e45c0736716efa8d26edddd03921a";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`bed02437b`, the
    /// rev-corr-ld2-bootinfo merge tip, PR #845).
    const LANE_FORK: &str = "bed02437b5272121e0bd2ccb6c01b7ca654ed47a";

    const ELF_RS: &str = "kernel/src/loader/elf.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const CONSUMER_RS: &str = "kernel/src/component/consumer.rs";
    const USTAR_RS: &str = "kernel/src/component/ustar.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_audit_loader2.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-audit-loader.md";
    const AMBIENT_DOC: &str = "docs/tracku/reviews/w25-fchmodat2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_LD2_RESIDUES.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-ld2-residues.cmd.txt";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "corr-w25-ld2-residues";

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

    /// The `### <section>` region of the findings ledger -- all
    /// row scans bound to the section this lane mutates.
    fn section<'a>(doc: &'a str, mark: &str) -> &'a str {
        let a = pos(doc, mark);
        assert_ne!(a, usize::MAX, "ledger section absent: {mark}");
        let rest = &doc[a + mark.len()..];
        let b = rest
            .find("\n### ")
            .map(|x| a + mark.len() + x)
            .unwrap_or(doc.len());
        &doc[a..b]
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

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is
    /// unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    /// Recursive .rs wc-loc total under `dir`.
    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    // === F-LD2-2 (n): the user-VA floor `MIN_USER_VA` joined to
    //        both `load_elf` vaddr gates -- a PT_LOAD or an
    //        `e_entry` under `0x400000` now refuses, so the
    //        conventional unmapped NULL/near-null band is
    //        guaranteed again.

    /// Healed literals: `MIN_USER_VA = 0x400000` (the link
    /// address every shipped userland image rides) sits beside
    /// `USER_SPACE_LIMIT`, and the floor gate precedes its
    /// ceiling twin in BOTH the PT_LOAD arm and the entry arm
    /// -- the defect pin's own
    /// `MIN_USER_VA`/`start_vaddr < ` needles flip green on the
    /// real literals.
    #[test]
    fn corr_ld2_2_user_va_floor_healed() {
        let elf = read_anchor(ELF_RS);
        for needle in [
            "const MIN_USER_VA: u64 = 0x400000;",
            "if start_vaddr < MIN_USER_VA {",
            "[ELF] PT_LOAD vaddr below user-space floor",
            "if header.e_entry < MIN_USER_VA {",
            "[ELF] Entry point below user-space floor",
        ] {
            assert!(elf.contains(needle), "healed literal missing: {needle}");
        }
        // The defect pin's own parse flips green here --
        // re-derived, not edited.
        assert!(
            elf.contains("MIN_USER_VA") || elf.contains("start_vaddr < "),
            "the F-LD2-2 healed-shape literal is absent"
        );
        // The floor gates sit ahead of their ceiling twins in
        // the same gate arm (a low vaddr never reaches the
        // upper check).
        let seg = window(&elf, "let start_vaddr = phdr.p_vaddr;", "let end_vaddr =");
        assert!(
            pos(&seg, "start_vaddr < MIN_USER_VA") < pos(&seg, "start_vaddr >= USER_SPACE_LIMIT"),
            "the segment floor gate does not precede the ceiling gate"
        );
        let ent = window(
            &elf,
            "Validate entry point is in user space.",
            "if !entry_in_exec_segment {",
        );
        assert!(
            pos(&ent, "e_entry < MIN_USER_VA") < pos(&ent, "e_entry >= USER_SPACE_LIMIT"),
            "the entry floor gate does not precede the ceiling gate"
        );
        // Frozen defect-site + neighboring literals kept
        // verbatim (the floor joins the gates; it does not
        // move them).
        for needle in [
            "let start_vaddr = phdr.p_vaddr;",
            "if vaddr_overlaps_reserved(start_page, end_page, initramfs_size)",
            "let mut entry_in_exec_segment = false;",
            "header.e_entry < end_vaddr",
            "if !entry_in_exec_segment {",
            "if start_vaddr >= USER_SPACE_LIMIT {",
            "if header.e_entry >= USER_SPACE_LIMIT {",
            "const USER_SPACE_LIMIT: u64 = USER_CANONICAL_TOP + 1;",
        ] {
            assert!(elf.contains(needle), "frozen literal drifted: {needle}");
        }
    }

    /// Behavioral re-derivation of the floor+ceiling gate
    /// pair: the model refuses `p_vaddr = 0` (the user NULL
    /// page), every sub-floor start, every ceiling-touching
    /// start, and an `e_entry` of 0 even inside a declared
    /// PF_X byte range -- the exact over-acceptance the
    /// finding described. The floor is inclusive at
    /// `0x400000`: every shipped userland image links there.
    #[test]
    fn corr_ld2_2_floor_model() {
        const MIN_USER_VA: u64 = 0x400000;
        // USER_SPACE_LIMIT = USER_CANONICAL_TOP + 1.
        const USER_SPACE_LIMIT: u64 = 0x0000_8000_0000_0000;
        assert!(
            MIN_USER_VA < USER_SPACE_LIMIT,
            "floor must sit under the ceiling"
        );
        fn segment_ok(vaddr: u64) -> bool {
            !(vaddr < MIN_USER_VA || vaddr >= USER_SPACE_LIMIT)
        }
        // The finding's trap: the user NULL page.
        assert!(
            !segment_ok(0),
            "a p_vaddr of 0 maps the NULL page -- refused"
        );
        // Every sub-floor start refuses, page-aligned or not.
        assert!(!segment_ok(0x3f_f000));
        assert!(!segment_ok(MIN_USER_VA - 1));
        // The floor is inclusive: the conventional first user
        // page (every shipped image's link address) passes.
        assert!(segment_ok(0x400000));
        // The last user page passes; the ceiling still
        // refuses.
        assert!(segment_ok(USER_SPACE_LIMIT - 0x1000));
        assert!(!segment_ok(USER_SPACE_LIMIT));
        assert!(!segment_ok(USER_SPACE_LIMIT + 0x1000));
        // The defect shape contrasted: the upper-only gate
        // accepted every refused low case.
        for v in [0u64, 0x3f_f000, MIN_USER_VA - 1] {
            assert!(v < USER_SPACE_LIMIT, "the upper-only gate accepted {v:#x}");
        }
        // The entry gate is the same floor+ceiling pair ANDed
        // with the PF_X byte-range probe -- `e_entry = 0`
        // inside a declared exec range is refused at the
        // floor before the range can arm it.
        fn entry_ok(e: u64, exec_ranges: &[(u64, u64)]) -> bool {
            if e < MIN_USER_VA || e >= USER_SPACE_LIMIT {
                return false;
            }
            exec_ranges.iter().any(|&(s, en)| s <= e && e < en)
        }
        assert!(
            !entry_ok(0, &[(0, 0x1000)]),
            "e_entry = 0 inside a PF_X byte range refuses at the floor"
        );
        assert!(
            !entry_ok(0x2000, &[(0x2000, 0x3000)]),
            "a sub-floor entry inside a PF_X range still refuses"
        );
        assert!(entry_ok(0x400000, &[(0x400000, 0x401000)]));
        assert!(
            !entry_ok(0x400000, &[(0x500000, 0x600000)]),
            "the byte-range arm is kept: a floored entry outside every PF_X range refuses"
        );
        assert!(!entry_ok(
            USER_SPACE_LIMIT,
            &[(0x400000, USER_SPACE_LIMIT + 1)]
        ));
    }

    // === F-LD2-4 (n): the install_booted_components refusal
    //        arm unwinds the armed BootSet it gets back
    //        (shared per-component teardown) instead of
    //        dropping it orphaned.

    /// Healed literals: main's `Err(returned)` arm binds the
    /// refused set and runs `rollback_spawned(&returned)` --
    /// consumer's per-component `teardown_booted_component`
    /// loop promoted `pub(crate)` for the arm -- before the
    /// refused print. The defect pin's own +-500/+200 window
    /// around `"component registry install refused"` carries
    /// `rollback`/`teardown` and no `Err(_) =>` drop arm.
    #[test]
    fn corr_ld2_4_refusal_unwinds_healed() {
        let main = read_anchor(MAIN_RS);
        for needle in [
            "Err(returned) => {",
            "crate::component::consumer::rollback_spawned(",
            "&returned",
            "kprintln!(\"[CM] component registry install refused\")",
        ] {
            assert!(main.contains(needle), "healed literal missing: {needle}");
        }
        // The defect pin's own parse flips green here --
        // re-derived, not edited: the +-500/+200 window around
        // the refused literal carries the unwind.
        let a = pos(&main, "component registry install refused");
        assert_ne!(a, usize::MAX, "install-refused arm drifted");
        let w = &main[a.saturating_sub(500)..(a + 200).min(main.len())];
        assert!(
            w.contains("teardown") || w.contains("rollback") || !w.contains("Err(_) =>"),
            "the refusal arm carries no unwind"
        );
        // The rollback runs BEFORE the print inside the arm
        // (the armed residue is unwound, then reported).
        assert!(
            pos(&w, "rollback_spawned") < pos(&w, "component registry install refused"),
            "the unwind does not precede the refused print"
        );
        // The frozen install boundary kept verbatim -- the
        // heal is on the caller arm, not the install contract.
        let consumer = read_anchor(CONSUMER_RS);
        for needle in [
            "pub(crate) fn rollback_spawned(set: &BootSet)",
            "fn teardown_booted_component",
            "for booted in set.components.iter()",
            "teardown_booted_component(booted);",
            "pub fn install_booted_components(set: BootSet) -> Result<(), BootSet> {",
            "if registry.is_some() {",
            "return Err(set);",
            "*registry = Some(set);",
        ] {
            assert!(
                consumer.contains(needle),
                "consumer literal drifted: {needle}"
            );
        }
        // The arm rides the SAME unwind the other consume
        // paths ride -- rollback_spawned's own body holds the
        // shared teardown call.
        let rb = window(
            &consumer,
            "fn rollback_spawned(set: &BootSet) {",
            "pub fn consume_and_spawn",
        );
        assert!(
            rb.contains("teardown_booted_component(booted)"),
            "rollback_spawned does not run the shared teardown"
        );
        // main.rs frozen literals kept verbatim.
        for needle in [
            "core::slice::from_raw_parts(base as *const u8, size as usize)",
            "component registry install refused",
        ] {
            assert!(main.contains(needle), "frozen literal drifted: {needle}");
        }
    }

    /// Behavioral re-derivation of the refusal arm: an
    /// `Err(set)` carries live+armed components back, and the
    /// healed arm unwinds every one through the shared
    /// teardown before printing -- the orphaned-residue shape
    /// (drop the set, armed count unreachable) is gone.
    #[test]
    fn corr_ld2_4_rollback_model() {
        #[derive(Clone)]
        struct Comp {
            armed: bool,
        }
        struct BootSet {
            components: Vec<Comp>,
        }
        // install_booted_components' contract: Err hands the
        // set back unchanged when a registry already exists.
        fn install(registry_full: bool, set: BootSet) -> Result<(), BootSet> {
            if registry_full {
                return Err(set);
            }
            Ok(())
        }
        fn rollback_spawned(set: &BootSet) -> BootSet {
            BootSet {
                components: set
                    .components
                    .iter()
                    .map(|c| Comp { armed: false })
                    .collect(),
            }
        }
        // The healed arm: rollback, then print. Return the
        // armed count that survives the arm.
        fn refusal_arm(returned: BootSet) -> usize {
            let unwound = rollback_spawned(&returned);
            unwound.components.iter().filter(|c| c.armed).count()
        }
        let set = BootSet {
            components: vec![Comp { armed: true }, Comp { armed: true }],
        };
        match install(true, set) {
            Ok(()) => panic!("a full registry must refuse"),
            Err(returned) => {
                assert_eq!(
                    refusal_arm(returned),
                    0,
                    "every armed component is unwound on refusal"
                );
            }
        }
        // The install-once contract keeps refusing while the
        // first set stands installed.
        assert!(install(false, BootSet { components: vec![] }).is_ok());
        assert!(
            install(true, BootSet { components: vec![] }).is_err(),
            "a second install hands the set back"
        );
        // The defect shape contrasted: dropping the set left
        // the armed count live but unreachable -- no unwind
        // ran at all.
        let dropped = BootSet {
            components: vec![Comp { armed: true }],
        };
        assert_eq!(
            dropped.components.iter().filter(|c| c.armed).count(),
            1,
            "the drop arm left armed residue the registry could never reach"
        );
    }

    // === F-LD2-5 (n): find_file consults the ustar prefix
    //        field `header[345..500]` inside the name-match
    //        arm -- a prefix-bearing member can neither alias
    //        a bare-name lookup nor duplicate-count.

    /// Healed literals: `prefix_len` measures the member's
    /// `header[345..500]` prefix inside the typeflag-name
    /// block, and the name match requires `prefix_len == 0`
    /// before the found/dup logic runs. The defect pin's own
    /// `header[345` needle flips green on the real literal.
    #[test]
    fn corr_ld2_5_prefix_gate_healed() {
        let ustar = read_anchor(USTAR_RS);
        for needle in [
            "let prefix_len = header[345..500]",
            ".unwrap_or(155)",
            "if prefix_len == 0 {",
            "let name_len = header[0..100].iter().position(|&b| b == 0).unwrap_or(100);",
            "if &header[0..name_len] == name.as_bytes() {",
            "if found.is_some() {",
            "found = Some(&archive[data_off..data_end]);",
            "&header[257..263] != USTAR_MAGIC",
            "let padded = (size + 511) & !511;",
        ] {
            assert!(ustar.contains(needle), "literal drifted: {needle}");
        }
        // The defect pin's own parse flips green here.
        assert!(
            ustar.contains("header[345"),
            "the F-LD2-5 healed-shape literal is absent"
        );
        // The prefix gate sits INSIDE the name-match arm ahead
        // of the found/dup logic -- a member whose name field
        // matches but whose prefix field names a directory
        // cannot reach `found`.
        let m = window(
            &ustar,
            "if &header[0..name_len] == name.as_bytes() {",
            "let padded =",
        );
        assert!(
            m.contains("prefix_len == 0"),
            "the prefix consult is absent"
        );
        assert!(
            pos(&m, "prefix_len == 0") < pos(&m, "found.is_some()"),
            "the prefix gate does not precede the found/dup check"
        );
        // The prefix measure itself sits inside the same
        // typeflag-name block, before the name compare.
        let seg = window(&ustar, "let name_len = header[0..100]", "let padded =");
        assert!(
            pos(&seg, "header[345..500]") < pos(&seg, "name.as_bytes()"),
            "the prefix field is not measured before the match"
        );
    }

    /// Behavioral re-derivation of the healed match: a member
    /// stored `sub/manifest.vcmf` no longer matches a
    /// top-level `"manifest.vcmf"` lookup (over-match gone),
    /// and a top-level twin beside a prefixed member resolves
    /// unambiguously (over-refusal gone) -- while two true
    /// top-level twins still refuse as ambiguous.
    #[test]
    fn corr_ld2_5_prefix_model() {
        // The healed shape: name compare AND prefix-free.
        fn member_matches(name_field: &[u8], prefix_field: &[u8], needle: &str) -> bool {
            let name_len = name_field
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(name_field.len());
            let prefix_len = prefix_field.iter().position(|&b| b == 0).unwrap_or(155);
            &name_field[..name_len] == needle.as_bytes() && prefix_len == 0
        }
        // The defect shape kept for contrast: name-only.
        fn member_matches_defect(name_field: &[u8], needle: &str) -> bool {
            let name_len = name_field
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(name_field.len());
            &name_field[..name_len] == needle.as_bytes()
        }
        fn member(name: &str, prefix: &str) -> ([u8; 100], [u8; 155]) {
            let mut n = [0u8; 100];
            n[..name.len()].copy_from_slice(name.as_bytes());
            let mut p = [0u8; 155];
            p[..prefix.len()].copy_from_slice(prefix.as_bytes());
            (n, p)
        }
        fn find<'a>(
            members: &'a [([u8; 100], [u8; 155], &'a str)],
            needle: &str,
        ) -> Option<&'a str> {
            let mut found = None;
            for (n, p, data) in members {
                if member_matches(n, p, needle) {
                    if found.is_some() {
                        return None;
                    }
                    found = Some(*data);
                }
            }
            found
        }
        // A true top-level member still resolves.
        let top = member("manifest.vcmf", "");
        assert_eq!(
            find(
                &[(top, "TOP-DATA")].map(|(m, d)| (m.0, m.1, d)),
                "manifest.vcmf"
            ),
            Some("TOP-DATA")
        );
        // A prefixed member no longer aliases a bare lookup.
        let sub = member("manifest.vcmf", "sub");
        assert!(
            !member_matches(&sub.0, &sub.1, "manifest.vcmf"),
            "sub/manifest.vcmf must not match a top-level lookup"
        );
        assert_eq!(
            find(
                &[(sub, "SUB-DATA")].map(|(m, d)| (m.0, m.1, d)),
                "manifest.vcmf"
            ),
            None,
            "the prefixed member alone resolves to nothing"
        );
        // The finding's second half: a prefixed twin beside a
        // real top-level member -- the defect shape
        // duplicate-counted and refused the archive; the
        // healed shape resolves the true member.
        assert!(
            member_matches_defect(&sub.0, "manifest.vcmf"),
            "the defect shape over-matched the prefixed member"
        );
        let pair = [(sub.0, sub.1, "SUB-DATA"), (top.0, top.1, "TOP-DATA")];
        assert_eq!(
            find(&pair, "manifest.vcmf"),
            Some("TOP-DATA"),
            "the real top-level member resolves beside a prefixed twin"
        );
        // Two true top-level twins still refuse as ambiguous
        // -- the dup guard is kept, not widened.
        let top2 = member("manifest.vcmf", "");
        let dups = [(top.0, top.1, "TOP-DATA"), (top2.0, top2.1, "TOP2-DATA")];
        assert_eq!(
            find(&dups, "manifest.vcmf"),
            None,
            "two bare-name members stay ambiguous"
        );
    }

    // === Cross-lane verbatim + window identity + scope.

    /// The armed defect pins exist verbatim in the frozen
    /// review pin file, the finding ids are verbatim in the
    /// review doc, and the corrective addendum carries exactly
    /// three `| CLOSED |` rows naming F-LD2-2 + F-LD2-4 +
    /// F-LD2-5. The defect-prefix needle is assembled so this
    /// module adds zero defect-site census cells.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        let pin_prefix = ["fn ", "defect_"].concat();
        for pin in ["ld2_2", "ld2_4", "ld2_5"] {
            assert!(
                rev.contains(&format!("{pin_prefix}{pin}")),
                "defect pin missing: defect_{pin}"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for fid in ["F-LD2-2", "F-LD2-4", "F-LD2-5"] {
            assert!(doc.contains(fid), "finding id missing: {fid}");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-ld2-residues)")
            .nth(1)
            .expect("corrective addendum missing");
        for fid in ["F-LD2-2", "F-LD2-4", "F-LD2-5"] {
            assert!(
                addendum.contains(&format!("| {fid} | CLOSED |")),
                "addendum does not close {fid}"
            );
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            3,
            "the addendum must close exactly the three n findings"
        );
        // The ledger rows keep `| OPEN |` (or a post-merge
        // `| MERGED |`) with this lane's fix-lane cell --
        // bounded to the audit's own section.
        let ledger = read_anchor(LEDGER);
        let sec = section(&ledger, "### audit-w25-loader findings");
        for fid in ["F-LD2-2", "F-LD2-4", "F-LD2-5"] {
            let row = sec
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("ledger row missing: {fid}"));
            assert!(
                row.contains("| corr-w25-ld2-residues |"),
                "{fid} fix-lane cell not this lane: {row}"
            );
            assert!(
                row.ends_with("| OPEN |") || row.ends_with("| MERGED |"),
                "{fid} row tail drifted: {row}"
            );
        }
        // The sibling lane's seats stay healed (MERGED, or
        // OPEN pending the integrator's flip).
        for fid in ["F-LD2-1", "F-LD2-3"] {
            let row = sec
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("ledger row missing: {fid}"));
            assert!(
                row.contains("| corr-w25-ld2-bootinfo |")
                    && (row.ends_with("| OPEN |") || row.ends_with("| MERGED |")),
                "{fid} seat drifted: {row}"
            );
        }
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself).
    #[test]
    fn corr_window_identity() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        if LANE_HEAD == "TBD-UNSET" {
            return;
        }
        assert_eq!(
            merge_base_of(LANE_FORK, LANE_HEAD),
            LANE_FORK,
            "frozen window endpoints no longer base-consistent"
        );
    }

    /// Literal-window scope guard over `LANE_FORK..LANE_HEAD`:
    /// the kernel/src delta is exactly the four granted heal
    /// files (loader/elf.rs + component/{ustar,consumer}.rs +
    /// main.rs); every other authored file is a declared
    /// record surface; the frozen review pin + ambient-damage
    /// doc + sibling evidence dirs are untouched; the review
    /// doc delta is append-only; the findings-ledger delta is
    /// confined to the three `| F-LD2-2 |` / `| F-LD2-4 |` /
    /// `| F-LD2-5 |` rows; R0_14 removals confined to the
    /// four re-aimed cells.
    #[test]
    fn corr_scope_declared_surfaces_only() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        let base = LANE_FORK;
        let mut ksrc = diff_names(base, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![
                CONSUMER_RS.to_string(),
                USTAR_RS.to_string(),
                ELF_RS.to_string(),
                MAIN_RS.to_string(),
            ],
            "kernel/src delta beyond the granted heal files: {ksrc:?}"
        );
        for dir in [
            "shared",
            "bootloader",
            "libveridian",
            "vmm_smoke",
            "init",
            "tools",
        ] {
            let names = diff_names(base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen surfaces byte-identical: the review pin, the
        // ambient-damage doc, sibling evidence dirs.
        for p in [
            REV_PIN,
            AMBIENT_DOC,
            "kernel/logs/audit-loader",
            "kernel/logs/corr-w25-ld2-bootinfo",
            "kernel/logs/corr-w25-io-irte",
            "kernel/logs/corr-w25-sched-switch-reap",
            "kernel/logs/corr-w25-sched-affinity-wake",
            "kernel/logs/rev-corr-lsr-rev1",
            "kernel/logs/rev-corr-io-amd",
            "kernel/logs/rev-corr-io-irte",
            "kernel/logs/rev-corr-sched-switch-reap",
            "kernel/logs/rev-corr-ld2-bootinfo",
        ] {
            assert!(
                diff_names(base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // Findings-ledger delta: only the three F-LD2 rows
        // move, each gaining this lane's fix-lane cell.
        for l in diff_text(base, LEDGER).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| F-LD2-2 |")
                            || b.starts_with("| F-LD2-4 |")
                            || b.starts_with("| F-LD2-5 |"),
                        "ledger delta removed a foreign line: {b:?}"
                    );
                }
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        (b.starts_with("| F-LD2-2 |")
                            || b.starts_with("| F-LD2-4 |")
                            || b.starts_with("| F-LD2-5 |"))
                            && b.contains("| corr-w25-ld2-residues |")
                            && (b.ends_with("| OPEN |") || b.ends_with("| MERGED |")),
                        "ledger delta added a foreign line: {b:?}"
                    );
                }
            }
        }
        // R0_14 delta: removals confined to the four re-aimed
        // cells' rows (loader/, component/, top-level,
        // **total**).
        for l in diff_text(base, R0_14).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| `loader/` |")
                            || b.starts_with("| `component/` |")
                            || b.starts_with("| top-level (`kernel/src/*.rs`) |")
                            || b.starts_with("| **total** |"),
                        "R0_14 delta removed a foreign row: {b:?}"
                    );
                }
            }
        }
        // TRACKER delta: exactly one added row -- this lane's
        // END row.
        for l in diff_text(base, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a row: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-ld2-residues |"),
                        "TRACKER delta added a foreign row: {b:?}"
                    );
                }
            }
        }
        // lib.rs delta: only this lane's admits.
        for l in diff_text(base, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("r_corr_w25_ld2_residues")
                            || b.contains("corr-w25-ld2-residues")
                            || b.trim_start().starts_with("//"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // .gitignore delta: only this lane's negations +
        // comment lines.
        for l in diff_text(base, GITIGNORE).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!(".gitignore delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("corr-w25-ld2-residues")
                            || b.contains("corr-ld2-residues")
                            || b.trim_start().starts_with('#'),
                        ".gitignore delta touched foreign patterns: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            ELF_RS,
            USTAR_RS,
            CONSUMER_RS,
            MAIN_RS,
            TRACKER,
            REVIEW_DOC,
            CORR_DOC,
            SIDECAR,
            LIB_RS,
            GITIGNORE,
            SELF_RS,
            LEDGER,
            R0_14,
        ];
        for f in diff_names(base, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-ld2-residues/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Live census cells at this lane's tip -- rows/decls
    //        carry +1 own admits; sites carry this file's own
    //        count (zero -- needles assembled); dir_loc carries
    //        the +49 heal legs; arch is untouched.

    #[test]
    fn live_census_cells() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_258 -> 1_307 */, /* Re-aim (merge-corr-w25-ld2-residues integrator): fused-tip 1_256 + rev-audit-sched + own END rows */
            /* Re-aim (corr-w25-ld2-residues): +1 own END row at the lane tip */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_472 -> 1_530 */, /* Re-aim (merge-corr-w25-ld2-residues integrator): fused-tip 1_470 + rev-audit-sched + own END decls */
            /* Re-aim (corr-w25-ld2-residues): +1 own END decl at the lane tip */
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches(&needle).count();
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        assert_eq!(mine, 0, "a corr lane mints zero defect-site cells");
        assert_eq!(
            sites,
            1_618 + mine, /* Re-aim (merge-corr-w25-ld2-residues integrator): fused-tip 1_603 + rev-audit-sched pin +15 */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_319, /* Re-aim (corr-w25-ld2-residues): 175_270 -> 175_319 (+49 heal legs) */
            "kernel/src total loc"
        );
        assert_eq!(dir_loc("kernel/src/arch"), 21_725, "kernel/src/arch loc") /* Re-aim (integrator, PR #877 merge): +64 arch heals */;
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, corr doc + sidecar exist, authored
    //        surfaces US-ASCII, review addendum marked, gate
    //        evidence committed under
    //        kernel/logs/corr-w25-ld2-residues/ with the
    //        .gitignore negations keeping it committable.

    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-ld2-residues |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-ld2-residues");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_ld2_residues;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_ld2_residues;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_ld2_residues\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-ld2-residues |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_ld2_bootinfo <
        // r_corr_w25_ld2_residues < r_corr_w25_lsr_doccell.
        let mine = line_idx(&lib, "\"r_corr_w25_ld2_residues\"");
        let prev = line_idx(&lib, "\"r_corr_w25_ld2_bootinfo\"");
        let next = line_idx(&lib, "\"r_corr_w25_lsr_doccell\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: within the +4 window after
        // | audit-w25-loader | (the sibling corr row + the
        // review row take the slack).
        let audit_row = line_idx(&lib, "\"| audit-w25-loader |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-ld2-residues |\"");
        assert!(
            my_row > audit_row && my_row <= audit_row + 4,
            "corr row not pair-adjacent to the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for fid in ["F-LD2-2", "F-LD2-4", "F-LD2-5"] {
            assert!(corr.contains(fid), "corr doc missing {fid}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB/ELF/MAIN/R0_14
        // carry pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for (path, fids) in [
            (ELF_RS, "F-LD2-2"),
            (USTAR_RS, "F-LD2-5"),
            (CONSUMER_RS, "F-LD2-4"),
            (MAIN_RS, "F-LD2-4"),
        ] {
            for line in read_anchor(path)
                .lines()
                .filter(|l| l.contains("corr-w25-ld2-residues") || l.contains(fids))
            {
                assert!(line.is_ascii(), "non-ASCII corr line in {path}");
            }
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_ld2_residues") || l.contains("corr-w25-ld2-residues")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        // R0_14 rows are single lines carrying other lanes'
        // bytes (a pre-existing em-dash rides the component/
        // row's notes cell) -- assert this lane's own Re-aim
        // comment spans instead of the whole line.
        for (i, seg) in read_anchor(R0_14)
            .split("<!-- Re-aim (corr-w25-ld2-residues):")
            .skip(1)
            .enumerate()
        {
            let comment = &seg[..seg.find("-->").expect("unclosed R0_14 corr comment")];
            assert!(comment.is_ascii(), "non-ASCII Re-aim comment #{i} in R0_14");
        }
        // The tracker row this lane appended is whole-line
        // ASCII (earlier rows carry pre-existing bytes).
        for line in read_anchor(TRACKER)
            .lines()
            .filter(|l| l.contains("corr-w25-ld2-residues"))
        {
            assert!(line.is_ascii(), "non-ASCII corr row in TRACKER");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-ld2-residues/ -- the .gitignore
        // negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-ld2-residues/suite-head.txt",
            "kernel/logs/corr-w25-ld2-residues/suite-base.txt",
            "kernel/logs/corr-w25-ld2-residues/suite-module.txt",
            "kernel/logs/corr-w25-ld2-residues/head-only.txt",
            "kernel/logs/corr-w25-ld2-residues/base-only.txt",
            "kernel/logs/corr-w25-ld2-residues/module-gates.txt",
            "kernel/logs/corr-w25-ld2-residues/defect-flips.txt",
            "kernel/logs/corr-w25-ld2-residues/cargo-check.txt",
            "kernel/logs/corr-w25-ld2-residues/abi-freeze.txt",
            "kernel/logs/corr-w25-ld2-residues/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-ld2-residues/**/*.{log,txt}",
            "!kernel/logs/corr-w25-ld2-residues/**/*.log",
            "!kernel/logs/corr-w25-ld2-residues/**/*.txt",
            "!kernel/logs/solo-integration/corr-ld2-residues.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
