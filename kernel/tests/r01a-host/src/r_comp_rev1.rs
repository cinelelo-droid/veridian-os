//! r_comp_rev1 — comp-rev-1 (review/comp-1) pins: adversarial +
//! fidelity review of merged `a-comp-corr` (corrective `9989ae52`,
//! merge `b5c7f24e`, reviewed at merge HEAD). Review lanes never touch
//! source — these pins freeze post-review truth per the pin lifecycle:
//!   * verified-good invariants the corrective landed — `unwind_spawn`
//!     exists once with reverse-acquisition order (unmapped stack
//!     frames back to the PMM → `destroy_vspace` at the armed record's
//!     own generation → `destroy_cspace_handle`, every arm `let _ =` so
//!     the unwind never masks the in-flight Err), exactly five
//!     post-commit failure legs route through it (cspace create /
//!     record arm / stack-alloc shortfall / stack-map / elf-load —
//!     `unwind_spawn(` census = 6 counting the definition; a 6th arm
//!     would be REVISE), the caller rollback re-derives the live
//!     generation via `vspace_generation_of` (the old phys-only
//!     `destroy_vspace(phys, 0)` was refused by the incarnation gate —
//!     a silent live-leak), the attachment pair's write census is
//!     symmetric (six `attachment_issued[index] =` writes vs six
//!     `attachment_domain[index] =` writes), and `destroy_vspace` is
//!     tombstone-first with the incarnation gate + `cap_owns_phys`
//!     leaf skip;
//!   * this review's findings' anchors — F-COMP-REV-1-1
//!     (`provision_device` dissolves the attachment pair but never
//!     retires `attachment_epoch` — on the ratified
//!     Unprovisioned|Revoked→Provisioned of a claim-attached device a
//!     same-domain re-attach mints a byte-identical
//!     `DeviceAttachmentToken`, violating the F-9 "retired never
//!     equals re-issued" contract; the sidecar's stated mechanism —
//!     "the re-provision stamp is the generations[index] bump" —
//!     never reaches any token field), F-COMP-REV-1-2 (the
//!     `| a-comp-corr |` U-ledger row claims the epoch advance +
//!     rollback restore + pre-commit arithmetic that the code does
//!     not contain — contradicting the lane's own sidecar),
//!     F-COMP-REV-1-3 (`set.components.push(booted)` failure arms
//!     early-return with zero teardown — the fully-armed component
//!     leaks and the collection arm additionally bypasses the
//!     already-spawned rollback loop; dead code today only because
//!     `resolved.len() <= MAX_COMPONENTS` is preflighted) —
//!     Re-aim targets for the next corrective: these pins assert the
//!     *recorded* finding text so a fix must re-aim them;
//!   * the report's shape and the `| comp-rev-1 |` ledger position —
//!     the successor-family whitelist admits `| comp-` for the next
//!     comp-* lane (prior lanes' pins untouched per the review-lane
//!     convention; their END-scans rejecting this row are the
//!     standard fallout, recorded verbatim in the sidecar).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/comp-rev-1.cmd.txt";
    const REPORT: &str = "docs/reviews/REV-COMP-1.md";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_comp_audit1.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const BROKER: &str = "kernel/src/platform/broker/broker.rs";
    const AUTHORITY: &str = "kernel/src/platform/broker/authority.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const OWNERSHIP: &str = "kernel/src/platform/ownership.rs";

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

    /// Verified-good — F-COMP-1-1: `unwind_spawn` is defined once and
    /// unwinds in reverse-acquisition order (unmapped stack frames →
    /// vspace record+vspace → cspace root), every arm `let _ =` so the
    /// unwind can never mask the in-flight Err.
    #[test]
    fn rev1_unwind_spawn_structure_and_order() {
        let c = read_anchor(CONSUMER);
        assert_eq!(
            c.matches("fn unwind_spawn(").count(),
            1,
            "unwind_spawn must be a single private helper"
        );
        let flat_c = flat(&c);
        let pos = |needle: &str| flat_c.find(needle).unwrap_or(usize::MAX);
        let def = pos("fnunwind_spawn(");
        let free = pos("let_=crate::mm::pmm::PMM.lock().free(*frame,0);");
        let dv = pos("let_=crate::mm::vmm::destroy_vspace(vspace,vspace_generation);");
        let dc = pos("let_=crate::cap::space::destroy_cspace_handle(root);");
        assert!(
            def < free && free < dv && dv < dc,
            "unwind_spawn order is not frames -> vspace -> cspace"
        );
        // Best-effort arms only — no `?`/unwrap inside the unwind body.
        let body_start = c.find("fn unwind_spawn(").unwrap();
        let body_end = c[body_start..]
            .find("\n    }\n")
            .map(|i| body_start + i)
            .expect("unwind_spawn body unterminated");
        let body = &c[body_start..body_end];
        assert!(
            !body.contains('?') && !body.contains("unwrap") && !body.contains("expect"),
            "unwind_spawn must never propagate or panic"
        );
        assert_eq!(
            body.matches("let _ =").count(),
            3,
            "the three teardown doors stay best-effort"
        );
    }

    /// Verified-good — F-COMP-1-1 + the TCG-gap census: the failure-arm
    /// census in-pin is complete — `unwind_spawn(` occurs exactly six
    /// times (one definition + five post-commit legs: cspace create /
    /// record arm / stack-alloc shortfall / stack-map / elf-load). A
    /// sixth call arm would mean a leg outside the audit's census.
    #[test]
    fn rev1_unwind_leg_census_five() {
        let c = read_anchor(CONSUMER);
        assert_eq!(
            c.matches("unwind_spawn(").count(),
            6,
            "unwind arm census drifted — a 6th leg is REVISE-class"
        );
        // Leg 1 (cspace create fail): untracked vspace -> phys-only destroy.
        assert!(c.contains("unwind_spawn(vspace, 0, None, &[]);"));
        // Leg 2 (record arm fail): cspace live, vspace untracked.
        assert!(c.contains("unwind_spawn(vspace, 0, Some(root_cap.object_handle()), &[]);"));
        // Leg 5 (elf load fail): everything armed, frames owned by the walk.
        assert!(
            c.contains("unwind_spawn(vspace, vspace_generation, Some(root_cap.object_handle()), &[]);")
        );
        let flat_c = flat(&c);
        // Leg 3 (stack-alloc shortfall): allocated-but-unmapped prefix freed directly.
        assert!(flat_c.contains("&stack_frames[..frames_allocated]"));
        // Leg 4 (stack-map fail): mapped prefix dies in the destroy walk,
        // unmapped tail freed directly.
        assert!(flat_c.contains("&stack_frames[frames_mapped..]"));
    }

    /// Verified-good — F-COMP-1-1/axis-5: the unwind runs under
    /// `#![forbid(unsafe_code)]` and uses only the sanctioned teardown
    /// doors — `destroy_vspace`'s incarnation gate + tombstone-first
    /// record retirement + `cap_owns_phys` leaf skip all survive (no
    /// record-erase bypass of the F-MEM-1-1 class).
    #[test]
    fn rev1_unwind_doors_and_destroy_gates() {
        let c = read_anchor(CONSUMER);
        assert!(c.contains("#![forbid(unsafe_code)]"));
        let v = read_anchor(VMM);
        assert!(
            v.contains("vspace incarnation required"),
            "the generation-0-on-live-record refusal gate is gone"
        );
        let flat_v = flat(&v);
        // Tombstone-first: the tombstone is minted strictly before the
        // user-half PML4 walk begins.
        let retire = flat_v.find("note_vspace_destroyed(root,").unwrap_or(usize::MAX);
        let walk = flat_v.find("forpml4_iin0..256usize").unwrap_or(usize::MAX);
        assert!(retire < walk, "the record must retire before the walk");
        // cap-owned leaves (brokered frames) are skipped by the walk.
        assert!(v.contains("cap_owns_phys(leaf_phys)"), "leaf-skip gone");
    }

    /// Verified-good — the bonus fix: the caller-side rollback re-derives
    /// the live record's generation via `vspace_generation_of`; no
    /// phys-only `destroy_vspace(phys, 0)` survives on that path.
    #[test]
    fn rev1_generation_rederivation() {
        let c = read_anchor(CONSUMER);
        let flat_c = flat(&c);
        assert!(flat_c.contains(
            "crate::mm::vmm::destroy_vspace(vspace_phys,crate::mm::vmm::vspace_generation_of(vspace_phys),)"
        ));
        assert!(
            !flat_c.contains("destroy_vspace(vspace_phys,0"),
            "gen-0 destroy on a live record silently refuses — it must stay gone"
        );
        let v = read_anchor(VMM);
        assert!(v.contains("pub fn vspace_generation_of("));
    }

    /// Verified-good — F-COMP-1-2: the attachment pair's write census is
    /// symmetric — every mutation site sets or clears both fields
    /// together (4 clear-doors + 1 issue + 1 provision-rollback = 6
    /// writes per field), and `attachment_epoch` is bumped by exactly the
    /// three stated doors (clear_dma_attachment / revoke_device /
    /// release_provisioned).
    #[test]
    fn rev1_attachment_pair_write_census() {
        let b = read_anchor(BROKER);
        assert_eq!(
            b.matches("attachment_issued[index] = ").count(),
            6,
            "attachment_issued write census drifted"
        );
        assert_eq!(
            b.matches("attachment_domain[index] = ").count(),
            6,
            "attachment_domain[index] = None/write census drifted — the pair is split"
        );
        assert_eq!(b.matches("attachment_issued[index] = false;").count(), 4);
        assert_eq!(b.matches("attachment_domain[index] = None;").count(), 4);
        assert!(b.contains("attachment_issued[index] = true;"));
        assert!(b.contains("attachment_domain[index] = Some(presented);"));
        assert!(b.contains("attachment_issued[index] = previous_issued;"));
        assert!(b.contains("attachment_domain[index] = previous_domain;"));
        assert_eq!(
            b.matches("attachment_epoch[index] = ").count(),
            3,
            "epoch bump census drifted — provision_device is the door that does not bump"
        );
    }

    /// Verified-good — the two doc dispositions: F-COMP-1-3's vacuity
    /// is documented BY DESIGN at the sole `RIGHTS_ALL` call site (and
    /// names the future DeriveFrom/delegation call site), and
    /// F-COMP-1-4's `CAP_SPACE → PHASE2_BROKER → CLAIM_TABLES` edge is
    /// named on the leaf.
    #[test]
    fn rev1_minor_disposition_anchors() {
        let c = read_anchor(CONSUMER);
        assert!(c.contains("vacuous BY DESIGN"));
        assert!(c.contains("DeriveFrom/delegation call site"));
        assert!(c.contains("validate_declared_grants(&parsed, RIGHTS_ALL)?;"));
        let o = read_anchor(OWNERSHIP);
        let flat_o = flat(&o);
        assert!(
            flat_o.contains("CAP_SPACE→PHASE2_BROKER→CLAIM_TABLES"),
            "the CLAIM_TABLES callers-above doc dropped the broker edge"
        );
    }

    /// Finding — F-COMP-REV-1-1 (minor): `provision_device` dissolves
    /// the attachment (clears both pair fields + restores only the pair
    /// on rollback) but NEVER retires `attachment_epoch` — the one
    /// counter that makes a retired token never Eq-equal to a re-issued
    /// one (authority.rs F-9 contract). On the ratified
    /// Unprovisioned|Revoked→Provisioned of a claim-attached device, a
    /// same-domain re-attach mints a byte-identical
    /// `DeviceAttachmentToken`. The sidecar's stated mechanism — "the
    /// re-provision stamp is the generations[index] bump" — never
    /// reaches any token field: `generations[]` is the provisioning
    /// counter, the token's epoch fields all derive from
    /// `attachment_epoch`.
    #[test]
    fn rev1_f_comp_rev_1_1_epoch_not_retired_on_reprovision() {
        let b = read_anchor(BROKER);
        let prov_start = b.find("pub fn provision_device").expect("provision_device missing");
        let prov_end = b[prov_start..]
            .find("pub fn deliver_dma_domain")
            .map(|i| prov_start + i)
            .expect("deliver_dma_domain missing");
        let prov = &b[prov_start..prov_end];
        assert!(prov.contains("attachment_issued[index] = false;"));
        assert!(prov.contains("attachment_domain[index] = None;"));
        assert!(prov.contains("attachment_issued[index] = previous_issued;"));
        assert!(prov.contains("attachment_domain[index] = previous_domain;"));
        assert!(
            !prov.contains("attachment_epoch"),
            "F-COMP-REV-1-1 fixed — re-aim this pin"
        );
        // The F-9 contract the fix must satisfy stays on the record.
        let a = read_anchor(AUTHORITY);
        assert!(a.contains("retired token can never compare equal to a"));
        assert!(a.contains("re-issued one"));
        // And the broker field doc still names only the bumping doors.
        assert!(b.contains("cleared by `clear_dma_attachment` and by"));
    }

    /// Finding — F-COMP-REV-1-2 (note): the `| a-comp-corr |` U-ledger
    /// row asserts an epoch mechanism that does not exist —
    /// "advances `attachment_epoch` like the other attachment-clearing
    /// doors", "the rollback restores issued + domain + epoch",
    /// "(epoch arithmetic computed before any field commits …)". The
    /// code carries none of it, and the lane's own sidecar records the
    /// deliberate opposite. Same published-prose class as
    /// F-BOOT-REV-1-2.
    #[test]
    fn rev1_f_comp_rev_1_2_ledger_epoch_overclaim() {
        let ledger = u_ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| a-comp-corr |"))
            .expect("the a-comp-corr ledger row is missing");
        for claim in [
            "advances `attachment_epoch` like the other attachment-clearing doors",
            "restores issued + domain + epoch",
            "epoch arithmetic computed before any field commits",
        ] {
            assert!(
                row.contains(claim),
                "F-COMP-REV-1-2 re-aimed — the row lost its recorded claim: {claim}"
            );
        }
    }

    /// Finding — F-COMP-REV-1-3 (note): `set.components.push(booted)`
    /// failure arms are early-return/`?` legs with ZERO teardown — the
    /// just-spawned component (live enqueued thread + vspace + cspace +
    /// armed record + frames) leaks, and the collection arm additionally
    /// bypasses the already-spawned rollback loop (it exists exactly
    /// once, inside the spawn `Err` match arm). Latent — unreachable
    /// while `resolved.len() <= MAX_COMPONENTS` is preflighted — but it
    /// is the commissioned early-return-bypassing-unwind class.
    #[test]
    fn rev1_f_comp_rev_1_3_push_arm_bypasses_teardown() {
        let c = read_anchor(CONSUMER);
        let flat_c = flat(&c);
        assert!(flat_c.contains(
            "set.components.push(booted).map_err(|_|ManifestError::ArrayOverflow)?;"
        ));
        assert!(flat_c.contains(
            "set.components.push(booted).map_err(|_|ManifestError::ArrayOverflow).is_err(){returnErr(ManifestError::ArrayOverflow);}"
        ));
        assert_eq!(
            c.matches("for booted in set.components.iter()").count(),
            1,
            "the already-spawned rollback loop must live in one place — the spawn Err arm"
        );
    }

    /// Recount cells — mechanical re-derivation of the merged truth:
    /// 248 .rs files / 144,099 LoC / 560 unsafe / 133 asm! on this tree
    /// (hop (xix) = a-comp-corr +126; hop (xx) = boot-r1-corr +3
    /// framebuffer = merged truth 144,099.)
    #[test]
    fn rev1_recount_mechanical() {
        fn recount_kernel_src() -> (usize, usize, usize, usize) {
            let root = anchor_path("kernel/src");
            let mut files = 0usize;
            let mut loc = 0usize;
            let mut unsafe_lines = 0usize;
            let mut asm_lines = 0usize;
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
                        for line in bytes.split(|&b| b == b'\n') {
                            let has = |needle: &[u8]| {
                                line.windows(needle.len()).any(|w| w == needle)
                            };
                            if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                                unsafe_lines += 1;
                            }
                            if has(b"asm!") {
                                asm_lines += 1;
                            }
                        }
                    }
                }
            }
            (files, loc, unsafe_lines, asm_lines)
        }
        let (files, loc, uns, asm) = recount_kernel_src();
        assert_eq!(files, 248, ".rs file count drifted: {files}");
        assert_eq!(loc, 144_099, "kernel/src LoC drifted: {loc}");
        assert_eq!(uns, 560, "lexical unsafe count drifted: {uns}");
        assert_eq!(asm, 133, "asm! count drifted: {asm}");
    }

    /// Re-aimed `r_comp_audit1` defect pins survived the merge at
    /// equal-or-greater strength — the per-finding test names and the
    /// `Re-aim (a-comp-corr)` markers are all present.
    #[test]
    fn rev1_re_aimed_audit_pins_equal_or_greater() {
        let a = read_anchor(AUDIT_PINS);
        for t in [
            "f_comp_1_1_record_armed_before_check_and_rollback_only_covers_spawned",
            "f_comp_1_1_boot_continues_on_rejection",
            "f_comp_1_2_provision_clears_issued_not_domain_and_rollback_incomplete",
            "f_comp_1_3_declared_grants_gate_is_vacuous_at_sole_call_site",
            "f_comp_1_4_phase2_broker_to_claim_tables_edge_is_real",
        ] {
            assert!(a.contains(t), "a per-finding pin test vanished: {t}");
        }
        assert!(
            a.matches("Re-aim (a-comp-corr)").count() >= 4,
            "the re-aim markers were stripped"
        );
    }

    /// Report shape: REV-COMP-1.md carries the verdict line, all three
    /// finding ids, the per-fix verdict table, and the recount cells.
    #[test]
    fn rev1_report_shape() {
        let rep = read_anchor(REPORT);
        for s in [
            "REV-COMP-1",
            "REVISE",
            "0c/0M/1m/2n",
            "F-COMP-REV-1-1",
            "F-COMP-REV-1-2",
            "F-COMP-REV-1-3",
            "Per-fix verdicts",
            "VERIFIED",
            "144,096",
            "unwind_spawn",
            "attachment_epoch",
        ] {
            assert!(rep.contains(s), "report missing `{s}`");
        }
    }

    /// The `| comp-rev-1 |` row sits at the END of `## U-ledger`, and
    /// the sidecar carries its asserted fields.
    #[test]
    fn rev1_ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("---"))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| comp-rev-1 |"))
            .expect("the comp-rev-1 ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| comp-rev-1 |"))
                .count(),
            1,
            "comp-rev-1 row duplicated"
        );
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| arch-")
                    || next_row.starts_with("| boot-")
                    || next_row.starts_with("| cap-")
                    || next_row.starts_with("| comp-")
                    || next_row.starts_with("| corr")
                    || next_row.starts_with("| i")
                    || next_row.starts_with("| mem-")
                    || next_row.starts_with("| sch")
                    || next_row.starts_with("| u")
                    || next_row.starts_with("| U")
                    || next_row.starts_with("| contrib")
                    || next_row.starts_with("| virt-"),
                "an unexpected U-ledger row follows comp-rev-1: {next_row:?}"
            );
        }
        let row = rows[pos];
        assert!(row.contains("REV-COMP-1.md"), "the row lost its report link");
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "comp-rev-1",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: review/comp-1",
            "SCOPE:",
            "VERDICT:",
            "REVISE",
            "0c/0M/1m/2n",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
