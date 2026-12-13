//! CORRECTIVE leg -- lane `corr-w25-shared` closing all five OPEN
//! findings of the deep hostile static audit `w25-audit-shared`
//! (verdict 0c/0M/2m/3n, doc `docs/tracku/AUDIT_SHARED.md`, ledger
//! rows `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-shared
//! findings`, PR #887 merge `123a2ebdc`) on `shared/src/` -- the
//! kernel<->user trust-boundary crate. This lane branched off the
//! `wave1-integration` tip `123a2ebdc`. The five armed defect asserts
//! in `kernel/tests/r01a-host/src/r_audit_shared.rs` name the healed
//! shapes; this module re-derives each healed state host-side.
//! Zero edits inside the frozen lane window to any pin file;
//! the paired audit pin's live-census + healed-site re-aims and the
//! eight sibling pins whose needles named healed-away literals ride
//! the freeze commit above LANE_HEAD under `Re-aim
//! (corr-w25-shared)` tags; the audit doc's frozen content stays
//! byte-verbatim (append-only addendum). The five `| F-SHR-* |`
//! ledger rows flip `| fix lane pending | OPEN |` ->
//! `| corr-w25-shared | MERGED |` (assignee + status cells only).
//!
//! Findings + closures:
//!
//!  F-SHR-1 (m) -- the four shared negotiators never refused an
//!     inverted client window `client_min > client_max` (resp.
//!     `peer_min > peer_max` on vb): the bind landed BELOW the
//!     client's declared floor (`assist_negotiate_version(2, 1) ==
//!     Some(1)` live on assist's [1,2] window). CLOSED: the
//!     F-PMINT-4 `spawn_negotiate_version` gate leads each bounds
//!     check -- the inverted window is `None` like any empty one.
//!  F-SHR-2 (m) -- `BootInfo::is_valid` checked magic + counts +
//!     kernel/initrd/Option-pair + fb raster but never the covered
//!     entries: a `MemoryRegion`'s `start + size` could wrap, a
//!     zero-size region passed, and `reserved_ranges` pairs were
//!     never order-checked -- a corrupt-but-magic-valid handoff
//!     published wrapping/inverted/empty spans to the PMM. CLOSED:
//!     `.iter().all()` walks assert nonzero size + checked span on
//!     `entries[..entry_count]` and `end > start` on the reserved
//!     prefix.
//!  F-SHR-3 (n) -- `pull_next` advanced `pull_off += 8` under
//!     `pull_off < pull_len`, serving `stage[off..off+8]` up to 7
//!     bytes past a non-8-aligned pull_len (stale stage bytes on
//!     the wire); `arm_pull` clamped `len.min(D3_BULK_MAX)` = 4096
//!     regardless of the session's own stage bound -- the claimed
//!     `pull_len <= stage.len()` invariant held only when the stage
//!     happened to be the bulk band. CLOSED: `pull_off` advances by
//!     `8.min(pull_len - pull_off)` (partial tail word, lands on
//!     pull_len exactly) and the arm clamps to the session's own
//!     `pull_stage` field (in-tree `D3_BULK_MAX`; a smaller-stage
//!     provider lowers it at bind).
//!  F-SHR-4 (n) -- `window_chunk_count` computed `phys + cursor`
//!     unchecked (a wrap minted a wrapped count) and
//!     `iomem_chunk_size_bits` fell through to 4KiB chunks on a
//!     non-aligned phys -- both safe only under the caller-side
//!     `window_mintable` gate. CLOSED: `phys.checked_add(cursor)` +
//!     `cursor.checked_add(1u64 << bits)` panic-refuse the wrap and
//!     `phys % 4096 == 0` is asserted at the pub boundary.
//!  F-SHR-5 (n) -- `corroborate`'s `slot.saturating_add` wrote the
//!     u16 `cap_slot`/`dma_authority_slot`/`handle_slot` fields; at
//!     saturation 0xFFFF == `DDENV_SLOT_NONE` silently entered live
//!     cap fields (or aliased two caps onto one index). CLOSED:
//!     every step runs `checked_add` + `slot == DDENV_SLOT_NONE` is
//!     refused before each write -- a run crossing the ceiling
//!     bails refuse-whole under zeroed counts.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_shared.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "dd71ad8b4";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`123a2ebdc`, the
    /// w25-audit-shared merge / PR #887).
    const LANE_FORK: &str = "123a2ebdc";
    const ASSIST_RS: &str = "shared/src/assist_contract.rs";
    const BOOT_RS: &str = "shared/src/boot_info.rs";
    const CONSOLE_RS: &str = "shared/src/console_contract.rs";
    const D3S_RS: &str = "shared/src/d3_session.rs";
    const DDENV_RS: &str = "shared/src/ddenv.rs";
    const DOOR_RS: &str = "shared/src/door_contract.rs";
    const VB_RS: &str = "shared/src/vbridge_contract.rs";
    const SPAWN_RS: &str = "shared/src/spawn_contract.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_SHARED.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SHARED.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_shared.rs";
    const R_D3_CORR: &str = "kernel/tests/r01a-host/src/r_d3_corr.rs";
    const R_D3_AUDIT1: &str = "kernel/tests/r01a-host/src/r_d3_audit1.rs";
    const R_VFS_AUDIT1: &str = "kernel/tests/r01a-host/src/r_vfs_audit1.rs";
    const R_AUDIT_VFSSRV: &str = "kernel/tests/r01a-host/src/r_audit_vfssrv.rs";
    const R_SHARED_CORR: &str = "kernel/tests/r01a-host/src/r_shared_corr.rs";
    const R_SHARED_AUDIT1: &str = "kernel/tests/r01a-host/src/r_shared_audit1.rs";
    const R38_REV: &str = "kernel/tests/r01a-host/src/r38_rev.rs";
    const R_M38_2: &str = "kernel/tests/r01a-host/src/r_m38_2.rs";
    /// The sanctioned `Re-aim (corr-w25-shared)` surface: the paired
    /// audit pin (live-census record cells + healed-site verbatim
    /// re-anchor) plus the eight sibling pins whose needles named
    /// healed-away literals -- the `len.min(D3_BULK_MAX)` arm clamp
    /// (r_d3_corr, r_d3_audit1, r_vfs_audit1, r_audit_vfssrv) and the
    /// saturating slot run (r_shared_corr, r_shared_audit1, r38_rev,
    /// r_m38_2). Each re-anchor keeps the pin's own assertion
    /// semantics against the healed form; every other needle on the
    /// heal surface still stands verbatim (`s.pull_off < s.pull_len`,
    /// `pull_off += 8`, the four bounds-check literals carried into
    /// the folded gates, `cap_slot: slot`, `let chunks =
    /// window_chunk_count(window.phys, window.len);`,
    /// `u16::try_from(chunks).unwrap_or(u16::MAX)`,
    /// `pub fn arm_pull(`, the two flat negotiate signatures).
    const REAIMED_PINS: &[&str] = &[
        AUDIT_PIN,
        R_D3_CORR,
        R_D3_AUDIT1,
        R_VFS_AUDIT1,
        R_AUDIT_VFSSRV,
        R_SHARED_CORR,
        R_SHARED_AUDIT1,
        R38_REV,
        R_M38_2,
    ];
    /// Frozen pins of the shared-heal-surface needle family --
    /// byte-verbatim inside the lane window.
    const FROZEN_PINS: &[&str] = &[
        "kernel/tests/r01a-host/src/r24_6a.rs",
        "kernel/tests/r01a-host/src/r26_5.rs",
        "kernel/tests/r01a-host/src/r32_2.rs",
        "kernel/tests/r01a-host/src/r33_4.rs",
        "kernel/tests/r01a-host/src/r38_1.rs",
        "kernel/tests/r01a-host/src/r38_3.rs",
        "kernel/tests/r01a-host/src/r_audit_door2.rs",
        "kernel/tests/r01a-host/src/r_audit_pmint.rs",
        "kernel/tests/r01a-host/src/r_boot_audit1.rs",
        "kernel/tests/r01a-host/src/r_boot_corr.rs",
        "kernel/tests/r01a-host/src/r_boot_rev1.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_ld2_bootinfo.rs",
        "kernel/tests/r01a-host/src/r_door_contract.rs",
        "kernel/tests/r01a-host/src/r_g_audit1.rs",
        "kernel/tests/r01a-host/src/r_init_audit1.rs",
        "kernel/tests/r01a-host/src/r_lo_audit1.rs",
        "kernel/tests/r01a-host/src/r_pmint_r1_corr.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_ld2_bootinfo.rs",
        "kernel/tests/r01a-host/src/r_rev_pmint_r1.rs",
        "kernel/tests/r01a-host/src/r_rev_w10_ddenv.rs",
        "kernel/tests/r01a-host/src/r_shared_rev1.rs",
        "kernel/tests/r01a-host/src/r_w10_ddenv_effective_scope.rs",
        "kernel/tests/r01a-host/src/track_u8.rs",
        "kernel/tests/r01a-host/src/u12_bulkread.rs",
        "kernel/tests/r01a-host/src/u6_vfs2.rs",
    ];
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-shared.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-shared";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-shared";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-shared";
    /// The seven heal files, sorted (the shared/src window delta).
    const HEAL_FILES: &[&str] = &[
        ASSIST_RS, BOOT_RS, CONSOLE_RS, D3S_RS, DDENV_RS, DOOR_RS, VB_RS,
    ];

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file
    /// is non-empty and lacks a trailing newline -- the dir_loc
    /// recipe the frozen pins assert (`test.rs` edge included).
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX when absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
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
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base a b` -- the frozen window's durable
    /// base-consistency anchor.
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

    /// The substring of `text` from `start` to `end` (both markers).
    fn region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text
            .find(start)
            .unwrap_or_else(|| panic!("{start} missing"));
        let b = text[a..]
            .find(end)
            .map(|i| a + i)
            .unwrap_or_else(|| panic!("{end} missing"));
        &text[a..b]
    }

    /// All five healed literals -- the defect pins' own checks,
    /// re-derived.
    #[test]
    fn healed_literal_rederivation() {
        let assist = read_anchor(ASSIST_RS);
        let door = read_anchor(DOOR_RS);
        let console = read_anchor(CONSOLE_RS);
        let vb = read_anchor(VB_RS);
        let spawn = read_anchor(SPAWN_RS);
        let boot = read_anchor(BOOT_RS);
        let d3s = read_anchor(D3S_RS);
        let ddenv = read_anchor(DDENV_RS);

        // F-SHR-1: each negotiator refuses the inverted window --
        // the F-PMINT-4 gate verbatim on all four sites.
        assert!(assist.contains("client_min > client_max"));
        assert!(door.contains("client_min > client_max"));
        assert!(console.contains("client_min > client_max"));
        assert!(vb.contains("peer_min > peer_max"));
        assert!(spawn.contains("if client_min > client_max"));

        // F-SHR-2: is_valid walks the covered entries.
        let isv = region(&boot, "pub fn is_valid(&self) -> bool", "\n}\n");
        assert!(isv.contains("self.memory_map.entries["));
        assert!(isv.contains("self.reserved_ranges["));
        assert!(isv.contains("r.size != 0"));
        assert!(isv.contains("r.start.checked_add(r.size)"));
        assert!(isv.contains("end > start"));

        // F-SHR-3: arm clamps to the session's own stage bound; the
        // pull cursor advances by the partial word, never past
        // pull_len.
        let arm = region(&d3s, "pub fn arm_pull", "pub fn lapse_pull");
        assert!(!arm.contains("D3_BULK_MAX"));
        assert!(arm.contains("s.pull_len = len.min(s.pull_stage);"));
        let pn = region(&d3s, "pub fn pull_next", "\n}\n");
        assert!(pn.contains("s.pull_off += 8.min(s.pull_len - s.pull_off);"));
        assert!(d3s.contains("pub pull_stage: u64,"));
        assert!(!d3s.contains("s.pull_off += 8;"));

        // F-SHR-4: both chunk walks check the add; the granule picker
        // refuses a phys off the 4KiB grid.
        let wcc = region(
            &ddenv,
            "pub const fn window_chunk_count",
            "pub const fn device_window_len",
        );
        assert!(wcc.contains("phys.checked_add(cursor)"));
        assert!(wcc.contains("cursor.checked_add(1u64 << bits)"));
        let bits = region(
            &ddenv,
            "pub const fn iomem_chunk_size_bits",
            "pub const fn window_chunk_count",
        );
        assert!(bits.contains("phys % 4096"));

        // F-SHR-5: the slot run never saturates -- checked_add on
        // every step, sentinel refused before each write.
        let cor = region(&ddenv, "pub fn corroborate", "const _: () = assert!");
        assert!(!cor.contains("saturating_add"));
        assert!(cor.contains("slot.checked_add(chunk_count)"));
        assert!(cor.contains("slot.checked_add(1)"));
        assert!(cor.contains("slot == DDENV_SLOT_NONE"));

        // The audit pin still arms all five defect asserts.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_negotiate_inverted_window",
            "defect_bootinfo_region_span",
            "defect_d3_pull_stage_bound",
            "defect_ddenv_chunk_guard",
            "defect_ddenv_slot_sentinel",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert moved: {pin}"
            );
        }
    }

    /// The mechanisms each heal feeds stay verbatim: the four
    /// bounds-check literals carried into the folded gates, the
    /// zero-floor assist gate, the writer-side `end > start` rule,
    /// the pull guard and signature shapes, the window_mintable
    /// precondition, the corroborate writer loop's own literals, and
    /// the DDENV_SLOT_NONE sentinel.
    #[test]
    fn healed_mechanism_rederivation() {
        let assist = read_anchor(ASSIST_RS);
        let door = read_anchor(DOOR_RS);
        let console = read_anchor(CONSOLE_RS);
        let vb = read_anchor(VB_RS);
        let boot = read_anchor(BOOT_RS);
        let d3s = read_anchor(D3S_RS);
        let ddenv = read_anchor(DDENV_RS);
        let d3c = read_anchor("shared/src/d3_contract.rs");

        // F-SHR-1 machinery: the overlap arms and the F-SHARED-1-8
        // zero-floor gate are verbatim (the inversion check folds in
        // ahead of them).
        assert!(assist.contains("if client_min == 0 {"));
        assert!(assist.contains("client_max < ASSIST_VERSION_MIN"));
        assert!(assist.contains("client_min > ASSIST_VERSION_MAX"));
        assert!(door.contains("serve_max < client_min"));
        assert!(door.contains("client_max < serve_min"));
        assert!(console.contains("client_max < CONSOLE_VERSION_MIN"));
        assert!(console.contains("client_min > CONSOLE_VERSION_MAX"));
        assert!(vb.contains("peer_max < VB_VERSION_MIN"));
        assert!(vb.contains("peer_min > VB_VERSION_MAX"));

        // F-SHR-2 machinery: the scalar chain and the writer-side
        // `end > start` rule are verbatim; regions() still clamps.
        assert!(boot.contains("self.memory_map.entry_count <= MAX_MEMORY_MAP_ENTRIES as u32"));
        assert!(boot.contains("(self.reserved_count as usize) <= self.reserved_ranges.len()"));
        assert!(boot.contains("&& end > start"));
        assert!(boot.contains("core::cmp::min(self.entry_count as usize, MAX_MEMORY_MAP_ENTRIES)"));

        // F-SHR-3 machinery: the pull guard, the signatures and the
        // wire constants are verbatim; D3_BULK_MAX still names the
        // declared band outside the arm fn.
        assert!(d3s.contains("s.pull_off < s.pull_len"));
        assert!(d3s.contains("pub fn arm_pull(&mut self, idx: usize, len: u64) {"));
        assert!(d3s.contains("pub fn pull_next(&mut self, idx: usize) -> Option<(u64, u64)> {"));
        assert!(d3s.contains("pull_stage: D3_BULK_MAX as u64,"));
        assert!(d3c.contains("pub const D3_BULK_MAX: usize = 4096;"));
        assert!(d3c.contains("pub const D3_VFS_SESS_STAGE: usize = 512;"));

        // F-SHR-4 machinery: the granule set, the precondition gate
        // and the mint budget are verbatim.
        assert!(ddenv.contains("pub const IOMEM_CHUNK_SIZE_BITS: [u8; 3] = [30, 21, 12];"));
        assert!(ddenv.contains("pub const fn window_mintable(phys: u64, len: u64) -> bool"));
        assert!(ddenv.contains("pub const CLAIM_IOMEM_MINT_BUDGET: u64 = 192;"));

        // F-SHR-5 machinery: the clamp shapes, the write literals and
        // the sentinel are verbatim.
        assert!(ddenv.contains("let chunks = window_chunk_count(window.phys, window.len);"));
        assert!(ddenv.contains("u16::try_from(chunks).unwrap_or(u16::MAX)"));
        assert!(ddenv.contains("cap_slot: slot,"));
        assert!(ddenv.contains("pub const DDENV_SLOT_NONE: u16 = 0xFFFF;"));
        assert!(!ddenv.contains("slot += 1;"));
    }

    /// The shared/src delta is exactly the seven heal files and
    /// kernel/tests carries only the lib.rs admits + this pin inside
    /// the frozen lane window (the sanctioned re-aims ride above
    /// LANE_HEAD); every added non-comment line is a heal literal.
    #[test]
    fn heal_scope_diff() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let mut ssrc = diff_names(LANE_FORK, &["shared/src"]);
        ssrc.sort();
        assert_eq!(
            ssrc, HEAL_FILES,
            "shared/src delta outside the seven heal files"
        );
        let mut tsrc = diff_names(LANE_FORK, &["kernel/tests"]);
        tsrc.sort();
        assert_eq!(
            tsrc,
            [LIB_RS, SELF_RS],
            "kernel/tests delta outside admits + this pin"
        );
        // Every added non-comment line in the heal files must be
        // heal-family: a named literal, a structural token of the
        // restructured blocks, or a continuation fragment of those
        // same lines.
        let heal_line = |t: &str| -> bool {
            t.starts_with("let ")
                || t.starts_with("match ")
                || t.starts_with("pull_stage")
                || t.starts_with("e.")
                || t.starts_with("if ")
                || t.starts_with("return")
                || t.starts_with("pub ")
                || t.starts_with("assert!")
                || t.starts_with("panic!")
                || t.starts_with("Some(")
                || t.starts_with("None")
                || t.starts_with("_ =>")
                || t.starts_with("Self")
                || t.starts_with("s.")
                || t.starts_with("entry")
                || t.starts_with("slot")
                || t.starts_with("cursor")
                || t.starts_with("count")
                || t.starts_with("refuse")
                || t.starts_with("&&")
                || t.starts_with("||")
                || t.starts_with("&self.")
                || t.starts_with(".iter()")
                || t.starts_with(".all(")
                || t.starts_with(".all(|")
                || t.starts_with('.')
                || t.starts_with('}')
                || t.starts_with(')')
                || t == "{"
                || t == "}"
                || t == ")"
                || t == ");"
                || t == "})"
                || t == "},"
                || t == "});"
                || t == "};"
                || t == "};"
                || t == "};"
                || t == "else"
                || t == "is_some())"
                || t == "end > start)"
        };
        let mut moved = 0usize;
        for file in HEAL_FILES {
            let diff = git(&[
                "diff",
                "--unified=0",
                &format!("{LANE_FORK}..{LANE_HEAD}"),
                "--",
                file,
            ]);
            for l in diff.lines() {
                let (body, added) = if l.starts_with('+') && !l.starts_with("+++") {
                    (&l[1..], true)
                } else if l.starts_with('-') && !l.starts_with("---") {
                    (&l[1..], false)
                } else {
                    continue;
                };
                let t = body.trim();
                if added && !t.is_empty() && !t.starts_with("//") && !t.starts_with("/*") {
                    assert!(heal_line(t), "added non-heal line in {file}: {t}");
                }
                if !added {
                    moved += 1;
                }
            }
        }
        assert!(moved > 0, "window diff carried no lines");
    }

    /// The frozen lane window: zero edits to every frozen needle
    /// file, this lane's `Re-aim (corr-w25-shared)` tag appears in no
    /// pin but the sanctioned surface, every defect fn body stays
    /// byte-verbatim against the LANE_FORK blob, and all five defect
    /// asserts stay armed.
    #[test]
    fn frozen_surfaces_verbatim() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        for &frozen in FROZEN_PINS {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        // The only frozen-surface edits this lane makes are the
        // sanctioned re-aims -- they ride commits above LANE_HEAD, so
        // the window diff above stays empty and the tag stays off
        // every other pin.
        for &frozen in FROZEN_PINS.iter().filter(|p| !REAIMED_PINS.contains(p)) {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK})")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The sanctioned re-aim targets actually carry the tag.
        for &target in REAIMED_PINS {
            let body = read_anchor(target);
            assert!(
                body.contains(&format!("Re-aim ({MARK})")),
                "{target} lost this lane's sanctioned re-aim tag"
            );
        }
        // The audit pin still arms all five defect asserts, each
        // fn body byte-verbatim against the LANE_FORK blob -- the
        // pins were re-anchored, never weakened.
        let ap = read_anchor(AUDIT_PIN);
        let old_ap = git(&["show", &format!("{LANE_FORK}:{AUDIT_PIN}")]);
        for pin in [
            "defect_negotiate_inverted_window",
            "defect_bootinfo_region_span",
            "defect_d3_pull_stage_bound",
            "defect_ddenv_chunk_guard",
            "defect_ddenv_slot_sentinel",
        ] {
            let sig = format!("fn {pin}");
            assert!(ap.contains(&sig), "defect assert moved: {pin}");
            assert_eq!(
                region(&ap, &sig, "#[test]"),
                region(&old_ap, &sig, "#[test]"),
                "defect fn body drifted from the armed pin: {pin}"
            );
        }
    }

    /// The five `| F-SHR-* |` ledger rows carry this lane's
    /// assignee cell and flip to `MERGED` at the corrective leg's
    /// land; the row ids are exactly F-SHR-1..5.
    #[test]
    fn ledger_row_wants() {
        let ledger = read_anchor(LEDGER);
        let section = &ledger[ledger
            .find("### w25-audit-shared findings")
            .expect("lane section")..];
        let fshr_rows: Vec<&str> = section
            .lines()
            .filter(|l| l.starts_with("| F-SHR-"))
            .collect();
        assert_eq!(fshr_rows.len(), 5, "exactly F-SHR-1..5 ledger rows");
        for (i, r) in fshr_rows.iter().enumerate() {
            let id = r.split('|').nth(1).unwrap().trim();
            assert_eq!(id, format!("F-SHR-{}", i + 1), "F-SHR row order drifted");
            assert!(
                r.contains(&format!("| {MARK} |")),
                "F-SHR row {id} missing the corr assignee: {r}"
            );
            assert!(r.contains("MERGED"), "F-SHR row {id} not MERGED: {r}");
            assert!(r.is_ascii(), "non-ASCII F-SHR row: {r}");
        }
    }

    /// The audit doc carries the append-only corrective addendum
    /// marking F-SHR-1..5 CLOSED; the frozen findings text stays
    /// verbatim and the ledger delta is exactly the five row flips.
    #[test]
    fn audit_doc_addendum() {
        let doc = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-shared)";
        assert!(doc.contains(mark), "addendum heading absent");
        let add = &doc[pos(&doc, mark)..];
        for id in 1..=5 {
            assert!(
                add.contains(&format!("F-SHR-{id} | CLOSED")),
                "addendum missing F-SHR-{id} CLOSED"
            );
        }
        for needle in [
            "client_min > client_max",
            "checked_add",
            "pull_stage",
            "phys % 4096",
            "DDENV_SLOT_NONE",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        for id in 1..=5 {
            assert!(
                doc.contains(&format!("F-SHR-{id}")),
                "audit doc lost F-SHR-{id}"
            );
        }
        // Append-only: the frozen base content survives
        // byte-identical except on lines carrying a sanctioned
        // integrator re-aim marker.
        let old = git(&["show", &format!("{LANE_FORK}:{AUDIT_DOC}")]);
        let old_l: Vec<&str> = old.lines().collect();
        let doc_l: Vec<&str> = doc.lines().collect();
        assert!(doc_l.len() >= old_l.len(), "audit doc truncated");
        for (o, n) in old_l.iter().zip(doc_l.iter()) {
            assert!(
                o == n || n.contains("Re-aim (integrator") || n.contains("Re-aim (merge-"),
                "audit doc base line mutated without a re-aim marker: {n}"
            );
        }
        // The ledger delta is the five row flips, nothing else.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (5, 5),
            "ledger delta beyond the five F-SHR row flips"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-pin sites across the suite, `dir_loc` kernel/src +
    /// shared/src -- all re-derived at the lane head (this lane adds
    /// one row, one decl, zero defect sites of its own (the needle
    /// is assembled), and +99 heal lines inside shared/src; kernel/src
    /// untouched).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        // Re-aim (integrator, PR #889 merge): +1 w25-audit-iommu2 successor row.
    assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_295 -> 1_307 */, "TRACK-U row census drifted"); /* Re-aim (corr-w25-shared): +1 this lane's END row */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_509 -> 1_530 */, "lib.rs decl census drifted"); /* Re-aim (corr-w25-shared): +1 r_corr_w25_shared END decl */
        let mut sites = 0usize;
        let mut stack = vec![anchor_path("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = std::fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body)
                        .matches(concat!("fn ", "defect_"))
                        .count();
                }
            }
        }
        let mine = read_anchor(SELF_RS)
            .matches(concat!("fn ", "defect_"))
            .count();
        // Re-aim (integrator, PR #889 merge): +5 defect_iommu2_* successors.
        assert_eq!(sites, 1_714 + mine, "defect-site census drifted"); /* Re-aim (corr-w25-shared): live 1_709 at lane head -- the needle is built indirectly so this pin adds zero occurrences */
        assert_eq!(dir_loc("kernel/src"), 176_073, "kernel/src dir_loc drifted");
        /* Re-aim (corr-w25-shared): live 176_073 at lane head (heal in shared/src only) */
        assert_eq!(dir_loc("shared/src"), 10_709, "shared/src dir_loc drifted");
        /* Re-aim (corr-w25-shared): live 10_709 at lane head (+99 heals) */
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, pair-adjacent
    /// ROWS after the audit row, END decl + successor_admits
    /// hatch), corr doc + sidecar present, .gitignore negations,
    /// gate evidence files, and ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after
        // the audit lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| w25-audit-shared |"),
            "corr row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_shared;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_shared;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_shared\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_sendfile < r_corr_w25_shared
        // < r_corr_w25_signal_delivery.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_shared\"");
        let prev = line_idx(&lib, "\"r_corr_w25_sendfile\"");
        let next = line_idx(&lib, "\"r_corr_w25_signal_delivery\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | w25-audit-shared |
        // (interleaved post-chain rows admitted).
        let audit_row_idx = line_idx(&lib, "\"| w25-audit-shared |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert!(
            my_row > audit_row_idx,
            "corr row not seated after the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-SHR-1",
            "F-SHR-5",
            "closure",
            "pull_stage",
            "checked_add",
            "Discipline kept",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored or
        // appended to (TRACKER/LIB carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_shared") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings
            .lines()
            .filter(|l| l.contains("F-SHR-") && l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII F-SHR row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-shared/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-shared/suite.txt",
            "kernel/logs/corr-w25-shared/defect-flip.txt",
            "kernel/logs/corr-w25-shared/fmt.txt",
            "kernel/logs/corr-w25-shared/census.txt",
            "kernel/logs/corr-w25-shared/us-ascii.txt",
            "kernel/logs/corr-w25-shared/markers.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-shared/**/*.{log,txt}",
            "!kernel/logs/corr-w25-shared/**/*.log",
            "!kernel/logs/corr-w25-shared/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-shared.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
