//! BLK-CONF v1 — TCG client (the Ring-3 half of the oracle).
//!
//! 29.2 (P29-R9 / DQ-29-2a): the client is a **claims-free domain**,
//! staged as `vfs_server.elf` under the conf profile so it rides the
//! existing `DRIVER_DOMAINS` spec (`requests=&[]`, `service=Some`) —
//! zero spec-table change, and the real vfs is absent by design
//! (DQ-29-3: the vfs-dependent legs are dropped from this profile).
//!
//! The wire adaptation (P29-R4): the roadmap client predates
//! reply-binding — it `ipc_send`ed every op and pulled replies from a
//! deposited endpoint. On the merged tree every request is a
//! deadline-armed `SYS_CALL` on the provider's door (the `call_words`
//! discipline 28.x standardized, ported verbatim below):
//!
//!   * `blk` resolves by `OP_LOOKUP` on `DOMAIN_SERVICE_REGISTRY_SLOT`
//!     (@96) — the reply's cap deposit is a fresh CSpace slot holding
//!     the provider's door endpoint copy.
//!   * `D3_OP_HELLO` deposits a copy of `DOMAIN_SERVICE_CLIENT_ENDPOINT_
//!     SLOT` (@99) and replies `D3_OP_ACK`; the provider binds the
//!     session to this thread (cap-deposit reply path proven by
//!     27.4/28.2).
//!   * `D3_OP_LOAD_RANGE` replies `D3_OP_CHUNK` and arms a per-word
//!     pull: each `D3_OP_NEXT` request is answered with the next `u64`
//!     of staged payload; `D3_OP_DONE` past the end (27.5 contract).
//!   * `D3_OP_STORE_CHUNK` replies `D3_OP_ACK` — the requester ignores
//!     it, so `DoorLink::send` consumes the ACK (the ACK is evidence
//!     the splice landed; a missing reply fails the op).
//!   * `D3_OP_STORE_RANGE` replies `D3_OP_DONE`; errors reply
//!     `D3_OP_ERR`. Both are terminal words the harness expects, so
//!     `send` reifies them into the pending queue for `recv`.
//!
//! The `D3Link` shape is unchanged, so `conformance/blk`'s cases run
//! identical logic on the loopback and on this wire — but the wire's
//! observability is honestly narrower (29.7b / 29-rev F-29-02): one
//! reply word per door call means `DoorLink` reports
//! `Observability::DOOR_WIRE`, the cases mark the synthesized
//! sub-assertions `n/a-wire`, and the load cases verify payload
//! content against the deterministic D1 superblock prefix.
//! 30.5 adds the v2 legs' machinery: a foreign-tid HELLO sibling, the
//! bounded `send_once` probe, `recv_unsolicited`/`abandon_stream`.
//! 31.7 (A-31-BLK v1.1) adds the v3 legs: `D3_OP_CLOSE` on the door
//! plus a persistent foreign-op sibling (HELLO + CLOSE from a second
//! tid — the domain spec mints one provider-TCB slot, so the sibling
//! serves every foreign op off a notification-driven request word).

#![no_std]
#![no_main]

use core::fmt::Write;
use core::panic::PanicInfo;

use blk_conf::cases::{Config, Outcome};
use blk_conf::link::{D3Link, LinkError, Observability};
use blk_conf::table::render;
use libveridian::ddenv::{DDENV_MAGIC, DDENV_MAP_VADDR, DDENV_VERSION, Ddenv};
use libveridian::ipc::{OP_LOOKUP, ServiceName};
use libveridian::syscalls::{
    print, signal, tcb_configure, tcb_create, tcb_start, thread_arg0, wait, yield_now,
};
use libveridian::types::{CapRights, CapType, Capability, MessageRegisters, RecvOutput};
use veridian_shared::d3_contract as d3;
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT, DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
    DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_REQ_NOTIF_SLOT,
    DOMAIN_SERVICE_RSP_NOTIF_SLOT,
};

/// Reply deadline for every reply-bound leg — the same 27.5 bound the
/// driver's door legs carry (lapse ⇒ resend an idempotent request
/// instead of parking on a dropped reply).
const IPC_REPLY_TIMEOUT_US: u64 = 400_000;
/// Bounded `blk` lookup: the conf profile spawns this ELF after the
/// blk domain, but blk's own pre-registration legs still run — a
/// lapsed/missed lookup retries with a yield.
const BLK_LOOKUP_RETRIES: u32 = 4096;
/// Bounded retry on a lapsed provider hop (a dropped reply is
/// retryable; every `send` request is idempotent at the op level —
/// a LOAD_RANGE resend re-stages, a STORE_CHUNK resend rewrites the
/// same window, a STORE_RANGE resend rewrites the same data).
const OP_RETRIES: u32 = 16;

/// 8 MiB D1 disk image = 16384 sectors.
const IMAGE_SECTORS: u64 = 16384;
/// Writable scratch past the D1 files (superblock@0, files@1..5);
/// store-readback splices one sector here and reads it back.
const SCRATCH_LBA: u64 = 64;
/// Second writable scratch — the v2 interleave/torn legs keep their
/// writes here so their staged-state claims never depend on v1's
/// store-readback residue at sector 64.
const SCRATCH_LBA_B: u64 = 65;
/// Third writable scratch — the rejected-commit leg lands the stage
/// that survived its ERR here before checking the refused target.
const SCRATCH_LBA_C: u64 = 66;
/// 30.5: one-shot probe deadline for the post-device-fault leg —
/// comfortably past any healthy reply yet orders under the wedged
/// provider's would-be hang.
const PROBE_TIMEOUT_US: u64 = 50_000;

/// 29.7b (F-29-02): the D1 superblock's deterministic 16-byte prefix
/// — `VRD1FS\0\0` + file_count(4) + writable_mask(8), both LE u32 —
/// pinned from `tools/build_d1_disk.py`. The `load-*` cases verify it
/// byte-for-byte on the pulled payload.
const D1_LBA0_PREFIX: [u8; 16] = [
    b'V', b'R', b'D', b'1', b'F', b'S', 0, 0, 4, 0, 0, 0, 8, 0, 0, 0,
];

mod d1_pins;

const NEXT_MSG: [u64; 8] = [d3::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0];
const DONE_MSG: [u64; 8] = [d3::D3_OP_DONE, 0, 0, 0, 0, 0, 0, 0];
const ERR_MSG: [u64; 8] = [d3::D3_OP_ERR, 0, 0, 0, 0, 0, 0, 0];

/// `SYS_CALL` lapsed: u64::MAX is the generic IPC error and
/// u64::MAX - 1 is SYS_ERR_IPC_TIMEOUT — both mean the reply never
/// landed, so the caller retries an idempotent request.
const CALL_ERROR: u64 = u64::MAX;
const CALL_TIMEOUT: u64 = u64::MAX - 1;

const AGENT_OUTPUT_BYTES: usize = 2048;
/// Bounded spin for the foreign-tid leg's reply — generous headroom
/// over one door SYS_CALL + one notification signal.
const FOREIGN_REPLY_SPINS: u32 = 1 << 20;

/// Raw `rdi` as delivered at thread entry (`SYS_TCB_CONFIGURE` R9 →
/// `CpuContext.rdi`). Written by the `_start` prologue as its first
/// instruction, before any Rust code can clobber the register.
static mut ENTRY_RDI: u64 = 0;

core::arch::global_asm!(
    // ELF entry per agent.ld (`ENTRY(_start)`). Nothing precedes the
    // store — the captured value is the register image the kernel
    // seeded, not an ABI-inferred argument.
    ".global _start",
    "_start:",
    "mov qword ptr [rip + {slot}], rdi",
    "jmp {entry}",
    slot = sym ENTRY_RDI,
    entry = sym rust_entry,
);

/// The claims-free DDENV corroboration — a domain spawn delivers
/// `DDENV_MAP_VADDR` on the entry-RDI door AND as thread arg0, and the
/// mapped block reads back magic/version/`device_count == 0` (the spec
/// declared no requests, so any device entry means the wrong domain
/// spawned us).
fn corroborate_ddenv_zero(ddenv_addr: u64) -> bool {
    let ddenv = unsafe { &*(ddenv_addr as *const Ddenv) };
    ddenv.magic == DDENV_MAGIC && ddenv.version == DDENV_VERSION && ddenv.device_count == 0
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    park()
}

/// `D3Link` over the reply-bound door wire. `send` is a `SYS_CALL`
/// whose single-word reply is the op's answer; `recv` surfaces the
/// queued terminal words and synthesizes CHUNK messages from the
/// per-word `D3_OP_NEXT` pull.
struct DoorLink {
    provider_ep: u64,
    /// One terminal word the harness still owes (`DONE`/`ERR` observed
    /// while a pull was mid-chunk).
    pending: Option<[u64; 8]>,
    /// A LOAD_RANGE's `D3_OP_CHUNK` reply armed the provider's stream
    /// cursor — `recv` pulls words until `D3_OP_DONE`.
    stream_armed: bool,
    /// Byte offset of the pull cursor — the synthesized CHUNK header.
    stream_off: u64,
    /// 31.7: the foreign-op sibling is spawned once — the domain spec
    /// mints a single provider-TCB slot (98), so the parked thread
    /// serves every foreign leg off FOREIGN_REQ.
    foreign_spawned: bool,
}

impl DoorLink {
    fn new(provider_ep: u64) -> Self {
        Self {
            provider_ep,
            pending: None,
            stream_armed: false,
            stream_off: 0,
            foreign_spawned: false,
        }
    }

    /// 31.7: run one op on the foreign sibling — spawned once on the
    /// minted provider-TCB slot; its kernel-delivered sender tid
    /// differs from this thread's, which is the leg's entire point.
    /// The sibling's reply word comes back over statics + the domain's
    /// request notification (minted, unused by this claims-free spec).
    fn foreign_op(&mut self, op: u64) -> Result<u64, LinkError> {
        if !self.foreign_spawned {
            unsafe {
                FOREIGN_EP = self.provider_ep;
            }
            // Stack top 0 → the kernel auto-provisions one in this
            // domain's vspace (SYS_TCB_CONFIGURE); vspace/cspace 0
            // keep the domain's.
            if tcb_create(DOMAIN_SERVICE_PROVIDER_TCB_SLOT, 0) == u64::MAX
                || tcb_configure(
                    DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
                    foreign_op_thread as *const () as u64,
                    0,
                    0,
                    0,
                ) == u64::MAX
                || tcb_start(DOMAIN_SERVICE_PROVIDER_TCB_SLOT) == u64::MAX
            {
                return Err(LinkError::Closed);
            }
            self.foreign_spawned = true;
        }
        unsafe {
            FOREIGN_REQ = op;
            FOREIGN_REPLY = u64::MAX;
        }
        // Post the request (notification bits latch — a signal ahead
        // of the sibling's wait is never lost) and await its reply.
        let _ = signal(DOMAIN_SERVICE_RSP_NOTIF_SLOT, 1);
        await_foreign_reply()
    }
}

/// 30.5 foreign-tid leg, generalized at 31.7: a sibling thread issues
/// session-boundary ops on the provider door — the door binds the
/// epoch by sender tid, so only a real second thread is a foreign
/// requester (the client cannot forge a tid). The spec mints ONE
/// provider-TCB slot (98), so the sibling persists: each foreign op
/// posts its op word to FOREIGN_REQ + RSP_NOTIF@101, the reply lands
/// on FOREIGN_REPLY + REQ_NOTIF@100 wakes the main thread.
static mut FOREIGN_EP: u64 = 0;
static mut FOREIGN_REQ: u64 = 0;
static mut FOREIGN_REPLY: u64 = u64::MAX;

extern "C" fn foreign_op_thread() -> ! {
    let ep = unsafe { FOREIGN_EP };
    loop {
        let _ = wait(DOMAIN_SERVICE_RSP_NOTIF_SLOT);
        let op = unsafe { FOREIGN_REQ };
        // HELLO carries the endpoint cap deposit; every other op is a
        // bare reply-bound call (the reply is the op's own answer).
        let word = if op == d3::D3_OP_HELLO {
            door_hello(ep)
        } else {
            call_words(ep, &[op, 0, 0, 0, 0, 0, 0, 0])
        };
        unsafe {
            FOREIGN_REPLY = word;
        }
        let _ = signal(DOMAIN_SERVICE_REQ_NOTIF_SLOT, 1);
    }
}

/// Bounded wait for the foreign thread's reply — polling the static
/// the sibling writes; a faulted sibling surfaces as Timeout instead
/// of a hung run (the sibling's notification signal is diagnostic
/// only, and SYS_WAIT has no deadline form).
fn await_foreign_reply() -> Result<u64, LinkError> {
    for _ in 0..FOREIGN_REPLY_SPINS {
        let word = unsafe { FOREIGN_REPLY };
        if word != u64::MAX {
            return Ok(word);
        }
        yield_now();
    }
    Err(LinkError::Timeout)
}

/// One door-wire HELLO (cap deposit + reply-bound call); returns the
/// raw reply word0 — the caller decides whether ACK or ERR is the
/// conforming answer. Lapsed calls retry (a resend is idempotent: a
/// same-requester HELLO re-ACKs).
fn door_hello(provider_ep: u64) -> u64 {
    let mut msg = MessageRegisters::new();
    msg.words[0] = d3::D3_OP_HELLO;
    msg.info.length = 1;
    msg.cap_transfer[0] = Some(Capability {
        cap_type: CapType::Endpoint,
        object_ref: DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT,
        rights: CapRights::ALL,
        badge: 0,
    });
    msg.info.extra_caps = 1;
    let mut word = u64::MAX;
    for _ in 0..OP_RETRIES {
        word = call_deadline(provider_ep, &msg, &mut RecvOutput::new());
        if word != CALL_ERROR && word != CALL_TIMEOUT {
            break;
        }
        yield_now();
    }
    word
}

impl D3Link for DoorLink {
    fn hello(&mut self) -> Result<(), LinkError> {
        match door_hello(self.provider_ep) {
            d3::D3_OP_ACK => Ok(()),
            CALL_TIMEOUT | CALL_ERROR => Err(LinkError::Timeout),
            // ERR here is the provider's `busy`/`no-session`
            // refusal — on a fresh provider that is itself a
            // divergence, so the harness sees the failure.
            _ => Err(LinkError::Closed),
        }
    }

    fn send(&mut self, words: &[u64; 8]) -> Result<(), LinkError> {
        for _ in 0..OP_RETRIES {
            match call_words(self.provider_ep, words) {
                // Contract: the requester ignores the ACK — it is the
                // call's own reply, consumed here; it never enters the
                // requester-observable stream.
                d3::D3_OP_ACK => return Ok(()),
                // DONE/ERR are terminal words the case flow expects to
                // observe — surface them through `recv`.
                d3::D3_OP_DONE => {
                    self.pending = Some(DONE_MSG);
                    return Ok(());
                }
                d3::D3_OP_ERR => {
                    self.pending = Some(ERR_MSG);
                    return Ok(());
                }
                // A CHUNK reply arms the provider's stream cursor; the
                // payload arrives on the NEXT pull inside `recv`.
                d3::D3_OP_CHUNK => {
                    self.stream_armed = true;
                    self.stream_off = 0;
                    return Ok(());
                }
                CALL_ERROR | CALL_TIMEOUT => yield_now(), // lapsed — retry
                // A word outside the reply alphabet is a contract
                // divergence, not a transport fault — fail closed.
                _ => return Err(LinkError::Closed),
            }
        }
        Err(LinkError::Timeout)
    }

    fn recv(&mut self) -> Result<[u64; 8], LinkError> {
        if let Some(queued) = self.pending.take() {
            return Ok(queued);
        }
        if !self.stream_armed {
            return Err(LinkError::Timeout);
        }
        // Synthesize one CHUNK message per `D3_CHUNK_DATA_WORDS` pull:
        // the wire carries bare u64 payload words, so the adapter owns
        // the chunk framing (op + byte offset + zero-padded tail).
        let mut msg = [0u64; 8];
        msg[0] = d3::D3_OP_CHUNK;
        msg[1] = self.stream_off;
        let mut filled = 0usize;
        while filled < d3::D3_CHUNK_DATA_WORDS {
            let word = call_words(self.provider_ep, &NEXT_MSG);
            if word == d3::D3_OP_DONE || word == d3::D3_OP_ERR {
                // End of stream (or a typed error): surface what was
                // pulled so far plus the terminator. The sentinel test
                // is a VALUE test on a raw data word — payload equal to
                // DONE/ERR terminates early; that is the 28.8 F-7 wire
                // restriction, documented in the contract.
                self.stream_armed = false;
                let terminal = if word == d3::D3_OP_DONE {
                    DONE_MSG
                } else {
                    ERR_MSG
                };
                if filled == 0 {
                    return Ok(terminal);
                }
                self.pending = Some(terminal);
                return Ok(msg);
            }
            if word == CALL_ERROR || word == CALL_TIMEOUT {
                // A lapsed pull leaves the provider's stream cursor
                // unknown — re-driving NEXT is not idempotent, so the
                // stream is poisoned; fail the case closed.
                self.stream_armed = false;
                return Err(LinkError::Closed);
            }
            msg[2 + filled] = word;
            filled += 1;
            self.stream_off += 8;
        }
        Ok(msg)
    }

    fn observability(&self) -> Observability {
        // One reply word per door call — the chunk offset, the padding,
        // the terminator payload, and post-terminal quiet are all
        // synthesized by `recv`, never wire-observed (29.7b).
        Observability::DOOR_WIRE
    }

    fn foreign_hello(&mut self) -> Result<u64, LinkError> {
        self.foreign_op(d3::D3_OP_HELLO)
    }

    /// 31.7 (A-31-BLK v1.1): the teardown op — one reply-bound call;
    /// the ACK is this call's own answer. Resend-safe (CLOSE is
    /// idempotent), so the lapse-retry loop matches `send`.
    fn close(&mut self) -> Result<u64, LinkError> {
        for _ in 0..OP_RETRIES {
            match call_words(self.provider_ep, &[d3::D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]) {
                word @ (d3::D3_OP_ACK | d3::D3_OP_ERR) => {
                    // Teardown lapses the pull — the requester-side
                    // arm is dead too.
                    self.stream_armed = false;
                    return Ok(word);
                }
                CALL_ERROR | CALL_TIMEOUT => yield_now(),
                _ => return Err(LinkError::Closed),
            }
        }
        Err(LinkError::Timeout)
    }

    /// 31.7: a foreign tid's CLOSE on the open epoch — the sibling's
    /// reply word is the provider's typed busy ERR on conformance.
    fn foreign_close(&mut self) -> Result<u64, LinkError> {
        self.foreign_op(d3::D3_OP_CLOSE)
    }

    /// 30.5: a single bounded attempt for the post-fault probe — a
    /// wedged provider answers nothing, and that absence must fail the
    /// case fast rather than burn the retry budget (the ai_daemon IPI
    /// residual fires mid-spin otherwise).
    fn send_once(&mut self, words: &[u64; 8]) -> Result<(), LinkError> {
        match call_words_deadline(self.provider_ep, words, PROBE_TIMEOUT_US) {
            d3::D3_OP_ACK => Ok(()),
            d3::D3_OP_DONE => {
                self.pending = Some(DONE_MSG);
                Ok(())
            }
            d3::D3_OP_ERR => {
                self.pending = Some(ERR_MSG);
                Ok(())
            }
            d3::D3_OP_CHUNK => {
                self.stream_armed = true;
                self.stream_off = 0;
                Ok(())
            }
            CALL_ERROR | CALL_TIMEOUT => Err(LinkError::Timeout),
            _ => Err(LinkError::Closed),
        }
    }

    /// Reply-bound wire: nothing arrives unasked — only the terminal
    /// words `send` captured. An armed pull is requester-driven, so an
    /// armed-but-unpulled stream reads as idle here (correctly: the
    /// provider pushes nothing).
    fn recv_unsolicited(&mut self) -> Result<[u64; 8], LinkError> {
        self.pending.take().ok_or(LinkError::Timeout)
    }

    /// The provider's pull cursor resets on the next LOAD_RANGE (the
    /// contract is silent on its lifetime); abandoning drops the
    /// requester-side arm only.
    fn abandon_stream(&mut self) {
        self.stream_armed = false;
    }
}

struct PrefixedOutput {
    bytes: [u8; AGENT_OUTPUT_BYTES],
    len: usize,
    line_start: bool,
}

impl PrefixedOutput {
    const fn new() -> Self {
        Self {
            bytes: [0; AGENT_OUTPUT_BYTES],
            len: 0,
            line_start: true,
        }
    }

    fn flush(self) {
        if let Ok(text) = core::str::from_utf8(&self.bytes[..self.len]) {
            print(text);
        } else {
            print("[BLK-CONF] FAIL reason=output-encoding\n");
        }
    }
}

impl Write for PrefixedOutput {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        for byte in text.bytes() {
            if self.line_start {
                self.push_bytes(b"[BLK-CONF] ")?;
                self.line_start = false;
            }
            self.push(byte)?;
            if byte == b'\n' {
                self.line_start = true;
            }
        }
        Ok(())
    }
}

impl PrefixedOutput {
    fn push(&mut self, byte: u8) -> core::fmt::Result {
        if self.len == self.bytes.len() {
            return Err(core::fmt::Error);
        }
        self.bytes[self.len] = byte;
        self.len += 1;
        Ok(())
    }

    fn push_bytes(&mut self, bytes: &[u8]) -> core::fmt::Result {
        for byte in bytes {
            self.push(*byte)?;
        }
        Ok(())
    }
}

extern "C" fn rust_entry() -> ! {
    print("[BLK-CONF] alive\n");

    // The domain arm: entry-RDI and thread arg0 must both deliver
    // DDENV_MAP_VADDR, and the mapped block must read back as the
    // claims-free (zero-entry) env — this profile is what proves the
    // client rode the claims-free DRIVER_DOMAINS spec.
    let entry_rdi = unsafe { ENTRY_RDI };
    let arg0 = thread_arg0();
    if entry_rdi == 0 || entry_rdi != DDENV_MAP_VADDR || arg0 != DDENV_MAP_VADDR {
        print("[BLK-CONF] FAIL reason=not-domain-arm\n");
        park();
    }
    if !corroborate_ddenv_zero(entry_rdi) {
        print("[BLK-CONF] FAIL reason=ddenv-not-claims-free\n");
        park();
    }
    print("[BLK-CONF] domain-arm\n");

    let provider_ep = lookup_provider();
    print("[BLK-CONF] blk provider endpoint ok\n");

    let mut link = DoorLink::new(provider_ep);
    let verdicts = blk_conf::cases::run_all(
        &mut link,
        &Config {
            scratch_lba: SCRATCH_LBA,
            backing_sectors: IMAGE_SECTORS,
            // DQ-29-3: honest on the merged provider — door_probe no
            // longer HELLOs, so `no-hello` runs live.
            fresh_provider: true,
            // 29.7b: the D1 image is deterministic — verify the
            // superblock prefix on LBA-0 loads.
            lba0_prefix: Some(&D1_LBA0_PREFIX),
            expected_image_byte: None,
            scratch_lba_b: SCRATCH_LBA_B,
            scratch_lba_c: SCRATCH_LBA_C,
            content_pins: d1_pins::D1_PINS,
            image_byte: d1_pins::d1_image_byte,
        },
    );
    let mut output = PrefixedOutput::new();
    if render(&verdicts, &mut output).is_err() {
        print("[BLK-CONF] FAIL reason=table-output\n");
        park();
    }
    output.flush();

    let failed = verdicts
        .iter()
        .any(|verdict| matches!(verdict.outcome, Outcome::Fail(_)));
    if failed {
        print("[BLK-CONF] verdict=FAIL\n");
    } else {
        print("[BLK-CONF] verdict=PASS\n");
    }
    park()
}

/// `blk` lookup on the domain registry EP@96 — the reply's cap deposit
/// is a fresh CSpace slot holding the provider's door endpoint copy.
/// Deadline-armed + bounded: a dropped reply retries rather than
/// parking, and a spec-mate that never registers fails visible instead
/// of hanging the domain.
fn lookup_provider() -> u64 {
    let name_words = ServiceName::from_str("blk").into_words();
    for _ in 0..BLK_LOOKUP_RETRIES {
        let mut msg = MessageRegisters::new();
        msg.words[0] = OP_LOOKUP;
        msg.words[1..5].copy_from_slice(&name_words);
        msg.info.length = 5;
        let mut out = RecvOutput::new();
        if call_deadline(DOMAIN_SERVICE_REGISTRY_SLOT, &msg, &mut out) != 0 {
            yield_now();
            continue;
        }
        if out.words[0] == 0 && out.extra_caps_count > 0 {
            return out.cap_slots[0];
        }
        yield_now();
    }
    print("[BLK-CONF] FAIL reason=blk-lookup\n");
    park();
}

/// A deadline-armed SYS_CALL of an 8-word message; returns the reply's
/// word0 (the caller's only reply channel — SYS_REPLY_RECV carries one
/// word). `u64::MAX`/`u64::MAX - 1` on error/timeout — the caller
/// retries, because a timed-out CALL can leave the server holding a
/// dropped reply.
fn call_words(ep: u64, words: &[u64; 8]) -> u64 {
    let mut msg = MessageRegisters::new();
    for i in 0..8 {
        msg.words[i] = words[i];
    }
    msg.info.length = 8;
    let mut out = RecvOutput::new();
    call_deadline(ep, &msg, &mut out)
}

/// `call_words` with an explicit reply deadline — the post-fault
/// probes bound a lapsed call tightly (PROBE_TIMEOUT_US) instead of
/// paying the full IPC_REPLY_TIMEOUT_US per attempt.
fn call_words_deadline(ep: u64, words: &[u64; 8], timeout_us: u64) -> u64 {
    let mut msg = MessageRegisters::new();
    for i in 0..8 {
        msg.words[i] = words[i];
    }
    msg.info.length = 8;
    let mut out = RecvOutput::new();
    call_deadline_us(ep, &msg, &mut out, timeout_us)
}

/// SYS_CALL with the IPC deadline armed. Returns the reply word0
/// (rax), or `u64::MAX` / `u64::MAX - 1` on error/timeout. Ported
/// verbatim from the 28.x `call_deadline` the vfs domain arm carries.
fn call_deadline(ep: u64, msg: &MessageRegisters, out: &mut RecvOutput) -> u64 {
    call_deadline_us(ep, msg, out, IPC_REPLY_TIMEOUT_US)
}

fn call_deadline_us(ep: u64, msg: &MessageRegisters, out: &mut RecvOutput, timeout_us: u64) -> u64 {
    let extra_count = msg.info.length.saturating_sub(1) as u64;
    let extra_ptr = if extra_count > 0 {
        msg.words[1..].as_ptr() as u64
    } else {
        0
    };
    let extra_caps = msg.info.extra_caps as u64;
    let mut cptrs = [0u64; 3];
    for i in 0..msg.info.extra_caps.min(3) {
        if let Some(ref cap) = msg.cap_transfer[i] {
            cptrs[i] = cap.object_ref;
        }
    }
    let cptrs_ptr = if extra_caps > 0 { cptrs.as_ptr() as u64 } else { 0 };
    let ret: u64;
    let cap_slot: u64;
    let caps_count: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") 33u64 => ret, // SYS_CALL
            in("rdi") ep,
            in("rsi") msg.words[0],
            inlateout("rdx") msg.info.label => out.label,
            inout("r10") extra_count => _,
            inout("r8") extra_ptr => _,
            inlateout("r9") extra_caps => caps_count,
            inlateout("r12") cptrs_ptr => cap_slot,
            inout("r13") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") timeout_us => _,
            out("rcx") _,
            out("r11") _,
            options(nostack)
        );
    }
    out.badge = 0;
    out.sender_tid = 0;
    out.words[0] = ret;
    out.extra_caps_count = caps_count;
    if caps_count > 0 {
        out.cap_slots[0] = cap_slot;
    }
    ret
}

fn park() -> ! {
    loop {
        yield_now();
    }
}

const _: () = assert!(IMAGE_SECTORS * 512 == 8 * 1024 * 1024);
