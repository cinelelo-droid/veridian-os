//! Guest VFS server boot wiring: task-table entry, minimal cap grant,
//! fail-closed fallback decision for shell `ls`/`cat` dispatch.
//!
//! Pure `core`-only logic with no guest dependencies so host tests can pin
//! it via `#[path]` import (same pattern as `shell_filecmds.rs`). The guest
//! executor lives in `main.rs` (`boot_vfs_server`, boot section only) and
//! drives this plan with real syscall outcomes; this module owns the slot
//! numbers, the step order, and the routing decision.
//!
//! # Why the guest shell still prints the conditional notice today
//!
//! Audit at `dc9c8f4b7` found no wireable guest server path. The blockers
//! below are the exact seam: the boot executor runs every step that can run
//! today and stops at `ConstructServer`, where the state machine drops to
//! `Fallback` and [`route`] stays `Conditional` — the guest shell keeps
//! printing today's explicit "VFS unavailable" notice through
//! `shell_filecmds::write_conditional`. Never silent fake success.
//!
//! * **B1 — server construction unavailable in the init link.**
//!   `init/Cargo.toml` depends only on `veridian-shared` + `libveridian`;
//!   `veridian-vfs-core` is not a dependency, so guest code cannot name
//!   `VfsServer` at all. Even with the dep added, `VfsServer::new()`
//!   heap-boxes six tables (`crates/veridian-vfs-core/src/server.rs`,
//!   `VfsServer::new`) and `FsPool::new()` boxes its pool, while the init
//!   binary never initializes the libveridian heap: `init_heap`
//!   (`libveridian/src/allocator.rs`) is called by `llm_agent` and
//!   `vision_agent` only. First allocation would hit the alloc-error
//!   handler and panic. Fix: add the dep (Cargo.toml, outside this lane's
//!   owned files) and carve/init a heap window in init boot.
//! * **B2 — no guest IPC transport.** The only `VfsTransport` impls are
//!   `InProcessVfsTransport` (same address space; `PathRef`/`BufferRef`
//!   pointers interpreted by `MockUserMemory`), `BlockVfsTransport`
//!   (client-side sector reader), and the mock. Syscall IPC in init moves
//!   at most 8 words per send (`runtime::send_words` rejects more) and
//!   there is no remote-memory copy in the ABI init uses, so typed
//!   request structs carrying raw pointers cannot cross from the shell
//!   thread's address space to a server thread. Fix: a wire transport
//!   (chunked words or a shared VFS frame) plus its server-side loop.
//! * **B3 — shell cannot observe init readiness.** The shell payload runs
//!   in its own vspace/cspace with only its shmem frame, code, and rodata
//!   mapped (`validate_console_and_shell` in `main.rs`); init statics are
//!   not visible to it. A readiness flag must travel via a cap probe on
//!   [`SHELL_VFS_ENDPOINT_SLOT`] or a shared frame, and `execute_command`
//!   must consult it — a shell-side change outside this lane's boot-only
//!   scope. [`route`] is the pinned decision that change will call.
//! * **B4 — shell lifetime.** `validate_console_and_shell` deletes the
//!   shell TCB and revokes its cspace during cleanup, so granting the
//!   endpoint into the shell cspace only becomes meaningful once the
//!   shell is a long-lived production task (integrator decision).
//!
//! The orchestration allowance below covers the pending guest bindings
//! (spawn + grant executor steps past the seam), mirroring
//! `shell_filecmds.rs`.
#![allow(dead_code)]

/// Init root-cspace slot for the VFS server thread TCB. Server thread
/// follows the keyboard-driver pattern: same vspace/cspace as init, so no
/// code-frame payload copy is needed. 2100 sits clear of the shell block
/// (2000..=2093: TCB/cspace/notif/shmem-frame + code/rodata bases in
/// `main.rs`) and of every other root slot in `runtime.rs`.
pub const CPTR_VFS_TCB: u64 = 2100;
/// Init root-cspace slot for the VFS service endpoint the server thread
/// receives on.
pub const CPTR_VFS_ENDPOINT: u64 = 2101;

/// Shell-cspace slot receiving the minted VFS endpoint cap. The shell
/// cspace is radix 6 (slots 0..=63); in use today: 0 = self copy,
/// 10 = wait notification, 11 = signal notification (the `runtime.rs`
/// `CHILD_SRV_*` pair). 12 is the first free slot. Named without the
/// `CHILD_CSPACE_` prefix deliberately: that namespace is the loader
/// agent canon in `libveridian/src/types.rs`, enforced by
/// `tools/check-cspace-slots.sh`; like the echo service slots in
/// `runtime.rs`, this legacy-child slot is single-sourced here and used
/// symbolically on both sides.
pub const SHELL_VFS_ENDPOINT_SLOT: u64 = 12;

/// ProcessId the shell presents as a VFS client once the transport lands
/// (matches the client pid in the r01a `ShellFs` host stack).
pub const VFS_CLIENT_PID: u64 = 1;
/// `FsDriverId` of the single in-memory mock driver (matches the r01a
/// `ShellFs` host stack).
pub const VFS_DRIVER_ID: u64 = 10;
/// Mount point of that driver.
pub const VFS_MOUNT_PATH: &[u8] = b"/";

/// Rights on the endpoint cap minted into the shell cspace: send-only
/// (clients send requests; replies return on the same endpoint pair via
/// the kernel's sender/receiver rendezvous). Value mirrors
/// `CAP_RIGHT_WRITE` in `shared/src/syscall_abi.rs` — the machine-checked
/// equality pin lives in the r01a wiring tests; the guest executor passes
/// the shared constant itself.
pub const VFS_SHELL_GRANT_RIGHTS: u32 = 1 << 1;

/// B1 seam flag: the init link cannot construct a `VfsServer` today
/// (no `veridian-vfs-core` dependency; heap never initialized).
pub const GUEST_SERVER_CONSTRUCTIBLE: bool = false;
/// B2 seam flag: no guest IPC `VfsTransport` exists today.
pub const GUEST_TRANSPORT_PRESENT: bool = false;

/// One step of the VFS boot plan, in execution order ([`PLAN`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Retype `CPTR_VFS_ENDPOINT` in the init root cspace.
    RetypeEndpoint,
    /// Construct and configure the server (namespace bind, driver
    /// registration, mount, shell credentials). **Seam B1.**
    ConstructServer,
    /// Spawn the server thread (keyboard-driver pattern: inherits init
    /// vspace/cspace, blocks receiving on `CPTR_VFS_ENDPOINT`).
    SpawnTask,
    /// Mint a send-only endpoint cap into the shell cspace at
    /// `SHELL_VFS_ENDPOINT_SLOT` with `VFS_SHELL_GRANT_RIGHTS`.
    GrantShellCap,
    /// Publish readiness. Only now may dispatch route to the server.
    MarkReady,
}

/// The full boot plan. Order is load-bearing: caps are granted only into
/// a running task, and readiness is published last.
pub const PLAN: [Step; 5] = [
    Step::RetypeEndpoint,
    Step::ConstructServer,
    Step::SpawnTask,
    Step::GrantShellCap,
    Step::MarkReady,
];

/// Outcome of one executor step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
    /// Step completed.
    Ok,
    /// Step attempted and failed (syscall error).
    Failed,
    /// Step cannot run on this build: a documented seam (B1/B2) blocks
    /// it before any attempt. Treated exactly like `Failed` by the state
    /// machine — the plan stops, fallback engages.
    SeamBlocked,
}

/// Boot state machine. `Fallback(step)` records the step that stopped
/// the plan; it is terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootState {
    Unwired,
    EndpointReady,
    ServerConstructed,
    TaskRunning,
    CapGranted,
    Ready,
    Fallback(Step),
}

/// Advance the machine by one step outcome. Fail-closed: any non-`Ok`
/// outcome, any out-of-order `Ok`, and any step attempted from
/// `Fallback` yields `Fallback(step)` (from `Fallback`, the original
/// stopping step is preserved).
pub fn advance(state: BootState, step: Step, outcome: StepOutcome) -> BootState {
    if let BootState::Fallback(first) = state {
        return BootState::Fallback(first);
    }
    if outcome != StepOutcome::Ok {
        return BootState::Fallback(step);
    }
    match (state, step) {
        (BootState::Unwired, Step::RetypeEndpoint) => BootState::EndpointReady,
        (BootState::EndpointReady, Step::ConstructServer) => BootState::ServerConstructed,
        (BootState::ServerConstructed, Step::SpawnTask) => BootState::TaskRunning,
        (BootState::TaskRunning, Step::GrantShellCap) => BootState::CapGranted,
        (BootState::CapGranted, Step::MarkReady) => BootState::Ready,
        _ => BootState::Fallback(step),
    }
}

/// Where a shell file command routes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Hand the command to the VFS server over the guest transport.
    Server,
    /// Print today's explicit conditional notice; never fake output.
    Conditional,
}

/// Routing decision: `Server` only from `Ready` with a guest transport
/// present. Every other state — including every `Fallback` — routes
/// `Conditional`.
pub fn route(state: BootState, transport_present: bool) -> Route {
    if state == BootState::Ready && transport_present {
        Route::Server
    } else {
        Route::Conditional
    }
}

/// Routing decision for the current guest build (seam flags above).
pub fn guest_route(state: BootState) -> Route {
    route(state, GUEST_TRANSPORT_PRESENT)
}
