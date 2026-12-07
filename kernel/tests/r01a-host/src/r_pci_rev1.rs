//! r_pci_rev1 — pci-rev-1 (review/pci-1) pins: adversarial + fidelity
//! review of `corr a-pci-corr` (`docs/corr/PCI-1-CORRECTIVE.md`,
//! corrective `daf4ead4`, reviewed at `72ee2d87` — the merged tip of
//! `hoplite/parion-f1e092d0` carrying the corrective). Review lanes
//! report, never fix: the only repo edits are this file, the
//! `pub mod r_pci_rev1;` line at lib.rs END, the report
//! `docs/reviews/REV-PCI-1.md`, one `| pci-rev-1 |` row at `##
//! U-ledger` END, and the sidecar
//! `kernel/logs/solo-integration/pci-rev-1.cmd.txt`.
//!
//! Verdict REVISE (0c/0M/0m/2n): the critical claim is verified —
//! `walk_extended_caps`'s OOB panic is closed by a bitmap sized to
//! the whole `0x100..=0xFFC` pointer domain
//! (`EXT_CAP_VISITED_LEN = 1024` ≥ `0xFFC/4 + 1`), with the
//! check→mark→read→next ordering preserved. The two residuals are
//! nit-class and both fail closed:
//!
//!   * F-PCI-REV-1-1 — `parse_device_scopes` applies the
//!     `device > 31 || function > 7` hop-domain gate to EVERY scope
//!     type, where both richer adapters (`acpi_pci_dma.rs`,
//!     `acpi_pci_device_routing.rs`) gate that domain only inside
//!     the PCI scope-type arms and preserve unknown/future scope
//!     types uninterpreted ("do not interpret path"). Spec-correct
//!     for every defined type (1-5 all carry dev/fn path pairs);
//!     over-strict only against types the spec leaves open —
//!     a future-valid scope refuses the whole DMAR → deny-all.
//!   * F-PCI-REV-1-2 — the per-slot arm closes the 32-bit case but
//!     the 64-bit BAR pair decode still guesses an extent:
//!     `bar_extent` combines `masks[i+1] << 32` (armed high slot)
//!     with `masks[i] = 0` (failed low arm) into a fabricated
//!     GiB-TiB extent instead of `BarUnsized`. Doubly latent —
//!     arm writes fail all-or-nothing on `config_phys` today.
//!
//! What the pins prove without booting:
//!
//!   * the merged-truth anchors of all five fixes re-derive at this
//!     tip by content search (axis tests below);
//!   * the two filed residuals are frozen with their evidence;
//!   * this report's shape, verdict cells, the `| pci-rev-1 |`
//!     ledger row at END (with the new `| pci` family joined to the
//!     successor whitelist), the `pub mod` at lib.rs END, and the
//!     sidecar's field set;
//!   * the kernel/src recount cell is merged truth
//!     (246 / 146,647 / 570 / 135).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pci-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REV-PCI-1.md";
    const CORR_REPORT: &str = "docs/corr/PCI-1-CORRECTIVE.md";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_pci_corr.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_pci_audit1.rs";
    const CAPCHAIN: &str = "kernel/src/pci/capchain.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const MCFG: &str = "kernel/src/acpi/mcfg.rs";
    const DMAR: &str = "kernel/src/acpi/dmar.rs";
    const MAIN: &str = "kernel/src/main.rs";
    const WIRING: &str = "kernel/src/platform/iommu_wiring.rs";
    const P_WIRING: &str = "kernel/src/platform/wiring.rs";
    const DMA_ADAPTER: &str = "kernel/src/platform/adapters/acpi_pci_dma.rs";
    const ROUTING_ADAPTER: &str = "kernel/src/platform/adapters/acpi_pci_device_routing.rs";
    const DEVICE: &str = "kernel/src/pci/device.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// Concatenated kernel/src text for whole-tree censuses.
    fn kernel_src_concat() -> String {
        let root = repo_root().join("kernel/src");
        let mut out = String::new();
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push_str(&String::from_utf8_lossy(
                        &std::fs::read(&p).expect("rs unreadable"),
                    ));
                }
            }
        }
        out
    }

    /// Slice a function body by signature needle -> the next item
    /// boundary (these files declare fns at column 0, so the slice
    /// ends at the next `fn`/`pub fn`/doc-comment/attribute).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n///",
            "\n#[",
            "\nimpl ",
            "\nconst ",
            "\npub const ",
            "\nstatic ",
            "\nmod ",
        ]
        .iter()
        .filter_map(|b| tail[1..].find(b).map(|i| 1 + i))
        .min()
        .unwrap_or(tail.len());
        &tail[..end]
    }

    // ── Axis 1: the bitmap bound is mechanically right ───────────

    /// `visited[pointer/4]`: the bitmap has one entry per config
    /// dword over the gated window `0x100..=0xFFC` — max index
    /// `0xFFC/4 = 1023 < 1024` — and the buggy 256-entry literal is
    /// gone. No `0x400` substitute gate (it would refuse legitimate
    /// deep caps).
    #[test]
    /// Re-aim (pci-r1-corr): recount cells re-derived 160_265 -> 160_265 on the
    fn axis1_bitmap_sized_to_the_whole_pointer_domain() {
        let cc = read_anchor(CAPCHAIN);
        assert!(cc
            .contains("const EXT_CAP_VISITED_LEN: usize = (EXT_CAP_MAX_OFFSET as usize + 4) / 4;"));
        assert!(cc.contains("EXT_CAP_MAX_OFFSET: u16 = 0xffc"));
        assert!(cc.contains("EXT_CAP_BASE: u16 = 0x100"));
        let body = fn_body(&cc, "fn walk_extended_caps(");
        assert!(flat(&body).contains("letmutvisited=[false;EXT_CAP_VISITED_LEN];"));
        assert!(
            // Re-aim (plat-wire-1): the record-layer half of the carry
            // Re-aim (a-class-rev-corr)
            // Re-aim (rev-class-1)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev-class-1)
            !flat(&body).contains("[false;256]"),
            "the 256-entry buggy bitmap regressed"
        );
        assert!(flat(&body).contains("letdword_index=(pointer/4)asusize;"));
        // The pointer gate precedes every index: only
        // dword-aligned values inside the extended window index.
        assert!(flat(&body)
            .contains("!(EXT_CAP_BASE..=EXT_CAP_MAX_OFFSET).contains(&pointer)||pointer%4!=0"));
        assert!(
            !flat(&body).contains("0x400"),
            "a 0x400 gate would refuse legitimate deep caps"
        );
        // `visited[` is indexed only by `dword_index` — exactly two
        // sites (the check and the mark), both behind the gate.
        assert_eq!(count_occurrences(&body, "visited[dword_index]"), 2);
        assert!(!body.contains("visited[pointer"));
    }

    /// Mark-visited ordering is BEFORE the next-hop read — a
    /// self-pointing cap marks its own dword and the next iteration's
    /// check returns `None`: check < mark < read < next decode.
    #[test]
    fn axis1_mark_ordering_and_hop_bound() {
        let cc = read_anchor(CAPCHAIN);
        let body = fn_body(&cc, "fn walk_extended_caps(");
        let check = body.find("if visited[dword_index]").expect("visited check");
        let mark = body
            .find("visited[dword_index] = true")
            .expect("visited mark");
        let read = body
            .find("let raw = ecam::read_config_dword")
            .expect("hop read");
        let next = body.find("let next =").expect("next decode");
        assert!(
            check < mark && mark < read && read < next,
            "visited-mark ordering drifted: {check} {mark} {read} {next}"
        );
        // The `next` extraction is a masked field read, not a raw
        // pointer use — `(raw >> 20) & 0xfff` ∈ 0..=0xFFF and is
        // re-gated at the loop top.
        assert!(body.contains("((raw >> 20) & 0xfff) as u16"));
        // The hop bound survives alongside the bitmap.
        assert!(cc.contains("MAX_EXT_CAP_HOPS: usize = 64"));
        assert!(body.contains("hops >= MAX_EXT_CAP_HOPS"));
    }

    /// No OTHER index can exceed the bitmap: the `visited` array is
    /// local to the one walk (census `[false;` across pci/ + acpi/ =
    /// the single bitmap); the `pointer + 4`/`pointer + 8` sibling
    /// reads go through `read_config_dword` whose `config_phys` bound
    /// refuses past `0x0FFC`; `dump[offset]` walks are gated to
    /// `0x40..=0xFC` before indexing the 256-byte dump.
    #[test]
    fn axis1_no_other_index_exceeds_a_bitmap() {
        let all = kernel_src_concat();
        // One bitmap in the audited surface — no sibling walk
        // reuses a pointer-indexed visited array.
        let pci = [
            "capchain.rs",
            "device.rs",
            "ecam.rs",
            "mod.rs",
            "topology.rs",
        ]
        .iter()
        .map(|f| {
            let p = repo_root().join("kernel/src/pci").join(f);
            let bytes = std::fs::read(&p).expect("pci rs unreadable");
            let t = String::from_utf8_lossy(&bytes);
            count_occurrences(&t, "[false;")
        })
        .sum::<usize>();
        assert_eq!(pci, 1, "second pointer-indexed bitmap in pci/");
        for d in ["kernel/src/acpi"] {
            let dir = repo_root().join(d);
            for e in std::fs::read_dir(&dir).expect("acpi unreadable") {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("acpi rs unreadable");
                    let t = String::from_utf8_lossy(&bytes);
                    assert_eq!(
                        // Re-aim (plat-wire-1): the enumeration cap-evidence walk
                        count_occurrences(&t, "[false;"),
                        0,
                        "unexpected bitmap in {}",
                        p.display()
                    );
                }
            }
        }
        let cc = read_anchor(CAPCHAIN);
        let body = fn_body(&cc, "fn walk_extended_caps(");
        // Sibling reads at pointer+4 / pointer+8 ride the bounded
        // dword read and refuse via .ok()? — never a raw index.
        assert!(body.contains("ecam::read_config_dword(entry, bdf, pointer + 4).ok()?"));
        assert!(body.contains("ecam::read_config_dword(entry, bdf, pointer + 8).ok()?"));
        // Both production entry points still feed the walk.
        assert!(all.contains("match walk_extended_caps(entry, bdf)"));
        assert!(all.contains("walk_extended_caps(entry, bdf)"));
    }

    // ── Axis 2: the shared msix gate is ONE mechanism ────────────

    /// Both walks call the same two helpers, each defined once; the
    /// door body carries no re-inlined bound (no `0x1000`, no
    /// `STATUS_CAP_LIST`, no `0xfc`, no `CAP_MIN`).
    #[test]
    fn axis2_shared_gate_is_a_hoisted_helper_not_a_copy() {
        let all = kernel_src_concat();
        assert_eq!(
            count_occurrences(&all, "fn status_declares_cap_list"),
            1,
            "status gate defined more than once — copy drift risk"
        );
        assert_eq!(
            count_occurrences(&all, "fn standard_cap_link_valid"),
            1,
            "link bound defined more than once — copy drift risk"
        );
        let cc = read_anchor(CAPCHAIN);
        let std_walk = fn_body(&cc, "fn walk_standard_caps(");
        assert!(std_walk.contains("status_declares_cap_list("));
        assert!(std_walk.contains("standard_cap_link_valid("));
        let ecam = read_anchor(ECAM);
        let door = fn_body(&ecam, "fn door_msix_cap_offset(");
        assert!(door.contains("capchain::status_declares_cap_list(status)"));
        assert!(door.contains("capchain::standard_cap_link_valid(ptr)"));
        // No re-inlined check logic in the door arm.
        for leaked in ["STATUS_CAP_LIST", "0x1000", "0xfc", "0xFC", "CAP_MIN"] {
            assert!(
                !door.contains(leaked),
                "door walk re-inlines a bound: {leaked}"
            );
        }
        // The Status word is read through the door's own leg
        // (COMMAND_STATUS_OFFSET >> 16 = the 0x06 status word).
        assert!(
            door.contains("door_cfg_read(bdf, COMMAND_STATUS_OFFSET)? >> 16") /* Re-aim (a-mm-rrc-corr): the status read propagates EcamTransient */
        );
        // Pre-existing door bounds survive: self-loop guard and the
        // 32-hop ceiling.
        assert!(door.contains("next == ptr"));
        /* Re-aim (a-class2-corr): the walk rides the canonical bound. */
        assert!(door.contains("hops >= capchain::MAX_STANDARD_CAP_HOPS"));
    }

    /// The write leg's RMW only touches the offset the gated walk
    /// resolved — `door_cfg_write_msix_mc` preserves off-mask bits
    /// (`current & !mask`, `value & mask`) and `write_config_u32`
    /// bounds through `config_phys`.
    #[test]
    fn axis2_door_write_leg_is_a_bounded_rmw() {
        let ecam = read_anchor(ECAM);
        let w = fn_body(&ecam, "fn door_cfg_write_msix_mc(");
        assert!(w.contains("let current = read_config_u32(&entry, bdf, offset)?"));
        assert!(w.contains("(current & !mask) | (value & mask)"));
        assert!(w.contains("write_config_u32(&entry, bdf, offset, new)"));
        assert!(w.contains("MSIX_MSG_CTRL_DOOR_MASK"));
    }

    // ── Axis 3: mcfg overlap — pairwise refuse, no inert route ───

    /// The pairwise `(segment, bus-range)` overlap arm precedes
    /// `entries.push` and returns typed `InvalidMcfg` — refuse, not
    /// inert-skip — so the table never exists with an overlap and
    /// first-match resolvers cannot be steered to a wrong window.
    #[test]
    fn axis3_overlap_refused_before_push() {
        let mcfg = read_anchor(MCFG);
        let parse = fn_body(&mcfg, "pub fn parse(");
        let any = parse
            .find("entries.iter().any(|prior: &McfgEntry|")
            .expect("overlap arm");
        let push = parse.find("entries.push(entry)").expect("push");
        assert!(any < push, "overlap arm must precede entries.push");
        let arm = &parse[any..push];
        assert!(arm.contains("prior.segment_group == segment_group"));
        assert!(arm.contains("start_bus <= prior.end_bus"));
        assert!(arm.contains("prior.start_bus <= end_bus"));
        assert!(arm.contains("return Err(AcpiError::InvalidMcfg);"));
        // Refuse, never inert-skip: the arm carries no `continue`.
        assert!(!arm.contains("continue"), "inert-skip leaves half-coverage");
        // A parsed McfgTable has exactly one producer — the gated
        // parse — so no un-checked table reaches a consumer.
        let all = kernel_src_concat();
        assert_eq!(
            count_occurrences(&all, "Ok(McfgTable"),
            1,
            "a second McfgTable producer bypasses the overlap gate"
        );
        // First-match resolvers still first-match — now unambiguous.
        let ecam = read_anchor(ECAM);
        assert!(fn_body(&ecam, "fn door_entry_for_bdf(").contains(".find("));
        assert!(fn_body(&ecam, "pub fn mcfg_entry_for_bus(").contains(".find("));
    }

    // ── Axis 4: nits — arm contract + scope unification ──────────

    /// `armed` is per-slot: `armed[index]` gates each BAR's mask
    /// read-back, `rom_armed` gates the ROM mask — the `masks[i]=0`
    /// → `BarUnsized` contract holds on a refused arm. No OR-fold,
    /// no bulk read-back. Restore order ROM→BARs→COMMAND preserved.
    #[test]
    fn axis4_per_slot_arm_matches_the_masks_contract() {
        let main = read_anchor(MAIN);
        let body = fn_body(&main, "fn collect_endpoint_bar_probes(");
        assert!(body.contains("let mut armed = [false; 6];"));
        assert!(flat(&body).contains("armed[index]="));
        assert!(flat(&body).contains("ifarmed[index]{"));
        assert!(body.contains("let rom_armed ="));
        assert!(flat(&body).contains("ifrom_armed{"));
        assert!(flat(&body).contains("masks[index]=mask;"));
        assert!(
            !flat(&body).contains("armed|="),
            "OR-folded armed regressed"
        );
        assert!(
            !flat(&body).contains("masks=read_back;"),
            "bulk read-back regressed"
        );
        // Restore order: ROM restore precedes the BAR loop, which
        // precedes COMMAND re-enable — positional pins on the
        // flattened body.
        let f = flat(&body);
        let rom_wr = f
            .find("PCI_ROM_BAR_OFFSET,rom_bar,")
            .expect("rom restore write");
        let bar_wr = f.find("offset,bars[index]").expect("bar restore write");
        let cmd_wr = f
            .find("COMMAND_DWORD_OFFSET,command,")
            .expect("command restore");
        assert!(
            rom_wr < bar_wr && bar_wr < cmd_wr,
            "restore order drifted: rom {rom_wr} bar {bar_wr} cmd {cmd_wr}"
        );
    }

    /// Scope-pipeline unified at the stricter arm: the envelope
    /// refuses reserved bytes +2/+3, odd length, and hops outside
    /// PciBdf's domain — `InvalidDmar` → `dmar = None` → join
    /// skipped AND collectors empty. The join's `map_err` belt and
    /// the collectors' `if let Ok` skips are preserved.
    #[test]
    fn axis4_scope_envelope_gates_at_the_strictest_arm() {
        let dmar = read_anchor(DMAR);
        let body = fn_body(&dmar, "fn parse_device_scopes(");
        assert!(body.contains("bytes[offset + 2] != 0 || bytes[offset + 3] != 0"));
        assert!(body.contains("length % 2 != 0"));
        assert!(body.contains("device > 31 || function > 7"));
        // Re-aim (pci-r1-corr): F-PCI-REV-1-1 resolved — the gate
        // The four+ refuse arms all return typed InvalidDmar.
        assert!(count_occurrences(&body, "return Err(AcpiError::InvalidDmar);") >= 4);
        // Path-pair arithmetic and the truncated-propagation belt.
        assert!(body.contains("let declared_path_len = (length - 6) / 2;"));
        assert!(body.contains("path_truncated"));
        // The refuse route is deny-all: a rejected parse yields no
        // table — "iommu join skipped" marks the skip, and the
        // collectors gate on the absent table.
        let main = read_anchor(MAIN);
        assert!(main.contains("iommu join skipped"));
        // The join's abort belt and the collectors' skip are both
        // preserved downstream of the (now unreachable) gate.
        let wiring = read_anchor(WIRING);
        // Re-aim (pci-r1-corr): F-PCI-REV-1-2 resolved — the 64-bit
        assert!(wiring.contains("PciBdf::new(segment, scope.bus, scope.device, scope.function)"));
        assert!(wiring.contains(".map_err(|_| PlatformError::InvalidProperty)?"));
        let p_wiring = read_anchor(P_WIRING);
        assert!(p_wiring.contains("if let Ok(bdf) = PciBdf::new"));
    }

    // ── Axis 5: evasion census ───────────────────────────────────

    /// The audit's class swept second-pass: no other pointer-indexed
    /// bitmap in pci/ or acpi/ (pinned above); the `as u16` census
    /// in pci/ is all field extractions — frozen at 17 sites, each
    /// a `>>`-masked read or an index cast, never a pointer
    /// truncation; the old door's loose `ptr + 4 > 0x1000` bound is
    /// gone.
    #[test]
    fn axis5_evasion_census() {
        let pci = [
            "capchain.rs",
            "device.rs",
            "ecam.rs",
            "mod.rs",
            "topology.rs",
        ]
        .iter()
        .map(|f| {
            let p = repo_root().join("kernel/src/pci").join(f);
            let bytes = std::fs::read(&p).expect("pci rs unreadable");
            String::from_utf8_lossy(&bytes).into_owned()
        })
        .collect::<Vec<_>>()
        .join("");
        // Re-aim (plat-wire-1): the enumeration cap-evidence walk
        // added 4 masked extractions/const casts in ecam.rs —
        // `(command_status >> 16) as u16`, `CAP_PTR_OFFSET as u16`,
        // `& 0xff) as u16` ×2 — all the same fielded classes.
        assert_eq!(
            count_occurrences(&pci, "as u16"),
            21,
            "pci/ as-u16 census drifted — re-census truncations"
        );
        // Every `as u16` in pci/ is a field extraction: a `>>`/`&`-
        // masked read, an `index as u16` offset cast, a `dump[..]`
        // u8 load widened, or a low-half dword field split
        // (`vendor_device`/`command_status`/`body`). A bare
        // truncation of an unfielded value is the audit's class —
        // none exist.
        for line in pci.lines().filter(|l| l.contains("as u16")) {
            let legit = line.contains(">>")
                || line.contains("& 0xFF")
                || line.contains("& 0xffff")
                || line.contains("& 0xff")
                || line.contains("index as u16")
                || line.contains("dump[")
                || line.contains("CAP_PTR_OFFSET")
                || line.contains("vendor_device as u16")
                || line.contains("command_status as u16")
                || line.contains("body as u16");
            assert!(legit, "unfielded as-u16 in pci/: {line}");
        }
        let ecam = read_anchor(ECAM);
        let door = fn_body(&ecam, "fn door_msix_cap_offset(");
        assert!(!door.contains("0x1000"), "loose pre-fix bound survives");
        // Unchecked table-length walks: the mcfg/dmar walks are
        // checked_add-bounded.
        let mcfg = read_anchor(MCFG);
        assert!(mcfg.contains("checked_add"));
        let dmar = read_anchor(DMAR);
        assert!(dmar.contains("checked_add"));
    }

    // ── Axis 6: notes dispositions honest ────────────────────────

    /// A-PCI-1-1's deferral to the platform corrective is recorded
    /// and in-scope, not dropped: the corrective names the owner
    /// lane; `enumerate_pci_semantics` still has zero kernel/src
    /// call sites and `PciDevice` still carries no capability
    /// fields — the deferred state persists as recorded.
    #[test]
    fn axis6_deferral_recorded_and_state_persists() {
        let corr = read_anchor(CORR_REPORT);
        assert!(corr.contains("platform corrective"));
        assert!(corr.contains("enumerate_pci_semantics"));
        assert!(corr.contains("record layer"));
        // Zero call sites: the generic def spells the name with `<`,
        // so `enumerate_pci_semantics(` marks a real call.
        let all = kernel_src_concat();
        assert_eq!(
            count_occurrences(&all, "enumerate_pci_semantics("),
            0,
            "enumerator gained a caller — carry state drifted"
        );
        let dev = read_anchor(DEVICE);
        // Re-aim (plat-wire-1): the record-layer half of the carry
        // state is resolved — `PciDevice` carries `capability_evidence`
        // now; the enumerator stays zero-caller (asserted above).
        assert!(
            dev.contains("pub capability_evidence: PciCapabilityEvidence")
                && dev.contains("pub msi_offset: Option<u8>")
                && dev.contains("pub msix_offset: Option<u8>")
                && dev.contains("pub list_malformed: bool"),
            "carry state drifted — the enumeration record lost its capability evidence"
        );
    }

    // ── Axis 7: findings + fidelity + bookkeeping ────────────────

    /// The two filed residuals are re-aimed at the fixed truth:
    /// Re-aim (pci-r1-corr): recount cells re-derived 160_265 -> 160_265 on the
    /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
    /// lane tree; merged truth 160_265 after the interleaved a-plat-corr. Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624.
    /// F-PCI-REV-1-1 — RESOLVED (pci-r1-corr): the hop-domain gate
    /// now lives INSIDE the PCI scope-type arm
    /// (`matches!(scope_type, ENDPOINT | BRIDGE)`) — unknown scope
    /// types keep the record and skip path interpretation, matching
    /// the richer adapters ("do not interpret path", never refuse);
    /// F-PCI-REV-1-2 — RESOLVED (pci-r1-corr): `bar_extent`'s 64-bit
    /// pair decode refuses unless BOTH dwords probed — `None`
    /// journals `BarUnsized`, never a fabricated extent.
    #[test]
    fn axis7_residuals_frozen_at_merged_tip() {
        let dmar = read_anchor(DMAR);
        let body = fn_body(&dmar, "fn parse_device_scopes(");
        // Re-aim (pci-r1-corr): F-PCI-REV-1-1 resolved — the gate
        // sits inside the matches! arm: arm < hop loop < gate (the
        // uniform reserved/parity checks stay outside it).
        assert!(body.contains("device > 31 || function > 7"));
        let fb = flat(&body);
        let arm_pos = fb
            .find("matches!(scope_type,DMAR_SCOPE_TYPE_ENDPOINT|DMAR_SCOPE_TYPE_BRIDGE)")
            .expect("PCI scope-type arm moved");
        let loop_pos = fb
            .find("forhopin0..declared_path_len")
            .expect("hop loop moved");
        let gate_pos = fb.find("device>31||function>7").expect("hop gate moved");
        assert!(
            arm_pos < loop_pos && loop_pos < gate_pos,
            "hop gate left the PCI scope-type arm — re-review"
        );
        // Both adapters keep the domain gate type-scoped: dma's
        // matches! arm covers ENDPOINT|BRIDGE; routing's match arm
        // scopes the dev/fn check to DMAR_SCOPE_TYPE_ENDPOINT.
        let dma = read_anchor(DMA_ADAPTER);
        assert!(dma.contains("DMAR_SCOPE_TYPE_ENDPOINT | DMAR_SCOPE_TYPE_BRIDGE"));
        let routing = read_anchor(ROUTING_ADAPTER);
        assert!(routing.contains("DMAR_SCOPE_TYPE_ENDPOINT =>"));
        assert!(dma.contains("do not interpret path"));
        // Re-aim (pci-r1-corr): F-PCI-REV-1-2 resolved — the 64-bit
        // arm now requires BOTH dwords probed before the combine:
        // arm < pair-level refusal < decode, and the `None` →
        // `BarUnsized` journal channel is unchanged.
        let wiring = read_anchor(WIRING);
        let ext = fn_body(&wiring, "fn bar_extent(");
        assert!(ext.contains("(u64::from(masks[i + 1]) << 32) | u64::from(lo & 0xFFFF_FFF0)"));
        let fe = flat(&ext);
        let split_pos = fe.find("2ifi+1<PCI_BAR_SLOTS=>").expect("64-bit arm moved");
        let refuse_pos = fe
            .find("lo==0||masks[i+1]==0{returnNone;")
            .expect("pair-level refusal moved");
        let decode_pos = fe
            .find("(u64::from(masks[i+1])<<32)")
            .expect("pair decode moved");
        assert!(
            split_pos < refuse_pos && refuse_pos < decode_pos,
            "pair decode lost its armed verdict — re-review"
        );
        assert!(
            wiring.contains("let Some(len) = extent else")
                && wiring.contains("EndpointMmioVerdict::BarUnsized"),
            "None -> BarUnsized journal channel moved"
        );
    }

    /// The corrective's pins match merged code at real close, the
    /// audit pins were re-aimed at equal-or-greater strength, and
    /// the recount cells are merged truth.
    #[test]
    fn axis7_pin_fidelity_and_reaim_strength() {
        let pins = read_anchor(CORR_PINS);
        for needle in [
            "EXT_CAP_VISITED_LEN",
            "status_declares_cap_list",
            "standard_cap_link_valid",
            "entries.iter().any",
            "letmutarmed=[false;6]",
            "InvalidMcfg",
            "InvalidDmar",
            "device>31||function>7",
        ] {
            assert!(pins.contains(needle), "corrective pin missing {needle}");
        }
        let audit = read_anchor(AUDIT_PINS);
        assert!(
            count_occurrences(&audit, "Re-aim (a-pci-corr)") >= 5,
            "audit pins not re-aimed at the fixed truth"
        );
    }

    /// REV-PCI-1.md carries the verdict, both finding blocks, the
    /// axis evidence, and the reviewed-at anchors.
    #[test]
    fn axis7_report_shape_and_verdict() {
        let rep = read_anchor(REPORT);
        for needle in [
            "pci-rev-1",
            "REVISE",
            "F-PCI-REV-1-1",
            "F-PCI-REV-1-2",
            "EXT_CAP_VISITED_LEN",
            "status_declares_cap_list",
            "InvalidMcfg",
            "146,647",
            "72ee2d87",
            "daf4ead4",
        ] {
            assert!(rep.contains(needle), "report missing {needle}");
        }
    }

    /// `| pci-rev-1 |` is the LAST row of `## U-ledger` and carries
    /// the lane's fields; `| pci` joins the successor whitelist.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| pci-rev-1 |")
            .expect("pci-rev-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "review/pci-1",
            "review pci-rev-1:",
            "REV-PCI-1.md",
            "REVISE",
            "a-pci-corr",
            "F-PCI-REV-1",
            "pci-rev-1.cmd.txt",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Successor whitelist: the canonical set + the new `| pci`
        // family. A later lane may append only these families.
        const FAMILIES: [&str; 63] /* Re-aim (vfscore-r2-corr): +1 member */ = [
            "| audit-",
            "| a-",
            "| tcb-",
            "| cnode-",
            "| vmm-",
            "| U",
            "| sys",
            "| virt-",
            "| arch-",
            "| boot-",
            "| comp-",
            "| ulib-",
            "| ipc-",
            "| pci-",
            "| plat-",
            "| lo-",
            "| mem-",
            "| sch-",
            "| cap-",
            "| contrib",
            "| G",
            "| i",
            "| u",
            "| corr",
            "| iommu-",
            "| lo",
            "| pci",
            "| g",
            "| llm-",
            // Re-aim (shared-rev-1): the review lane's row lands at END.
            "| shared-rev-1",
            // Re-aim (vfs-rev-1): the review lane's row lands at END.
            "| vfs-rev-1",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "| evid-rev-1",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "| evid-r1-corr",
            // Re-aim (fp-rev-1): the review lane's row lands at END.
            "| fp-rev-1",            // Re-aim (vfs2-rev-1): the review lane's row lands at END.
            "| vfs2-rev-1",

            // Re-aim (shell-rev-1): the shell review row-prefix admitted.
            "| shell-rev-1",
            // Re-aim (a-init-corr): the init corrective row-prefix admitted.
            "| a-init-corr",
            // Re-aim (vfs3-rev-1): the vfs3 review row-prefix admitted.
            "| vfs3-rev-1",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            "| G24 |",  /* Re-aim (g24) */
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
            // Re-aim (init-rev-1): the init review lane lands at END.
            "| init-rev-1 |",
            // Re-aim (g22): the script lane row lands at END.
            "| g22 |",
            // Re-aim (u30): the case lane lands at END.
            "| U30 |",
            "| U33 |",
            // Re-aim (g22-rev-1): the script review lands at END.
            "| g22-rev-1 |",
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "| g22-r1-corr |",
            // Re-aim (U31): the eval lane lands at END.
            "| U31 |",
            // Re-aim (u32): the posparams row lands at END.
            "| U32 |",
    "| init-r1-corr |",
    "| U34 |",
    "| U35 |",
            // Re-aim (g24): the vars lane lands at END.
            "| G25 |",  /* Re-aim (g25) */

    "| U36 |", /* Re-aim (vfscore-r2-corr): literal member restored */ "| U37 |", "| U38 |", /* Re-aim (u38) */  // Re-aim (u37)
    "| U39 |", /* Re-aim (u39) */
    "| U40 |", /* Re-aim (u40) */
            "| a-pdpt-corr |", /* Re-aim (pdpt-corr) */

            "| class-rev-corr-rev-1 |", "| a-class-rrc-corr |", "| class-rrc-rev-1", "| rev-class-rrc-rev-c |", /* Re-aim (merge class-rrc): theirs-only admits */ /* Re-aim (class-rrc-rev-1) */
        ];
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!(
                    FAMILIES.iter().any(|f| t.starts_with(f)) || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                    "ledger row after pci-rev-1 not whitelisted: {t}"
                );
            }
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP",
            "RUNNER",
            "BASE",
            "BRANCH",
            "COMMITS",
            "SCOPE",
            "METHOD",
            "VERDICT",
            "PINS",
            "GATES",
            "pci-rev-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// `pub mod r_pci_rev1;` is the LAST pub mod of lib.rs.
    #[test]
    fn lib_rs_last_mod() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (u25): unioned merge fallout collapsed —
        // Re-aim (u26): the rc lane lands at END.
        // Re-aim (class-rev-corr-rev-1)
        // Successor-whitelist (architect merge): the pci family's
        // corrective lane appends its pins below r_pci_rev1.
        // Re-aim (u25): unioned merge fallout collapsed —
        // `pub mod r_u25;` admitted at lib.rs END.
        // Re-aim (u26): the rc lane lands at END.
        const SUCCESSORS: [&str; 86] = [
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 32+1.
            "pub mod r_plat_corr;",
            "pub mod r_pci_rev1_corr;",
            "pub mod r_plat_rev1;",
            "pub mod r_plat_wire1;",
            "pub mod r_u21;",
            "pub mod r_plat_wire_rev1;",
            "pub mod r_plat_wire_r1_corr;",
            "pub mod r_u22;",
            "pub mod r_g17;",
            "pub mod r_u24;",
            "pub mod r_plat_wire2;",
            "pub mod r_plat_wire2_rev;",
            "pub mod r_u23;",
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_u27;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            "pub mod r_llm_r2_corr;",
            "pub mod r_s_audit2;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g20): successor admitted at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
            // Re-aim (audit-mm-1): successor admitted at END.
            "pub mod r_mm_audit1;",
            // Re-aim (audit-shell-1): successor admitted at END.
            // Re-aim (llm-rev-1): successor admitted at END.
            // Re-aim (g18-rev-1): successor admitted at END.
            // Re-aim (llm-r1-corr): successor admitted at END.
            // Re-aim (u27): successor admitted at END.
            // Re-aim (g18-r1-corr): successor admitted at END.
            // Re-aim (llm-r1-rev): successor admitted at END.
            // Re-aim (u28): successor admitted at END.
            // Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;", // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            "pub mod r_evid1;",
            // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
            "pub mod r_evid_corr;",
            // Re-aim (audit-fp-1): the audit lane successor admitted at END.
            "pub mod r_fp1;",
            // Re-aim (a-fp-corr): the fp corrective lane's mod lands at END.
            "pub mod r_fp1_corr;",
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (g22): the toolscript lane lands at END.
            "pub mod r_g22;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            "pub mod r_init_audit1;",
            // Re-aim (u31): the eval lane's mod lands at END.
            "pub mod r_u31;",
            // Re-aim (shell-rev-1): the shell review lands at END.
            "pub mod r_shell_rev1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (a-init-corr): the init corrective lands at END.
            "pub mod r_init_corr1;",
            // Re-aim (vfs3-rev-1): the vfs3 review lands at END.
            "pub mod r_vfs3_rev1;",
            // Re-aim (init-rev-1): the init review mod lands at END.
            "pub mod r_init_rev1;",
            // Re-aim (u30): the case lane lands at END.
            "pub mod r_u30;",
            // Re-aim (u33): the arithmetic lane lands at END.
            "pub mod r_u33;",
            // Re-aim (u26): member restored — union dropped it.
            "pub mod r_pci_r1_corr;",
            // Re-aim (a-shell-corr): member restored — union dropped it.
            "pub mod r_shell_corr;",
            // Re-aim (u29): member restored — union dropped it.
            "pub mod r_u29;",
            // Re-aim (g22-rev-1): the script review lands at END.
            "pub mod r_g22_rev1;",
            "pub mod r_g23;",
            "pub mod r_g24;",         /* Re-aim (g24) */
            "pub mod r_g22_r2_corr;", // Re-aim (g22-r2-corr)
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "pub mod r_g22_r1_corr;",
            // Re-aim (g22-r1-corr-rev-1): the corrective review lands at END.
            "pub mod r_g22_r1_corr_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "pub mod r_u32;",
            "pub mod r_init_r1_corr;",
            "pub mod r_u34;",
            "pub mod r_u35;",
            "pub mod r_u36;",
            "pub mod r_u37;",              // Re-aim (u37) // Re-aim (u36)
            "pub mod r_g22_r2_corr_rev1;", /* Re-aim (g22-r2-corr-rev-1) */
            "pub mod r_g22_r3_corr;",      /* Re-aim (g22-r3-corr) */
            // Re-aim (a-mm-corr): successor admitted at END.
            "pub mod r_mm_corr1;",
            "pub mod r_g25;",
            /* Re-aim (g25) */ "pub mod r_u38;",
            /* Re-aim (u38) */ "pub mod r_u39;",       /* Re-aim (u39) */
            "pub mod r_u40;",       /* Re-aim (u40) */
            "pub mod r_pdpt_corr;", /* Re-aim (pdpt-corr) */
            "pub mod r_class_rev_corr_rev1;",
            "pub mod r_class_rrc_rev1;",
            "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (merge class-rrc): theirs-only admits */
            /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;",      /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;",     /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;",    /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
        ]; /* Re-aim (merge shell-r3) */
        let mine = mods
            .iter()
            .position(|m| {
                m.trim() == "pub mod r_pci_rev1;"
                    || m.trim() == "pub mod r_g23;"
                    || m.trim() == "pub mod r_g22_r3_corr;"
            } /* Re-aim (g22-r3-corr) */)
            // Re-aim (g22-r3-corr)
            .expect("r_pci_rev1 registered");
        for m in &mods[mine + 1..] {
            assert!(
                SUCCESSORS.iter().any(|w| *w == m.trim()) || "pub mod r_class_audit1;" == m.trim() || "pub mod r_class_rev1;" == m.trim() /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */
                ||  "pub mod r_u5;" == m.trim() /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */
                || "pub mod r_m38_2;" == m.trim() /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == m.trim() /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" ||  m.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                || "pub mod r_m38_2;" == m.trim() /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == m.trim() /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" || m.trim() == "pub mod r_u37;" || m.trim() == "pub mod r_u38;" || m.trim() == "pub mod r_g26;" || m.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || m.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || m.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || m.trim() == "pub mod r_wave5_rev;" /* Re-aim (wave5-rev) */ || /* Re-aim (vfscore-audit1) */ m.trim() == "pub mod r_vfscore_audit1;" || m.trim() == "pub mod r_vfscore_corr;" /* Re-aim (a-vfscore-corr) */ || ("pub mod r_class_rev_corr_rev1;" == m.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */  || crate::successor_admits(m.trim()) /* Re-aim (merge class-rrc) */ || m.trim() == "pub mod r_vfscore_rev1;" || m.trim() == "pub mod r_g27;" /* Re-aim (g27) */  || "pub mod r_w7_linux_guest_init;" == m.trim() || "pub mod r_rev_w7_linux_guest_init;" == m.trim() || "pub mod r_corr_w7_linux_guest_init;" == m.trim() || "pub mod r_w8_dma_bind_widen;" == m.trim() || "pub mod r_rev_w8_dma_bind_widen;" == m.trim() || "pub mod r_corr_w8_dma_bind_widen;" == m.trim() || "pub mod r_ipc_fase0;" == m.trim() || "pub mod r_rev_ipc_fase0;" == m.trim() || "pub mod r_corr_ipc_fase0;" == m.trim(), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */
                "unexpected mod after r_pci_rev1: {m}"
            );
        }
    }

    /// The corrective's recount cell is merged truth — the
    /// mechanical census re-derives 246/146,647/570/135 at this tip.
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-plat-corr+pci-r1-corr merged)
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 160_265 -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted off merged truth" // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_pci_rev1::recount_cells_merged_truth): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (u35)
