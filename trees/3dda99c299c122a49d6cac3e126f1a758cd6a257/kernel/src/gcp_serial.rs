//! # GCP-over-serial bridge (lane05 — QEMU-reachable endpoint)
//!
//! Feature `gcp-serial` (default OFF) binds a second
//! [`GuestChannel`](crate::guest_control::channel::GuestChannel) to the
//! machine's physical COM2 UART (0x2F8) — the same polled
//! [`SerialPort`](crate::serial::SerialPort) transport the SVM Linux model
//! borrows for guest ttyS1. QEMU exposes COM2 through a second `-serial`
//! backend; the lane-05 profile wires it to a TCP chardev
//! (`-chardev socket,...,server=on,wait=off` + `-serial chardev:gcp0`), so
//! a host-side tool opens a loopback socket and peers the full GCP session
//! — supervisor HELLO, peer HELLO, `Ready`, then `EXEC_COMMAND` —
//! against the production wire/state machines. Nothing about the channel
//! is stubbed or reimplemented here: this module is only the byte pump
//! between a real UART and `feed_rx`/`pop_tx`.
//!
//! Why a second channel instead of the existing SVM COM1 binding: that
//! channel is bound inside the emulated UART of the *nested* guest and is
//! only reachable by code running inside that guest (`vgcp_agent.c`) —
//! which additionally requires a nested-virt accelerator (KVM+SVM/NRIPS)
//! that Windows/TCG QEMU cannot provide. The COM2 binding is reachable
//! from the QEMU host under any accelerator, including TCG.
//!
//! ## Ownership
//!
//! - COM2 is claimed by `init()` only when the scratch-register probe
//!   passes; an absent port leaves the bridge `None` and prints a SKIP —
//!   fail-closed, boot proceeds untouched.
//! - `hypervisor-linux-smoke` also owns COM2 while it runs, but that run
//!   completes before the scheduler starts; this bridge initializes after
//!   it, so ownership is strictly sequential.
//! - `pump()` runs only from the BSP idle loop, so the channel sees a
//!   single-threaded caller. The static is an [`IrqMutex`] per the lane-04
//!   irqsave discipline — `pump` may execute with the timer IRQ pending.
//!
//! ## Session policy
//!
//! - The supervisor HELLO is armed at init and **retransmitted every
//!   `REARM_TICKS` pump ticks while `HelloSent`**: QEMU drops guest TX
//!   bytes while no socket client is attached, so a late-connecting tool
//!   still receives a HELLO promptly.
//! - `NegotiationState::Failed` (peer timeout, conflicting HELLO, epoch
//!   contradiction) rebuilds the channel and re-arms — a fresh session
//!   offer on the same wire, which is also what makes a tool reconnect
//!   produce a new handshake rather than a wedged endpoint.
//! - The channel's own deadlines run on a pump-tick logical clock
//!   (~timer IRQ cadence), same convention as the SVM binding's exit
//!   counter.

#![allow(dead_code)]

#[cfg(feature = "gcp-exec")]
use crate::gcp_exec_mbox;
use crate::guest_control::channel::GuestChannel;
use crate::guest_control::state::NegotiationState;
use crate::guest_control::wire::{
    HelloPayload, Role, Version, VersionRange, EXTENSION_FEATURES,
    FEATURE_BIDIRECTIONAL_REQUESTS, MAX_SUPPORTED_MINOR, MIN_SUPPORTED_MINOR,
    SUPPORTED_MAJOR,
};
use crate::irqmutex::IrqMutex;
use crate::serial::SerialPort;
#[cfg(feature = "gcp-exec")]
use veridian_shared::gcp_exec::{
    ExecResultPayload, FilePushResult, GcpExecRequest, GcpPushRequest, ERRNO_EACCES,
    ERRNO_EAGAIN, ERRNO_EFBIG, ERRNO_EINVAL, ERRNO_ENODEV, ERRNO_ETIMEDOUT,
    FILE_PUSH_FLAG_BEGIN, FILE_PUSH_TOTAL_MAX, GCP_EXEC_ARGS_MAX, GCP_EXEC_NAME_MAX,
    GCP_EXEC_ST_EXITED, GCP_EXEC_ST_TIMEOUT, GCP_PUSH_ST_ACKED, GCP_PUSH_ST_COMMITTED,
};

/// Display helper for wire bytes in marker lines — ASCII-printable
/// bytes pass through, everything else renders `?` so a hostile argv0
/// cannot smuggle control codes into the serial log.
#[cfg(feature = "gcp-exec")]
struct PrintableBytes<'a>(&'a [u8]);

#[cfg(feature = "gcp-exec")]
impl core::fmt::Display for PrintableBytes<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        for &b in self.0 {
            let c = if (0x20..0x7f).contains(&b) { b as char } else { '?' };
            f.write_str(core::str::from_utf8(&[c as u8]).unwrap_or("?"))?;
        }
        Ok(())
    }
}

#[cfg(feature = "gcp-exec")]
fn printable_arg(bytes: &[u8]) -> PrintableBytes<'_> {
    PrintableBytes(bytes)
}

/// Physical COM2 base port (QEMU's second `-serial` backend).
const COM2_PORT: u16 = 0x02F8;

/// Session epoch for the COM2 bridge channel.
const GCP_SERIAL_EPOCH: u64 = 1;
/// Opaque supervisor instance tag for this bridge ("VERICM2\x01").
const GCP_SERIAL_INSTANCE: u64 = 0x5645_5249_434D_3201;
/// Opaque per-launch nonce for this bridge (not cryptographic).
const GCP_SERIAL_NONCE: u64 = 0x4756_4D5F_434F_4D32;

/// Peer-HELLO window in pump ticks. The pump runs from the BSP idle loop
/// (~100 Hz under the PIT/LAPIC tick): this window is ~50 minutes of idle
/// time, effectively unbounded for a smoke run — a session that still
/// cannot handshake by then is wedged, and `Failed` triggers a rebuild.
const HELLO_TIMEOUT_TICKS: u64 = 300_000;
/// HELLO retransmit interval in pump ticks (~2 s at 100 Hz): covers
/// late-attaching socket clients, whose connection QEMU cannot signal
/// through the UART model.
const REARM_TICKS: u64 = 200;
/// UART RX drain bound per pump call — keeps one idle-loop pass prompt
/// under a saturated sender (QEMU backpressures the socket past the
/// 16-byte FIFO anyway; nothing is lost by bounding).
const RX_DRAIN_MAX: usize = 64;
/// Statistics re-print interval in pump ticks while the session has seen
/// peer traffic (~10 s at 100 Hz).
const STATS_TICKS: u64 = 1000;

/// Lane-05 round-2 exec whitelist: the only wire argv0 values the bridge
/// will run, mapped to the initramfs member name the agent resolves.
/// Deliberately a closed table — the exec surface is spawn-policy, not
/// a general shell, so anything not named here is refused `EACCES`
/// before it can reach the loader. `hello` parks forever and exercises
/// the timeout path; `spawn_exit` self-terminates and exercises the
/// real exit-status path.
#[cfg(feature = "gcp-exec")]
const EXEC_WHITELIST: &[(&[u8], &[u8])] = &[
    (b"/sbin/spawn_exit", b"spawn_exit"),
    (b"spawn_exit", b"spawn_exit"),
    (b"/sbin/hello", b"hello"),
    (b"hello", b"hello"),
];

/// Bridge-side bounds on an outstanding deferred exec (100 Hz ticks).
///
/// - `EXEC_AGENT_ABSENT_TICKS` (~120 s): the agent has not published
///   `agent_ready` yet — it is spawned late in init's boot and under
///   TCG that alone can outrun a naive 30 s bound. Requests wait here.
/// - `EXEC_BRIDGE_TIMEOUT_TICKS` (~80 s): the agent IS serving but no
///   result landed — must exceed the agent's own child-wait cap
///   (60 s) plus spawn time so a parked-but-slow child (e.g. `hello`)
///   still reports its real `TimedOut` verdict instead of a stub
///   `ENOSYS`. If this fires the agent is wedged mid-request and the
///   peer gets the honest not-implemented answer the stub always gave.
#[cfg(feature = "gcp-exec")]
const EXEC_BRIDGE_TIMEOUT_TICKS: u64 = 8000;
/// See `EXEC_BRIDGE_TIMEOUT_TICKS` — the pre-ready grace bound.
#[cfg(feature = "gcp-exec")]
const EXEC_AGENT_ABSENT_TICKS: u64 = 12000;

/// Local supervisor HELLO for the COM2 channel — mirrors
/// `svm_linux_supervisor_hello` (same offer: ratified request root +
/// compiled extension drafts, real RX bound, 1.0..=1.1 span), distinct
/// instance/nonce tags so wire captures can tell the bindings apart.
fn bridge_supervisor_hello() -> HelloPayload {
    use crate::guest_control::channel::CHANNEL_RX_CAPACITY;
    HelloPayload {
        role: Role::Supervisor,
        versions: VersionRange::new(
            Version {
                major: SUPPORTED_MAJOR,
                minor: MIN_SUPPORTED_MINOR,
            },
            Version {
                major: SUPPORTED_MAJOR,
                minor: MAX_SUPPORTED_MINOR,
            },
        ),
        minimum_acceptable: Version {
            major: SUPPORTED_MAJOR,
            minor: MIN_SUPPORTED_MINOR,
        },
        epoch: GCP_SERIAL_EPOCH,
        instance_id: GCP_SERIAL_INSTANCE,
        features: FEATURE_BIDIRECTIONAL_REQUESTS | EXTENSION_FEATURES,
        max_message_len: CHANNEL_RX_CAPACITY as u32,
        max_pending_requests: 16,
        session_nonce: GCP_SERIAL_NONCE,
    }
}

/// Bookkeeping for one deferred `EXEC_COMMAND` pushed to the agent.
#[cfg(feature = "gcp-exec")]
struct ExecInFlight {
    /// Wire `request_id` the terminal response echoes.
    request_id: u64,
    /// `exec_token` the result payload echoes — the pump matches agent
    /// results on the pair, so a stale result can never bind a later
    /// command.
    exec_token: u64,
    /// Pump tick at mailbox enqueue — drives `EXEC_BRIDGE_TIMEOUT_TICKS`.
    enqueued_tick: u64,
}

/// Bookkeeping for one deferred `FILE_PUSH` chunk pushed to the agent.
#[cfg(feature = "gcp-exec")]
struct PushInFlight {
    /// Wire `request_id` the chunk response echoes.
    request_id: u64,
    /// `push_token` the result payload echoes — agent results match on
    /// the pair, so a stale result can never bind a later chunk.
    push_token: u64,
    /// Pump tick at mailbox enqueue — drives the push bound.
    enqueued_tick: u64,
}

/// Destination-name policy for `FILE_PUSH` (lane-05 round-4): the same
/// printable charset `spawn-srv` enforces on VFS verbs — alphanumeric
/// plus `_ . -`, non-empty, never dot-leading. Checked bridge-side on
/// the `BEGIN` chunk so an illegal name is refused `EINVAL` before a
/// single byte reaches the agent or the filesystem.
#[cfg(feature = "gcp-exec")]
fn push_name_ok(name: &[u8]) -> bool {
    if name.is_empty() || name.len() > 32 || name[0] == b'.' {
        return false;
    }
    name.iter()
        .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'-')
}

/// One COM2-bound GCP session: the channel, its UART, and the
/// transition-log bookkeeping that keeps pump-side prints edge-triggered.
struct GcpSerialBridge {
    port: SerialPort,
    channel: GuestChannel,
    /// Monotonic pump clock — drives `channel.tick` and the re-arm/HELLO
    /// deadline bookkeeping.
    tick: u64,
    /// Tick of the last `channel.arm` (for the HelloSent retransmit).
    last_arm: u64,
    /// `Ready` marker already printed for the current session.
    ready_logged: bool,
    /// `exec_dispatched` count last seen — deltas print the dispatch line.
    exec_dispatched: u64,
    /// A deferred exec is out with the agent — the result ring is
    /// drained each pump until it answers or the bridge timeout fires.
    #[cfg(feature = "gcp-exec")]
    exec_in_flight: Option<ExecInFlight>,
    /// A deferred `FILE_PUSH` chunk is out with the agent.
    #[cfg(feature = "gcp-exec")]
    push_in_flight: Option<PushInFlight>,
    /// An exec result frame was queued and not yet fully drained — the
    /// "result on wire" marker prints when TX empties after a dispatch.
    result_pending: bool,
    /// A push result frame was queued and not yet fully drained — the
    /// "push result frame on wire" marker prints on drain.
    #[cfg(feature = "gcp-exec")]
    push_result_pending: bool,
    /// First peer bytes logged (edge trigger).
    rx_logged: bool,
    /// Last periodic stats print tick.
    last_stats: u64,
    /// Channel rebuilds after a terminal `Failed` negotiation.
    rebuilds: u64,
    /// Tick of the last liveness heartbeat print (bounded to `HB_MAX`).
    last_hb: u64,
    /// Liveness heartbeats printed so far.
    hb_count: u64,
}

impl GcpSerialBridge {
    fn new(port: SerialPort) -> Option<Self> {
        let channel = match GuestChannel::new(bridge_supervisor_hello(), HELLO_TIMEOUT_TICKS) {
            Ok(channel) => channel,
            Err(_) => return None,
        };
        Some(Self {
            port,
            channel,
            tick: 0,
            last_arm: 0,
            ready_logged: false,
            exec_dispatched: 0,
            #[cfg(feature = "gcp-exec")]
            exec_in_flight: None,
            #[cfg(feature = "gcp-exec")]
            push_in_flight: None,
            result_pending: false,
            #[cfg(feature = "gcp-exec")]
            push_result_pending: false,
            rx_logged: false,
            last_stats: 0,
            rebuilds: 0,
            last_hb: 0,
            hb_count: 0,
        })
    }

    /// Builds a fresh channel and arms it immediately (fresh HELLO offer
    /// into TX). Used for `Failed` rebuilds. On success the session-side
    /// bookkeeping resets with the channel's counters.
    fn rearm_fresh(&mut self) {
        if let Ok(mut channel) =
            GuestChannel::new(bridge_supervisor_hello(), HELLO_TIMEOUT_TICKS)
        {
            if channel.arm(self.tick).is_ok() {
                #[cfg(feature = "gcp-exec")]
                {
                    channel.set_exec_deferred(true);
                    channel.set_push_deferred(true);
                }
                self.channel = channel;
                self.last_arm = self.tick;
                self.ready_logged = false;
                self.exec_dispatched = 0;
                #[cfg(feature = "gcp-exec")]
                {
                    self.exec_in_flight = None;
                    self.push_in_flight = None;
                    self.push_result_pending = false;
                }
                self.result_pending = false;
            }
        }
    }

    /// Lane-05 round-2 exec processing — runs every pump once the
    /// channel defers dispatch to this binding:
    ///
    /// 1. **Admit**: each parked command is whitelist-checked. A listed
    ///    argv0 becomes a `GcpExecRequest` on the shared mailbox page for
    ///    the init-side agent; anything else is refused immediately with
    ///    `LaunchDenied`/`EACCES` (typed refusal — same deterministic
    ///    surface the stub exposed, but it now names the real reason).
    /// 2. **Complete**: agent results are drained off the mailbox ring
    ///    and turned into terminal `ExecResult` frames. Results are
    ///    matched on `(request_id, exec_token)` — an orphan result names
    ///    no in-flight exec and is dropped, never answered.
    /// 3. **Bound**: if the agent does not answer inside
    ///    `EXEC_BRIDGE_TIMEOUT_TICKS` the peer gets the honest
    ///    `NotImplemented`/`ENOSYS` verdict the stub always produced —
    ///    a wedged or absent agent can never hang the session.
    #[cfg(feature = "gcp-exec")]
    fn process_exec(&mut self) {
        // ── 1. Parked commands → mailbox or typed refusal ─────────
        while let Some(pending) = self.channel.take_pending_exec() {
            let argv0 = &pending.argv0[..pending.argv0_len];
            let whitelisted = EXEC_WHITELIST
                .iter()
                .find(|(wire, _)| *wire == argv0)
                .map(|(_, name)| *name);
            let Some(name) = whitelisted else {
                let result =
                    ExecResultPayload::launch_denied(pending.exec_token, ERRNO_EACCES);
                match self
                    .channel
                    .respond_exec_result(pending.request_id, &result)
                {
                    Ok(_) => {
                        self.result_pending = true;
                        crate::serial_println!(
                            "[GCP-BRIDGE] EXEC_COMMAND refused by whitelist: argv0='{}' errno=EACCES",
                            printable_arg(argv0)
                        );
                    }
                    Err(_) => crate::serial_println!(
                        "[GCP-BRIDGE] exec refusal encode failed (EACCES)"
                    ),
                }
                continue;
            };
            let mut request = GcpExecRequest {
                request_id: pending.request_id,
                exec_token: pending.exec_token,
                timeout_ms: pending.timeout_ms,
                name_len: name.len() as u32,
                args_len: pending.args_len as u32,
                name: [0u8; GCP_EXEC_NAME_MAX],
                args: [0u8; GCP_EXEC_ARGS_MAX],
            };
            request.name[..name.len()].copy_from_slice(name);
            // The parked tail was join-bounded at park time
            // (GCP_EXEC_ARGS_MAX); the copy stays inside both arrays by
            // construction — `args_len` is the only cross-boundary
            // value and it can never exceed the destination.
            request.args[..pending.args_len]
                .copy_from_slice(&pending.args[..pending.args_len]);
            if gcp_exec_mbox::push_request(&request) {
                self.exec_in_flight = Some(ExecInFlight {
                    request_id: pending.request_id,
                    exec_token: pending.exec_token,
                    enqueued_tick: self.tick,
                });
                crate::serial_println!(
                    "[GCP-BRIDGE] EXEC_COMMAND deferred to agent: req={:#x} name='{}' args='{}'",
                    pending.request_id,
                    printable_arg(name),
                    printable_arg(&pending.args[..pending.args_len])
                );
            } else {
                // Mailbox absent or ring full — the agent cannot take
                // the work; answer the honest stub verdict instead of
                // leaving the peer waiting forever.
                let result = ExecResultPayload::not_implemented(pending.exec_token);
                match self
                    .channel
                    .respond_exec_result(pending.request_id, &result)
                {
                    Ok(_) => {
                        self.result_pending = true;
                        crate::serial_println!(
                            "[GCP-BRIDGE] exec mailbox unavailable: ENOSYS result queued (req={:#x})",
                            pending.request_id
                        );
                    }
                    Err(_) => crate::serial_println!(
                        "[GCP-BRIDGE] exec refusal encode failed (ENOSYS)"
                    ),
                }
            }
        }

        // ── 2. Agent completions → terminal ExecResult frames ──────
        while let Some(res) = gcp_exec_mbox::pop_result() {
            let owns = self
                .exec_in_flight
                .as_ref()
                .is_some_and(|f| {
                    f.request_id == res.request_id && f.exec_token == res.exec_token
                });
            if !owns {
                // Orphan: no in-flight exec names this pair. Drop — a
                // stale result must never bind a later command.
                crate::serial_println!(
                    "[GCP-BRIDGE] orphan exec result dropped: req={:#x} token={:#x}",
                    res.request_id,
                    res.exec_token
                );
                continue;
            }
            self.exec_in_flight = None;
            let (payload, label, code) = match res.status {
                GCP_EXEC_ST_EXITED => (
                    // Mailbox bytes are untrusted: clamp into the wire
                    // range ExecResultPayload::validate requires.
                    ExecResultPayload::exited(res.exec_token, res.exit_code.clamp(0, 255)),
                    "exited",
                    res.exit_code.clamp(0, 255),
                ),
                GCP_EXEC_ST_TIMEOUT => (
                    ExecResultPayload::timed_out(res.exec_token),
                    "timeout",
                    -1,
                ),
                _ => (
                    ExecResultPayload::launch_denied(res.exec_token, res.errno),
                    "denied",
                    -1,
                ),
            };
            match self.channel.respond_exec_result(res.request_id, &payload) {
                Ok(_) => {
                    self.result_pending = true;
                    crate::serial_println!(
                        "[GCP-BRIDGE] exec result: req={:#x} status={} exit={} errno={}",
                        res.request_id,
                        label,
                        code,
                        res.errno
                    );
                }
                Err(_) => crate::serial_println!(
                    "[GCP-BRIDGE] exec result encode failed (req={:#x})",
                    res.request_id
                ),
            }
        }

        // ── 3. Outstanding wait bound ──────────────────────────────
        // Absent-grace until the agent publishes liveness (init boots
        // the thread late — under TCG that alone can outrun a naive
        // 30 s bound); the shorter ready bound once it is serving.
        let exec_bound = if gcp_exec_mbox::agent_ready() {
            EXEC_BRIDGE_TIMEOUT_TICKS
        } else {
            EXEC_AGENT_ABSENT_TICKS
        };
        if let Some(flight) = self.exec_in_flight.take() {
            if self.tick.saturating_sub(flight.enqueued_tick) >= exec_bound {
                let result = ExecResultPayload::not_implemented(flight.exec_token);
                match self
                    .channel
                    .respond_exec_result(flight.request_id, &result)
                {
                    Ok(_) => {
                        self.result_pending = true;
                        crate::serial_println!(
                            "[GCP-BRIDGE] exec timeout: agent never answered req={:#x} — ENOSYS result queued",
                            flight.request_id
                        );
                    }
                    Err(_) => crate::serial_println!(
                        "[GCP-BRIDGE] exec timeout encode failed (req={:#x})",
                        flight.request_id
                    ),
                }
            } else {
                self.exec_in_flight = Some(flight);
            }
        }
    }

    /// Lane-05 round-4 `FILE_PUSH` processing — runs every pump once the
    /// channel defers push dispatch to this binding:
    ///
    /// 1. **Admit/policy**: each parked chunk is checked against the
    ///    push policy BEFORE the agent sees it — a `BEGIN` must declare
    ///    `total_len` inside `FILE_PUSH_TOTAL_MAX` (the 2048-byte VFS
    ///    stage ceiling) and carry a legal destination name; any chunk's
    ///    `file_off + chunk_len` must stay inside the same ceiling.
    ///    Violations answer `DENIED`/`EFBIG` or `DENIED`/`EINVAL` on the
    ///    wire — typed refusals, never a silent drop and never a partial
    ///    mutation.
    /// 2. **Forward**: a chunk that passes becomes a `GcpPushRequest`
    ///    on the shared mailbox push ring for the init-side agent; the
    ///    agent stages it and, on `COMMIT`, drives the spawn-srv VFS
    ///    write path.
    /// 3. **Complete**: agent results drain into `FilePushResult`
    ///    frames, matched on `(request_id, push_token)` — an orphan
    ///    result names no in-flight chunk and is dropped.
    /// 4. **Bound**: an unanswered chunk gets `DENIED`/`ETIMEDOUT` once
    ///    the bound fires (absent-grace before the agent is ready, the
    ///    shorter bound after) — a wedged commit can never hang the
    ///    session.
    #[cfg(feature = "gcp-exec")]
    fn process_push(&mut self) {
        // ── 1. Parked chunks → policy → mailbox or typed refusal ──
        while let Some(pending) = self.channel.take_pending_push() {
            // One outstanding chunk per session — the single mailbox
            // slot mirrors the wire's stop-and-wait pacing.
            if self.push_in_flight.is_some() {
                let result = FilePushResult::denied(pending.push_token, ERRNO_EAGAIN);
                match self
                    .channel
                    .respond_push_result(pending.request_id, &result)
                {
                    Ok(_) => {
                        self.push_result_pending = true;
                        crate::serial_println!(
                            "[GCP-BRIDGE] FILE_PUSH refused: second chunk in flight (EAGAIN) req={:#x}",
                            pending.request_id
                        );
                    }
                    Err(_) => crate::serial_println!(
                        "[GCP-BRIDGE] push refusal encode failed (EAGAIN)"
                    ),
                }
                continue;
            }
            // Bridge-side policy — refused before the mailbox so the
            // agent's staging state can never be poisoned by a chunk
            // that could never legitimately land.
            let begin = pending.flags & FILE_PUSH_FLAG_BEGIN != 0;
            let mut errno: u32 = 0;
            if begin {
                if pending.total_len == 0
                    || !push_name_ok(&pending.name[..pending.name_len])
                {
                    errno = ERRNO_EINVAL;
                } else if u64::from(pending.total_len) > FILE_PUSH_TOTAL_MAX {
                    errno = ERRNO_EFBIG;
                }
            }
            if errno == 0
                && u64::from(pending.file_off) + pending.chunk_len as u64
                    > FILE_PUSH_TOTAL_MAX
            {
                errno = ERRNO_EFBIG;
            }
            if errno != 0 {
                let result = FilePushResult::denied(pending.push_token, errno);
                match self
                    .channel
                    .respond_push_result(pending.request_id, &result)
                {
                    Ok(_) => {
                        self.push_result_pending = true;
                        crate::serial_println!(
                            "[GCP-BRIDGE] FILE_PUSH refused by policy: req={:#x} seq={} errno={}",
                            pending.request_id,
                            pending.seq,
                            errno
                        );
                    }
                    Err(_) => crate::serial_println!(
                        "[GCP-BRIDGE] push refusal encode failed (policy)"
                    ),
                }
                continue;
            }
            let mut request = GcpPushRequest {
                request_id: pending.request_id,
                push_token: pending.push_token,
                flags: pending.flags,
                seq: pending.seq,
                file_off: pending.file_off,
                total_len: pending.total_len,
                name_len: pending.name_len as u32,
                chunk_len: pending.chunk_len as u32,
                name: [0u8; veridian_shared::gcp_exec::GCP_PUSH_NAME_MAX],
                chunk: [0u8; veridian_shared::gcp_exec::GCP_PUSH_CHUNK_MAX],
            };
            request.name[..pending.name_len]
                .copy_from_slice(&pending.name[..pending.name_len]);
            request.chunk[..pending.chunk_len]
                .copy_from_slice(&pending.chunk[..pending.chunk_len]);
            if gcp_exec_mbox::push_push_request(&request) {
                self.push_in_flight = Some(PushInFlight {
                    request_id: pending.request_id,
                    push_token: pending.push_token,
                    enqueued_tick: self.tick,
                });
                crate::serial_println!(
                    "[GCP-BRIDGE] FILE_PUSH deferred to agent: req={:#x} seq={} off={} len={} flags={:#x}",
                    pending.request_id,
                    pending.seq,
                    pending.file_off,
                    pending.chunk_len,
                    pending.flags
                );
            } else {
                // Mailbox absent or slot occupied — the agent cannot
                // take the chunk; answer the typed unavailable verdict
                // instead of leaving the peer waiting forever.
                let result = FilePushResult::denied(pending.push_token, ERRNO_ENODEV);
                match self
                    .channel
                    .respond_push_result(pending.request_id, &result)
                {
                    Ok(_) => {
                        self.push_result_pending = true;
                        crate::serial_println!(
                            "[GCP-BRIDGE] push mailbox unavailable: ENODEV result queued (req={:#x})",
                            pending.request_id
                        );
                    }
                    Err(_) => crate::serial_println!(
                        "[GCP-BRIDGE] push refusal encode failed (ENODEV)"
                    ),
                }
            }
        }

        // ── 2. Agent completions → FilePushResult frames ──────────
        while let Some(res) = gcp_exec_mbox::pop_push_result() {
            let owns = self
                .push_in_flight
                .as_ref()
                .is_some_and(|f| {
                    f.request_id == res.request_id && f.push_token == res.push_token
                });
            if !owns {
                // Orphan: no in-flight chunk names this pair. Drop — a
                // stale result must never bind a later chunk.
                crate::serial_println!(
                    "[GCP-BRIDGE] orphan push result dropped: req={:#x} token={:#x}",
                    res.request_id,
                    res.push_token
                );
                continue;
            }
            self.push_in_flight = None;
            // Mailbox bytes are untrusted: rebuild the result through
            // the schema-typed constructors so an incoherent
            // (status, errno, written) triple can never reach the wire.
            let payload = match res.status {
                GCP_PUSH_ST_ACKED => FilePushResult::acked(res.push_token, res.written),
                GCP_PUSH_ST_COMMITTED => {
                    FilePushResult::committed(res.push_token, res.written)
                }
                _ => FilePushResult::denied(
                    res.push_token,
                    if res.errno == 0 { ERRNO_EINVAL } else { res.errno },
                ),
            };
            match self.channel.respond_push_result(res.request_id, &payload) {
                Ok(_) => {
                    self.push_result_pending = true;
                    crate::serial_println!(
                        "[GCP-BRIDGE] push result: req={:#x} status={} written={} errno={}",
                        res.request_id,
                        res.status,
                        res.written,
                        res.errno
                    );
                }
                Err(_) => crate::serial_println!(
                    "[GCP-BRIDGE] push result encode failed (req={:#x})",
                    res.request_id
                ),
            }
        }

        // ── 3. Outstanding wait bound — same discipline as exec ────
        let push_bound = if gcp_exec_mbox::agent_ready() {
            EXEC_BRIDGE_TIMEOUT_TICKS
        } else {
            EXEC_AGENT_ABSENT_TICKS
        };
        if let Some(flight) = self.push_in_flight.take() {
            if self.tick.saturating_sub(flight.enqueued_tick) >= push_bound {
                let result = FilePushResult::denied(flight.push_token, ERRNO_ETIMEDOUT);
                match self
                    .channel
                    .respond_push_result(flight.request_id, &result)
                {
                    Ok(_) => {
                        self.push_result_pending = true;
                        crate::serial_println!(
                            "[GCP-BRIDGE] push timeout: agent never answered req={:#x} — ETIMEDOUT result queued",
                            flight.request_id
                        );
                    }
                    Err(_) => crate::serial_println!(
                        "[GCP-BRIDGE] push timeout encode failed (req={:#x})",
                        flight.request_id
                    ),
                }
            } else {
                self.push_in_flight = Some(flight);
            }
        }
    }

    fn log_stats(&self) {
        let s = self.channel.stats();
        let neg = self.channel.negotiation();
        crate::serial_println!(
            "[GCP-BRIDGE] channel: state={:?} negotiated={:#x} frames={} hello_rx={} commits={} neg_err={} stream_rej={} registry(req/rsp/ev)={}/{}/{} unsup={} refused(silent={} invalid_state={}) exec(disp={} obs={} err={}) push(disp={} err={}) tx(q={} pop={} drop={}) rx_bytes={} rebuilds={}",
            neg.state(),
            neg.negotiated_features(),
            s.frames,
            s.hello_accepted,
            s.ready_commits,
            s.negotiation_errors,
            s.stream_rejected,
            s.registry_requests,
            s.registry_responses,
            s.registry_events,
            s.unsupported_kinds,
            s.refused_silent,
            s.refusal_frames_sent,
            s.exec_dispatched,
            s.exec_observed,
            s.exec_errors,
            s.push_dispatched,
            s.push_errors,
            s.tx_queued,
            s.tx_popped,
            s.tx_dropped,
            s.rx_bytes,
            self.rebuilds,
        );
    }
}

/// The bridge singleton — `None` until `init` probes COM2. IrqMutex: the
/// pump runs on the BSP idle loop where a timer IRQ may be pending.
static GCP_SERIAL_BRIDGE: IrqMutex<Option<GcpSerialBridge>> = IrqMutex::new(None);

/// Probes COM2 and, if present, binds + arms the GCP channel. Call once
/// during late boot (before `sched::scheduler::start`), while the boot
/// CPU still owns the UART and `serial_println` is safe.
pub fn init() {
    let port = SerialPort::new(COM2_PORT);
    if !port.probe() {
        crate::serial_println!(
            "[GCP-BRIDGE] SKIP: COM2 absent — gcp-serial bridge inactive"
        );
        return;
    }
    port.init_transport();
    let Some(mut bridge) = GcpSerialBridge::new(port) else {
        crate::serial_println!("[GCP-BRIDGE] FAIL: channel construction refused");
        return;
    };
    match bridge.channel.arm(0) {
        Ok(len) => {
            #[cfg(feature = "gcp-exec")]
            {
                bridge.channel.set_exec_deferred(true);
                bridge.channel.set_push_deferred(true);
            }
            crate::serial_println!(
                "[GCP-BRIDGE] COM2 probed; channel armed: supervisor HELLO {}B queued (peer deadline {} ticks, retransmit ~{} ticks)",
                len,
                HELLO_TIMEOUT_TICKS,
                REARM_TICKS
            );
        }
        Err(err) => {
            crate::serial_println!("[GCP-BRIDGE] FAIL: arm refused: {:?}", err);
            return;
        }
    }
    *GCP_SERIAL_BRIDGE.lock() = Some(bridge);
}

/// One pump step: drain COM2 RX into `feed_rx`, advance the session clock,
/// re-emit a HELLO while the session is unbound, drain channel TX onto the
/// wire, and print the transition markers the gate asserts on. Idempotent
/// and cheap when idle; safe to call every idle-loop pass.
pub fn pump() {
    let mut guard = GCP_SERIAL_BRIDGE.lock();
    let Some(bridge) = guard.as_mut() else {
        return;
    };
    // Channel clock = the real PIT tick (~100 Hz): pump() is invoked from
    // both the BSP idle loop (latency) and the BSP timer tick (cadence), so
    // a per-call counter would run fast under IRQ-dense stretches. Deadlines
    // and retransmit intervals stay wall-honest by reading TICKS directly.
    bridge.tick = crate::arch::x86_64::timer::ticks();

    // 1. guest-bound bytes: physical RX FIFO -> stream decoder.
    let mut rx = [0u8; RX_DRAIN_MAX];
    let mut rx_len = 0usize;
    while rx_len < rx.len() {
        match bridge.port.try_read() {
            Some(byte) => {
                rx[rx_len] = byte;
                rx_len += 1;
            }
            None => break,
        }
    }
    if rx_len > 0 {
        if !bridge.rx_logged {
            bridge.rx_logged = true;
            crate::serial_println!(
                "[GCP-BRIDGE] first peer bytes on COM2 ({}B this drain)",
                rx_len
            );
        }
        bridge.channel.feed_rx(&rx[..rx_len]);
    }

    // 2. Terminal negotiation -> rebuild + fresh HELLO (reconnect path).
    //    Bounded logging: a rebuild that cannot arm would otherwise print
    //    every pump tick.
    if bridge.channel.negotiation().state() == NegotiationState::Failed {
        bridge.rebuilds += 1;
        let log = bridge.rebuilds <= 8;
        bridge.rearm_fresh();
        if log {
            crate::serial_println!(
                "[GCP-BRIDGE] negotiation failed; channel rebuilt (#{}), HELLO re-armed",
                bridge.rebuilds
            );
        }
    }

    // 3. HELLO retransmit while unadmitted: QEMU discards guest TX when no
    //    socket client is attached, so a late peer needs a fresh copy.
    if bridge.channel.negotiation().state() == NegotiationState::HelloSent
        && bridge.channel.tx_pending() == 0
        && bridge.tick.saturating_sub(bridge.last_arm) >= REARM_TICKS
    {
        if bridge.channel.arm(bridge.tick).is_ok() {
            bridge.last_arm = bridge.tick;
        }
    }

    // 4. Transition markers (edge-triggered, one line each).
    if !bridge.ready_logged
        && bridge.channel.negotiation().state() == NegotiationState::Ready
    {
        bridge.ready_logged = true;
        let s = bridge.channel.stats();
        crate::serial_println!(
            "[GCP-BRIDGE] peer HELLO accepted; session Ready: negotiated={:#x} hello_rx={} commits={} bound={}",
            bridge.channel.negotiation().negotiated_features(),
            s.hello_accepted,
            s.ready_commits,
            bridge.channel.admission_bound()
        );
    }
    let stats = bridge.channel.stats();
    if stats.exec_dispatched > bridge.exec_dispatched {
        bridge.exec_dispatched = stats.exec_dispatched;
        #[cfg(not(feature = "gcp-exec"))]
        crate::serial_println!(
            "[GCP-BRIDGE] EXEC_COMMAND dispatched (disp={})",
            stats.exec_dispatched
        );
    }
    // Lane-05 round-2: hand admitted commands to the agent / emit typed
    // refusals, drain agent completions into ExecResult frames, bound
    // the outstanding wait.
    #[cfg(feature = "gcp-exec")]
    {
        bridge.process_exec();
        // Lane-05 round-4: same pump discipline for FILE_PUSH chunks.
        bridge.process_push();
    }

    // 5. host-bound bytes: channel TX -> physical THR (bounded by queue).
    let mut drained = 0u64;
    while let Some(byte) = bridge.channel.pop_tx() {
        bridge.port.write_byte(byte);
        drained += 1;
    }
    if bridge.result_pending && bridge.channel.tx_pending() == 0 && drained > 0 {
        bridge.result_pending = false;
        crate::serial_println!(
            "[GCP-BRIDGE] exec result frame on wire: response drained to COM2"
        );
    }
    #[cfg(feature = "gcp-exec")]
    if bridge.push_result_pending && bridge.channel.tx_pending() == 0 && drained > 0 {
        bridge.push_result_pending = false;
        crate::serial_println!(
            "[GCP-BRIDGE] push result frame on wire: response drained to COM2"
        );
    }

    // 6. Deadlines + sparse stats heartbeat while the session has traffic.
    bridge.channel.tick(bridge.tick);
    if bridge.rx_logged
        && bridge.tick.saturating_sub(bridge.last_stats) >= STATS_TICKS
    {
        bridge.last_stats = bridge.tick;
        bridge.log_stats();
    }

    // 7. Bring-up liveness probe (bounded): proves the pump iterates and
    //    snapshots COM2 LSR so a silent-wire run distinguishes "pump not
    //    reached" from "QEMU never delivered bytes".
    if bridge.hb_count < 4 && bridge.tick.saturating_sub(bridge.last_hb) >= 500 {
        bridge.last_hb = bridge.tick;
        bridge.hb_count += 1;
        crate::serial_println!(
            "[GCP-BRIDGE] pump alive tick={} lsr=0x{:02x} state={:?}",
            bridge.tick,
            bridge.port.lsr(),
            bridge.channel.negotiation().state()
        );
    }
}
