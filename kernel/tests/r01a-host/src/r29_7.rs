//! Phase 29.7 (29-rev corrective lane): host pins for the findings
//! closed by `phase29 29.7a/b/c` — this module grows one section per
//! corrective commit.
//!
//! F-29-01 — `set_guest_boot_real_mode` wrote guest `EFER = 0`, so
//! VMRUN's APM §15.5.1 consistency check would fail with
//! `VMEXIT_INVALID` on the AMD box before the first guest instruction
//! (`svm.rs` is not host-mountable — these are source pins plus a
//! sweep of every `set_guest_efer` call site, the review's "audit
//! EVERY guest-state writer" made mechanical).
//!
//! F-29-02 — the TCG client printed `PASS` on cells the reply-bound
//! door wire cannot observe (chunk-offset synthesis, padding
//! acceptance, terminator-payload echo, post-terminal quiet — all
//! synthesized inside `DoorLink`), and load cases never checked the
//! received payload. The fix declares each transport's
//! `Observability`, reports unobservable checks as `n/a-wire:<cells>`
//! on the verdict line, and checks payload content where the wire
//! can observe it (D1's LBA-0 header prefix + non-zero body on TCG;
//! every byte against the loopback image on host). These pins hold
//! the honest-marking contract at the source (the TCG table is
//! already pinned verbatim by `expected/native-tcg.txt`).
//!
//! F-29-03 — `AGENT_MAX_IDX = 3` admits an idx-3 agent whose staged
//! demand can exceed the band's true run (vfs fallback's ~42 pages vs
//! the 32-page gap to the populated Llm@1 worker band at 3532) → the
//! spawn died mid-staging inside SYS_RETYPE. The fix budgets the real
//! staged-page demand against the populated-or-reserved limit and
//! refuses `[loader] agent spawn refused: band budget` before the
//! first side effect. `loader.rs` is not host-mountable — these are
//! source pins; the demand-vs-budget arithmetic is modeled for real
//! in r29_5::demand_based_bound_arithmetic.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const SVM: &str = "kernel/src/arch/x86_64/svm.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice `src[start_marker..end_marker)` — panics when absent.
    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let start = src
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &src[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    // ── F-29-01: cold-boot guest EFER arms SVME ───────────────────

    /// The F-29-01 fix: `set_guest_boot_real_mode` must arm
    /// `EFER.SVME` — the VMRUN consistency check rejects a VMCB whose
    /// guest EFER has it clear. Pinned at the source since svm.rs does
    /// not mount on the host harness.
    #[test]
    fn cold_boot_arms_svme_source_pin() {
        let svm = read_anchor(SVM);
        let body = between(&svm, "fn set_guest_boot_real_mode", "pub fn set_guest_cr2");
        let body = flat(&body);
        assert!(
            body.contains("set_guest_efer(EFER_SVME)"),
            "cold-boot init must set EFER_SVME — EFER=0 fails the \
             VMRUN consistency check (VMEXIT_INVALID) on real hardware"
        );
        assert!(
            !body.contains("set_guest_efer(0)"),
            "the F-29-01 regression — cold-boot EFER=0 — is back"
        );
    }

    /// The audit the review asked for, mechanized: EVERY
    /// `set_guest_efer` call site in svm.rs either writes `EFER_SVME`
    /// outright, ORs it in, or inherits the host's EFER (armed by
    /// `ensure_bsp_host_svm`). `set_guest_efer(0)` must not appear
    /// anywhere in the file.
    #[test]
    fn every_guest_efer_writer_keeps_svme_pin() {
        let svm = flat(&read_anchor(SVM));
        assert!(
            !svm.contains("set_guest_efer(0)"),
            "a guest-EFER writer dropped SVME — the F-29-01 class"
        );
        // Count the call sites (the `.` prefix excludes the setter's
        // own `fn set_guest_efer(&mut self, …)` definition): the review
        // found 4 correct + 1 wrong; the fix leaves 5 known shapes and
        // no others.
        let callsites = svm.matches(".set_guest_efer(").count();
        let armed = svm.matches(".set_guest_efer(EFER_SVME)").count()
            + svm.matches(".set_guest_efer(self.msrs.efer|EFER_SVME)").count()
            + svm.matches(".set_guest_efer(guest_efer)").count() // host-inherited
            + svm.matches(".set_guest_efer(value)").count(); // Re-aim (corr-ext-smp-pins): the sreg-idx39 arm delegates to the setter, which ORs EFER_SVME (svm.rs:1157,1380) -- armed by construction
        // The delegation is only armed because the setter ORs the bit:
        // keep that proved too.
        assert!(
            svm.contains("self.write_u64(VMCB_SAVE_EFER,value|EFER_SVME)"),
            "set_guest_efer lost the EFER_SVME OR the idx39 arm inherits"
        );
        assert_eq!(
            callsites, armed,
            "a new `set_guest_efer` call site appeared — audit it for \
             the SVME class (expected every writer to arm or inherit it)"
        );
    }

    // ── F-29-02: door-wire observability + real payload checks ────

    const CASES: &str = "conformance/blk/src/cases.rs";
    const TABLE: &str = "conformance/blk/src/table.rs";
    const TCG_CLIENT: &str = "conformance/blk-tcg-client/src/main.rs";

    /// The TCG client declares the door-wire observability class —
    /// the four synthesized checks are exactly the review's set:
    /// chunk offsets, chunk padding, the terminator payload, and
    /// post-terminal quiet.
    #[test]
    fn tcg_client_declares_door_wire_observability_pin() {
        let src = flat(&read_anchor(TCG_CLIENT));
        assert!(
            src.contains("Observability::DOOR_WIRE"),
            "DoorLink::observability must return the DOOR_WIRE class \
             (the synthesized checks are unobservable on the wire)"
        );
        // And the DOOR_WIRE set itself names the four synthesized cells.
        let link = flat(&read_anchor("conformance/blk/src/link.rs"));
        for cell in [
            "chunk_offset", "chunk_pad", "terminator_payload", "post_terminal",
        ] {
            assert!(
                link.contains(cell),
                "Observability::{cell} field renamed — keep the \
                 DOOR_WIRE set in sync with the synthesized cells"
            );
        }
    }

    /// Unobservable checks are reported, not silently asserted: each
    /// case's `obs.xxx` gate must convert a skipped check into the
    /// matching `NA_*` bit so the verdict line can carry
    /// `n/a-wire:`.
    #[test]
    fn unobservable_cells_reported_not_asserted_pin() {
        let src = flat(&read_anchor(CASES));
        for (gate, bit) in [
            ("obs.chunk_offset", "NA_CHUNK_OFFSET"),
            ("obs.chunk_pad", "NA_CHUNK_PAD"),
            ("obs.terminator_payload", "NA_TERMINATOR_PAYLOAD"),
            ("obs.post_terminal", "NA_POST_TERMINAL"),
        ] {
            assert!(
                src.contains(&format!("if{gate}")),
                "the {gate} checks must be observability-gated"
            );
            assert!(
                src.contains(bit),
                "{bit} must exist and be applied where {gate} is false"
            );
        }
        // And the verdict line carries the marker.
        let table = flat(&read_anchor(TABLE));
        assert!(
            table.contains("n/a-wire"),
            "verdict lines must render `n/a-wire:` when checks were \
             skipped — silent vacuous PASS was the finding"
        );
    }

    /// Load cases must check received payload where the wire can
    /// observe it: `check_load_content` runs on every successful
    /// load, and the TCG client pins the D1 image's deterministic
    /// LBA-0 header (VRD1FS\0\0 + file_count 4 + writable mask 8).
    #[test]
    fn load_cases_check_payload_pin() {
        let src = flat(&read_anchor(CASES));
        // check_load_content gates both pure-load cases; store-readback
        // has its own (stronger) pattern-equality check.
        let applications = src.matches("check_load_content(cfg,").count();
        assert!(
            applications >= 2,
            "check_load_content should gate load-single and load-max \
             (found {applications})"
        );
        assert!(
            src.contains("output[..pattern.len()]!=pattern"),
            "store-readback must compare the read-back bytes to the \
             stored pattern"
        );
        let client = flat(&read_anchor(TCG_CLIENT));
        assert!(
            client.contains("expected_image_byte:None")
                && client.contains("lba0_prefix:Some(&D1_LBA0_PREFIX)"),
            "the TCG client checks the deterministic D1 LBA-0 header \
             prefix plus non-zero body (the D1 body isn't byte-pinned)"
        );
        assert!(
            client.contains("b'V'") && client.contains("b'R'"),
            "D1_LBA0_PREFIX pins the VRD1FS signature"
        );
    }

    // ── F-29-03: pre-side-effect band-budget refusal ──────────────

    const LOADER: &str = "init/src/loader.rs";

    /// The demand is the real staged-page count: every PT_LOAD's page
    /// span (the staging loop's own `(vaddr&!0xFFF)..(vaddr+memsz)`
    /// arithmetic), the safetensors image, and the stack — computed
    /// before anything is retyped.
    #[test]
    fn band_budget_demand_is_real_pin() {
        let src = flat(&read_anchor(LOADER));
        let body = between(&read_anchor(LOADER), "fn agent_staged_pages", "fn agent_frame_budget");
        let body = flat(&body);
        for needle in [
            "phdr.p_type==1",
            "p_vaddr&!0xFFF",
            "checked_add(phdr.p_memsz)",
            "AGENT_STACK_PAGES",
            "safetensors.len()",
        ] {
            assert!(
                body.contains(needle),
                "agent_staged_pages must sum PT_LOAD spans + safetensors \
                 + stack (missing {needle})"
            );
        }
        let _ = src;
    }

    /// The budget is populated-or-reserved claimants, not the static
    /// max: next band floor, radix top, DRIVER_DOMAINS stage windows,
    /// the virtio-driver window — and the Llm worker bands only where
    /// `LLM_BANDS_POPULATED` (or this spawn's own Llm arm) claims them.
    #[test]
    fn band_budget_claimants_pin() {
        let loader = read_anchor(LOADER);
        let body = between(&loader, "fn agent_frame_budget", "pub fn spawn_agent");
        let body = flat(&body);
        for needle in [
            "INIT_ROOT_SLOTS",
            "AGENT_FRAME_STRIDE",
            "LLM_BANDS_POPULATED.load",
            "LLM_WORKER_TCB_BASE",
            "LLM_WORKER_NOTIF_BASE",
            "DRIVER_DOMAINS",
            "VIRTIO_DRIVER_FRAME_BASE",
            "agent_kind==AgentKind::Llm",
        ] {
            assert!(
                body.contains(needle),
                "agent_frame_budget must account for {needle}"
            );
        }
        // The Llm arm commits its bands as populated before filling.
        assert!(
            flat(&loader).contains("LLM_BANDS_POPULATED.fetch_or(1usize<<agent_idx"),
            "the Llm arm must mark its worker bands populated before \
             the frame loop so later agents see the reservation"
        );
    }

    /// The refusal is pre-side-effect and pre-banner: `band budget`
    /// sits between `idx bound` and `Spawning agent...` — before the
    /// first retype, before the name is even printed.
    #[test]
    fn band_budget_refusal_is_pre_side_effect_pin() {
        let loader = read_anchor(LOADER);
        let idx_refusal = loader
            .find("agent spawn refused: idx bound")
            .expect("idx bound refusal");
        let band_refusal = loader
            .find("agent spawn refused: band budget")
            .expect("band budget refusal — the F-29-03 fix");
        let banner = loader.find("Spawning agent").expect("spawn banner");
        assert!(
            idx_refusal < band_refusal && band_refusal < banner,
            "band budget refusal must run after the idx bound and \
             before the first side effect (the banner precedes all \
             retypes)"
        );
    }
}
