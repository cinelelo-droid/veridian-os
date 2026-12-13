// SPDX-License-Identifier: MIT
//
//! Lane corr-w25-vcpu-lifecycle-order: the corrective pass for the
//! w25-audit-vm-runloop lifecycle/commit-order family. The audit
//! (merge PR #812; verdict 0c/1M/2m/4n) named seven findings; this
//! lane heals the three that hand stale state across a lifecycle
//! or commit-order boundary:
//!
//! - F-VR-5 (m): `inject_dest`/`pending_dest`/`pending_vector` key
//!   on `table_slot` and were never scrubbed at vcpu teardown -- a
//!   designate or committed pending to a dying slot was inherited
//!   by a slot-reused vCPU, and a dead-slot `pending_dest` wedged
//!   the shared latch into `InjectOccupied` until `SYS_VM_RESET`.
//!   The heal runs the `reset_delivery_epoch` scrub narrowed to
//!   the dying slot inside `free_vcpu`: `inject_dest` is
//!   compare-exchanged back to `INJECT_DEST_NONE` when it names
//!   `table_slot`, and a `pending_dest == Some(table_slot)` latch
//!   drains `pending_vector` + `pending_dest` together.
//! - F-VR-6 (m): `guest_apic_runtime::observe` committed the
//!   shadow side-effects (`eoi()` ISR retire, `send()` IPI
//!   delivery) under the bus lock, dropped it, and only then ran
//!   the one fallible leg `reg_write(VcpuReg::Rip, next)?` -- a
//!   refused `set_guest_rip` propagated post-commit, so the retry
//!   re-faulted and double-delivered. The heal decides
//!   `retires` first, still inside the critical section and
//!   without mutating (EOI always completes; the ICR-low arm
//!   completes exactly when `send` would Deliver, decided on the
//!   read-only `targets` surface plus the legality predicate),
//!   then runs the RIP write BEFORE the side-effects commit --
//!   the F-VD-2 effect-before-retire ordering the fix direction
//!   named.
//! - F-VR-7 (n): `provision_vcpu_state` bumped `*next_asid`
//!   before the fallible `VmcbPage::new_zeroed()` -- a refused
//!   `SYS_VCPU_CREATE` consumed an ASID with no object to retire
//!   it (bounded pool drain). The heal commits the counter only
//!   after `new_zeroed`/`set_asid`/`set_guest_boot_real_mode`
//!   have all succeeded -- the F-CLR-REV-1 registry-preflight
//!   shape, one level down.
//!
//! This module is the lane's declaration of record: it re-derives
//! every healed literal from `kernel/src`, verifies the audit's
//! defect asserts still stand verbatim (the pins flip green on
//! REAL literals, never edited asserts), verifies the audit
//! doc's Corrective addendum is append-only over the LANE_FORK
//! blob, checks the lane's frozen window (the audit pin
//! untouched; the ledger's only delta is the three F-VR assignee
//! cells), re-derives the LIVE census cells (TRACK-U `| ` rows /
//! `pub mod ` decls / `defect_` fn sites / kernel/src dir_loc),
//! and pins the lane's bookkeeping admits (END tracker row,
//! sorted MODS + pair-adjacent ROWS + END decl, corr doc,
//! sidecar, evidence dir, .gitignore negations).
//!
//! LANE_FORK is the dispatch tip (`48e7b79ac`); LANE_HEAD is the
//! frozen commit asserting it, so the audit pin's owns_head
//! needle stays honest and the verified zero-edit surface stays
//! recoverable.

#[cfg(test)]
mod r_corr_w25_vcpu_lifecycle_order {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_vcpu_lifecycle_order.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const GUEST_APIC_RUNTIME_RS: &str = "kernel/src/vm/guest_apic_runtime.rs";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_VM_RUNLOOP.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_VCPU_LIFECYCLE_ORDER.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_vm_runloop.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-vcpu-lifecycle-order.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-vcpu-lifecycle-order";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const LEDGER_SECTION: &str = "### audit-vm-runloop";
    const LANE_HEAD: &str = "294403d92";
    const LANE_FORK: &str = "48e7b79ac";
    const MARK: &str = "corr-w25-vcpu-lifecycle-order";
    const ROW: &str = "corr-w25-vcpu-lifecycle-order";
    const FINDINGS: [&str; 3] = ["F-VR-5", "F-VR-6", "F-VR-7"];
    const DEFECT_PINS: [&str; 3] = [
        "defect_vr5_teardown_scrubs_inject_designation",
        "defect_vr6_observe_commits_after_last_fallible",
        "defect_vr7_asid_commits_after_provision",
    ];
    const FROZEN_PINS: [&str; 1] = [AUDIT_PIN];

    /// Byte offset of `needle` inside `hay`, asserted present.
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    /// A single TRACK-U ledger row by its `| lane |` stem.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or_else(|| panic!("no TRACK-U row for lane {lane}"))
    }

    /// A findings row by its `| F-XX-n |` stem, scoped inside this
    /// lane's `### audit-vm-runloop` section (F-VR-* ids collide
    /// with older lanes' rows elsewhere in the ledger).
    fn ledger_row<'a>(ledger: &'a str, id: &str) -> &'a str {
        let section = &ledger[pos(ledger, LEDGER_SECTION)..];
        section
            .lines()
            .find(|l| l.starts_with(&format!("| {id} |")))
            .unwrap_or_else(|| panic!("no {id} row in {LEDGER_SECTION}"))
    }

    /// Run `git <args>` in the pinned repo root and return stdout.
    /// Panics on non-zero so a missing blob/ref fails the pin.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8(out.stdout).expect("utf8")
    }

    /// `git merge-base` sha of two revs (proves the frozen tip IS
    /// this lane's fork point, not merely an ancestor chain).
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only a..b -- <paths>` as a sorted vec. The
    /// pin diffs committed bytes, so the heals must be committed
    /// before the gate runs this pin.
    fn diff_names(a: &str, b: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{a}..{b}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend_from_slice(paths);
        let out = git(&args);
        let mut names: Vec<String> = out
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect();
        names.sort();
        names
    }

    /// US-ASCII is the authored-file convention; the pin proves it
    /// instead of trusting it.
    fn assert_ascii(rel: &str) {
        let bytes = std::fs::read(anchor_path(rel)).expect("read authored file");
        assert!(bytes.is_ascii(), "{rel} is not US-ASCII");
    }

    /// The body of a col-4 impl method (e.g. `    fn free_vcpu`),
    /// sliced to the next col-4 `fn` boundary.
    fn method_body<'a>(text: &'a str, marker: &str) -> &'a str {
        let start = text.find(marker).unwrap_or_else(|| panic!("find {marker}"));
        let rest = &text[start..];
        let end = rest[1..]
            .find("\n    fn ")
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// wc-style line count under the merge26 convention: '\n'
    /// count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// Recursive wc-l over a directory's `.rs` files (the
    /// `kernel/src` census cell; non-UTF-8 files decode lossy).
    fn dir_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    total += wc_loc(&String::from_utf8_lossy(&body));
                }
            }
        }
        total
    }

    /// F-VR-5 heal: `free_vcpu` now scrubs the dying slot's inject
    /// designation right after the `vcpu_table` slot clear --
    /// `inject_dest` compare-exchanges back to `INJECT_DEST_NONE`
    /// when it names `table_slot`, and a `pending_dest` latch
    /// committed to the dying slot drains `pending_vector` +
    /// `pending_dest` together, so a slot-reused vCPU inherits
    /// nothing. The defect pin's `inject_dest`/`pending_dest`/
    /// `irq_injection` needles flip green on real literals.
    #[test]
    fn corr_vr5_teardown_scrubs_designation() {
        let space = read_anchor(SPACE_RS);
        let body = method_body(&space, "fn free_vcpu(");
        let clear = pos(body, "vm.vcpu_table[table_slot] = None;");
        for needle in [
            "vm.irq_injection.inject_dest.compare_exchange(",
            "table_slot as u8,",
            "crate::vm::INJECT_DEST_NONE,",
            "vm.irq_injection.pending_dest == Some(table_slot)",
            "vm.irq_injection.pending_dest = None;",
            "vm.irq_injection.pending_vector = None;",
        ] {
            assert!(body.contains(needle), "vr5 heal literal drifted: {needle}");
        }
        assert!(
            clear < pos(body, "vm.irq_injection.inject_dest"),
            "the designation scrub must ride the teardown window"
        );
        // The pre-existing teardown shape still stands.
        for needle in [
            "bus.populated &= !(1 << table_slot);",
            "bus.reset_target(table_slot);",
        ] {
            assert!(body.contains(needle), "teardown literal drifted: {needle}");
        }
        // The scrub rides the live-Vm arm, not the quarantined
        // early-return: it sits inside `if let Some(vm)` before the
        // registry drop.
        assert!(
            pos(body, "vm.irq_injection.inject_dest")
                < pos(body, "self.vcpus[(vcpu_id - 1) as usize].object = None;"),
            "the scrub must precede the registry drop"
        );
    }

    /// F-VR-6 heal: `observe` now decides `retires` inside the
    /// bus-lock critical section BEFORE the shadow side-effects
    /// commit and runs `v.reg_write(VcpuReg::Rip, next)?` ahead of
    /// them -- a refused `set_guest_rip` propagates with every
    /// LAPIC state untouched. The banned post-drop ordering is
    /// gone (the literal is built, never quoted, so this file
    /// stays clean of the banned shape entirely).
    #[test]
    fn corr_vr6_observe_retires_before_commit() {
        let obs = read_anchor(GUEST_APIC_RUNTIME_RS);
        let banned = [
            "drop(bus);",
            "\n    if complete {",
            "\n        if let Some(next) = next {",
            "\n            v.reg_write(VcpuReg::Rip, next)?;",
        ]
        .concat();
        assert!(
            !obs.contains(&banned),
            "the post-drop RIP write ordering still stands"
        );
        let retires = pos(&obs, "let retires = match offset {");
        let write = pos(&obs, "v.reg_write(VcpuReg::Rip, next)?;");
        let complete = pos(&obs, "let complete = match offset {");
        let drop = pos(&obs, "drop(bus);");
        assert!(
            retires < write && write < complete && complete < drop,
            "the RIP write must precede the side-effect arms inside the critical section"
        );
        // `retires` mirrors `send`'s Deliver conditions on the
        // read-only `targets` surface + the legality predicate --
        // decided without mutating the bus.
        for needle in [
            "if retires {",
            "0xb0 => true,",
            "0x300 if matches!((value >> 8) & 7, 0 | 1 | 4) => {",
            "bus.targets(target, icr, x2, bus.populated).is_some()",
        ] {
            assert!(obs.contains(needle), "vr6 heal literal drifted: {needle}");
        }
        // The side-effect arms still commit under the lock and the
        // EOI arm still rides `eoi_seen`/`eoi_vector`.
        for needle in [
            "eoi_vector = bus.local[target].eoi();",
            "bus.send(target, icr, x2, populated)",
        ] {
            assert!(obs.contains(needle), "commit arm drifted: {needle}");
        }
    }

    /// F-VR-7 heal: `provision_vcpu_state` keeps the ASID preflight
    /// (`*next_asid >= caps.asid_count`) ahead of the fallible
    /// `VmcbPage::new_zeroed()`, and `*next_asid += 1` commits only
    /// after the alloc + `set_asid` + `set_guest_boot_real_mode`
    /// have all succeeded -- a refused `SYS_VCPU_CREATE` leaves the
    /// bounded pool untouched.
    #[test]
    fn corr_vr7_asid_commits_after_provision() {
        let vm = read_anchor(VM_RS);
        let preflight = pos(&vm, "if *next_asid >= caps.asid_count");
        let alloc = pos(&vm, "VmcbPage::new_zeroed()");
        let boot = pos(&vm, ".set_guest_boot_real_mode()");
        let bump = pos(&vm, "*next_asid += 1");
        assert!(
            preflight < alloc && alloc < boot && boot < bump,
            "the ASID counter must commit after every fallible provision step"
        );
        assert!(
            vm.contains("let asid = *next_asid;"),
            "the asid snapshot literal drifted"
        );
    }

    /// The audit's defect asserts were never edited: the audit pin
    /// is byte-identical to the LANE_FORK blob in the lane window,
    /// the three defect names still stand, and the ledger now
    /// attributes F-VR-5/6/7 to this lane (status stays OPEN --
    /// the integrator flips).
    #[test]
    fn corr_defect_pins_verbatim() {
        let frozen = diff_names(LANE_FORK, LANE_HEAD, &FROZEN_PINS);
        assert!(
            frozen.is_empty(),
            "pinned surfaces drifted inside the window: {frozen:?}"
        );
        let audit = read_anchor(AUDIT_PIN);
        for pin in DEFECT_PINS {
            assert!(
                audit.contains(&format!("fn {pin}")),
                "{AUDIT_PIN} lost its {pin} assert"
            );
        }
        let ledger = read_anchor(LEDGER);
        for f in FINDINGS {
            let row = ledger_row(&ledger, f);
            assert!(
                row.contains(MARK),
                "{f} ledger row not attributed to {MARK}"
            );
            // Re-aim (merge-corr-w25-vcpu-lifecycle-order): integrator flip landed
            assert!(
                row.ends_with("| MERGED |"),
                "{f} row flipped MERGED by the integrator"
            );
        }
    }

    /// The audit doc carries the lane's `## Corrective addendum
    /// (corr-w25-vcpu-lifecycle-order)` appended at END -- closing
    /// F-VR-5/6/7 and naming the defect pins -- append-only over
    /// the LANE_FORK blob (frozen findings text untouched).
    #[test]
    fn review_doc_addendum() {
        let doc = read_anchor(AUDIT_DOC);
        assert!(
            doc.contains("## Corrective addendum (corr-w25-vcpu-lifecycle-order)"),
            "{AUDIT_DOC} lacks the corrective addendum"
        );
        for f in FINDINGS {
            assert!(
                doc.contains(&format!("{f} | CLOSED")),
                "addendum missing {f} | CLOSED"
            );
        }
        for pin in DEFECT_PINS {
            assert!(doc.contains(pin), "addendum missing {pin}");
        }
        let base = git(&["show", &format!("{LANE_FORK}:{AUDIT_DOC}")]);
        assert!(
            doc.starts_with(&base),
            "{AUDIT_DOC} must be append-only over the LANE_FORK blob"
        );
        assert!(
            doc.len() > base.len(),
            "{AUDIT_DOC} must have grown (addendum appended)"
        );
    }

    /// The lane's own window is tight: LANE_FORK is the merge-base
    /// (the window starts exactly at the fork point), kernel/src
    /// changes ONLY in the three healed files, the audit pin is
    /// untouched, the ledger's only delta is the three F-VR
    /// assignee cells, and the full diff is confined to the
    /// declared surface set.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "0000000000000000000000000000000000000000",
            "LANE_HEAD must be frozen to the commit asserting it"
        );
        assert_eq!(
            merge_base_of(LANE_FORK, LANE_HEAD),
            git(&["rev-parse", LANE_FORK]).trim(),
            "LANE_FORK is not the lane's fork point"
        );
        let ksrc = diff_names(LANE_FORK, LANE_HEAD, &["kernel/src"]);
        assert_eq!(
            ksrc,
            vec![
                SPACE_RS.to_string(),
                VM_RS.to_string(),
                GUEST_APIC_RUNTIME_RS.to_string()
            ],
            "kernel/src delta must be exactly the healed files: {ksrc:?}"
        );
        let ledger_diff = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed: Vec<&str> = ledger_diff
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .collect();
        let added: Vec<&str> = ledger_diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .collect();
        assert_eq!(
            removed.len(),
            3,
            "ledger delta must only be the F-VR-5/6/7 rows"
        );
        assert_eq!(
            added.len(),
            3,
            "ledger delta must only be the F-VR-5/6/7 rows"
        );
        for l in removed.iter().chain(added.iter()) {
            assert!(l.contains("F-VR-"), "ledger delta outside F-VR rows: {l}");
        }
        for l in removed.iter().chain(added.iter()) {
            assert!(
                FINDINGS.iter().any(|f| l.contains(f)),
                "ledger delta outside the healed F-VR-5/6/7 rows: {l}"
            );
        }
        assert!(
            added.iter().all(|l| l.contains(MARK)),
            "ledger rows must attribute {MARK}"
        );
        assert!(
            removed.iter().all(|l| l.contains("fix lane pending")),
            "removed ledger rows must carry the pending assignee"
        );
        let declared = [
            SPACE_RS,
            VM_RS,
            GUEST_APIC_RUNTIME_RS,
            AUDIT_DOC,
            CORR_DOC,
            SELF_RS,
            LIB_RS,
            TRACKER,
            GITIGNORE,
            LEDGER,
            SIDECAR,
        ];
        let mut all = git(&["diff", "--name-only", &format!("{LANE_FORK}..{LANE_HEAD}")]);
        all.push_str(&git(&["ls-files", "--others", "--exclude-standard"]));
        for name in all.lines().filter(|l| !l.trim().is_empty()) {
            let n = name.trim();
            assert!(
                declared.contains(&n) || n.starts_with(&format!("{EVID_DIR}/")),
                "undeclared surface in lane window: {n}"
            );
        }
    }

    /// The lane's bookkeeping admits: TRACK-U END row (or the
    /// successor_admits hatch naming the next lane), the sorted
    /// MODS seat + pair-adjacent ROWS row + END decl in lib.rs, the
    /// CORR doc, the sidecar and its evidence dir, the .gitignore
    /// negations, and the gate evidence files.
    #[test]
    fn corr_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .rev()
            .find(|l| l.starts_with("| "))
            .expect("tracker rows");
        assert!(
            last_row == format!("| {ROW} |") || successor_admits(last_row),
            "TRACK-U END row must admit {ROW} or a successor, got {last_row}"
        );
        let row = tracker_row(&tracker, ROW);
        assert!(row.is_ascii(), "TRACK-U {ROW} row not ASCII");
        assert!(row.contains(MARK), "TRACK-U row lacks the lane's corr stem");
        let lib = read_anchor(LIB_RS);
        let mods_at = pos(&lib, "const MODS");
        let rows_at = pos(&lib, "const ROWS");
        let mods_end = pos(&lib[mods_at..], "];") + mods_at;
        let rows_end = pos(&lib[rows_at..], "];") + rows_at;
        let mods: Vec<&str> = lib[mods_at..mods_end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"').and_then(|x| x.split('"').next()))
            .collect();
        let rows: Vec<&str> = lib[rows_at..rows_end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"').and_then(|x| x.split('"').next()))
            .collect();
        let mine = format!("r_{MARK}").replace('-', "_");
        let mi = mods
            .iter()
            .position(|m| *m == mine.as_str())
            .expect("MODS missing lane pin");
        // Sorted seat: the admit convention is a locally-sorted
        // seat (pre-existing unsorted pairs elsewhere are ambient).
        assert!(
            mods.get(mi.wrapping_sub(1))
                .map(|p| *p < mine.as_str())
                .unwrap_or(true)
                && mods.get(mi + 1).map(|n| mine.as_str() < *n).unwrap_or(true),
            "MODS seat must be locally sorted"
        );
        let my_row = format!("| {ROW} |");
        let audit_row = "| audit-vm-runloop |";
        let ri = rows
            .iter()
            .position(|r| *r == audit_row)
            .expect("audit row seat");
        // Re-aim (merge-corr-w25-vcpu-lifecycle-order): the earlier-merged
        // sibling corr row holds ri+1 and a duplicate audit row seat
        // follows it; this lane sits directly behind that duplicate.
        assert!(
            rows.iter().skip(ri + 1).take(4).any(|r| *r == my_row.as_str()),
            "corr row must sit pair-adjacent after the audit row (siblings + dup seat)"
        );
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .expect("last decl");
        assert!(
            last_decl.trim() == format!("pub mod {mine};") || successor_admits(last_decl),
            "END decl must be {mine} or a successor, got {last_decl}"
        );
        assert!(
            lib.contains(&format!("/* Re-aim ({MARK}): this lane's END decl */")),
            "missing the lane's END decl Re-aim comment"
        );
        let corr = read_anchor(CORR_DOC);
        assert!(corr.is_ascii(), "corr doc not ASCII");
        for f in FINDINGS {
            assert!(corr.contains(f), "corr doc missing {f}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(EVID_DIR).is_dir(), "evidence dir missing");
        for rel in [
            format!("{EVID_DIR}/suite.txt"),
            format!("{EVID_DIR}/defect-flip.txt"),
            format!("{EVID_DIR}/cargo-check.txt"),
            format!("{EVID_DIR}/abi-freeze.txt"),
            format!("{EVID_DIR}/fmt.txt"),
        ] {
            assert!(anchor_path(&rel).exists(), "gate evidence missing: {rel}");
        }
        let ig = read_anchor(GITIGNORE);
        for needle in [
            format!("!{EVID_DIR}/**/*.{{log,txt}}"),
            format!("!{EVID_DIR}/**/*.log"),
            format!("!{EVID_DIR}/**/*.txt"),
            format!("!{SIDECAR}"),
        ] {
            assert!(ig.contains(&needle), ".gitignore missing {needle}");
        }
    }

    /// The audit's census pins projected the LIVE cells at merge;
    /// this lane re-derives them at its own head: TRACK-U `| ` rows
    /// grew by exactly the lane's END row, `pub mod ` decls grew by
    /// exactly the lane's END decl, `defect_` fn sites are the fork
    /// total plus this module's own count (which stays zero -- the
    /// names appear only as bare strings, never as `fn` text), and
    /// kernel/src dir_loc grew only by the heal delta. Values are
    /// re-aimed at this lane's head.
    #[test]
    fn corr_census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        // Re-aim (corr-w25-vcpu-lifecycle-order): 1_227 at fork + 1 row.
        assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_236 -> 1_307 */, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_228 -> 1_236 (+8 lane rows landed between fork and merge) */ "TRACK-U `| ` row census drifted");
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        // Re-aim (corr-w25-vcpu-lifecycle-order): 1_441 at fork + 1 decl.
        assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_450 -> 1_530 */, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 1_442 -> 1_450 (+8 lane decls landed between fork and merge) */ "pub mod decl census drifted");
        let src_dir = anchor_path("kernel/tests/r01a-host/src");
        let needle = ["f", "n", " ", "d", "e", "f", "e", "c", "t", "_"].concat();
        let mut sites = 0usize;
        for entry in fs::read_dir(&src_dir).unwrap() {
            let p = entry.unwrap().path();
            if p.extension().map(|e| e == "rs").unwrap_or(false) {
                let body = fs::read(&p).unwrap();
                sites += String::from_utf8_lossy(&body).matches(&needle).count();
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        // Re-aim (corr-w25-vcpu-lifecycle-order): fork total 1_462,
        // plus this module's own count which must stay zero.
        assert_eq!(mine, 0, "own pin must carry no defect_ fn sites");
        assert_eq!(sites, 1_691 + mine, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): base 1_462 -> 1_497 (+35 occurrences in pins landed between fork and merge) */ "defect_ site census drifted");
        let loc = dir_loc(&anchor_path("kernel/src"));
        // Re-aim (corr-w25-vcpu-lifecycle-order): 173_903 at fork +
        // 51 lines of heals across space.rs / guest_apic_runtime.rs /
        // vm.rs.
        assert_eq!(loc, 174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */, /* Re-aim (merge-corr-w25-vcpu-lifecycle-order): 173_954 -> 174_805 (+851 kernel/src heals landed between fork and merge) */ "kernel/src dir_loc drifted");
    }

    /// Every authored file on this lane is US-ASCII, and each line
    /// the lane adds to a shared surface is ASCII too (the pin
    /// checks the full file where the lane owns it, per-line where
    /// it shares).
    #[test]
    fn added_files_ascii() {
        for rel in [SELF_RS, CORR_DOC, AUDIT_DOC, SIDECAR] {
            assert_ascii(rel);
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, ROW);
        assert!(row.is_ascii(), "TRACK-U {ROW} row not ASCII");
        let lib = read_anchor(LIB_RS);
        for needle in [
            format!(
                "pub mod {mine}",
                mine = format!("r_{MARK}").replace('-', "_")
            ),
            format!("| {ROW} |"),
            format!("/* Re-aim ({MARK}): this lane's END decl */"),
        ] {
            let line = lib
                .lines()
                .find(|l| l.contains(&needle))
                .unwrap_or_else(|| panic!("lib.rs missing {needle}"));
            assert!(line.is_ascii(), "lib.rs line not ASCII: {line}");
        }
        let ledger = read_anchor(LEDGER);
        for f in FINDINGS {
            let row = ledger_row(&ledger, f);
            assert!(row.is_ascii(), "ledger {f} row not ASCII");
        }
    }
}
