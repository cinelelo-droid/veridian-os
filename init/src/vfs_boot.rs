//! Guest VFS server boot wiring: task-table entry, minimal cap grant,
//! fail-closed fallback decision for shell `ls`/`cat` dispatch.
//!
//! Pure `core`-only logic with no guest dependencies so host tests can pin
//! it via `#[path]` import (same pattern as `shell_filecmds.rs`). The guest
//! executor lives in `main.rs` (`boot_vfs_server`, boot section only) and
//! drives this plan with real syscall outcomes; this module owns the slot
//! numbers, the step order, and the routing decision.
//!
//! # Boot plan state (wave39: grant and readiness land)
//!
//! The boot executor runs the full plan: endpoint retype, server
//! construction, task spawn, the shell cap grant, and readiness. Any
//! refusal at any step (including every grant mint refusal) drops the
//! state machine to `Fallback` and [`route`] stays `Conditional` — the
//! guest shell keeps printing today's explicit "VFS unavailable"
//! notice through `shell_filecmds::write_conditional`. Never silent
//! fake success. (B1 and B2 both cleared: the server is constructed,
//! configured, spawned, and granted in guest boot.)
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
//!   and links for `x86_64-unknown-none`. The constructed server is
//!   retained for the spawn step, which gives it a task to serve on.
//! * **B2 — CLEARED (wave39): entry loop plus drain-all reply door,
//!   grant lands.** The wire core landed earlier (Lane 1, wave-7:
//!   `veridian_vfs_proto::wire_codec` pure encode/decode of requests
//!   as <=8-word frames with chunked inline path bytes and scalar
//!   handle/opcode fields), and the guest server task entry in
//!   `main.rs` reassembles one request frame batch per wakeup,
//!   serves it through `serve_wire_request` in frame-only shape (no
//!   data trailer for `Write`, zero-length staging for `Read`), and
//!   sends the reply frames toward [`CPTR_VFS_REPLY_ENDPOINT`].
//!   Data-carrying ops refuse serve-side without mutation in that
//!   shape: a `Write` with a nonzero count and no trailer is a typed
//!   `InvalidMessageSize` refusal before dispatch, and a frame-only
//!   `Read` stages zero bytes and does not advance the file offset
//!   (host pins in `shell_filecmds_vfs_tests.rs`). The data leg
//!   (trailer framing both ways) is the next step after the grant.
//!   The wave37 wedge (granting while the shell door received one
//!   message per command) is gone: the shell reply door now drains
//!   the full multi-frame reply before its next command (wave38),
//!   and the grantpath37/38 host pins proved the mint chain into the
//!   shell cspace (ALL parents in init, WRITE-only into slot 12,
//!   READ-only into slot 13, occupied slots refuse, children hold
//!   no GRANT). The reply endpoint is retyped by the spawn step
//!   (wave46: the server task runs under its own dedicated
//!   cspace root, so the reply parent must exist before the
//!   server-local mints and the configure that installs that
//!   root); `GrantShellCap` mints both shell caps from the
//!   retained parents and reports `SeamBlocked` on any
//!   refusal (partial grant included; a partial grant whose
//!   slot 12 landed cleans up by revoking the request parent
//!   in the init cspace, whose CDT cascade sweeps the minted
//!   child — there is no direct foreign-slot revoke, wave41).
//!   [`GUEST_TRANSPORT_PRESENT`] flips to `true` in the same
//!   commit, and `MarkReady` succeeds only
//!   after the grant.
//! * **B3 — shell cannot observe init readiness.** The shell payload runs
//!   in its own vspace/cspace with only its shmem frame, code, and rodata
//!   mapped (`validate_console_and_shell` in `main.rs`); init statics are
//!   not visible to it. A readiness flag must travel via a cap probe on
//!   [`SHELL_VFS_ENDPOINT_SLOT`] or a shared frame, and `execute_command`
//!   must consult it — a shell-side change outside this lane's boot-only
//!   scope. [`route`] is the pinned decision that change will call.
//! * **B4 — CLEARED (wave34).** On the validation success path the
//!   shell TCB, cspace, notification, shmem frame, and code/rodata
//!   frames stay live, and `boot_vfs_server` runs next against that
//!   live shell cspace. The mint shapes the grant needs are proven
//!   in-tree: `cnode_mint` into a child cspace with reduced rights
//!   (echo service setup in `main.rs`), the shell cspace root slot
//!   (`CPTR_SHELL_CSPACE_ROOT` in `main.rs`) with slots 12 and 13
//!   still free (only 0, 10, and 11 are written), and the free root
//!   slot [`CPTR_VFS_REPLY_ENDPOINT`] for the reply endpoint retype.
//!   With B2 cleared (wave39), the grant step runs against that
//!   live shell cspace.
//!
//! The orchestration allowance below covers the pending guest bindings
//! (spawn + grant executor steps past the seam), mirroring
//! `shell_filecmds.rs`.
#![allow(dead_code)]

/// Init root-cspace slot for the VFS server thread TCB. Server thread
/// follows the keyboard-driver pattern for its vspace (the init vspace
/// is kept, so no code-frame payload copy is needed and init statics
/// stay reachable), but it runs under its own dedicated cspace root
/// ([`CPTR_VFS_SERVER_CSPACE_ROOT`], configured at spawn) instead of
/// inheriting this root. 2100 sits clear of the shell block
/// (2000..=2093: TCB/cspace/notif/shmem-frame + code/rodata bases in
/// `main.rs`) and of every other root slot in `runtime.rs`.
pub const CPTR_VFS_TCB: u64 = 2100;
/// Init root-cspace slot for the VFS service endpoint the server thread
/// receives on.
pub const CPTR_VFS_ENDPOINT: u64 = 2101;
/// Init root-cspace slot for the reply endpoint: the server task
/// sends reply frames here and the shell receives them. Sits clear
/// of the 2100 block like the slots above and is unused in the init
/// root cspace today. Retyped by the spawn step, before the server
/// locals are minted and the server task is configured (the reply
/// object must exist before it can be minted into the server root),
/// mirroring the request-endpoint retype shape. The server task
/// reaches it through its WRITE-only minted copy at server-local
/// [`VFS_SERVER_SEND_SLOT`]; the shell receives a minted read-only
/// copy at [`SHELL_VFS_REPLY_SLOT`].
pub const CPTR_VFS_REPLY_ENDPOINT: u64 = 2102;
/// Init root-cspace slot for the VFS server task's own dedicated
/// cspace root (wave46 F1). Next free slot after the contiguous
/// 2100/2101/2102 block, same next-free class the shell slots
/// below use; clear of the shell block (2000..=2093) and inside
/// the radix-12 init root. Retyped as a CNode by the spawn step
/// at radix 6 (64 slots: the kernel-bounded [4..12] range, the
/// shell/echo/shmem dedicated-root precedent; radix 4 would be
/// the 16-slot minimum for the two locals below, radix 6 buys
/// headroom for the same negligible cost). The spawn step mints
/// exactly two attenuated locals into it — the request parent
/// READ-only at [`VFS_SERVER_RECV_SLOT`] and the reply parent
/// WRITE-only at [`VFS_SERVER_SEND_SLOT`], badge 0 — then
/// configures the server task with this cap as its cspace root
/// (R8) before starting it. The parents stay at 2101/2102 in
/// this root as mint sources (including for the shell grant).
pub const CPTR_VFS_SERVER_CSPACE_ROOT: u64 = 2103;
/// Init root-cspace slots for the VFS server task's explicit stack
/// frames (2200..2232, clear of the 2100 block and the shell block).
/// The kernel auto-provisioned stack is one 4 KiB page;
/// `serve_wire_request` overflowed it on the first shell `ls`
/// (observed #PF write at RSP in serve_wire_request), so the server
/// task gets an explicit 128 KiB stack mapped RW/NX in the init
/// (`serve_wire_request` alone reserves a 0x82e8-byte frame; a
/// 32 KiB stack overflowed into the guard on the same `ls`).
/// vspace (which it keeps), guard page below the base unmapped.
pub const CPTR_VFS_STACK_FRAME_BASE: u64 = 2200;
pub const VFS_STACK_PAGES: usize = 32;
pub const VFS_STACK_BASE: u64 = 0x7FF1_0000_0000;

/// Server-cspace local slot holding the minted request-endpoint
/// cap (READ-only: the server task receives wire frames here).
/// Single-sourced here like the shell slots below so the spawn
/// mint destination and the serve-loop receive cannot drift.
/// Local slot 1 follows the aux dedicated-root convention
/// (`AUX_CNODE_ENDPOINT_SLOT` in `runtime.rs`); slot 0 is the
/// self slot, which the server path never touches (the kernel
/// reads the stored `tcb.cspace_root`).
pub const VFS_SERVER_RECV_SLOT: u64 = 1;
/// Server-cspace local slot holding the minted reply-endpoint
/// cap (WRITE-only: the server task sends reply frames here).
/// Local slot 2 follows the aux convention
/// (`AUX_CNODE_CROSS_ENDPOINT_SLOT` in `runtime.rs`), next after
/// the receive local [`VFS_SERVER_RECV_SLOT`].
pub const VFS_SERVER_SEND_SLOT: u64 = 2;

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
/// endpoint. The server entry loop has landed (wave37) and the
/// shell door drains multi-frame replies (wave38); the grant step
/// mints this cap with READ-only rights (wave39).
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

/// Rights on the reply cap minted into the shell cspace at
/// [`SHELL_VFS_REPLY_SLOT`]: read-only (the shell receives replies
/// and never sends on the reply endpoint). Value mirrors
/// `CAP_RIGHT_READ` in `shared/src/syscall_abi.rs`, under the same
/// pinning arrangement as [`VFS_SHELL_GRANT_RIGHTS`] above. The
/// server sends with its WRITE-only local mint at
/// [`VFS_SERVER_SEND_SLOT`] of its dedicated cspace root; the
/// retained parent at [`CPTR_VFS_REPLY_ENDPOINT`] stays in the
/// init root as the grant step's mint source.
pub const VFS_SHELL_REPLY_RIGHTS: u32 = 1 << 0;

/// B1 seam flag: the init link constructs and configures a `VfsServer`
/// in boot (dependency linked; heap initialized before construction).
/// Flipped only after `cargo check` and a linked release build for
/// `x86_64-unknown-none` both passed with the construction call site.
pub const GUEST_SERVER_CONSTRUCTIBLE: bool = true;
/// B2 seam flag: the server entry loop serves wire frames
/// (wave37), the shell door drains multi-frame replies (wave38),
/// and the grant step mints both shell caps (wave39). The guest
/// transport is presented to dispatch only through this flag plus
/// a Ready state; flipped in the same commit the grant landed.
pub const GUEST_TRANSPORT_PRESENT: bool = true;

/// One step of the VFS boot plan, in execution order ([`PLAN`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Retype `CPTR_VFS_ENDPOINT` in the init root cspace.
    RetypeEndpoint,
    /// Construct and configure the server (namespace bind, driver
    /// registration, mount, shell credentials). Runs for real since
    /// B1 cleared; the server drops after this step until B2.
    ConstructServer,
    /// Spawn the server thread (keyboard-driver pattern for the
    /// vspace; dedicated cspace root at
    /// `CPTR_VFS_SERVER_CSPACE_ROOT`, blocks receiving on the
    /// server-local `VFS_SERVER_RECV_SLOT`).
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
