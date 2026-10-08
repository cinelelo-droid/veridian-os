//! r_audit_userlandrt — lane audit/userland-rt (audit-userland-rt):
//! hostile audit of the `userland_rt` crate as a unit post-Wave-C —
//! the `domain_entry!` weak-`_start` trampoline, `ENTRY_RDI` +
//! DDENV corroborate, the call/recv/reply legs, the bounded NEXT-pull
//! machinery, lookup/register wire shape, run-hold epoch tables, the
//! door_contract helpers, `spawn_wait`, and the whole `toolcall`
//! alphabet (`assist_turn`, `tool_loop`, `exec`, `ConfirmGate`), with
//! `shell` as the consumer cross-check (doc:
//! `docs/audits/AUDIT-USERLAND-RT.md`).
//!
//!   * Verdict: 0 critical / 0 Major / 4 minor / 10 nit.
//!   * F-AURT-1 (minor): `register_service` (userland_rt/src/lib.rs
//!     :689-716) emits only length-5 unscoped claims — the post-Wave-C
//!     scope word (`words[5]`, REGISTER_SCOPE_BOOT_CLASS) and member
//!     pin (`words[6..8]`) the registry decodes at
//!     registry/src/main.rs:415-449 are inexpressible; the live scoped
//!     registrants bypass the helper (llm_agent:789, vision_agent:58).
//!   * F-AURT-2 (minor): `pm_row_line` (toolcall.rs:860-868) and the
//!     `exec_sysinfo` procs census (:2877-2883) compare the packed
//!     `state|code<<32` row word WHOLE against bare `SPAWN_STATE_*` —
//!     a coded terminal row (`run bye 5`) renders `?` and drops from
//!     the census; SPAWN_STATE_FAULTED has no arm at all. The same
//!     crate's `spawn_wait` (lib.rs:1221) and the consumer's
//!     `pm_row_print` (shell:816) both mask.
//!   * F-AURT-3 (minor): `DoorEpoch::admit_hello` (lib.rs:1025-1028)
//!     returns indistinguishable `Bound` for a fresh bind AND a
//!     reap-and-rebind over a probe-dead owner — the dead owner's
//!     session residue survives invisible to the adopting door; the
//!     sibling `gate` exposes the identical transition as `Reap`
//!     (:1044). Helper unadopted today (assistant hand-rolls,
//!     :3511-3518) — latent.
//!   * F-AURT-4 (minor, latent): `domain_entry_asm!` (lib.rs:83-89)
//!     tail-`jmp`s to `rust_entry` on the kernel-seeded rsp ≡ 0 mod 16
//!     (STACK_TOP 0x7FFF_FFFF_F000, consumer.rs:474;
//!     `validate_user_stack_top` forces `& 0xF == 0`, helpers.rs:151)
//!     — the SysV callee contract is rsp ≡ 8 mod 16 at entry. No
//!     domain emits an aligned-SSE spill today; the first that does is
//!     a ring-3 #GP at entry → Faulted park.
//!   * Nits: A-AURT-5 `spawn_wait` `row: [u64; 6]` literal + `row[i]`
//!     raw index couples to SPAWN_ROW_WORDS; A-AURT-6 refused cap-call
//!     leaves `cap_slots[0]` echoing the stack cptrs pointer; A-AURT-7
//!     armed-window payload-opacity (documented m-WAVE4-1 trade);
//!     A-AURT-8 ENTRY_RDI single-writer assumption; A-AURT-9 park/halt
//!     terminal-by-construction; A-AURT-10 D3_SVC_NAME_MAX truncation
//!     + D3_HELD_MAX=2 coupling (fail-safe direction); A-AURT-11 dead
//!     words[0]==0 recheck in lookup_service; A-AURT-12 door helpers
//!     unadopted; A-AURT-13 ddenv helpers deref caller VA; A-AURT-14
//!     no ceiling on the can't-know pull arm.
//!   * Verified-good pinned at truth: the SYS_CALL register contract
//!     vs libveridian, extra_words kernel clamp + None-hole pre-refusal,
//!     `call_deadline==0` IS the registry status check (rax = reply
//!     word0 = status, registry:623), the total PullDrain verdict map,
//!     lapse-band-before-sentinel classification with exact `==`,
//!     epoch hygiene (note/held-CLOSE/forget/revoke), every tool output
//!     floor-guarded, shell's hold/forget/note ordering.
//!   * `| audit-userland-rt |` is the END ledger row and
//!     `kernel/logs/solo-integration/audit-userland-rt.cmd.txt`
//!     holds the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-userland-rt.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/AUDIT-USERLAND-RT.md";
    const URT: &str = "userland_rt/src/lib.rs";
    const TC: &str = "userland_rt/src/toolcall.rs";
    const D3L: &str = "userland_rt/src/d3_len.rs";
    const SHELL: &str = "shell/src/main.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const SCC: &str = "shared/src/spawn_contract.rs";
    const D3C: &str = "shared/src/d3_contract.rs";
    const LVT: &str = "libveridian/src/types.rs";
    const LVS: &str = "libveridian/src/syscalls.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const LLM: &str = "llm_agent/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const ASSISTANT: &str = "assistant/src/main.rs";
    const VFSSRV: &str = "vfs_server/src/main.rs";

    /// userland_rt file census: exactly lib.rs + toolcall.rs +
    /// d3_len.rs, each at audited LoC (central-table keys).
    #[test]
    fn userland_rt_module_census() {
        let dir = repo_root().join("userland_rt/src");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("userland_rt/src not readable at {dir:?}: {e}"))
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".rs"))
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["d3_len.rs", "lib.rs", "toolcall.rs"],
            "userland_rt/src module census drifted"
        );
        for p in [URT, TC, D3L] {
            assert_eq!(
                read_anchor(p).lines().count(),
                crate::expected_count(p),
                "{p}: LoC drifted from audited tip"
            );
        }
        // Exact values — re-aim (userland-rt-r1): +75 lib
        // (register_service_scoped/boot_class + DoorHello::Rebound +
        // A-AURT-5/6/11 repairs + call-trampoline doc), +18 toolcall
        // (packed-row decode + FAULTED arms + fault census).
        // Re-aim (ipc-fase5): +2 lib — absolute-instant derivation
        // comment at the call_deadline_us r15 leg.
        assert_eq!(crate::expected_count(URT), 1319);
        assert_eq!(crate::expected_count(TC), 3966);
        assert_eq!(crate::expected_count(D3L), 46);
    }

    /// Defect pins — each FAILS on the unfixed tree and passes once
    /// the mechanism-level fix lands (AUDIT-USERLAND-RT.md detail).
    #[test]
    fn defect_pins() {
        let urt = read_anchor(URT);
        let tc = read_anchor(TC);

        // F-AURT-1: the register helper must be able to emit the
        // post-Wave-C extension — a scope word in the claim and a
        // length >= 6 declaration (member words on top of that).
        assert!(
            urt.contains("words[5]"),
            "F-AURT-1: register path still cannot express the scope \
             extension word — length-5 unscoped claims only"
        );

        // F-AURT-2: the pm row decoders must mask the ADR-0013 pack —
        // `state = row_word & 0xFFFF_FFFF`, `code = row_word >> 32` —
        // and carry the SPAWN_STATE_FAULTED arm.
        assert!(
            tc.contains("row[1] & 0xFFFF_FFFF"),
            "F-AURT-2: pm_row_line compares the packed `state|code<<32` \
             word whole — coded terminal rows render `?`"
        );
        assert!(
            tc.contains("SPAWN_STATE_FAULTED"),
            "F-AURT-2: the toolcall pm decode carries no FAULTED arm — \
             faulted rows are silently `?`/uncounted"
        );

        // F-AURT-3: `admit_hello` must distinguish the reap-and-rebind
        // leg from an idempotent re-HELLO — a `DoorHello` variant the
        // adopter can hang dead-owner teardown on.
        assert!(
            urt.contains("DoorHello::Rebound") || urt.contains("DoorHello::Reaped"),
            "F-AURT-3: admit_hello still folds reap-and-rebind into an \
             indistinguishable Bound"
        );

        // F-AURT-4: the trampoline must deliver the SysV entry
        // alignment — `call` (or an explicit `sub rsp, 8`) instead of
        // a bare tail-`jmp` on the kernel's ≡0-mod-16 stack.
        assert!(
            !urt.contains("jmp {entry}"),
            "F-AURT-4: _start still tail-jmps rust_entry on rsp ≡ 0 \
             mod 16 — SysV callee expects ≡ 8"
        );
        assert!(
            urt.contains("call {entry}") || urt.contains("sub rsp, 8"),
            "F-AURT-4: no alignment fix present in the trampoline"
        );

        // A-AURT-5: spawn_wait's row store must not raw-index a
        // literal-sized buffer against SPAWN_ROW_WORDS — the
        // exec_status get_mut shape (or a const-sized row) is the fix.
        assert!(
            !urt.contains("|i, w| row[i] = w"),
            "A-AURT-5: spawn_wait still raw-indexes `row[i]` on a \
             [u64; 6] literal under a SPAWN_ROW_WORDS-armed pull"
        );
    }

    /// Presence pins — the verified-good invariants the audit relied
    /// on, frozen at the audited shapes.
    #[test]
    fn verified_good_invariants() {
        let urt = read_anchor(URT);
        let tc = read_anchor(TC);
        let registry = read_anchor(REGISTRY);
        let scc = read_anchor(SCC);
        let lvt = read_anchor(LVT);
        let lvs = read_anchor(LVS);
        let helpers = read_anchor(HELPERS);
        let consumer = read_anchor(CONSUMER);
        let interrupts = read_anchor(INTERRUPTS);
        let shell = read_anchor(SHELL);

        // Trampoline + ENTRY_RDI capture at the audited shape (the
        // weak-symbol rule and the first-instruction store).
        for needle in [
            ".weak _start",
            "mov qword ptr [rip + {slot}], rdi",
            "pub static mut ENTRY_RDI: u64",
            "pub fn entry_rdi()",
            "pub fn corroborate_ddenv_zero",
            "pub fn ddenv_args",
        ] {
            assert!(urt.contains(needle), "entry surface drifted: {needle}");
        }
        // vfs_server's own strong `_start` still carries the same
        // shape (the weak-macro motivation).
        let vfssrv = read_anchor(VFSSRV);
        assert!(
            vfssrv.contains("_start"),
            "vfs_server strong _start reference missing"
        );

        // SYS_CALL leg: register contract + None-hole pre-refusal +
        // kernel-clamped extra_words.
        for needle in [
            "inlateout(\"rax\") 33u64 => ret",
            /* Re-aim (ipc-fase5): R15 carries a derived absolute instant —
            `ipc_deadline_after(timeout_us)` computes sched_now +
            budget; the raw budget is revoked from the register. */
            "inout(\"r15\") libveridian::syscalls::ipc_deadline_after(timeout_us) => _",
            "let extra_count = msg.info.length.saturating_sub(1) as u64",
            "decode_cap_transfer_window(msg, &mut cptrs)",
            "out.words[0] = ret",
            "out.extra_caps_count = caps_count",
        ] {
            assert!(urt.contains(needle), "call leg drifted: {needle}");
        }
        for needle in ["pub fn ipc_call", "cap_slots", "pub const MAX_EXTRA_CAPS"] {
            assert!(
                lvt.contains(needle) || lvs.contains(needle),
                "libveridian IPC contract drifted: {needle}"
            );
        }

        // Bounded pull machinery: the total verdict map, lapse-band
        // classification before sentinels, exact `==` for DONE/ERR,
        // get_mut-bounded byte store.
        for needle in [
            "pub enum PullDrain",
            "Done { got: usize, tail: u64 }",
            "Ambiguous { got: usize, word: u64 }",
            "Overrun { got: usize, word: u64 }",
            "Lapsed { got: usize }",
            "pub fn pull_bounded",
            "pub fn d3_pull_bounded",
            "out.get_mut(i * 8 + j)",
            "is_lapse_word(w)",
            "w == d3_contract::D3_OP_DONE || d3_contract::d3_vfs_is_err(w)",
            "w == spawn_contract::SPAWN_OP_DONE || w == spawn_contract::SPAWN_OP_ERR",
            "pub const SPAWN_WAIT_POLLS: u32 = 256",
        ] {
            assert!(urt.contains(needle), "pull machinery drifted: {needle}");
        }

        // Registry wire correctness: length-5 claims, cap_transfer[0]
        // Endpoint deposit, ret==0 IS the status-0 read (registry
        // writes `reply_msg.words[0] = status`), lookup gates on
        // word0==0 && a deposited cap.
        for needle in [
            "msg.words[0] = OP_LOOKUP",
            "msg.info.length = 5",
            "reg_msg.words[0] = OP_REGISTER",
            "reg_msg.cap_transfer[0] = Some(Capability",
            "cap_type: CapType::Endpoint",
            "reg_msg.info.extra_caps = 1",
            // Re-aim (userland-rt-r1 / A-AURT-11): the dead words[0]
            // recheck is gone — a delivered cap IS the success read.
            "out.extra_caps_count > 0",
        ] {
            assert!(
                urt.contains(needle),
                "registry wire shape drifted: {needle}"
            );
        }
        for needle in [
            "reply_msg.words[0] = status",
            "boot_class_only",
            "status = 6; // NAME_TAKEN",
            "status = 8; // TOMBSTONE_SCOPE",
        ] {
            assert!(
                registry.contains(needle),
                "registry wire truth drifted: {needle}"
            );
        }
        // Re-aim (userland-rt-r1): both hand-rolled scoped sites
        // migrated onto the shared helper — the scope/member words
        // now emit from `register_service_boot_class` (F-AURT-1
        // closed at truth, not just in shape).
        let llm = read_anchor(LLM);
        let vision = read_anchor(VISION);
        assert!(
            llm.contains("userland_rt::register_service_boot_class("),
            "llm scoped register evidence missing"
        );
        assert!(
            llm.contains("Some(\"vision_agent\")"),
            "llm member claim missing"
        );
        assert!(
            vision.contains("userland_rt::register_service_boot_class("),
            "vision scoped register evidence missing"
        );

        // spawn_wait decodes the pack correctly (the same-crate
        // reference shape F-AURT-2 points at).
        for needle in [
            "pub fn spawn_wait",
            "let state = row[1] & 0xFFFF_FFFF",
            "let code = row[1] >> 32",
            "SpawnWait::Exited(code)",
            "SpawnWait::Killed(code)",
            "SpawnWait::Faulted(code)",
        ] {
            assert!(
                urt.contains(needle),
                "spawn_wait reference decode drifted: {needle}"
            );
        }
        assert!(
            scc.contains("SPAWN_ROW_WORDS"),
            "spawn contract row bound missing"
        );

        // Run-hold epoch tables + door helpers at audited shape.
        for needle in [
            "const D3_SVC_NAME_MAX: usize = 16",
            "const D3_EP_TRACK_MAX: usize = 12",
            "const D3_HELD_MAX: usize = 2",
            "pub fn d3_epoch_note",
            "pub fn d3_epoch_forget",
            "pub fn d3_hold_provider",
            "pub fn d3_ep_provider_held",
            "pub fn d3_held_close_mark",
            "pub fn door_request",
            "pub fn door_revoke_deposits",
            "pub fn door_tid_dead",
            "pub struct DoorEpoch",
            "DoorGate::Reap",
            "pub struct DoorPull",
        ] {
            assert!(urt.contains(needle), "epoch/door surface drifted: {needle}");
        }

        // toolcall bounds and gate surfaces at audited shape.
        for needle in [
            "fn assist_turn",
            "pub fn tool_loop",
            "out.calls >= tc::TOOL_BUDGET",
            "out.runs >= tc::TOOL_RUN_MAX",
            "tc::MULTI_MAX",
            "gate.propose(line.as_bytes())",
            "cl == line",
            "tc::TOOL_REFUSED_CONFIRM_REQUIRED",
            "pub trait ConfirmGate",
            "pub struct NoConfirm",
            "fn is_err_word",
            "fn vfs_bind",
            "fn vfs_release",
            "fn pm_bind",
            "fn read_window",
            "fn mem_drain",
            "emit_more_rows",
            "emit_more_unknowable",
            "push_refuse_ambiguity",
            "fn telemetry_fields",
        ] {
            assert!(tc.contains(needle), "toolcall surface drifted: {needle}");
        }

        // Kernel-side anchors the audit cites: the 16-alignment
        // enforcement, the page-aligned stack top, and the hlt→Faulted
        // park path.
        for needle in ["(raw_rsp & 0xF) != 0"] {
            assert!(
                helpers.contains(needle),
                "stack-top validation drifted: {needle}"
            );
        }
        assert!(
            consumer.contains("0x7FFF_FFFF_F000"),
            "STACK_TOP constant drifted"
        );
        for needle in ["handle_user_fault", "ThreadState::Faulted"] {
            assert!(
                interrupts.contains(needle),
                "user-fault park path drifted: {needle}"
            );
        }

        // Consumer cross-check: shell's epoch ordering (note →
        // held-skip → forget-always → unhold-before-release) and its
        // masking pm_row_print — the reference consumer shape.
        for needle in [
            "row_buf[1] & 0xFFFF_FFFF",
            "SPAWN_STATE_FAULTED",
            "d3_epoch_note",
            "d3_epoch_forget",
            "d3_hold_provider",
            "d3_unhold_provider",
            "SOURCE_DEPTH_MAX",
            "register_service(REG, \"shell\"",
        ] {
            assert!(
                shell.contains(needle),
                "shell consumer shape drifted: {needle}"
            );
        }
        // Re-aim (userland-rt-r1): A-AURT-12 closed — assistant's
        // door loop rides the shared deposit-revoke/request legs.
        let assistant = read_anchor(ASSISTANT);
        assert!(
            assistant.contains("door_revoke_deposits"),
            "A-AURT-12: assistant lost the shared revoke leg — adoption drifted"
        );

        // Lifecycle paths at audited shape.
        for needle in [
            "pub fn park() -> !",
            "yield_now();",
            "core::arch::asm!(\"hlt\"",
            "pub fn print_dec(mut v: u64)",
            "pub fn print_hex(v: u64)",
        ] {
            assert!(
                urt.contains(needle),
                "lifecycle/print surface drifted: {needle}"
            );
        }
    }

    /// `let _ =` census — every drop-silently site at audited count;
    /// a new tolerated fallible op fails the suite.
    #[test]
    fn drop_silently_census() {
        for (f, want) in [
            (URT, 2usize), // probe-armed + held-close sites
            (TC, 14),      // tolerated CLOSE/revoke tails
            (D3L, 0),
        ] {
            let n = read_anchor(f).matches("let _ =").count();
            assert_eq!(n, want, "{f}: drop-silently census drifted ({n} != {want})");
        }
    }

    /// Report pins: verdict, findings table census, section markers.
    #[test]
    fn report_sections() {
        let r = read_anchor(REPORT);
        for needle in [
            "0 critical / 0 Major / 4 minor / 10 nit",
            "F-AURT-1",
            "F-AURT-2",
            "F-AURT-3",
            "F-AURT-4",
            "A-AURT-5",
            "A-AURT-6",
            "A-AURT-7",
            "A-AURT-8",
            "A-AURT-9",
            "A-AURT-10",
            "A-AURT-11",
            "A-AURT-12",
            "A-AURT-13",
            "A-AURT-14",
            "admit_hello",
            "REGISTER_SCOPE_BOOT_CLASS",
            "state|code<<32",
            "jmp",
            "rsp",
        ] {
            assert!(r.contains(needle), "AUDIT-USERLAND-RT.md missing {needle}");
        }
        let rows = r.lines().filter(|l| l.starts_with("| F-AURT-")).count();
        assert_eq!(rows, 4, "findings row count drifted");
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_userlandrt;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_userlandrt must be the lib.rs END decl"
        );
        for needle in ["\"r_audit_userlandrt\"", "\"| audit-userland-rt |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-userland-rt |") || crate::successor_admits(last),
            "audit-userland-rt must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-userland-rt)` marker census — 4 in lib.rs
    /// (MODS insert, ROWS insert, expected_count new-keys block, END
    /// decl block); zero production bytes changed by this lane.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-userland-rt)").count(),
            4,
            "Re-aim (audit-userland-rt) marker census drifted"
        );
    }
}
