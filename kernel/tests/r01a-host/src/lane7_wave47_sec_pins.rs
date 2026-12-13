//! Lane 7 Wave-47 (sec47): disposition of the wave46 zero-root
//! census (10 cspace-zero sites / 7 TCBs post-F1).
//!
//! GENUINE RISK (fixed here, F1 pattern): the two long-lived
//! `-> !` threads that inherited the full init cspace root and
//! are never deleted --
//!   * AI daemon: policy authority (SYS_TCB_MIGRATE +
//!     SYS_POLICY_INJECT via CPTR_POLICY_CAP) plus, by root
//!     inheritance, every other init cap (bootstrap untyped,
//!     endpoints, TCBs). Now dedicated root 87, local 1 =
//!     policy cap only.
//!   * Keyboard driver: untrusted hardware-input handler with
//!     IoPort/IRQ authority plus full init root. Now dedicated
//!     root 94, locals 1/2/3 = IRQ notif wait / IRQ ack /
//!     console notif signal only.
//! Exploit path pre-fix: any memory-safety or logic compromise
//! of either thread (KB parses device-controlled scancodes;
//! AI acts on telemetry/policy state) escalates to full init
//! authority -- retype from bootstrap untyped, mint/copy any
//! cap, configure/start/delete any TCB. Severity: high
//! (least-privilege / capability-isolation violation, same
//! class as pre-F1 VFS server); not a kernel bug.
//!
//! Second sweep: LLM workers fixed the same way (dedicated roots,
//! locals 1/2 = start READ / done WRITE); registry/llm/vision/virtio
//! already spawn into fresh loader cnodes and roottask/provider_svc
//! into ADR-0005 minimal roots -- safe by construction, pinned below.
//!
//! SAFE BY CONSTRUCTION (remaining 8 sites / 5 TCBs): all are
//! short-lived init-internal validation threads, deleted in
//! the same validate_* function, or (AUX_TCB_TEST) a configure
//! that must be refused on a running target and never takes
//! effect. None parses untrusted input, none outlives boot
//! validation. P8/P5 keep explicit vspace + zero cspace.
//! Test-only pins; TESTED only, never BOOTED.

use crate::source_pins;

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn window<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
    let s = src.find(start).expect("window start anchor");
    let e = src[s..].find(end).expect("window end anchor") + s;
    &src[s..e]
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor: {needle}"))
}

#[test]
fn lane7_wave47_sec_ai_kb_dedicated_roots_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    for needle in [
        "pub(crate) const CPTR_AI_CSPACE_ROOT: u64 = 87;",
        "pub(crate) const AI_POLICY_SLOT: u64 = 1;",
        "pub(crate) const CPTR_KB_CSPACE_ROOT: u64 = 94;",
        "pub(crate) const KB_NOTIF_SLOT: u64 = 1;",
        "pub(crate) const KB_IRQ_SLOT: u64 = 2;",
        "pub(crate) const KB_CON_NOTIF_SLOT: u64 = 3;",
    ] {
        assert_eq!(
            count(&runtime, needle),
            1,
            "root/local const: {needle} (wave47)"
        );
    }

    // AI: retype root < copy policy cap to local < configure(root) < start.
    let ai = window(
        &main,
        "fn validate_ai_daemon_and_telemetry() -> bool {",
        "fn validate_iomem() -> bool {",
    );
    assert!(
        idx(ai, "retype_cnode_into(CPTR_AI_CSPACE_ROOT, 6)")
            < idx(
                ai,
                "cnode_copy(CPTR_POLICY_CAP, CPTR_AI_CSPACE_ROOT, AI_POLICY_SLOT)"
            )
    );
    assert!(
        idx(
            ai,
            "cnode_copy(CPTR_POLICY_CAP, CPTR_AI_CSPACE_ROOT, AI_POLICY_SLOT)"
        ) < idx(ai, "CPTR_AI_CSPACE_ROOT,\n    );")
    );
    assert!(idx(ai, "CPTR_AI_CSPACE_ROOT,\n    );") < idx(ai, "tcb_start(CPTR_AI_TCB)"));
    assert_eq!(
        count(
            &main,
            "tcb_configure(CPTR_AI_TCB, ai_daemon_entry as *const () as u64, 0, 0, 0)"
        ),
        0,
        "AI zero-root configure spelling gone (wave47)"
    );

    // AI entry authority is exactly the local policy slot.
    let ai_entry = window(
        &main,
        "extern \"C\" fn ai_daemon_entry() -> ! {",
        "fn validate_ai_daemon_and_telemetry() -> bool {",
    );
    assert_eq!(
        count(ai_entry, "AI_POLICY_SLOT,"),
        2,
        "AI entry policy uses are local (wave47)"
    );
    assert_eq!(
        count(ai_entry, "CPTR_POLICY_CAP"),
        0,
        "AI entry never names init policy slot (wave47)"
    );

    // KB: retype root < copy notif/irq locals < configure(root) < start.
    let kb = window(
        &main,
        "fn validate_keyboard_driver() -> bool {",
        "fn cleanup_shmem_resources(",
    );
    assert!(
        idx(kb, "retype_cnode_into(CPTR_KB_CSPACE_ROOT, 6)")
            < idx(
                kb,
                "cnode_copy(CPTR_KB_NOTIF, CPTR_KB_CSPACE_ROOT, KB_NOTIF_SLOT)"
            )
    );
    // IRQ cap is minted directly into the KB root (RW, no GRANT):
    // an RW mint in the init root cannot be copied onward, and
    // RW|GRANT + copy would hand the driver GRANT.
    assert!(
        idx(kb, "CSPACE_INTERRUPT_SLOT,\n            CPTR_KB_CSPACE_ROOT,\n            KB_IRQ_SLOT,")
            < idx(kb, "CPTR_KB_CSPACE_ROOT,\n    );")
    );
    assert_eq!(
        count(kb, "cnode_copy(CPTR_KB_IRQ"),
        0,
        "KB irq never copied from init slot (wave47 integrated)"
    );
    assert!(idx(kb, "CPTR_KB_CSPACE_ROOT,\n    );") < idx(kb, "tcb_start(CPTR_KB_TCB)"));

    // KB entry authority is exactly locals 1/2 (+ dynamic local 3).
    let kb_entry = window(
        &main,
        "extern \"C\" fn keyboard_driver_thread_entry() -> ! {",
        "const CPTR_PAGER_ENDPOINT",
    );
    assert_eq!(
        count(kb_entry, "sys_wait(KB_NOTIF_SLOT)"),
        1,
        "KB wait local (wave47)"
    );
    // Two ack sites, both on the KB-local slot 2: the pre-wait
    // unmask (SYS_INTERRUPT_BIND leaves the IOAPIC entry masked;
    // without it the first IRQ1 never arrives) plus the per-IRQ
    // ack at the loop tail. Neither names the init slot (below).
    assert_eq!(
        count(kb_entry, "syscall(SYS_IRQ_ACK, KB_IRQ_SLOT,"),
        2,
        "KB ack local: pre-wait unmask + per-IRQ ack (wave47)"
    );
    assert_eq!(
        count(kb_entry, "CPTR_KB_NOTIF"),
        0,
        "KB entry never names init notif slot (wave47)"
    );
    assert_eq!(
        count(kb_entry, "CPTR_KB_IRQ"),
        0,
        "KB entry never names init irq slot (wave47)"
    );

    // Console signal cap is copied into KB root and stored as local 3,
    // never as the init slot number.
    assert_eq!(
        count(
            &main,
            "cnode_copy(CPTR_CON_NOTIF, CPTR_KB_CSPACE_ROOT, KB_CON_NOTIF_SLOT)"
        ),
        1,
        "console notif copied into KB root (wave47)"
    );
    assert_eq!(
        count(&main, "KB_SIGNAL_NOTIF.store(KB_CON_NOTIF_SLOT,"),
        1,
        "KB signal store is KB-local (wave47)"
    );
    assert_eq!(
        count(&main, "KB_SIGNAL_NOTIF.store(CPTR_CON_NOTIF,"),
        0,
        "KB signal store never init slot (wave47)"
    );
}

#[test]
fn lane7_wave47_sec_remaining_zero_sites_disposition_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");

    // Remaining zero-cspace TCBs are validation threads deleted in
    // their own validate_* scope (safe by construction).
    for tcb in [
        "CPTR_AUX_TCB_MANAGED",
        "CPTR_P7_FAST_TCB",
        "CPTR_P8_TEST_TCB",
        "CPTR_P5_TEST_TCB",
    ] {
        assert!(
            count(&main, &format!("tcb_delete({tcb})")) >= 1,
            "remaining zero-root TCB is deleted: {tcb} (wave47)"
        );
    }
    // AUX_TCB_TEST zero configure is the expected-refusal probe on a
    // running target; it must never take effect.
    assert!(
        main.contains(
            "tcb_configure(CPTR_AUX_TCB_TEST, 0x400000, 0x7000_0000_0000, 0, 0) != u64::MAX"
        ),
        "AUX test configure is refusal probe (wave47)"
    );
    assert!(
        main.contains("[init-tx] tcb configure accepted running target"),
        "AUX test configure refusal wording (wave47)"
    );

    // Long-lived threads are never deleted -- that is precisely why
    // AI/KB needed dedicated roots and the validation threads do not.
    assert_eq!(
        count(&main, "tcb_delete(CPTR_AI_TCB)"),
        0,
        "AI daemon long-lived (wave47)"
    );
    assert_eq!(
        count(&main, "tcb_delete(CPTR_KB_TCB)"),
        0,
        "KB driver long-lived (wave47)"
    );
}

#[test]
fn lane7_wave47_sec_long_lived_authority_sweep_pin() {
    // Second sweep (wave47): every other long-lived authority holder.
    // FIXED here: LLM workers (3, never deleted, `-> !`) were configured
    // with cspace 0 and inherited the llm_agent root -- self TCB WRITE,
    // registry WRITE, self endpoint RW|GRANT, scratch frame all-rights,
    // every worker TCB/notification -- although a worker only waits its
    // start notification and signals the done notification. Same
    // least-privilege class as AI/KB; severity high if a worker (which
    // runs matmul over job pointers) is compromised.
    let loader = source_pins::read_anchor("init/src/loader.rs");
    let llm = source_pins::read_anchor("llm_agent/src/main.rs");
    let types = source_pins::read_anchor("libveridian/src/types.rs");
    let consumer = source_pins::read_anchor("kernel/src/component/consumer.rs");
    let main = source_pins::read_anchor("init/src/main.rs");

    for needle in [
        "pub const CHILD_CSPACE_LLM_WORKER_CSPACE_ROOT_BASE_SLOT: u64 = 304;",
        "pub const LLM_WORKER_START_NOTIF_LOCAL_SLOT: u64 = 1;",
        "pub const LLM_WORKER_DONE_NOTIF_LOCAL_SLOT: u64 = 2;",
    ] {
        assert_eq!(
            count(&types, needle),
            1,
            "worker root const: {needle} (wave47)"
        );
    }

    // Loader builds each worker root fail-closed: retype radix 6, mint
    // start READ local 1, done WRITE local 2, root READ into agent.
    let block = window(
        &loader,
        "if safetensors_data.is_some() {",
        "let phoff = ehdr.e_phoff as usize;",
    );
    for needle in [
        "let worker_cnode_root_base = 3618 + agent_idx * 32;",
        "retype_cnode_into(worker_root_slot, 6)",
        "libveridian::types::LLM_WORKER_START_NOTIF_LOCAL_SLOT,\n                    libveridian::types::CapRights::READ.0,",
        "libveridian::types::LLM_WORKER_DONE_NOTIF_LOCAL_SLOT,\n                    libveridian::types::CapRights::WRITE.0,",
        "libveridian::types::CHILD_CSPACE_LLM_WORKER_CSPACE_ROOT_BASE_SLOT + worker,\n                    libveridian::types::CapRights::READ.0,",
        "Failed to build LLM worker cspace root",
    ] {
        assert_eq!(
            count(block, needle),
            1,
            "worker root build: {needle} (wave47)"
        );
    }

    // Agent configures workers with the dedicated root, never zero;
    // worker entry authority is exactly locals 1/2.
    assert_eq!(
        count(
            &llm,
            "CHILD_CSPACE_LLM_WORKER_CSPACE_ROOT_BASE_SLOT + worker as u64,"
        ),
        1,
        "worker configure dedicated root (wave47)"
    );
    let entry = window(
        &llm,
        "extern \"C\" fn microtensor_worker_entry() -> ! {",
        "fn process_worker_job(",
    );
    assert_eq!(
        count(entry, "LLM_WORKER_START_NOTIF_LOCAL_SLOT"),
        1,
        "worker wait local (wave47)"
    );
    assert_eq!(
        count(entry, "LLM_WORKER_DONE_NOTIF_LOCAL_SLOT"),
        1,
        "worker signal local (wave47)"
    );
    assert_eq!(
        count(entry, "CHILD_CSPACE_"),
        0,
        "worker entry names no agent slots (wave47)"
    );
    assert_eq!(
        count(&llm, "tcb_delete("),
        0,
        "LLM workers long-lived (wave47)"
    );

    // SAFE BY CONSTRUCTION -- already dedicated roots, no init inheritance:
    // registry/llm/vision via spawn_agent and virtio-blk via
    // spawn_virtio_driver each get a fresh radix-12 cnode passed as the
    // configure cspace; roottask/provider_svc (and exit/ipc components)
    // get the ADR-0005 minimal root from the component consumer.
    assert_eq!(
        count(&loader, "retype_cnode_into(cnode_slot, 12)"),
        2,
        "agent+virtio dedicated roots (wave47)"
    );
    assert_eq!(
        count(&loader, "cnode_slot,\n            arg_ptr,")
            + count(&loader, "cnode_slot,\n        arg_ptr,"),
        2,
        "agent+virtio configure roots (wave47)"
    );
    assert_eq!(
        count(&consumer, "create_minimal_root_cspace()"),
        1,
        "component minimal root (wave47)"
    );
    for call in [
        "spawn_agent(registry_data, None, 0, true)",
        "spawn_agent(agent_data, safetensors_data, 1, false)",
        "spawn_agent(agent_data, None, 2, false)",
        "spawn_virtio_driver(driver_data)",
    ] {
        assert_eq!(
            count(&main, call),
            1,
            "long-lived spawn door: {call} (wave47)"
        );
    }
}

#[test]
fn lane7_wave47_sec_grant_rights_sweep_pin() {
    // Third sweep (wave47): caps minted/copied with GRANT or WRITE
    // beyond need. Kernel facts the disposition rests on: IPC cap
    // transfer requires GRANT on the source cap
    // (resolve_ipc_send_caps) and deposits it with rights unchanged
    // (deposit_ipc_caps_transactional), and cross-CSpace Frame
    // transfer additionally requires REVOKE. So GRANT is load-bearing
    // exactly where a holder must delegate, and excess everywhere else.
    //
    // GENUINE EXCESS (fixed here):
    //   * Agent scratch frame minted 0xFFFF_FFFF (EXECUTE + every
    //     undefined bit; future rights would be silently acquired).
    //     Now RW|GRANT|REVOKE exactly -- the vision->llm frame
    //     delegation needs GRANT+REVOKE, mapping needs RW.
    //   * Echo registry cap WRITE|GRANT: echo never delegates the
    //     registry cap (it transfers its slot-3 send-only echo cap).
    //     Now WRITE only.
    //   * VirtioDevice broker policy RW+GRANT+REVOKE: every
    //     VirtioDevice syscall gates READ/WRITE and the driver never
    //     delegates the device cap. Now RW only.
    //
    // SAFE / LOAD-BEARING (pinned, not changed):
    //   * Shell VFS grant: WRITE-only badge 0, reply READ-only, no
    //     GRANT -- shell cannot re-mint or delegate (wave39/46).
    //   * Echo send-only slot 3 WRITE|GRANT: transferred to the
    //     registry at registration and redistributed on lookup;
    //     deposited rights are unchanged, so GRANT must ride along.
    //     Residual: lookup clients inherit GRANT and can re-delegate
    //     the echo endpoint -- inherent to the single-cap chain until
    //     the registry can mint attenuated copies.
    //   * Agent self endpoint: RW|GRANT at this sweep; superseded by
    //     the badge/identity sweep below (slot 3 RW only, slot 4
    //     WRITE|GRANT send-only registration mint).
    //   * Registry endpoint: WRITE for clients/virtio, RW only for
    //     the registry itself (recv + reply). Self TCB WRITE only.
    //   * provider_svc/roottask: ADR-0005 minimal root, no GRANT
    //     mints in either payload.
    let loader = source_pins::read_anchor("init/src/loader.rs");
    let main = source_pins::read_anchor("init/src/main.rs");
    let vfs_boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    let syscall = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let provider = source_pins::read_anchor("provider_svc/src/main.rs");
    let roottask = source_pins::read_anchor("roottask/src/main.rs");

    // Fixed: scratch frame exact rights, no all-bits mint in loader.
    assert_eq!(count(&loader, "        0xFFFF_FFFF,"), 0, "no all-rights mint (wave47)");
    assert_eq!(
        count(
            &loader,
            "libveridian::types::CapRights::RW.0\n            | libveridian::types::CapRights::GRANT.0\n            | libveridian::types::CapRights::REVOKE.0,"
        ),
        1,
        "scratch frame RW|GRANT|REVOKE (wave47)"
    );

    // Fixed: echo registry WRITE only; the one remaining
    // WRITE|GRANT mint in init is the send-only echo cap itself.
    assert_eq!(
        count(&main, "CAP_RIGHT_WRITE | CAP_RIGHT_GRANT"),
        1,
        "only echo send-only keeps WRITE|GRANT (wave47)"
    );
    let echo = window(
        &main,
        "// Slot 1: Registry Send-Only",
        "// Slot 3: Echo endpoint transferable",
    );
    assert_eq!(
        count(echo, "CAP_RIGHT_GRANT"),
        0,
        "echo registry/full slots carry no GRANT mint (wave47)"
    );

    // Fixed: virtio broker policy RW only.
    assert_eq!(
        count(
            &syscall,
            "let rights = CapRights::READ | CapRights::WRITE;"
        ),
        1,
        "virtio device policy RW (wave47)"
    );
    assert_eq!(
        count(&syscall, "RW+GRANT+REVOKE"),
        0,
        "virtio excess policy spelling gone (wave47)"
    );

    // Safe: shell VFS rights are single-bit WRITE / READ, badge 0.
    assert_eq!(
        count(&vfs_boot, "pub const VFS_SHELL_GRANT_RIGHTS: u32 = 1 << 1;"),
        1,
        "shell VFS send WRITE-only (wave47)"
    );
    assert_eq!(
        count(&vfs_boot, "pub const VFS_SHELL_REPLY_RIGHTS: u32 = 1 << 0;"),
        1,
        "shell VFS reply READ-only (wave47)"
    );

    // Load-bearing: agent self-endpoint send mint WRITE|GRANT
    // (registration transfer; badge sweep below), registry WRITE
    // for clients / RW for registry, self TCB WRITE only.
    assert_eq!(
        count(
            &loader,
            "libveridian::types::CapRights::WRITE.0 | libveridian::types::CapRights::GRANT.0,"
        ),
        1,
        "agent self-endpoint send mint WRITE|GRANT (wave47)"
    );
    assert_eq!(
        count(&loader, "let registry_rights = libveridian::types::CapRights::WRITE.0;"),
        1,
        "virtio registry WRITE (wave47)"
    );
    assert_eq!(
        count(
            &loader,
            "libveridian::types::CapRights::RW.0\n    } else {\n        libveridian::types::CapRights::WRITE.0"
        ),
        1,
        "registry RW / clients WRITE (wave47)"
    );

    // Safe: component payloads mint no GRANT authority.
    assert_eq!(count(&provider, "GRANT"), 0, "provider no GRANT (wave47)");
    assert_eq!(count(&roottask, "GRANT"), 0, "roottask no GRANT (wave47)");
}

#[test]
fn lane7_wave47_sec_badge_identity_sweep_pin() {
    // Fourth sweep (wave47): endpoint badges distinguishing clients.
    //
    // GENUINE IMPERSONATION (fixed here), two legs:
    //   1. Registry name hijack: every registry client (registry,
    //      llm, vision, virtio) held the registry endpoint minted
    //      badge 0, and both registry implementations replaced a
    //      name binding on any re-registration. A compromised
    //      vision/virtio could re-register "llm_agent" to its own
    //      endpoint and redirect every later lookup. Now the loader
    //      mints per-client badges (agent_idx + 1; virtio idx 3 -> 4;
    //      echo badge 1 in the separate test-registry namespace),
    //      both registries record the registering badge as owner,
    //      and only that badge may replace the binding (registry.elf
    //      NOT_OWNER status 5; test payload silently keeps the live
    //      binding). Behaviour pinned in service_registry_tests
    //      foreign_badge_cannot_hijack_registered_name.
    //   2. Service-endpoint receive theft: llm registered its RW|GRANT
    //      self endpoint; IPC deposit clones rights unchanged, so
    //      lookup clients held READ on the llm endpoint -- they could
    //      receive/steal requests addressed to llm and reply
    //      impersonating it. Now slot 3 is RW with no GRANT (never
    //      leaves the agent) and the loader provisions slot 4
    //      WRITE|GRANT send-only for registration, mirroring echo.
    //
    // SAFE BY CONSTRUCTION (pinned, not changed):
    //   * Shell VFS badge 0: the shell is the ONLY holder of the
    //     WRITE-only request cap (no GRANT, cannot delegate) and of
    //     the READ-only reply cap; the server holds the mirror pair.
    //     Identity rests on sole cap possession, not the badge, and
    //     reply confusion needs a second holder that cannot exist
    //     without a new mint. A second VFS client must get a
    //     distinct badge + per-client reply endpoint before grant.
    //   * Echo / agent send-only inherited GRANT: lookup clients can
    //     re-delegate SEND access only; WRITE-only caps cannot
    //     receive, so they cannot steal requests or impersonate the
    //     service. Residual is send-access proliferation, inherent
    //     to the single-cap chain until the registry can mint
    //     attenuated copies.
    //   * Send-cap badge 0: one shared send mint cannot distinguish
    //     lookup clients to the service; caller identity is not
    //     claimed from it.
    let loader = source_pins::read_anchor("init/src/loader.rs");
    let main = source_pins::read_anchor("init/src/main.rs");
    let types = source_pins::read_anchor("libveridian/src/types.rs");
    let llm = source_pins::read_anchor("llm_agent/src/main.rs");
    let table = source_pins::read_anchor("registry/src/table.rs");
    let registry = source_pins::read_anchor("registry/src/main.rs");
    let regsrv = source_pins::read_anchor("init/src/registry_srv.rs");

    // Per-client registry badges, never badge 0 for a client.
    assert_eq!(count(&loader, "agent_idx + 1,"), 1, "agent registry badge (wave47)");
    assert_eq!(
        count(&loader, "VIRTIO_DRIVER_AGENT_IDX + 1,"),
        1,
        "virtio registry badge (wave47)"
    );
    // Echo badge 1 in the test-registry mint window.
    let echo_reg = window(&main, "// Slot 1: Registry Send-Only", "// Slot 2: Echo Full Endpoint");
    assert!(echo_reg.contains("CAP_RIGHT_WRITE,\n        1,"), "echo registry badge 1 (wave47)");

    // Owner-checked replace in both registry implementations.
    assert_eq!(count(&table, "RegisterOutcome::NotOwner"), 1, "table owner check (wave47)");
    assert_eq!(
        count(&registry, "registry.register(req.name.into_words(), cap_cptr, out.badge)"),
        1,
        "registry passes sender badge (wave47)"
    );
    assert_eq!(count(&registry, "status = 5"), 1, "NOT_OWNER status (wave47)");
    assert_eq!(count(&regsrv, "RECV_BADGE_OFFSET: usize = 24"), 1, "payload badge offset (wave47)");
    assert_eq!(
        count(&regsrv, "registry_srv_load_indexed_u64(owners_ptr, existing) == sender_badge"),
        1,
        "payload owner-checked replace (wave47)"
    );

    // Send-only registration slot; RW self endpoint carries no GRANT.
    assert_eq!(
        count(&types, "pub const CHILD_CSPACE_SELF_ENDPOINT_SEND_SLOT: u64 = 4;"),
        1,
        "send slot canon (wave47)"
    );
    assert_eq!(
        count(&loader, "CHILD_CSPACE_SELF_ENDPOINT_SEND_SLOT"),
        1,
        "loader provisions send slot (wave47)"
    );
    assert_eq!(
        count(&llm, "object_ref: CHILD_CSPACE_SELF_ENDPOINT_SEND_SLOT,"),
        1,
        "llm registers send-only cap (wave47)"
    );
    assert_eq!(
        count(&llm, "object_ref: CHILD_CSPACE_SELF_ENDPOINT_SLOT,"),
        0,
        "llm never registers RW self endpoint (wave47)"
    );
    let self_ep = window(
        &loader,
        "// 3. Self Endpoint",
        "// 3b. Send-only self-endpoint mint",
    );
    assert_eq!(count(self_ep, "CapRights::GRANT"), 0, "self endpoint mint has no GRANT (wave47)");
    assert!(self_ep.contains("CapRights::RW.0,"), "self endpoint RW only (wave47)");
}
