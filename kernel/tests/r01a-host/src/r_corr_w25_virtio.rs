//! CORRECTIVE leg -- lane `corr-w25-virtio` closing all six OPEN
//! findings of the deep hostile static audit `w25-audit-virtio`
//! (verdict 0c/1M/3m/2n, doc `docs/tracku/AUDIT_VIRTIO.md`, ledger
//! rows `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-virtio
//! findings`, PR #859 merge `a61d633ea`) on `kernel/src/virtio/`.
//! This lane branched off the `wave1-integration` tip `bd3ec54e3`.
//! The six armed defect asserts in
//! `kernel/tests/r01a-host/src/r_audit_virtio.rs` name the healed
//! shapes; this module re-derives each healed state host-side.
//! Zero edits inside the frozen lane window to the audit pin (the
//! sanctioned live-census + healed-site re-aims ride the evidence
//! commit above LANE_HEAD), to the audit doc's frozen content
//! (append-only addendum), or to any other corr/rev/audit pin file.
//! The six `| F-VIO-* |` ledger rows flip `| fix lane pending |
//! OPEN |` -> `| corr-w25-virtio | MERGED |`; the audit doc closes
//! by an append-only `## Corrective addendum (corr-w25-virtio)`
//! section.
//!
//! Findings + closures:
//!
//!  F-VIO-1 (M) -- `teardown_device` never wrote the slot back to
//!     `None`, so `VIRTIO_DEVICES` tombstones were permanent: the
//!     `DuplicateBdf` scan matched a revoked BDF forever and the
//!     table went `TableFull` after `MAX_VIRTIO_DEVICES` cumulative
//!     lifecycles. CLOSED: teardown frees the slot via
//!     `table[idx] = None` after retiring the fields -- every
//!     remaining entry is live, so the unfiltered scan stays
//!     correct.
//!  F-VIO-2 (m) -- the mint-once latch check (`entry.handed_off`)
//!     and set (`mark_handed_off`) ran under two separate
//!     `VIRTIO_DEVICES` lock holds; concurrent binds could mint
//!     duplicate `VirtioDevice` caps. CLOSED:
//!     `mint_device_capability` sets `entry.handed_off = true`
//!     under the same hold that checks it; `mark_handed_off` stays
//!     verbatim as the post-install re-assert for the cap/space.rs
//!     bind and claim callers.
//!  F-VIO-3 (m) -- `parse_capabilities` returned `InvalidCapList`
//!     on a `PCI_CAP_ID_VNDR` cap with `cap_len < 16` before
//!     `cfg_type` could disambiguate -- a legal 3..15-byte
//!     non-virtio vendor cap failed enumeration. CLOSED: the
//!     short-cap arm `continue`s the walk; the link is walked
//!     before the parse (`cur`/`self_loop`) so `continue` still
//!     advances and the self-loop break keeps its post-parse
//!     position.
//!  F-VIO-4 (m) -- packed `walk_indirect` lacked the split
//!     walker's indirect-table guards: no entry-count cap (a u32
//!     `table_len` could size a ~4GiB `validate_range`) and no
//!     16-byte alignment check. CLOSED:
//!     `IndirectAddressMisaligned` on a non-`PACKED_DESC_SIZE`-
//!     aligned `table_addr` and `IndirectEntryCountTooLarge` when
//!     `table_len / 16 > MAX_INDIRECT_ENTRIES` (imported from
//!     `queue::chain`), both ahead of the span validation.
//!  F-VIO-5 (n) -- `compute_notify_offset` bounded the doorbell by
//!     the BAR grant only, never by `notify.length`, so a
//!     device-supplied `queue_notify_off` steered doorbell writes
//!     across the BAR. CLOSED: `queue_notify_off * mult` is
//!     rejected `InvalidCapList` when `>= notify.length`; the
//!     BAR-grant bound downstream via `checked_mmio_addr` is
//!     unchanged.
//!  F-VIO-6 (n) -- teardown left `iommu_domain`/`window`/
//!     `handed_off` stamped on the never-freed tombstone
//!     (compounding F-VIO-1). CLOSED: teardown clears
//!     `window`/`handed_off` before the free; the cfg-gated
//!     `iommu_domain`/`fault_observed` stamps retire with the
//!     dropped entry.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_virtio.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "a23a635b211eaed460199562bd3a011398301400";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`bd3ec54e3`).
    const LANE_FORK: &str = "bd3ec54e3";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
    const TRANSPORT_RS: &str = "kernel/src/virtio/transport.rs";
    const PACKED_CHAIN_RS: &str = "kernel/src/virtio/queue/packed/chain.rs";
    const SPLIT_CHAIN_RS: &str = "kernel/src/virtio/queue/chain.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_VIRTIO.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_VIRTIO.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_virtio.rs";
    /// Frozen pins of the virtio surface family -- byte-verbatim
    /// inside the lane window.
    const FROZEN_PINS: &[&str] = &[
        "kernel/tests/r01a-host/src/p37_rev.rs",
        "kernel/tests/r01a-host/src/r24_8d.rs",
        "kernel/tests/r01a-host/src/r26_10.rs",
        "kernel/tests/r01a-host/src/r27_7.rs",
        "kernel/tests/r01a-host/src/r35_1.rs",
        "kernel/tests/r01a-host/src/r35_5.rs",
        "kernel/tests/r01a-host/src/r36_6.rs",
        "kernel/tests/r01a-host/src/r37_6.rs",
        "kernel/tests/r01a-host/src/r38_rev.rs",
        "kernel/tests/r01a-host/src/r40_rev_corr.rs",
        "kernel/tests/r01a-host/src/r41_corr.rs",
        "kernel/tests/r01a-host/src/r42_2.rs",
        "kernel/tests/r01a-host/src/r_audit_merge27_w1.rs",
        "kernel/tests/r01a-host/src/r_audit_pci_config.rs",
        "kernel/tests/r01a-host/src/r_audit_space_doors.rs",
        "kernel/tests/r01a-host/src/r_audit_virtio.rs",
        "kernel/tests/r01a-host/src/r_audit_virtio_dev.rs",
        "kernel/tests/r01a-host/src/r_class_audit1.rs",
        "kernel/tests/r01a-host/src/r_class_audit3.rs",
        "kernel/tests/r01a-host/src/r_class_rev1.rs",
        "kernel/tests/r01a-host/src/r_corr_w11_virtio_blk.rs",
        "kernel/tests/r01a-host/src/r_corr_w12_virtio_net.rs",
        "kernel/tests/r01a-host/src/r_corr_w13_virtio_rng.rs",
        "kernel/tests/r01a-host/src/r_corr_w14_virtio_blk_e2e.rs",
        "kernel/tests/r01a-host/src/r_corr_w14_virtio_msix.rs",
        "kernel/tests/r01a-host/src/r_corr_w22_virtio_console.rs",
        "kernel/tests/r01a-host/src/r_corr_w24_virtio_rng.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_virtio_dev_rev.rs",
        "kernel/tests/r01a-host/src/r_fix_v03_virtio_enable.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_dma_record.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_pci_config.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_virtio_dev.rs",
        "kernel/tests/r01a-host/src/r_iommu_audit1.rs",
        "kernel/tests/r01a-host/src/r_iommu_corr.rs",
        "kernel/tests/r01a-host/src/r_iommu_rev1.rs",
        "kernel/tests/r01a-host/src/r_mm_rev1.rs",
        "kernel/tests/r01a-host/src/r_mm_rrc_rev1.rs",
        "kernel/tests/r01a-host/src/r_plat_audit1.rs",
        "kernel/tests/r01a-host/src/r_plat_rev1.rs",
        "kernel/tests/r01a-host/src/r_plat_wire1.rs",
        "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
        "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
        "kernel/tests/r01a-host/src/r_rev_corr_lsr_doccell.rs",
        "kernel/tests/r01a-host/src/r_rev_w11_virtio_blk.rs",
        "kernel/tests/r01a-host/src/r_rev_w12_virtio_net.rs",
        "kernel/tests/r01a-host/src/r_rev_w13_virtio_rng.rs",
        "kernel/tests/r01a-host/src/r_rev_w14_virtio_blk_e2e.rs",
        "kernel/tests/r01a-host/src/r_rev_w14_virtio_msix.rs",
        "kernel/tests/r01a-host/src/r_rev_w22_virtio_console.rs",
        "kernel/tests/r01a-host/src/r_rev_w24_virtio_rng.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_fix_pci_config.rs",
        "kernel/tests/r01a-host/src/r_rev_w25_virtio_dev.rs",
        "kernel/tests/r01a-host/src/r_rev_w7_iommu_multi_device.rs",
        "kernel/tests/r01a-host/src/r_virt_audit1.rs",
        "kernel/tests/r01a-host/src/r_virt_corr.rs",
        "kernel/tests/r01a-host/src/r_virt_r1_corr.rs",
        "kernel/tests/r01a-host/src/r_virt_rev1.rs",
        "kernel/tests/r01a-host/src/r_w11_virtio_blk.rs",
        "kernel/tests/r01a-host/src/r_w12_virtio_net.rs",
        "kernel/tests/r01a-host/src/r_w13_virtio_rng.rs",
        "kernel/tests/r01a-host/src/r_w14_virtio_blk_e2e.rs",
        "kernel/tests/r01a-host/src/r_w14_virtio_msix.rs",
        "kernel/tests/r01a-host/src/r_w22_virtio_console.rs",
        "kernel/tests/r01a-host/src/r_w24_virtio_rng.rs",
        "kernel/tests/r01a-host/src/r_w7_iommu_multi_device.rs",
    ];
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-virtio.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-virtio";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-w25-virtio";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-w25-virtio";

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

    /// The body of the `fn` enclosing offset `at`.
    fn fn_body_at<'a>(text: &'a str, at: usize) -> &'a str {
        let upto = (at + 3).min(text.len());
        let fstart = text[..upto]
            .rfind("fn ")
            .map(|i| text[..i].rfind('\n').map(|j| j + 1).unwrap_or(i))
            .expect("enclosing fn");
        let fend = text[fstart..]
            .find("\n}")
            .map(|i| fstart + i + 2)
            .unwrap_or(text.len());
        &text[fstart..fend]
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

    /// The `size` bytes of `text` starting at `start`.
    fn window<'a>(text: &'a str, start: &str, size: usize) -> &'a str {
        let a = text
            .find(start)
            .unwrap_or_else(|| panic!("{start} missing"));
        &text[a..(a + size).min(text.len())]
    }

    /// All six healed literals -- the defect pins' own checks,
    /// re-derived.
    #[test]
    fn healed_literal_rederivation() {
        let handoff = read_anchor(HANDOFF_RS);
        let transport = read_anchor(TRANSPORT_RS);
        let packed = read_anchor(PACKED_CHAIN_RS);

        // F-VIO-1: teardown frees the slot.
        assert!(
            handoff.contains("table[idx] = None"),
            "F-VIO-1 unhealed: teardown does not free the slot"
        );
        // F-VIO-2: the latch is set inside the mint region.
        let mint = region(
            &handoff,
            "pub fn mint_device_capability(",
            "pub fn mark_handed_off(",
        );
        assert!(
            mint.contains("handed_off = true"),
            "F-VIO-2 unhealed: mint does not set handed_off"
        );
        // F-VIO-3: the short-cap arm continues the walk.
        assert!(
            transport.contains("cap_len < 16 {\n                    continue"),
            "F-VIO-3 unhealed: short cap still hard-errors"
        );
        // F-VIO-4: both guards exist on the packed arm.
        for needle in ["IndirectAddressMisaligned", "IndirectEntryCountTooLarge"] {
            assert!(packed.contains(needle), "F-VIO-4 unhealed: {needle} absent");
        }
        // F-VIO-5: the doorbell is bounded by the declared length.
        let cno = window(&transport, "pub fn compute_notify_offset(", 2_000);
        assert!(
            cno.contains("notify.length"),
            "F-VIO-5 unhealed: no notify.length bound"
        );
        // F-VIO-6: the dormant stamps are cleared inside teardown.
        let td = region(&handoff, "fn teardown_device(", "fn is_device_active(");
        for needle in ["window = None", "handed_off = false"] {
            assert!(td.contains(needle), "F-VIO-6 unhealed: {needle} absent");
        }
        // The audit pin still arms all six defect asserts.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_vio1_revoked_slot_never_freed",
            "defect_vio2_mint_latch_nonatomic",
            "defect_vio3_short_vendor_cap_aborts_enum",
            "defect_vio4_packed_indirect_table_unguarded",
            "defect_vio5_notify_offset_unbounded_by_cap_len",
            "defect_vio6_teardown_leaves_stale_stamps",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert moved: {pin}"
            );
        }
    }

    /// The mechanisms each heal feeds stay verbatim: the
    /// `DuplicateBdf` scan and the free-slot arm in
    /// `register_device`, the `mark_handed_off` re-assert, the
    /// cap-walk link advance + `hops < 48` bound + self-loop break,
    /// the split walker's own two guards + the shared
    /// `MAX_INDIRECT_ENTRIES` import, the BAR-grant bound via
    /// `checked_mmio_addr` downstream of the notify offset, and the
    /// `release_handed_off` release site outside teardown.
    #[test]
    fn healed_mechanism_rederivation() {
        let handoff = read_anchor(HANDOFF_RS);
        let transport = read_anchor(TRANSPORT_RS);
        let packed = read_anchor(PACKED_CHAIN_RS);
        let split = read_anchor(SPLIT_CHAIN_RS);

        // F-VIO-1: the DuplicateBdf scan + free-slot arm are
        // verbatim -- correct once tombstones cannot exist.
        for needle in [
            "table.iter().flatten().any(|e| e.bdf == bdf)",
            "if slot.is_none()",
        ] {
            assert!(handoff.contains(needle), "scan literal moved: {needle}");
        }
        // The slot free lands inside teardown, after the field
        // retire and before the trailing result.
        let td = region(&handoff, "fn teardown_device(", "fn is_device_active(");
        let retire = td.find("entry.active = false;").expect("retire");
        let free = td.find("table[idx] = None;").expect("slot free");
        assert!(retire < free, "slot free must follow the field retire");

        // F-VIO-2: check and set are inside ONE mint lock hold, and
        // `mark_handed_off` keeps its own write verbatim.
        assert!(handoff.contains("e.handed_off = true;"), "re-assert moved");
        let mint = region(
            &handoff,
            "pub fn mint_device_capability(",
            "pub fn mark_handed_off(",
        );
        let check = mint.find("if entry.handed_off").expect("latch check");
        let set = mint.find("entry.handed_off = true;").expect("latch set");
        assert!(check < set, "set must follow the check inside mint");

        // F-VIO-3: the link is walked before the parse and the
        // `continue` cannot wedge a self-referencing cap.
        let walk = region(
            &transport,
            "while cap_ptr != 0 && cap_ptr + 2 <= config_space.len() && hops < 48",
            "if self_loop {",
        );
        let adv = walk.find("cap_ptr = next_ptr;").expect("link advance");
        let skip = walk
            .find("if cap_len < 16 {\n                    continue")
            .expect("short-cap skip");
        assert!(
            adv < skip,
            "link advance must precede the skip so continue progresses"
        );
        assert!(transport.contains("hops < 48"), "walk bound moved");
        assert!(transport.contains("self_loop"), "self-loop break moved");

        // F-VIO-4: split's guards are byte-verbatim (contrast
        // anchor) and packed imports the shared cap.
        for needle in [
            "pub const MAX_INDIRECT_ENTRIES: u32 = 65_536;",
            "IndirectAddressMisaligned",
            "IndirectEntryCountTooLarge",
        ] {
            assert!(split.contains(needle), "split guard moved: {needle}");
        }
        assert!(
            packed.contains("use crate::virtio::queue::chain::MAX_INDIRECT_ENTRIES;"),
            "packed does not import the shared cap"
        );
        // Both guards run ahead of the whole-span validate_range.
        let wi = window(&packed, "fn walk_indirect", 8_000);
        let align = wi.find("IndirectAddressMisaligned").expect("align guard");
        let count = wi.find("IndirectEntryCountTooLarge").expect("count guard");
        let span = wi.find(".validate_range(").expect("span validation");
        assert!(
            align < span && count < span,
            "guards must precede the span check"
        );

        // F-VIO-5: the BAR-grant bound stays downstream.
        let cno = window(&transport, "pub fn compute_notify_offset(", 2_000);
        assert!(
            cno.contains("queue_notify_off as u64"),
            "notify multiplier moved"
        );
        assert!(
            transport.contains("checked_mmio_addr(notify_bar_base, notify_offset, 2, bar_len)"),
            "BAR bound moved"
        );

        // F-VIO-6: the release path outside teardown is untouched.
        assert!(
            handoff.contains("pub fn release_handed_off("),
            "release_handed_off moved"
        );
        let rel = fn_body_at(
            &handoff,
            handoff.find("fn release_handed_off(").unwrap(),
        );
        assert!(
            rel.contains("e.handed_off = false;"),
            "release site drifted"
        );
    }

    /// The kernel/src delta is exactly `virtio/handoff.rs` +
    /// `virtio/transport.rs` + `virtio/queue/packed/chain.rs`, and
    /// every added non-comment line is a heal literal -- zero other
    /// functional bytes inside the frozen lane window.
    #[test]
    fn heal_scope_diff() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            [HANDOFF_RS, PACKED_CHAIN_RS, TRANSPORT_RS],
            "kernel/src delta outside the three heal files"
        );
        // Every added non-comment line must be heal-family: a named
        // literal, a structural token of the restructured blocks
        // (braces, field arms, the cap_ptr->cur renames re-indented
        // into the vend-cap gate, the checked-arithmetic chain), or a
        // continuation fragment of those same lines.
        let heal_line = |t: &str| -> bool {
            t.contains("table[idx] = None")
                || t.contains("entry.handed_off")
                || t.contains("entry.window")
                || t.contains("cap_len < 16")
                || t.contains("self_loop")
                || t.contains("let cur")
                || t.contains("cap_ptr = next_ptr")
                || t.contains("MAX_INDIRECT_ENTRIES")
                || t.contains("IndirectAddressMisaligned")
                || t.contains("IndirectEntryCountTooLarge")
                || t.contains("require_aligned_to")
                || t.contains("entries_u64")
                || t.contains("notify.length")
                || t.contains("VIRTIO_DEVICES.lock")
                || t.starts_with("let entry")
                || t.starts_with("continue")
                || t.starts_with("if cap_id")
                || t.starts_with("&& cur")
                || t.starts_with("let cap_len")
                || t.starts_with("let cfg_type_raw")
                || t.starts_with("let bar")
                || t.starts_with("config_space[cur")
                || t.starts_with("index:")
                || t.starts_with("count:")
                || t.starts_with("write!")
                || t.starts_with("f,")
                || t.starts_with("\"packed indirect")
                || t.starts_with("return Err(")
                || t.starts_with("Self::Indirect")
                || t.starts_with("if table_addr")
                || t.starts_with("let rel")
                || t.starts_with(".checked")
                || t.starts_with(".ok_or")
                || t.starts_with(".is_err")
                || t.starts_with('.')
                || t == "{"
                || t == "}"
                || t == "},"
                || t == "});"
                || t == "),"
                || t == "]"
                || t == "break;"
        };
        let mut moved = 0usize;
        for file in [HANDOFF_RS, TRANSPORT_RS, PACKED_CHAIN_RS] {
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

    /// The frozen lane window: zero edits to every frozen pin file,
    /// this lane's `Re-aim (corr-w25-virtio)` tag appears in no pin
    /// but the paired audit pin, and the six defect fns stay armed.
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
        // The only frozen-surface edit this lane makes is the
        // sanctioned live-census + healed-site re-aim on the paired
        // audit pin -- it rides the evidence commit above LANE_HEAD,
        // so the window diff above stays empty and the tag stays
        // off the other frozen pins.
        for &frozen in FROZEN_PINS.iter().filter(|p| **p != AUDIT_PIN) {
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK})")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The audit pin still arms all six defect asserts.
        let ap = read_anchor(AUDIT_PIN);
        for pin in [
            "defect_vio1_revoked_slot_never_freed",
            "defect_vio2_mint_latch_nonatomic",
            "defect_vio3_short_vendor_cap_aborts_enum",
            "defect_vio4_packed_indirect_table_unguarded",
            "defect_vio5_notify_offset_unbounded_by_cap_len",
            "defect_vio6_teardown_leaves_stale_stamps",
        ] {
            assert!(
                ap.contains(&format!("fn {pin}")),
                "audit pin's defect assert was retargeted: {pin}"
            );
        }
    }

    /// The six `| F-VIO-* |` ledger rows carry this lane's assignee
    /// cell and flip to `MERGED` at the corrective leg's land; the
    /// row ids are exactly F-VIO-1..6.
    #[test]
    fn ledger_row_wants() {
        let ledger = read_anchor(LEDGER);
        let section = &ledger[ledger
            .find("### w25-audit-virtio findings")
            .expect("lane section")..];
        let fvio_rows: Vec<&str> = section
            .lines()
            .filter(|l| l.starts_with("| F-VIO-"))
            .collect();
        assert_eq!(fvio_rows.len(), 6, "exactly F-VIO-1..6 ledger rows");
        for (i, r) in fvio_rows.iter().enumerate() {
            let id = r.split('|').nth(1).unwrap().trim();
            assert_eq!(id, format!("F-VIO-{}", i + 1), "F-VIO row order drifted");
            assert!(
                r.contains(&format!("| {MARK} |")),
                "F-VIO row {id} missing the corr assignee: {r}"
            );
            assert!(r.contains("MERGED"), "F-VIO row {id} not MERGED: {r}");
            assert!(r.is_ascii(), "non-ASCII F-VIO row: {r}");
        }
    }

    /// The audit doc carries the append-only corrective addendum
    /// marking F-VIO-1..6 CLOSED; the frozen findings text stays
    /// verbatim and the ledger delta is exactly the six row flips.
    #[test]
    fn audit_doc_addendum() {
        let doc = read_anchor(AUDIT_DOC);
        let mark = "## Corrective addendum (corr-w25-virtio)";
        assert!(doc.contains(mark), "addendum heading absent");
        let add = &doc[pos(&doc, mark)..];
        for id in 1..=6 {
            assert!(
                add.contains(&format!("F-VIO-{id} | CLOSED")),
                "addendum missing F-VIO-{id} CLOSED"
            );
        }
        for needle in [
            "table[idx] = None",
            "notify.length",
            "IndirectEntryCountTooLarge",
        ] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        for id in 1..=6 {
            assert!(
                doc.contains(&format!("F-VIO-{id}")),
                "audit doc lost F-VIO-{id}"
            );
        }
        // Append-only: the frozen base content is a strict prefix.
        let old = git(&["show", &format!("{LANE_FORK}:{AUDIT_DOC}")]);
        assert!(doc.starts_with(&old), "audit doc delta is not append-only");
        // The ledger delta is the six row flips, nothing else.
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
            (6, 6),
            "ledger delta beyond the six F-VIO row flips"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-pin sites across the suite, `dir_loc` kernel/src --
    /// all re-derived at the lane head (this lane adds one row, one
    /// decl, this pin file's own defect-needle occurrences, and
    /// +79 heal lines inside kernel/src).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_267 -> 1_307 */, "TRACK-U row census drifted"); /* Re-aim (corr-w25-virtio): 1_266 -> 1_267 */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_481 -> 1_530 */, "lib.rs decl census drifted"); /* Re-aim (corr-w25-virtio): 1_480 -> 1_481 */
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
        assert_eq!(sites, 1_654 + mine, "defect-site census drifted"); /* Re-aim (corr-w25-virtio): live 1_654 at lane head -- the needle is built indirectly so this pin adds zero occurrences and the audit pin's flat recipe agrees */
        assert_eq!(dir_loc("kernel/src"), 175_538, "kernel/src dir_loc drifted");
        /* Re-aim (corr-w25-virtio): live 175_538 at lane head (+79 heals) */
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
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| w25-audit-virtio |"),
            "corr row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_virtio;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_virtio;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_virtio\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_w25_vfs_links < r_corr_w25_virtio
        // < r_corr_w25_virtio_dev_rev.
        let mine_idx = line_idx(&lib, "\"r_corr_w25_virtio\"");
        let prev = line_idx(&lib, "\"r_corr_w25_vfs_links\"");
        let next = line_idx(&lib, "\"r_corr_w25_virtio_dev_rev\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after | w25-audit-virtio |.
        let audit_row_idx = line_idx(&lib, "\"| w25-audit-virtio |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert_eq!(
            my_row,
            audit_row_idx + 1,
            "corr row not pair-adjacent to the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-VIO-1",
            "F-VIO-6",
            "CLOSED",
            "table[idx] = None",
            "notify.length",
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
            .filter(|l| l.contains("r_corr_w25_virtio") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings.lines().filter(|l| l.contains("F-VIO-")) {
            assert!(line.is_ascii(), "non-ASCII F-VIO row in ledger");
        }
        // Gate logs land under kernel/logs/corr-w25-virtio/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-virtio/suite.txt",
            "kernel/logs/corr-w25-virtio/defect-flip.txt",
            "kernel/logs/corr-w25-virtio/abi-freeze.txt",
            "kernel/logs/corr-w25-virtio/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-virtio/**/*.{log,txt}",
            "!kernel/logs/corr-w25-virtio/**/*.log",
            "!kernel/logs/corr-w25-virtio/**/*.txt",
            "!kernel/logs/solo-integration/corr-virtio.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
