// FORCE REBUILD LINKER SCRIPT
#![no_std]
#![no_main]

use core::panic::PanicInfo;

// -- Syscall ABI (from shared crate) --
#[allow(dead_code)]
mod runtime;

use libveridian::types::*;
use runtime::*;
use veridian_shared::slot_layout::{
    BOOTCHECK_FRAME_UNTYPED_SLOT, BOOTCHECK_INTERRUPT_SLOT, BOOTCHECK_IOPORT_SLOT,
    BOOTCHECK_MMIO_RESERVED_SLOT, BOOTCHECK_POLICY_SLOT, BOOTCHECK_R01B3_MODE_SLOT,
    BOOTCHECK_READY_SLOT, BOOTCHECK_REGISTRY_AGENT_TCB_SLOT,
    BOOTCHECK_REGISTRY_ENDPOINT_SLOT,
};
use veridian_shared::syscall_abi::*;

mod loader;
mod pm_delegation;
mod tar;

/// F-22-11 mutation fixture (Phase 22.4a): set DF in user space, then
/// issue SYS_PRINT — a `copy_from_user` path implemented with
/// `rep movsb`. With IA32_FMASK masking DF (plus `cld` at syscall
/// entry) the kernel copy runs forward and the token prints intact;
/// pre-fix the copy reads *backwards* below `ptr` and the token
/// garbles — and kernel-stack memory below the destination buffer is
/// corrupted. `cld` restores DF for the rest of init.
#[cfg(feature = "r22-df-gate")]
fn df_gate_probe() {
    // Direct flag readback: std; pushfq shows whether DF actually set.
    let flags_after_std: u64;
    unsafe {
        core::arch::asm!(
            "std",
            "pushfq",
            "pop rax",
            "cld",
            out("rax") flags_after_std,
        );
    }
    if flags_after_std & 0x400 != 0 {
        print("[init] R22-DF-USER-DF1\n");
    } else {
        print("[init] R22-DF-USER-DF0\n");
    }
    unsafe { core::arch::asm!("std", options(nomem, nostack)) };
    print("[init] R22-DF-GATE-F22-OK\n");
    unsafe { core::arch::asm!("cld", options(nomem, nostack)) };
}

/// Track U wave-a-c3 (map §6): the evidence gauntlet now lives in the
/// `bootcheck` domain — init delegates the bootstrap authority the moved
/// legs consume by minting its own masters into the child's root CNode at
/// the same slot numbers (`slot_layout::BOOTCHECK_*`). The mints ride the
/// child-root cap `spawn_driver_domain` left in init's root; with no
/// `bootcheck.elf` staged in this initramfs every mint is a silent no-op.
/// `r01b3` carries the R01B3 route marker the gauntlet's mode arm reads.
fn provision_bootcheck_authority(r01b3: bool) {
    let Some(spec) = crate::loader::DRIVER_DOMAINS
        .iter()
        .find(|spec| spec.elf_name == "bootcheck.elf")
    else {
        return;
    };
    for (src, dst) in [
        (CSPACE_IOPORT_SLOT, BOOTCHECK_IOPORT_SLOT),
        (CSPACE_INTERRUPT_SLOT, BOOTCHECK_INTERRUPT_SLOT),
        (
            veridian_shared::slot_layout::BOOTSTRAP_ROOT_MMIO_RESERVED_SLOT,
            BOOTCHECK_MMIO_RESERVED_SLOT,
        ),
        (CPTR_FRAME_UNTYPED, BOOTCHECK_FRAME_UNTYPED_SLOT),
        (CPTR_POLICY_CAP, BOOTCHECK_POLICY_SLOT),
        // A-c5: the reg-doomed probe's authority — init's registry
        // endpoint and the registry agent's managed TCB (agent idx 0,
        // `AGENT_TCB_SLOT`). Unconditional like the masters: an absent
        // registry.elf leaves the endpoint unserved and the moved
        // probe prints its `SKIP (registry unreachable)` marker.
        (
            crate::runtime::CPTR_REGISTRY_ENDPOINT,
            BOOTCHECK_REGISTRY_ENDPOINT_SLOT,
        ),
        (
            crate::loader::AGENT_TCB_SLOT,
            BOOTCHECK_REGISTRY_AGENT_TCB_SLOT,
        ),
    ] {
        // Silent: with no `bootcheck.elf` staged the child-root slot is
        // empty and every mint fails — no marker, no evidence lane sees
        // a stray line (WAVE-A-C3.md documents the skip).
        let _ = cnode_mint(src, spec.cnode_slot, dst, CapRights::ALL.0, 0);
    }
    if r01b3 {
        let _ = cnode_mint(
            spec.cnode_slot,
            spec.cnode_slot,
            BOOTCHECK_R01B3_MODE_SLOT,
            CapRights::ALL.0,
            0,
        );
    }
    // A-c4: the pending choreo program — per-arm cap bundles land as
    // copies/moves at the same slot numbers, then the doorbell fires
    // the arm/variant mask. Still pre-READY; a bare mask reads as a
    // silent no-op when no hook recorded a bit.
    crate::loader::deliver_bootcheck_choreo(spec.cnode_slot, spec.untyped_source);
}

/// Track U wave-a-c3: the provisioning-complete sentinel — minted only
/// after `arm_spawn_door` so bootcheck's gauntlet never outruns the boot
/// it is meant to check (spawn -> provision -> arm -> gauntlet).
fn signal_bootcheck_ready() {
    if let Some(spec) = crate::loader::DRIVER_DOMAINS
        .iter()
        .find(|spec| spec.elf_name == "bootcheck.elf")
    {
        let _ = cnode_mint(
            spec.cnode_slot,
            spec.cnode_slot,
            BOOTCHECK_READY_SLOT,
            CapRights::ALL.0,
            0,
        );
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start(initramfs_ptr: *const u8, initramfs_size: usize) -> ! {
    #[cfg(feature = "r22-df-gate")]
    df_gate_probe();
    let tid = thread_id();
    if tid == u64::MAX {
        print("[init] failed to query thread id\n");
        loop {
            yield_now();
        }
    }

    let arg0 = thread_arg0();
    if arg0 == u64::MAX {
        print("[init] failed to query thread arg0\n");
        loop {
            yield_now();
        }
    }

    // Kernel bootstrap role: 0 = rx, 1 = tx — the kernel still spawns the
    // arg0 == 0/2 threads, but the evidence roles (receiver / r01c2
    // worker / sender gauntlet) live in the bootcheck domain since
    // wave-a-c3; init's extra threads idle.
    if arg0 == 0 || arg0 == 2 {
        loop {
            yield_now();
        }
    } else if arg0 == 1 || arg0 == 3 {
        if initramfs_size > 0 {
            print("[init] Initramfs loaded successfully at ring 3!\n");

            // Create the Registry Endpoint
            if crate::runtime::retype_endpoint(crate::runtime::CPTR_REGISTRY_ENDPOINT) == u64::MAX {
                print("[init] Failed to allocate Registry Endpoint\n");
                loop {
                    yield_now();
                }
            }

            let archive = tar::TarArchive::new(initramfs_ptr, initramfs_size);

            // 1. Spawn Registry Server (agent_idx = 0, kind = Registry)
            if let Some(registry_data) = archive.find_file("registry.elf") {
                if registry_data.len() >= 4
                    && registry_data[0] == 0x7F
                    && registry_data[1] == b'E'
                    && registry_data[2] == b'L'
                    && registry_data[3] == b'F'
                {
                    print("[init] Found and spawning 'registry.elf' (Naming Server)...\n");
                    crate::loader::spawn_agent(
                        registry_data,
                        crate::loader::AgentKind::Registry,
                        None,
                        0,
                    );

                    // A-c5: the Phase-11.4 (C1) doomed-probe block
                    // moved to the bootcheck gauntlet
                    // (`validate_registry_reply_failure`) — it now
                    // consumes the minted endpoint/agent-TCB copies
                    // delivered by `provision_bootcheck_authority`.
                } else {
                    print("[init] Validation FAIL: Invalid 'registry.elf'.\n");
                }
            } else {
                print("[init] File 'registry.elf' not found in initramfs.\n");
            }

            // 2. Spawn LLM Agent (agent_idx = 1, kind = Llm)
            let safetensors_data = archive.find_file("dummy.safetensors");

            if let Some(agent_data) = archive.find_file("llm_agent.elf") {
                if agent_data.len() >= 4
                    && agent_data[0] == 0x7F
                    && agent_data[1] == b'E'
                    && agent_data[2] == b'L'
                    && agent_data[3] == b'F'
                {
                    print("[init] Found and spawning 'llm_agent.elf'...\n");
                    crate::loader::spawn_agent(
                        agent_data,
                        crate::loader::AgentKind::Llm,
                        safetensors_data,
                        1,
                    );
                } else {
                    print("[init] Validation FAIL: Invalid 'llm_agent.elf'.\n");
                }
            } else {
                print("[init] File 'llm_agent.elf' not found in initramfs.\n");
            }

            // 3. Spawn Vision Agent (agent_idx = 2, kind = Vision)
            if let Some(agent_data) = archive.find_file("vision_agent.elf") {
                if agent_data.len() >= 4
                    && agent_data[0] == 0x7F
                    && agent_data[1] == b'E'
                    && agent_data[2] == b'L'
                    && agent_data[3] == b'F'
                {
                    print("[init] Found and spawning 'vision_agent.elf'...\n");
                    crate::loader::spawn_agent(
                        agent_data,
                        crate::loader::AgentKind::Vision,
                        None,
                        2,
                    );
                } else {
                    print("[init] Validation FAIL: Invalid 'vision_agent.elf'.\n");
                }
            } else {
                print("[init] File 'vision_agent.elf' not found in initramfs.\n");
            }

            // 4. Spawn the ring-3 virtio-blk driver ONLY when its ELF was
            //    staged into this profile's initramfs (G3 runs). Absent file
            //    keeps every other boot marker-free.
            //
            //    P26-R8: when a DRIVER_DOMAINS spec claims this ELF the
            //    domain spec wins — the claim path delivers the device,
            //    so the legacy SYS_VIRTIO_BIND spawn is suppressed for
            //    it. Conditional on spec-collision only: profiles that
            //    stage the ELF without a spec keep this legacy spawn.
            if let Some(driver_data) = archive.find_file("virtio_blk_driver.elf") {
                let magic_ok = driver_data.len() >= 4
                    && driver_data[0] == 0x7F
                    && driver_data[1] == b'E'
                    && driver_data[2] == b'L'
                    && driver_data[3] == b'F';
                if magic_ok {
                    if crate::loader::spec_claims_elf("virtio_blk_driver.elf") {
                        print(
                            "[init] 'virtio_blk_driver.elf' claimed by a DRIVER_DOMAINS spec — legacy spawn suppressed (P26-R8)\n",
                        );
                    } else {
                        print(
                            "[init] Found and spawning 'virtio_blk_driver.elf' (ring-3 virtio-blk)...\n",
                        );
                        crate::loader::spawn_virtio_driver(driver_data);
                    }
                } else {
                    print("[init] Validation FAIL: Invalid 'virtio_blk_driver.elf'.\n");
                }
            }

            // ADR-0009 (PLAN-PHASE10 10.6): the separate VFS server agent —
            // present only in storage-profile initramfs images.
            // 28.5: vfs runs as an ordinary DRIVER_DOMAINS entry on the
            // milestone profile; the staged-spawn choreography and the
            // deferred-spawn coupling are retired. The direct spawn
            // below is the agent-profile fallback (mailbox transport
            // retained, DQ-28-3a).
            let vfs_elf: Option<&[u8]> = match archive.find_file("vfs_server.elf") {
                Some(vfs_data) => {
                    let magic_ok = vfs_data.len() >= 4
                        && vfs_data[0] == 0x7F
                        && vfs_data[1] == b'E'
                        && vfs_data[2] == b'L'
                        && vfs_data[3] == b'F';
                    if magic_ok {
                        // 28.1 (P28-R5 / DQ-28-1): a `DRIVER_DOMAINS`
                        // spec claims 'vfs_server.elf' — the domain loop
                        // below spawns it claims-free — so the
                        // spawn_agent door suppresses like the vblk
                        // legacy path (P26-R8).
                        if crate::loader::spec_claims_elf("vfs_server.elf") {
                            print(
                                "[init] 'vfs_server.elf' claimed by a DRIVER_DOMAINS spec — agent spawn suppressed (P26-R8)\n",
                            );
                            None
                        } else {
                            Some(vfs_data)
                        }
                    } else {
                        print("[init] Validation FAIL: Invalid 'vfs_server.elf'.\n");
                        None
                    }
                }
                None => {
                    print("[init] File 'vfs_server.elf' not found in initramfs.\n");
                    None
                }
            };

            // 6. R0.8 Phase 24.5a: declarative driver domains — each
            //    staged ELF spawns with its declared device requests
            //    resolved against the published inventory and claimed
            //    into its root CNode, and a read-only DDENV delivered at
            //    DDENV_MAP_VADDR via the initial arg0. Absent ELF =
            //    domain skipped (per-initramfs profile).
            for spec in crate::loader::DRIVER_DOMAINS {
                if crate::loader::optional_device_absent(spec) {
                    continue;
                }
                if let Some(domain_data) = archive.find_file(spec.elf_name) {
                    let magic_ok = domain_data.len() >= 4
                        && domain_data[0] == 0x7F
                        && domain_data[1] == b'E'
                        && domain_data[2] == b'L'
                        && domain_data[3] == b'F';
                    if magic_ok {
                        // 24.6b: a successful spawn may carry a
                        // choreography (revoke/re-claim evidence) —
                        // `start_domain_choreo` no-ops for specs
                        // without a sync channel.
                        let mut boot_tid = 0u64;
                        if crate::loader::spawn_driver_domain(
                            domain_data,
                            spec,
                            &mut boot_tid,
                            None,
                            Some(&archive),
                        ) {
                            crate::loader::start_domain_choreo(spec);
                            // F-INIT-1-4: the domain's entry tid joins
                            // the door's tid→name map under its declared
                            // service name — the RUN/KILL/BUDGET gate
                            // admits only the pm-designated class.
                            crate::pm_delegation::record_boot_domain(
                                boot_tid,
                                spec.service
                                    .as_ref()
                                    .map(|s| s.name)
                                    .unwrap_or(spec.elf_name),
                            );
                            // U.5 (R-U-6): init's spawn records become
                            // the process table — boot domains record
                            // the same shape pool programs do. C-pm:
                            // the table itself lives in pm now; this
                            // writes the delegation-pack seed row.
                            pm_delegation::record_proc(
                                spec.elf_name,
                                spec.stage_span.base,
                            );
                        } else {
                            // e2e-platform: a refused spawn is a
                            // typed verdict, not a silent skip -- the
                            // [loader] denial immediately above
                            // carries the reason.
                            print("[init] domain '");
                            print(spec.elf_name);
                            print("' spawn refused (see [loader] reason)\n");
                        }
                    } else {
                        print("[init] Validation FAIL: invalid driver-domain ELF '");
                        print(spec.elf_name);
                        print("'.\n");
                    }
                }
            }

            // vfs_server agent-profile fallback — reached only when no
            // DRIVER_DOMAINS spec claims the ELF (the domain loop above
            // already spawned it claims-free otherwise). Under a broken
            // claim path this still runs and the server's `blk` lookup
            // fails honestly on the serial log.
            if let Some(vfs_data) = vfs_elf {
                print("[init] Found and spawning 'vfs_server.elf' (VFS server)...\n");
                crate::loader::spawn_agent(
                    vfs_data,
                    crate::loader::AgentKind::VfsServer,
                    None,
                    3,
                );
            }

            // C-pm: the process-manager domain — init's LAST bootstrap
            //    spawn. Every boot spawn path has settled by here, so
            //    the proc/tid seeds are complete; `spawn_pm` spawns pm
            //    claims-free (+grant_untyped: the delegated mint
            //    chain), moves the delegation pack frames into pm's
            //    root, then mints the registry endpoint LAST — the
            //    ready sentinel pm spins on before mounting the pack.
            pm_delegation::spawn_pm(&archive);
        } else {
            print("[init] WARNING: No initramfs provided to init process.\n");
        }

        // Track U wave-a-c3: delegate the evidence authority to the
        // bootcheck domain — mints land before the door arms; the ready
        // sentinel lands after, so its gauntlet sees spawn -> provision
        // -> arm ordering exactly like the in-init gauntlet did.
        provision_bootcheck_authority(arg0 == 3);

        // C-pm: the spawn door itself moved to the pm domain — init
        //    no longer arms a door thread; the `pm` service answers
        //    the wire from pm's own spaces. init's main thread now
        //    idles as the pm watch (below).

        signal_bootcheck_ready();

        // pm-failure-domain: init's idle loop is now the pm watch —
        // same yield spin, plus one ADR-0013 exit-status poll per
        // pass on pm's bound-TCB cap. A terminal pm (panic→Faulted
        // park, kill, kernel teardown) is reported loudly, its thread
        // deleted so the registry's janitor probe proves the death,
        // and the `pm` lease tombstoned via OP_NOTIFY_EXIT — a dead
        // door fails LOOKUPs clean instead of minting wedging caps.
        pm_delegation::watch_pm();
    } else {
        print("[init] unknown role\n");
        loop {
            yield_now();
        }
    }
}

fn print_u64(mut val: u64) {
    if val == 0 {
        print("0");
        return;
    }
    let mut buf = [0u8; 20];
    let mut idx = 20;
    while val > 0 {
        idx -= 1;
        buf[idx] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    if let Ok(s) = core::str::from_utf8(&buf[idx..]) {
        print(s);
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // F-INIT-1-6: the silent `loop {}` burned the CPU and carried no
    // marker — emit the panic payload on SYS_PRINT (allocation-free,
    // lock-free) then halt on the yield-spin recovery shape (still a
    // halt: never returns, makes no progress).
    print("[init] PANIC");
    if let Some(loc) = info.location() {
        print(" ");
        print(loc.file());
        print(":");
        print_u64(loc.line() as u64);
        print(":");
        print_u64(loc.column() as u64);
    }
    if let Some(msg) = info.payload().downcast_ref::<&'static str>() {
        print(" ");
        print(msg);
    }
    print("\n");
    recovery_spin()
}
// force rebuild 2
