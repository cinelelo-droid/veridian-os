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
//! today and stops at `SpawnTask`, where the state machine drops to
//! `Fallback` and [`route`] stays `Conditional` — the guest shell keeps
//! printing today's explicit "VFS unavailable" notice through
//! `shell_filecmds::write_conditional`. Never silent fake success.
//! (B1 cleared: the server is now constructed and configured in guest
//! boot; only the transport-backed steps past it remain blocked.)
//!
//! * **B1 — CLEARED: server construction in the init link.**
//!   `init/Cargo.toml` now depends on `veridian-vfs-proto` (the
//!   `crates/veridian-vfs-core` crate, in the form the workspace uses
//!   everywhere), and init boot initializes the libveridian heap before
//!   construction (`init_heap_once` in `main.rs`, same call shape as
//!   `llm_agent` / `vision_agent`; backing is init's own static `.bss`
//!   window, `INIT_HEAP_SIZE` in `runtime.rs`, instead of a loader
//!   grant). `VfsServer::new()` heap-boxes six tables (measured 198440 B
//!   of boxed pointees) — construction plus the host-stack configure
//!   sequence (namespace, driver, mount, shell credentials) compiles
//!   and links for `x86_64-unknown-none`. The server drops at the end
//!   of the construction step until B2 gives it a task to serve on.
//! * **B2 — no guest IPC transport.** The only `VfsTransport` impls are
//!   `InProcessVfsTransport` (same address space; `PathRef`/`BufferRef`
//!   pointers interpreted by `MockUserMemory`), `BlockVfsTransport`
//!   (client-side sector reader), and the mock. Syscall IPC in init moves
//!   at most 8 words per send (`runtime::send_words` rejects more) and
//!   there is no remote-memory copy in the ABI init uses, so typed
//!   request structs carrying raw pointers cannot cross from the shell
//!   thread's address space to a server thread. Fix: a wire transport
//!   (chunked words or a shared VFS frame) plus its server-side loop.
//!   Landed core (Lane 1, wave-7): `veridian_vfs_proto::wire_codec`
//!   pure encode/decode of requests as <=8-word frames with chunked
//!   inline path bytes and scalar handle/opcode fields — no syscall,
//!   no guest wiring, no transport impl yet, so
//!   `GUEST_TRANSPORT_PRESENT` stays `false` until that transport and
//!   the server-side loop land.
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

/// Shell-cspace slot receiving the minted reply endpoint cap (wave36
/// reply door). Same single-source carve-out as the endpoint slot
/// above: no `CHILD_CSPACE_` prefix, and `tools/check-cspace-slots.sh`
/// untouched. 13 is the next free shell slot after 12 (occupied in
/// the radix-6 shell cspace: 0 self, 10/11 `CHILD_SRV_*` pair, 12
/// above). The shell receives multi-word replies here via plain
/// `SYS_RECV`: a `SYS_CALL` reply carries only word0 + label, which
/// cannot return a full wire frame, so replies need their own
/// endpoint. Granting this cap stays with the later wave that lands
/// the server entry loop; `GrantShellCap` remains `SeamBlocked`.
pub const SHELL_VFS_REPLY_SLOT: u64 = 13;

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

/// B1 seam flag: the init link constructs and configures a `VfsServer`
/// in boot (dependency linked; heap initialized before construction).
/// Flipped only after `cargo check` and a linked release build for
/// `x86_64-unknown-none` both passed with the construction call site.
pub const GUEST_SERVER_CONSTRUCTIBLE: bool = true;
/// B2 seam flag: no guest IPC `VfsTransport` exists today.
pub const GUEST_TRANSPORT_PRESENT: bool = false;

/// One step of the VFS boot plan, in execution order ([`PLAN`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Retype `CPTR_VFS_ENDPOINT` in the init root cspace.
    RetypeEndpoint,
    /// Construct and configure the server (namespace bind, driver
    /// registration, mount, shell credentials). Runs for real since
    /// B1 cleared; the server drops after this step until B2.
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
