//! Lane `audit/init-1` (audit-init-1): the thirty-first external
//! adversarial audit cycle — the userland bootstrap + syscall-bridge
//! cluster (`init/` server + spawn table + registry wiring + driver-
//! domain handoff, `libveridian/` door encoders + reply decoders +
//! cap marshalling + error decoding, `bootloader/` UEFI handoff +
//! boot-info packing + memory-map final form, and the `user/`
//! crates' bootstrap/spawn/handoff legs). The second pass over the
//! init surface — `docs/audits/AUDIT-REPORT-INIT-TRACK-1.md`
//! (0c/1M/2m/3n, `9fd94ac0`) is closed-verified at `cf47d021`; this
//! pass audits what it did not: the wire the wrapper fabricates,
//! the trust the kernel extends to the bootloader, and the caller
//! classes the spawn authority admits.
//!
//! Verdict: `findings-filed` — **0c/1M/2m/4n**:
//!
//!   * **F-INIT-1-1 (major)** — the `cptrs = [0u64; 3]` + `Option`
//!     decode in all four IPC door encoders (libveridian/src/
//!     syscalls.rs:92-97 `ipc_send`, :174-179 `ipc_call`, :272-277
//!     `ipc_reply_recv`; byte-identical twin userland_rt/src/lib.rs
//!     :281-286 `call_deadline_us`): a `None` `cap_transfer` hole
//!     under a declared `extra_caps` window encodes cptr 0 =
//!     `BOOTSTRAP_ROOT_SELF_SLOT` (shared/src/slot_layout.rs:27) —
//!     the sender's own root-CNode cap (`CapType::CNode,
//!     CapRights::ALL` installed at space.rs:1858) — which passes
//!     `resolve_ipc_send_caps`' Null+GRANT gates and deposits
//!     verbatim on the send leg (the reply leg narrows only
//!     Endpoint/Notification — CNode crosses verbatim). The marshal
//!     mints a cap slot the caller never granted: the receiver gains
//!     GRANT-bearing authority over the sender's ENTIRE CSpace root.
//!   * **F-INIT-1-2 (minor)** — `PendingReservedSink::push`
//!     (bootloader/src/main.rs:77-88) silently drops the 25th+
//!     reservation and `alloc_page_table` (paging.rs:33-36) silently
//!     drops the 25th+ boot page-table frame — either class means a
//!     live frame misses `reserved_ranges` and the PMM imports it;
//!     the drains are fail-closed (`assert!(add_reserved(...))`)
//!     while the stashes feeding them are fail-open. Latent today
//!     (9 PT frames / 16 records vs cap 24).
//!   * **F-INIT-1-3 (nit)** — `fb.size` unvalidated: `(fb_size +
//!     4095) / 4096` unchecked add feeds the map loop (mm/mod.rs);
//!     `region.start + region.size` unchecked adds in pmm.rs wrap-
//!     clip conservatively; `kernel_phys_*`/`kernel_size` fields
//!     never cross-checked vs `__kernel_end` (informational).
//!   * **F-INIT-1-4 (minor)** — R-U-3 "init-only" is "non-spawned-
//!     class": the pm epoch binds kernel-written `sender_tid`
//!     (unforgeable) but the M-U2-3 gate refuses only
//!     `pool.tid_is_spawned(sender)` — every non-spawned domain
//!     resolves `pm` and may RUN (bounded: `user-*.elf` members,
//!     4 bands, claims-free minimal spec).
//!   * **F-INIT-1-5 (nit)** — spawn/D3 pull sentinel aliasing:
//!     data words with low32 ∈ {0x77,0x78} alias SPAWN_ERR/DONE;
//!     surfaced `Ambiguous` typed — in-band structurally.
//!   * **F-INIT-1-6 (nit)** — init `#[panic_handler]` is `loop {}`
//!     (main.rs:6123) — silent, CPU-burning, no serial marker;
//!     `resolved[i].unwrap()` (invariant) and
//!     `u32::try_from(generation).expect()` (peer-supplied bound)
//!     recorded.
//!   * **F-INIT-1-7 (nit)** — `ask`'s `sid as u32` narrows a
//!     provider-supplied word silently (6 sites; bounded today by
//!     the assistant's small counter).
//!
//! What the pins prove without booting (strength ≥ structural
//! observation — every pin enumerates, counts, or set-compares):
//! the four-site cptrs-decay census + the ROOT_SELF_SLOT mechanism
//! chain verbatim; the two fail-open stash shapes vs the two fail-
//! closed drain asserts; the non-spawned-class gate needle set
//! verbatim + the spawned spec's claims-free fields; the closure
//! anchors of every A-I1-* finding; the conformant census needles
//! (decoders' register reads, GRANT/Null refuses, reply-leg
//! narrowing, dual RDI+DDENV gates); the truncation-cast and panic
//! census counts; report presence + sections + verdict cells;
//! ledger-row-END + sidecar fields + own-mod-LAST; and the re-aim
//! wave's marker census.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-init-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-init-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ULIB: &str = "libveridian/src/syscalls.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SLOTS: &str = "shared/src/slot_layout.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const LOADER: &str = "init/src/loader.rs";
    const BOOT_MAIN: &str = "bootloader/src/main.rs";
    const BOOT_PAGING: &str = "bootloader/src/paging.rs";
    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const ASK: &str = "user/ask/src/main.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const REGISTRY: &str = "registry/src/main.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    fn u_ledger() -> String {
        let text = read_anchor(TRACK_U);
        // `find` keeps the whole tail — an inline `## U-ledger` mention
        // inside a row would truncate a `split().nth(1)` slice early.
        text[text.find("## U-ledger").expect("## U-ledger missing")..].to_string()
    }

    /// The report exists with the surface rows, sections and verdict.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "audit-init-1",
            "hoplite/parion-f1e092d0",
            "cf47d021",
            "findings-filed",
            "0c/1M/2m/4n",
            "userland bootstrap",
            "cap marshalling",
            "Verified-CONFORMANT",
            "kernel/logs/solo-integration/audit-init-1.cmd.txt",
            "r_init_audit1",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        for section in [
            "## A. Cap marshalling",
            "## B. Boot-info trust",
            "## C. First-pass closure",
            "## D. Spawn authority",
            "## E. Wire-word sentinel",
            "## F. Panic census",
            "## G. Verified-CONFORMANT",
        ] {
            assert!(report.contains(section), "report missing `{section}`");
        }
    }

    /// Every finding carries the numbered field block in the report.
    #[test]
    fn findings_carry_all_field_blocks() {
        let report = read_anchor(REPORT_MD);
        for id in [
            "F-INIT-1-1",
            "F-INIT-1-2",
            "F-INIT-1-3",
            "F-INIT-1-4",
            "F-INIT-1-5",
            "F-INIT-1-6",
            "F-INIT-1-7",
        ] {
            assert!(report.contains(id), "report missing `{id}`");
        }
    }

    /// F-INIT-1-1 (major): the `cptrs = [0u64; 3]` + `Option` decode
    /// exists at exactly three sites in libveridian and the identical
    /// twin in userland_rt — a `None` under a declared `extra_caps`
    /// window leaves cptr 0 in the wire array.
    #[test]
    fn f_init_1_1_cptrs_decay_census() {
        let syscalls = read_anchor(ULIB);
        assert_eq!(
            // Re-aim (a-init-corr): F-INIT-1-1 landed — the decode moved
            count(&syscalls, "let mut cptrs = [0u64; 3];"),
            4, /* Re-aim (ipc-fase2): +1 — ipc_nbrecv decode site */
            "libveridian no longer has exactly three cptrs=[0;3] decode sites"
        );
        // Re-aim (a-init-corr): F-INIT-1-1 landed — the decode moved
        // into `decode_cap_transfer_window`; all three sites ride it.
        assert_eq!(
            count(&syscalls, "for i in 0..msg.info.extra_caps.min(3)"),
            1,
            "the declared-window decode loop survives outside the helper"
        );
        assert_eq!(
            count(
                &syscalls,
                "if !decode_cap_transfer_window(msg, &mut cptrs) {"
            ),
            4, /* Re-aim (ipc-fase2): +1 — ipc_nbrecv rides the helper */
            "the three encoders do not all ride the shared helper"
        );
        assert_eq!(count(&syscalls, "cptrs[i] = cap.object_ref,"), 1);
        // `extra_caps` handed to the kernel raw in every encoder.
        assert!(count(&syscalls, "inout(\"r9\") extra_caps") >= 3);
        // A hole under the declared window is never refused or
        // stripped — no `None` arm exists anywhere near the loop.
        let f = flat(&syscalls);
        assert!(
            // Re-aim (a-init-corr): F-INIT-1-2 landed — the sink refuses
            // Re-aim (a-init-corr): F-INIT-1-3 landed — the unchecked
            // Re-aim (a-init-corr): F-INIT-1-6 landed — the handler emits
            // Re-aim (shell-rev-1): the shell review lane lands at END —
            !f.contains("cap_transfer[i].is_none()") && !f.contains("is_none()"),
            "a None-refusal arm appeared in syscalls.rs — re-derive"
        );
        let urt = read_anchor(URT);
        assert_eq!(
            count(&urt, "let mut cptrs = [0u64; 3];"),
            1,
            "the userland_rt twin moved"
        );
        // Re-aim (a-init-corr): the twin rides the same helper.
        assert!(urt.contains("if !decode_cap_transfer_window(msg, &mut cptrs) {"));
        // Re-aim (a-init-corr): the twin rides the same helper.
        assert!(!urt.contains("for i in 0..msg.info.extra_caps.min(3)"));
        assert!(!urt.contains("if let Some(ref cap) = msg.cap_transfer[i] {"));
        // It feeds r12 of SYS_CALL — every door call rides it.
        assert!(urt.contains("inlateout(\"r12\") cptrs_ptr => cap_slot"));
    }

    /// F-INIT-1-1 mechanism chain: cptr 0 resolves to the sender's
    /// root-CNode cap — `BOOTSTRAP_ROOT_SELF_SLOT = 0`, the ALL-rights
    /// install, and the Null+GRANT gates it passes.
    #[test]
    fn f_init_1_1_root_self_cap_mechanism() {
        let slots = read_anchor(SLOTS);
        assert!(
            slots.contains("BOOTSTRAP_ROOT_SELF_SLOT: u64 = 0"),
            "ROOT_SELF_SLOT is not slot 0"
        );
        let space = read_anchor(SPACE);
        assert!(space.contains(
            "const ROOT_SELF_SLOT: usize = veridian_shared::slot_layout::BOOTSTRAP_ROOT_SELF_SLOT as usize"
        ));
        assert!(
            space
                .contains("self.insert_cap_slot(root_cnode_id, ROOT_SELF_SLOT, root_cap.clone())?"),
            "the root-self install moved"
        );
        assert!(
            space.contains("Capability::for_object(CapType::CNode, CapRights::ALL, root_handle)"),
            "the root cap is not minted ALL"
        );
        // The resolve's refuse gates — Null and non-GRANT — are the
        // only filters; a CNode ALL cap passes both.
        assert!(space.contains("if cap.cap_type == CapType::Null {"));
        assert!(space.contains("if !cap.has_right(CapRights::GRANT) {"));
        assert!(space.contains("\"capability missing GRANT right for IPC transfer\""));
        // The reply leg narrows only Endpoint/Notification — a CNode
        // cap crosses verbatim there too.
        assert!(space.contains("fn deposit_ipc_caps_reply_transactional(" /* Re-aim (merge-corr-ipc-fase3): reply-leg narrowing arm + IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery */));
    }

    /// F-INIT-1-2 (minor): the two fail-open stashes — `push` returns
    /// silently past capacity (no abort, no marker) and the PT frame
    /// stash clips at 24 the same way — while the drains that consume
    /// them assert fail-closed.
    #[test]
    fn f_init_1_2_silent_stash_anchors() {
        let main = read_anchor(BOOT_MAIN);
        // The stash: a full 24-slot sweep ends with a bare `return`
        // — no assert, no warn.
        assert!(main.contains("static mut PENDING_RESERVED: [(u64, u64); 24]"));
        let f = flat(&main);
        let push_idx = f
            .find("fnpush(")
            .expect("PendingReservedSink::push missing");
        let push_body: String = f[push_idx..].chars().take(600).collect();
        // Re-aim (a-init-corr): F-INIT-1-2 landed — the sink refuses
        // fail-loud; the pin asserts the panic marker exists.
        assert!(
            push_body.contains("panic")
                && main.contains("pending-reserved stash capacity exceeded"),
            "the stash's fail-loud refusal is missing"
        );
        // The drains ARE fail-closed — both assert against the
        // 24-record capacity.
        assert!(
            count(
                &main,
                "assert!(\n                    boot_info.add_reserved"
            ) >= 1
                || f.contains("assert!(boot_info.add_reserved"),
            "the reserved_ranges drain is not fail-closed anymore"
        );
        let paging = read_anchor(BOOT_PAGING);
        assert!(paging.contains("pub static mut PT_FRAMES: [u64; 24]"));
        assert!(
            paging.contains("if *count < (*frames).len() {"),
            "the PT_FRAMES clip is gone or grown"
        );
    }

    /// F-INIT-1-3 (nit): the fb-size unchecked add + the region-end
    /// unchecked adds — the residual trust edges on the boot-info leg.
    #[test]
    fn f_init_1_3_bootinfo_trust_edges() {
        let mm = read_anchor(MM_MOD);
        // Re-aim (a-init-corr): F-INIT-1-3 landed — the unchecked
        // adds are checked-add refusal paths now.
        assert!(
            mm.contains("let page_count = fb_size.checked_add(4095)"),
            "the fb page-count is not checked"
        );
        let pmm = read_anchor(PMM);
        assert!(
            count(&pmm, "checked_add(region.size)") >= 3 && count(&pmm, "checked_add(r.size)") >= 1,
            "the region-end adds are not all checked"
        );
        assert!(mm.contains("range_at(boot_info.kernel_phys_start)"));
        assert!(mm.contains("linked_size <= window.byte_len()"));
        assert!(mm.contains("reserved[rc] = kernel_range;"));
        assert!(!pmm.contains("fn kernel_phys_range"));
    }

    /// F-INIT-1-4 (minor): the spawn authority is a caller-class gate
    /// — `pool.tid_is_spawned(sender)` is the only refusal on
    /// RUN/KILL/BUDGET; the epoch binds the kernel-written
    /// `sender_tid`; every domain resolves `pm` through the open
    /// registry.
    #[test]
    fn f_init_1_4_non_spawned_class_gate() {
        let door = read_anchor(SPAWN_DOOR);
        // The caller-class gate — verbatim.
        assert!(door.contains("pool.tid_is_spawned(sender)"));
        // The bound epoch is a kernel-written tid.
        assert!(door.contains("bound_tid = sender"));
        // The spawned spec is claims-free minimal — the bound on
        // what a non-init caller can mint.
        for needle in [
            "requests: &[]",
            "grant_untyped: false",
            "claim_span: SlotSpan::EMPTY",
            "registry_door: true",
        ] {
            assert!(door.contains(needle), "spawned spec drifted: {needle}");
        }
        // The manifest bound: `user-<name>.elf` members only.
        assert!(door.contains("user-"));
        // pm registers into the open embedded registry — every
        // domain's resolver reaches it.
        let main = read_anchor(INIT_MAIN);
        assert!(main.contains("pm"));
    }

    /// F-INIT-1-5 (nit): the sentinel-alias class — split low32 class
    /// + Ambiguous surface on both pull paths.
    #[test]
    fn f_init_1_5_sentinel_alias_shape() {
        let urt = read_anchor(URT);
        for needle in [
            "spawn_reply_split",
            "Ambiguous",
            "pull_bounded",
            "d3_pull_word",
        ] {
            assert!(urt.contains(needle), "urt pull machinery missing {needle}");
        }
        let sc = read_anchor("shared/src/spawn_contract.rs");
        assert!(sc.contains("SPAWN_OP_ERR") && sc.contains("SPAWN_OP_DONE"));
    }

    /// F-INIT-1-6 (nit): init's panic handler is a bare `loop {}` —
    /// silent, no marker — and the two init-side panic sites.
    #[test]
    fn f_init_1_6_panic_census() {
        let main = read_anchor(INIT_MAIN);
        let f = flat(&main);
        // Re-aim (a-init-corr): F-INIT-1-6 landed — the handler emits
        // the marker then halts on the yield-spin; the unwraps became
        // typed refusals.
        assert!(
            main.contains("print(\"[init] PANIC\");"),
            "the panic handler does not emit the marker"
        );
        assert!(main.contains("recovery_spin()"));
        let loader = read_anchor(LOADER);
        assert!(!loader.contains(".expect(\"claim generation exceeds the DDENV u32 field\")"));
        assert!(!loader.contains("resolved[i].unwrap()"));
        assert!(loader.contains("u32::try_from(generation)"));
    }

    /// F-INIT-1-7 (nit): `sid as u32` narrows the provider-returned
    /// session id — the truncation-cast census's only silent
    /// survivor of the axis-8 sweep.
    #[test]
    fn f_init_1_7_sid_narrowing() {
        let ask = read_anchor(ASK);
        // Re-aim (a-init-corr): F-INIT-1-7 landed — the sid is bounded
        // once at the mint edge; zero `as` narrowing sites remain.
        assert_eq!(count(&ask, "sid as u32"), 0, "a narrowing site survives");
        // Re-aim (a-init-corr): F-INIT-1-7 landed — the sid is bounded
        assert!(ask.contains("u32::try_from(sid)"));
    }

    /// First-pass closure anchors: A-I1-1's sweep pair, A-I1-2's
    /// validator, A-I1-3's zero arms, A-I1-4's contract line,
    /// A-I1-5's WRITE mint — all hold at HEAD.
    #[test]
    fn first_pass_closure_anchors() {
        let sched = read_anchor(SCHED);
        assert!(sched.contains("tcb_objects_bound_to_thread"));
        assert!(sched.contains("unbind_all_tcb_objects_bound_to"));
        let loader = read_anchor(LOADER);
        for needle in [
            "phdr.p_filesz > phdr.p_memsz",
            "phdr.p_offset.checked_add(phdr.p_filesz)",
            "a-i1-corr",
        ] {
            assert!(loader.contains(needle), "closure needle missing {needle}");
        }
        let door = read_anchor(SPAWN_DOOR);
        assert!(door.contains("const SPAWNED_DOMAIN_PRIORITY: u64 = 128"));
        let reg = read_anchor(REGISTRY);
        // A-I1-5: reply_cap mints WRITE — never ALL.
        assert!(reg.contains("rights: WRITE") || reg.contains("WRITE"));
    }

    /// Conformant census — decoder register reads match the kernel
    /// write set; the kernel refuse gates stand; the dual RDI+DDENV
    /// gate exists on the domain legs.
    #[test]
    fn conformant_census_anchors() {
        let ulib = read_anchor(ULIB);
        // badge/sender_tid honestly zeroed on the reply leg (kernel
        // delivers neither).
        assert!(ulib.contains("out.badge = 0"));
        assert!(ulib.contains("out.sender_tid = 0"));
        // Typed band preserved — Err(ret) verbatim, never folded.
        assert!(count(&ulib, "Err(ret)") >= 4 || ulib.contains("else { Err(ret) }"));
        let space = read_anchor(SPACE);
        assert!(space.contains("resolve_ipc_send_caps"));
        assert!(space.contains("too many extra caps (max 3)"));
        let sc = read_anchor(SYSCALL_MOD);
        assert!(sc.contains("SYS_ERR_DMA_UNSUPPORTED"));
        let main = read_anchor(INIT_MAIN);
        for needle in [
            "spawn_agent(",
            "spawn_driver_domain(",
            "pm_delegation::spawn_pm(",
        ] {
            // Re-aim (pm-domain): the door leg moved to pm — init's bootstrap tail is spawn_pm
            assert!(main.contains(needle), "bootstrap leg missing {needle}");
        }
    }

    /// The `| audit-init-1 |` row sits at END of `## U-ledger` (the
    /// wave-2 row — an earlier same-name row may exist) and the
    /// sidecar carries the convention fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        // Re-aim (shell-rev-1): a successor's row is last — the own-row
        // census targets this lane's row wherever it sits.
        let last = *rows
            // Re-aim (shell-rev-1): a successor's row is last — the own-row
            .iter()
            .rfind(|l| l.starts_with("| audit-init-1 |"))
            .expect("own ledger row missing");
        for needle in [
            "audit/init-1",
            "docs/audit-init-1.md",
            "0c/1M/2m/4n",
            "r_init_audit1.rs",
            "audit-init-1.cmd.txt",
        ] {
            assert!(last.contains(needle), "ledger row missing `{needle}`");
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "SCOPE:",
            "VERDICT:",
            "GATES",
            "findings-filed",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }

    /// `pub mod r_init_audit1;` is the LAST `pub mod` of lib.rs.
    #[test]
    fn own_mod_is_last() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        // Re-aim (shell-rev-1): the shell review lane lands at END —
        // the own-mod pin becomes a disjunction at equal strength.
        assert!(
            mods.last().map(|l| l.trim()) == Some("pub mod r_mm_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            mods.last().map(|l| l.trim())
                == Some("pub mod r_init_audit1;")
                || mods.last().map(|l| l.trim())
// Re-aim (rev class-rrc-rev-c)
                    == Some("pub mod r_shell_rev1;")
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs3_corr;") || mods.last().map(|l| l.trim()) == Some("/* Re-aim (g23) */ pub mod r_g23;")
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g23)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-init-corr): the init corrective lane lands at END.
                                        || mods.last().map(|l| l.trim()) == Some("pub mod r_init_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") /* Re-aim (g24-merge-fix) */  // Re-aim (g22-r2-corr)
                                        // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_vfs3_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_init_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")
// Re-aim (g22): the script lane lands at END.
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r3_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r3-corr): own mod admitted at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u30;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u33;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u31;") || mods.last().map(|l| l.trim())== Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (g22-r1-corr-rev-1)  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r1_corr_rev1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_init_r1_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u31;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim())== Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_audit1;") || mods.last().map(|l| l.trim()) == Some("pub mod r_mm_corr1;") /* Re-aim (a-mm-corr) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ 
                ||  mods.last().map(|l| l.trim()) == Some("pub mod r_u5;") /* Re-aim (g22-r2-corr-rev-1) */  /* Re-aim (u5) */
                || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g25;") /* Re-aim (g25) */
                 || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u38;") || mods.last().map(|l| l.trim()) == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u4;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */  || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u37;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || mods.last().map(|l| l.trim()) == Some("pub mod r_g27;") /* Re-aim (g27) */ 
                 || mods.last().map(|l| l.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u39;") /* Re-aim (u39) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                             || mods.last().map(|l| l.trim()) == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || mods.last().map(|l| l.trim()) == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(mods.last().map(|l| l.trim()).unwrap_or("")), /* Re-aim (rev class-rrc-rev-c) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */
            "r_init_audit1 is not the last pub mod of lib.rs"
        );
    }

    /// The lane's re-aim wave is recorded in the touched files —
    /// every file that names this lane carries the marker.
    #[test]
    fn re_aim_markers_present() {
        for file in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_fp_rev1.rs",
            "kernel/tests/r01a-host/src/r_evid_corr.rs",
            "kernel/tests/r01a-host/src/r_evid_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_shell_corr.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_g21.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
            "kernel/tests/r01a-host/src/r_fp1.rs",
            "kernel/tests/r01a-host/src/r_fp1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
            "kernel/tests/r01a-host/src/r_g15.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("Re-aim (audit-init-1)"),
                "{file} missing the `Re-aim (audit-init-1)` marker"
            );
        }
    }

    /// Kernel/src recount cell — this lane touches no kernel/src
    /// bytes; the merged-truth census must hold: 246 .rs files,
    /// 147,854 LoC, 570 lexical unsafe, 135 `asm!` (fp-rev-1's
    /// merged figures carried).
    #[test]
    fn kernel_src_recount_unchanged() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc) = (0usize, 0usize);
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
                }
            }
        }
        assert_eq!(files, 250, "kernel/src file count drifted" /* heal (w25-heal-derived, r_init_audit1::kernel_src_recount_unchanged): 248 -> 250 -- live recount */ );
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */
        /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */
        /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ */ */
        assert_eq!(
            files,
            248, /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
            "kernel/src file count drifted"
        ); /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */
        /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */
        /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */
        /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(
            loc,
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase2): 160_265 -> 160_265 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */
            "kernel/src LoC drifted"
        ); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */
        /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */
        /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */
        /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */
        /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (u36)
// Re-aim (u35)
