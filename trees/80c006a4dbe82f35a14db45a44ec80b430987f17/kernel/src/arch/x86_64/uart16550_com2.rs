//! Shared guest COM2 (0x2F8, IRQ3) transport-UART model — the lane04
//! interactive session device.
//!
//! One source of truth for the register semantics both hypervisor
//! backends expose: SVM wraps it as `SvmLinuxUart2`, VMX as
//! `VmxLinuxUart2`. Deliberately pure: no serial-port access, no
//! logging — guest→host TX bytes and divisor-latch writes are reported
//! to the backend through `Com2Write` so the host side (physical COM2
//! forward + diagnostic line mirror) stays per-backend while the
//! emulated register file stays shared and host-testable.
//!
//! Unlike COM1 this port is deliberately protocol-free — guest THR
//! writes are forwarded byte-for-byte to the machine's physical COM2
//! (QEMU's second `-serial` backend) and bytes received on the physical
//! port queue for the guest's RBR with RDAI/LSR.DR semantics from the
//! shared `uart16550` model.
//!
//! Stricter than COM1 where the guest 8250 driver needs it: ttyS1 has
//! no earlyprintk/console= shortcut, so `autoconfig` probes it from
//! scratch — IIR carries the FIFO-enable bits the probe reads, SCR is
//! a real scratch register (the 8250-vs-16550 discriminator), and the
//! IRQ line is gated by MCR.OUT2 like the real bus connection.

use super::uart16550;

/// Guest COM2 port window (8 registers from 0x2F8).
pub const UART_COM2_BASE: u16 = 0x02f8;
pub const UART_COM2_LAST: u16 = UART_COM2_BASE + 7;

/// Ring capacity for host→guest COM2 bytes. Deliberately deeper than a
/// real 16550 FIFO: this is a *transport* queue between the physical
/// port and the guest's emulated RBR, not a silicon replica — deeper is
/// strictly better for scripted input bursts while LSR.DR/RDAI
/// semantics stay faithful.
pub const UART2_RX_CAPACITY: usize = 1024;
/// FCR bit: reset/discard the receive FIFO. COM2 drops its queued RX
/// bytes on a guest FCR reset, matching hardware FIFO semantics (bytes
/// sent before the port is opened are discarded — a host client must
/// wait for the guest shell prompt before typing).
pub const UART2_FCR_CLEAR_RX: u8 = 1 << 1;
/// MCR bit: OUT2 — on a PC the UART's IRQ line reaches the bus only
/// while OUT2 is asserted. The real 8250 driver sets it during port
/// startup / autoconfig-irq; gating IRQ3 on it is faithful and also
/// proves the driver got far enough to enable the port.
pub const UART2_MCR_OUT2: u8 = 1 << 3;
/// MSR read value: CTS|DSR|DCD asserted — "link up" so a tty with
/// hardware flow control or a getty carrier check doesn't stall.
pub const UART2_MSR_LINK_UP: u8 = 0xB0;

// Register offsets within the 8-byte COM2 window. Named privately —
// the backend files keep their own UART_* aliases for COM1.
const REG_RBR_THR_DLL: u16 = 0;
const REG_IER_DLM: u16 = 1;
const REG_IIR_FCR: u16 = 2;
const REG_LCR: u16 = 3;
const REG_MCR: u16 = 4;
const REG_LSR: u16 = 5;
const REG_MSR: u16 = 6;
const REG_SCR: u16 = 7;
const LCR_DLAB: u8 = 1 << 7;

/// Side effects a guest COM2 register write produced — the backend
/// performs the host-visible halves (physical-port forward, diagnostic
/// line mirror, divisor log) while the register file stays shared.
#[derive(Debug, Clone, Copy, Default)]
pub struct Com2Write {
    /// A guest THR byte to forward onto the host transport and into
    /// the backend's line mirror.
    pub tx_byte: Option<u8>,
    /// A DLL or DLM write landed — the backend logs `divisor()` when
    /// it is non-zero (matches the pre-shared per-backend logging).
    pub divisor_written: bool,
}

/// The emulated COM2 register file + host→guest transport ring.
///
/// `irq_asserted` is the level-latch for the IRQ3 injection edge —
/// same pattern as COM1's latch: set by the injector when an injection
/// is queued for the next VM entry, cleared by PIC EOI or when all
/// sources drain. Public so each backend's injector/latch logic can
/// drive it; all transition rules live in the backends (SVM EVENTINJ /
/// VMX entry-info) which are *not* shared.
#[derive(Debug)]
pub struct Com2Uart {
    rbr: u8,
    thr: u8,
    ier: u8,
    iir: u8,
    fcr: u8,
    lcr: u8,
    mcr: u8,
    lsr: u8,
    msr: u8,
    scr: u8,
    dll: u8,
    dlm: u8,
    /// Host→guest transport ring (write pos `rx_head`, read `rx_tail`).
    rx_queue: [u8; UART2_RX_CAPACITY],
    rx_head: usize,
    rx_tail: usize,
    /// Bytes dropped when the ring filled — transport loss counter,
    /// surfaced in the run report.
    pub rx_dropped: u64,
    /// Guest→host bytes forwarded to the physical port.
    pub tx_bytes: u64,
    /// Host→guest bytes the guest actually consumed via RBR.
    pub rx_bytes_guest: u64,
    /// Level-latch for the IRQ3 injection edge.
    pub irq_asserted: bool,
}

impl Com2Uart {
    pub const fn new() -> Self {
        Self {
            rbr: 0,
            thr: 0,
            ier: 0,
            iir: uart16550::IIR_NO_INTERRUPT,
            fcr: 0,
            lcr: 0,
            mcr: 0,
            lsr: uart16550::LSR_THRE | uart16550::LSR_TEMT,
            msr: 0,
            scr: 0,
            dll: 0,
            dlm: 0,
            rx_queue: [0; UART2_RX_CAPACITY],
            rx_head: 0,
            rx_tail: 0,
            rx_dropped: 0,
            tx_bytes: 0,
            rx_bytes_guest: 0,
            irq_asserted: false,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn rx_queued(&self) -> bool {
        self.rx_head != self.rx_tail
    }

    /// Enqueue a host→guest byte from the physical COM2 drain. Returns
    /// false (and counts the drop) when the ring is full.
    pub fn push_rx(&mut self, byte: u8) -> bool {
        let next = (self.rx_head + 1) % UART2_RX_CAPACITY;
        if next == self.rx_tail {
            self.rx_dropped += 1;
            return false;
        }
        self.rx_queue[self.rx_head] = byte;
        self.rx_head = next;
        true
    }

    fn pop_rx(&mut self) -> Option<u8> {
        if self.rx_head == self.rx_tail {
            return None;
        }
        let byte = self.rx_queue[self.rx_tail];
        self.rx_tail = (self.rx_tail + 1) % UART2_RX_CAPACITY;
        Some(byte)
    }

    fn read_rbr(&mut self) -> u8 {
        match self.pop_rx() {
            Some(byte) => {
                self.rbr = byte;
                self.rx_bytes_guest += 1;
                byte
            }
            None => self.rbr,
        }
    }

    /// IRQ3 pending: level-triggered, gated by MCR.OUT2 (the real bus
    /// connection), sources from the shared `uart16550` model — RDAI
    /// while transport bytes are queued and IER.RDAI armed, THRI while
    /// IER.THRI armed and THR empty (always, in this model).
    pub fn irq_pending(&self) -> bool {
        (self.mcr & UART2_MCR_OUT2) != 0
            && uart16550::irq_pending(self.ier, self.lsr, self.rx_queued())
    }

    /// IIR read: shared `pending_iir` priority (RDAI before THRI), plus
    /// the FIFO-enable bits a real IIR reports in [7:6] — the 8250
    /// autoconfig probe distinguishes 16550A from earlier parts exactly
    /// by writing FCR.ENABLE and reading those bits back.
    fn read_iir(&self) -> u8 {
        let fifo_bits: u8 = if (self.fcr & 0x01) != 0 { 0xC0 } else { 0x00 };
        match uart16550::pending_iir(self.ier, self.lsr, self.rx_queued()) {
            Some(code) => code | fifo_bits,
            None => self.iir | fifo_bits | uart16550::IIR_NO_INTERRUPT,
        }
    }

    /// LSR read: THRE/TEMT pinned (instant transmit model), DR overlaid
    /// from the transport ring.
    fn read_lsr(&self) -> u8 {
        let mut value = self.lsr | uart16550::LSR_THRE | uart16550::LSR_TEMT;
        if self.rx_queued() {
            value |= uart16550::LSR_DR;
        }
        value
    }

    fn dlab_enabled(&self) -> bool {
        (self.lcr & LCR_DLAB) != 0
    }

    /// The programmed divisor latch (`DLM:DLL`) — for the backend's
    /// `configured divisor` log line after a latch write.
    pub fn divisor(&self) -> u16 {
        ((self.dlm as u16) << 8) | self.dll as u16
    }

    /// Guest register read at `offset` (0..7 within the COM2 window).
    pub fn read(&mut self, offset: u16) -> u8 {
        if self.dlab_enabled() {
            match offset {
                REG_RBR_THR_DLL => return self.dll,
                REG_IER_DLM => return self.dlm,
                _ => {}
            }
        }
        match offset {
            REG_RBR_THR_DLL => self.read_rbr(),
            REG_IER_DLM => self.ier,
            REG_IIR_FCR => self.read_iir(),
            REG_LCR => self.lcr,
            REG_MCR => self.mcr,
            REG_LSR => self.read_lsr(),
            REG_MSR => self.msr | UART2_MSR_LINK_UP,
            REG_SCR => self.scr,
            _ => 0,
        }
    }

    /// Guest register write at `offset`. Register-file effects are
    /// applied here; host-visible side effects ride back in
    /// `Com2Write` for the backend to perform.
    pub fn write(&mut self, offset: u16, value: u8) -> Com2Write {
        if self.dlab_enabled() {
            match offset {
                REG_RBR_THR_DLL => {
                    self.dll = value;
                    return Com2Write {
                        divisor_written: true,
                        ..Com2Write::default()
                    };
                }
                REG_IER_DLM => {
                    self.dlm = value;
                    return Com2Write {
                        divisor_written: true,
                        ..Com2Write::default()
                    };
                }
                _ => {}
            }
        }
        match offset {
            REG_RBR_THR_DLL => {
                self.write_thr(value);
                Com2Write {
                    tx_byte: Some(value),
                    ..Com2Write::default()
                }
            }
            REG_IER_DLM => {
                self.ier = value;
                Com2Write::default()
            }
            REG_IIR_FCR => {
                self.fcr = value;
                if value & UART2_FCR_CLEAR_RX != 0 {
                    // Hardware FIFO-reset semantics: queued host→guest
                    // bytes are discarded (e.g. bytes sent before the
                    // port was opened). Recompute the level latch the
                    // same way COM1's channel path does.
                    self.rx_head = 0;
                    self.rx_tail = 0;
                    self.irq_asserted = self.irq_pending();
                }
                Com2Write::default()
            }
            REG_LCR => {
                self.lcr = value;
                Com2Write::default()
            }
            REG_MCR => {
                self.mcr = value;
                Com2Write::default()
            }
            REG_SCR => {
                self.scr = value;
                Com2Write::default()
            }
            _ => Com2Write::default(),
        }
    }

    /// THR write: holding register + instant-transmit line status +
    /// the guest→host counter. Forwarding/mirroring is the backend's
    /// half (`Com2Write::tx_byte`).
    fn write_thr(&mut self, value: u8) {
        self.thr = value;
        self.lsr |= uart16550::LSR_THRE | uart16550::LSR_TEMT;
        self.tx_bytes += 1;
    }
}

// ─── VMX resume-boundary injection decision ──────────────────────────
//
// The VMX backend delivers PIC interrupts by writing
// `VM_ENTRY_INTR_INFO` before each `vmresume` — the counterpart of
// SVM's per-VMRUN VMCB EVENTINJ writes. The decision is pure (pending
// level, latch, deliverability, vector) so it lives here where host
// tests can mount it; the VMCS read/write stays in vmx.rs.

/// `VM_ENTRY_INTR_INFO` valid bit.
pub const VMX_INTR_INFO_VALID: u64 = 1 << 31;

/// The entry interruption-information value for an external interrupt
/// on `vector` (interruption type 0, valid set).
pub const fn vmx_external_irq_info(vector: u8) -> u64 {
    (vector as u64) | VMX_INTR_INFO_VALID
}

/// Resume-boundary decision for one emulated level-triggered PIC line.
///
/// Returns `(intr_info, latch)`:
/// * `intr_info` — the candidate field value: a valid external-irq
///   encoding when this line should inject this boundary, else 0.
/// * `latch` — the new `irq_asserted` value: cleared when the line
///   deasserts (so the next edge re-arms), held while a previously
///   injected level is still in service, set on a fresh injection.
///
/// `deliverable` folds every guest-visible gate the backend checks —
/// SVM: `RFLAGS.IF && PIC line unmasked`; VMX additionally requires no
/// interruptibility blocking (STI/MOV-SS shadow, bits[1:0] of
/// GUEST_INTERRUPTIBILITY) because an injected external interrupt is
/// not deliverable there and can fault the entry on real silicon.
pub const fn vmx_level_irq_entry(
    pending: bool,
    asserted: bool,
    deliverable: bool,
    vector: u8,
) -> (u64, bool) {
    if !pending {
        // Line deasserted: drop the latch; the caller writes 0 so no
        // stale valid bit persists in the VMCS.
        (0, false)
    } else if asserted {
        // Level still held from an earlier injection: no new edge.
        (0, true)
    } else if !deliverable {
        // Undeliverable this boundary: latch stays clear so the edge
        // is still owed; nothing injected.
        (0, false)
    } else {
        (vmx_external_irq_info(vector), true)
    }
}

/// Two-line arbitration identical to the SVM write order: the COM2
/// (IRQ3) candidate was evaluated *after* COM1 (IRQ4) in SVM's
/// injector sequence and its EVENTINJ write landed last — COM2 wins a
/// same-entry collision. Both latches still update through
/// `vmx_level_irq_entry`: the losing line's latch stays set and
/// re-injects after the next PIC EOI releases it.
pub const fn vmx_uart_irq_entry(com1: (u64, bool), com2: (u64, bool)) -> u64 {
    if com2.0 != 0 {
        com2.0
    } else {
        com1.0
    }
}

// ─── Lane-04 guest-console escape parser ─────────────────────────────
//
// The `~.` detach sequence (ssh/minicom convention): `~` seen at
// beginning-of-line followed by `.` ends the host-console session.
// Everything else forwards verbatim to the guest's emulated COM2
// transport ring. The parser is pure + allocation-free so host tests
// can mount it; the byte stream it parses is the backend's choice —
// SVM console mode drains physical COM1 (the `-serial stdio` wire the
// operator types on) through this parser.
//
// Deliberately a 1-byte lookahead only: a `~` at line start is held
// pending and the *next* byte decides — `.` detaches, anything else
// emits the literal `~` ahead of it. `~~.` therefore reaches the guest
// as the literal text `~~.` with no detach — a doubled tilde can never
// form the escape, matching the escape-tilde intuition.

/// BOL-tracked `~.` parser state.
#[derive(Debug, Clone, Copy)]
pub struct GuestEscape {
    /// The next byte sits at line start — true initially and after
    /// every `\r`/`\n` that reaches the guest.
    bol: bool,
    /// A `~` at line start is held pending: the next byte decides
    /// between the `.` detach and a literal `~` + byte forward.
    tilde_pending: bool,
}

/// One host byte's parse result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EscapeDecision {
    /// Bytes to forward to the guest (0, 1, or 2 — a pending `~` that
    /// resolved literal emits its tilde ahead of the current byte).
    pub emit: [u8; 2],
    /// Valid prefix length of `emit`.
    pub emit_len: usize,
    /// The `~.` sequence completed — the caller ends the session
    /// without forwarding anything further.
    pub detach: bool,
}

impl GuestEscape {
    pub const fn new() -> Self {
        Self {
            bol: true,
            tilde_pending: false,
        }
    }

    /// Parse one host byte. The caller maps `emit[..emit_len]` onto
    /// `Com2Uart::push_rx` and ends the session on `detach`.
    pub fn feed(&mut self, byte: u8) -> EscapeDecision {
        if self.tilde_pending {
            self.tilde_pending = false;
            if byte == b'.' {
                return EscapeDecision {
                    emit: [0; 2],
                    emit_len: 0,
                    detach: true,
                };
            }
            // Literal tilde: it forwards ahead of this byte, and the
            // byte itself still updates line-start (a `~\n` re-arms
            // BOL so `~\n~.` still detaches).
            self.bol = byte == b'\n' || byte == b'\r';
            return EscapeDecision {
                emit: [b'~', byte],
                emit_len: 2,
                detach: false,
            };
        }
        if self.bol && byte == b'~' {
            self.tilde_pending = true;
            return EscapeDecision {
                emit: [0; 2],
                emit_len: 0,
                detach: false,
            };
        }
        self.bol = byte == b'\n' || byte == b'\r';
        EscapeDecision {
            emit: [byte, 0],
            emit_len: 1,
            detach: false,
        }
    }
}

impl Default for GuestEscape {
    fn default() -> Self {
        Self::new()
    }
}

// ─── Lane-04 guest-console session report (pure half) ────────────────
//
// The `GUEST_RUN_END_*` reason codes, the outcome struct both backends
// fill, the end-reason classifier, and the u64 pack `SYS_GUEST_RUN`
// returns to the shell — all allocation-free and dependency-free so the
// host suite mounts them through this file. The public-ABI twins live
// in `syscall/abi.rs` + `shared/src/syscall_abi.rs`; `guest_console.rs`
// pins the parity with compile-time asserts.

/// `~.` host detach — the operator asked for the shell back.
pub const GUEST_RUN_END_DETACH: u64 = 0;
/// Guest payload poweroff / payload-declared done.
pub const GUEST_RUN_END_POWEROFF: u64 = 1;
/// Interactive-session quiet window elapsed (COM2 silent).
pub const GUEST_RUN_END_QUIET: u64 = 2;
/// Absolute session/exit cap reached.
pub const GUEST_RUN_END_CAP: u64 = 3;
/// Backend stopped for a backend reason (bad exit, fault, entry fail).
pub const GUEST_RUN_END_FAULT: u64 = 4;

/// `SYS_GUEST_RUN` RDI op selectors — the pure-model copy of the ABI
/// twins' `GUEST_RUN_OP_*` block (`guest_console.rs` pins parity).
pub const GUEST_RUN_OP_ATTACH: u64 = 0;
pub const GUEST_RUN_OP_KILL: u64 = 1;
pub const GUEST_RUN_OP_FRESH: u64 = 2;

/// `GUEST_RUN_OP_KILL` return codes — the pure-model copy of the ABI
/// twins' `GUEST_KILL_*` block. 0 = nothing parked, 1 = torn down
/// (flush committed, resources freed), 2 = quarantined (flush failed,
/// retained never freed).
pub const GUEST_KILL_NONE: u64 = 0;
pub const GUEST_KILL_TORN_DOWN: u64 = 1;
pub const GUEST_KILL_QUARANTINED: u64 = 2;

/// Outcome of one `SYS_GUEST_RUN` session — what the SVM/VMX backends
/// report back and what `pack_report` folds into the syscall's u64
/// return. The unsaturated authoritative counters ride the
/// `[GCONS] exit` serial line alongside it.
#[derive(Debug, Clone, Copy, Default)]
pub struct GuestConsoleOutcome {
    /// One of `GUEST_RUN_END_*`.
    pub end_reason: u64,
    /// `~.` escape drove the detach (mirrors bit 4 of the pack).
    pub detached: bool,
    /// This attach RESUMED a parked session rather than booting a fresh
    /// guest (mirrors bit 5 of the pack).
    pub resumed: bool,
    /// The guest PARKED at run end — still resident; the next attach
    /// resumes it (mirrors bit 6 of the pack). Only the SVM backend
    /// implements park: on VMX a `~.` detach tears the guest down, so
    /// bit 4 reports the escape while bit 6 stays clear — init reads
    /// the pair as "detached, guest stopped" rather than promising a
    /// resume that would never come.
    pub parked: bool,
    /// Fresh-boot session ordinal — `GUEST_SESSION_SEQ` at launch;
    /// packed mod 256 at bits [56:63].
    pub session_id: u64,
    /// COM2 bytes the guest transmitted (mirrored to host COM1).
    pub com2_tx: u64,
    /// COM2 bytes the guest consumed from its RBR (host→guest).
    pub com2_rx_guest: u64,
    /// Host→guest bytes dropped at a full transport ring.
    pub com2_dropped: u64,
}

/// Pack the outcome into the `SYS_GUEST_RUN` return word.
///
/// Layout (u64):
///   bits [0:3]  — end reason (`GUEST_RUN_END_*`)
///   bit  [4]    — session ended via `~.` host detach
///   bit  [5]    — this attach resumed a parked session
///   bit  [6]    — the guest PARKED at run end (still resident; SVM
///                 only — a VMX `~.` reports bit 4 alone: detached,
///                 guest stopped)
///   bits [8:31] — COM2 TX bytes (guest→host), saturated at 0xFF_FFFF
///   bits[32:55] — COM2 RX bytes consumed by the guest (host→guest),
///                 saturated at 0xFF_FFFF
<<<<<<< HEAD
///   bits[56:63] — fresh-boot session ordinal, `session_id` mod 256
=======
>>>>>>> 62ccc96f7
pub fn pack_report(outcome: &GuestConsoleOutcome) -> u64 {
    (outcome.end_reason & 0x7)
        | ((outcome.detached as u64) << 4)
        | ((outcome.resumed as u64) << 5)
        | ((outcome.parked as u64) << 6)
        | ((outcome.com2_tx.min(0x00FF_FFFF)) << 8)
        | ((outcome.com2_rx_guest.min(0x00FF_FFFF)) << 32)
        | ((outcome.session_id & 0xFF) << 56)
}

/// What a finished session does with its vCPU/memory context — the
/// park/retire decision the SVM backend applies on every run end.
/// Kept pure so the lifecycle contract is host-test pinned rather than
/// re-derived per backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionDisposition {
    /// `~.` detach — the session's frozen vCPU, guest RAM, NPT, and
    /// COM2 transport state PARK for a later attach to resume.
    Park,
    /// Any other end (poweroff/quiet/cap/fault/backend error) — the
    /// guest is dead: ASID-scoped teardown flush on the run-CPU
    /// history, then the resources free.
    Teardown,
}

/// The post-run disposition — parked iff the operator's `~.` ended the
/// session. Every other end state means the guest cannot honestly
/// resume (a powered-off or capped-out guest has no live shell to
/// return to) so it takes the §9.5 teardown.
pub const fn session_disposition(detached: bool, end_reason: u64) -> SessionDisposition {
    if detached && end_reason == GUEST_RUN_END_DETACH {
        SessionDisposition::Park
    } else {
        SessionDisposition::Teardown
    }
}

/// How an ATTACH/`FRESH` op uses a possibly-parked session — pure so
/// both the launcher and the host tests share the same truth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachDecision {
    /// Boot a fresh guest (no park exists, or `GUEST_RUN_OP_FRESH`
    /// retired it first).
    FreshBoot,
    /// A parked session exists and the op allows resume — the frozen
    /// vCPU, guest RAM, NPT, and COM2 state all carry over.
    Resume,
}

/// `op` is the `SYS_GUEST_RUN` RDI selector; `parked` whether a session
/// is parked. Returns the attach kind plus whether a parked session
/// must be torn down first (`FRESH` on a live park).
pub const fn attach_decision(op: u64, parked: bool) -> (AttachDecision, bool) {
    match op {
<<<<<<< HEAD
        // `GUEST_RUN_OP_FRESH` — retire the park (if any) then boot fresh.
        2 => (AttachDecision::FreshBoot, parked),
        // `GUEST_RUN_OP_ATTACH` — resume wins over fresh boot.
=======
        2 => (AttachDecision::FreshBoot, parked),
>>>>>>> 62ccc96f7
        _ => {
            if parked {
                (AttachDecision::Resume, false)
            } else {
                (AttachDecision::FreshBoot, false)
            }
        }
    }
}

/// `GUEST_RUN_OP_KILL` outcome — what the backend did with a request
/// to retire the parked session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestKillOutcome {
    /// Nothing was parked — the kill is a well-formed no-op.
    NoParked,
    /// The parked session's ASID flush committed and its guest
    /// RAM/VMCB/pages were freed.
    TornDown,
    /// The teardown flush failed: §9.5 fail-closed — the session is
    /// retained (never freed) and no longer resumable.
    Quarantined,
}

/// The `SYS_GUEST_RUN` op=KILL wire code init decodes — matches the
/// `GUEST_KILL_*` constants in both ABI twins.
pub const fn kill_outcome_code(outcome: GuestKillOutcome) -> u64 {
    match outcome {
        GuestKillOutcome::NoParked => 0,
        GuestKillOutcome::TornDown => 1,
        GuestKillOutcome::Quarantined => 2,
    }
}

/// Small end-reason classifier shared by both backends — kept pure so
/// SVM and VMX report identical `GUEST_RUN_END_*` semantics from the
/// same inputs and host tests can mount it.
pub const fn classify_end_reason(
    detached: bool,
    payload_done: bool,
    session_armed: bool,
    quiet_deadline_hit: bool,
    cap_hit: bool,
) -> u64 {
    if detached {
        GUEST_RUN_END_DETACH
    } else if payload_done {
        GUEST_RUN_END_POWEROFF
    } else if session_armed && quiet_deadline_hit {
        GUEST_RUN_END_QUIET
    } else if cap_hit {
        GUEST_RUN_END_CAP
    } else {
        GUEST_RUN_END_FAULT
    }
}
