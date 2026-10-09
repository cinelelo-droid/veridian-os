//! virtio-console device model — spec §5.3 (PLAN-PHASE31 row 31.3).
//!
//! One port, no multiport: queue 0 is the port-0 **receiveq** (the
//! device fills guest-posted writable buffers with console input) and
//! queue 1 is the port-0 **transmitq** (guest output — every drained
//! byte is handed to the model's [`ConsoleSink`], the interface the K
//! leg binds to the real `[VMM][hvc0]`-prefixed host-log door).
//!
//! Offered device features: [`VIRTIO_CONSOLE_F_SIZE`] only — the
//! cols/rows device-cfg pair is valid. `VIRTIO_CONSOLE_F_MULTIPORT` is
//! never offered (single port; no control queues exist) and
//! `VIRTIO_CONSOLE_F_EMERG_WRITE` is never offered — a guest write to
//! `emerg_wr` lands in the transport's defined device-cfg-write no-op.
//!
//! The device-cfg image is the §5.3.4 layout (`cols`, `rows`,
//! `max_nr_ports = 1`, `emerg_wr = 0`), served read-only through the
//! transport's I/O BAR at [`pci::DEVCFG_OFF`]. cols/rows are static
//! this phase — the `config_generation`/config-irq resize path exists
//! in the transport (`bump_config_generation`/`raise_config_irq`) and
//! stays unused until a resize source lands.
//!
//! Queue mechanics ride [`queue::SplitQueue`] + [`GuestMem`]: the
//! engine's full validation set runs before any byte moves, and the
//! model adds the port-protocol direction rules on top — receiveq
//! chains must be all-writable (the device fills them), transmitq
//! chains all-readable (the device drains them; a `WRITE` flag there
//! would hand the device a writable view of output buffers). Every
//! routed violation is a named [`ConsoleError`] + `DEVICE_NEEDS_RESET`;
//! unroutable accesses (decode gated off, GPA outside the notify
//! window) pass through as transport errors with the device clean —
//! the same two-class split the hostile suite pins on the transport.
//!
//! `no_std`, `forbid(unsafe_code)`, no alloc: staged console input is a
//! fixed [`RX_PENDING_CAP`]-byte FIFO and TX payloads are chunked
//! through a stack buffer — nothing here prints. Evidence class H
//! (host pins `r31_3`); the `console=hvc0` guest leg is K-parked in
//! `kernel/logs/r31-k/NOTES.md`.

#![forbid(unsafe_code)]

use super::guestmem::{GuestMem, MemError};
use super::pci::{InjectDecision, VirtioPciDevice, VirtioPciError};
use super::queue::{AvailChain, TableKind, ValidatedDesc, VirtqError};

/// virtio device id for the console (spec §5.3).
pub const VIRTIO_DEV_CONSOLE: u16 = 3;
/// Non-transitional PCI device id (`0x1040 + virtio id`).
pub const CONSOLE_PCI_ID: u16 = 0x1040 + VIRTIO_DEV_CONSOLE;
/// PCI class code in the transport's `{class,subclass,prog_if}` packing:
/// communication controller / other — what QEMU exposes for
/// virtio-console.
pub const CONSOLE_CLASS: u32 = 0x07_80_00;

/// Queue count — receiveq + transmitq only; no control queues exist
/// because multiport is never offered.
pub const CONSOLE_NQ: usize = 2;
/// Queue index of the port-0 receiveq (device → guest input).
pub const Q_RX: u16 = 0;
/// Queue index of the port-0 transmitq (guest → device output).
pub const Q_TX: u16 = 1;

/// `VIRTIO_CONSOLE_F_SIZE` (bit 0) — cols/rows in device cfg are valid.
pub const VIRTIO_CONSOLE_F_SIZE: u64 = 1 << 0;
/// `VIRTIO_CONSOLE_F_MULTIPORT` (bit 1) — never offered.
pub const VIRTIO_CONSOLE_F_MULTIPORT: u64 = 1 << 1;
/// `VIRTIO_CONSOLE_F_EMERG_WRITE` (bit 2) — never offered; `emerg_wr`
/// stays a readable-zero cfg field and writes to it are the transport's
/// defined no-op.
pub const VIRTIO_CONSOLE_F_EMERG_WRITE: u64 = 1 << 2;

/// Every per-device feature this model offers.
pub const CONSOLE_FEATURES: u64 = VIRTIO_CONSOLE_F_SIZE;

/// `virtio_console_config` byte length (spec §5.3.4):
/// `{cols: u16, rows: u16, max_nr_ports: u32, emerg_wr: u32}`.
pub const CONSOLE_CFG_LEN: usize = 12;

/// Staged console-input capacity in bytes. Input the guest has not yet
/// drained is the VMM's obligation — a full FIFO refuses (typed error),
/// it never silently drops.
pub const RX_PENDING_CAP: usize = 4096;
/// TX payloads are copied to the sink in chunks of this size.
pub const TX_CHUNK: usize = 256;

/// Device-cfg image — the §5.3.4 layout, always `max_nr_ports = 1` and
/// `emerg_wr = 0` (EMERG_WRITE is never offered; the field exists in
/// the image because the spec layout is fixed-size).
#[derive(Debug)]
pub struct ConsoleDeviceCfg {
    img: [u8; CONSOLE_CFG_LEN],
}

impl ConsoleDeviceCfg {
    /// Build the image: `{cols, rows, max_nr_ports = 1, emerg_wr = 0}`.
    #[must_use]
    pub fn new(cols: u16, rows: u16) -> Self {
        let mut img = [0u8; CONSOLE_CFG_LEN];
        img[0..2].copy_from_slice(&cols.to_le_bytes());
        img[2..4].copy_from_slice(&rows.to_le_bytes());
        img[4..8].copy_from_slice(&1u32.to_le_bytes());
        // img[8..12] = emerg_wr — stays 0 (feature never offered).
        Self { img }
    }

    /// The raw image bytes (what the transport serves at `DEVCFG_OFF`).
    #[must_use]
    pub fn image(&self) -> &[u8; CONSOLE_CFG_LEN] {
        &self.img
    }

    /// `cols` field.
    #[must_use]
    pub fn cols(&self) -> u16 {
        u16::from_le_bytes([self.img[0], self.img[1]])
    }

    /// `rows` field.
    #[must_use]
    pub fn rows(&self) -> u16 {
        u16::from_le_bytes([self.img[2], self.img[3]])
    }
}

/// The model's defined output sink — the consumer of every byte the
/// guest puts on the transmitq (the hvc0 mirror). The K leg binds this
/// to the real door that assembles `[VMM][hvc0]`-prefixed host-log
/// lines; the host pins bind a capture closure. Bytes arrive in chain
/// order in ≤ [`TX_CHUNK`]-byte pieces — the sink sees a byte stream,
/// not messages.
pub trait ConsoleSink {
    /// Consume one chunk of guest output.
    fn emit(&mut self, bytes: &[u8]);
}

impl<F: FnMut(&[u8])> ConsoleSink for F {
    fn emit(&mut self, bytes: &[u8]) {
        self(bytes);
    }
}

/// Named console-model errors. Transport-layer failures carry the
/// transport's [`VirtioPciError`] through unchanged — including which
/// side of the routed/unroutable line they sit on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConsoleError {
    /// Transport-layer failure (notify decode, queue engine, MSI-X).
    /// `NEEDS_RESET` state is whatever the transport's own rule latched.
    Transport(VirtioPciError),
    /// A receiveq chain held a descriptor without `WRITE` — the device
    /// cannot fill a read-only buffer; the chain is a protocol violation.
    RxDescNotWritable {
        /// Descriptor-table index of the offending entry.
        index: u16,
    },
    /// A transmitq chain held a descriptor with `WRITE` — guest output
    /// buffers are device-readable only.
    TxDescWritable {
        /// Descriptor-table index of the offending entry.
        index: u16,
    },
    /// A payload copy failed inside a descriptor the engine had already
    /// bounds-validated — unreachable under a consistent `GuestMem`,
    /// named anyway (never a panic path).
    Payload {
        /// The guest-memory bounds failure.
        source: MemError,
    },
    /// `push_rx` could not stage all of the offered input: `staged`
    /// bytes were accepted, `offered - staged` were refused.
    RxPendingFull {
        /// Bytes that made it into the FIFO.
        staged: usize,
        /// Bytes the caller tried to stage.
        offered: usize,
    },
    /// The descriptor overlaps the leg-injected coverage gap -- a
    /// GPA range inside `ram_len` that the VMM's memory view does
    /// not back (the linux_leg flat window's index-0 hole). Moving
    /// bytes through it would copy a scratch stand-in, so the chain
    /// fails routed instead -- the sibling models' (`blk`/`net`/`rng`)
    /// `MemGap` ruling verbatim.
    MemGap {
        /// Ring/table index of the overlapping entry.
        index: u16,
    },
}

impl core::fmt::Display for ConsoleError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        use ConsoleError::*;
        let s = match self {
            Transport(_) => "transport error",
            RxDescNotWritable { .. } => "receiveq descriptor not writable",
            TxDescWritable { .. } => "transmitq descriptor writable",
            Payload { .. } => "console payload copy failed",
            RxPendingFull { .. } => "console input staging full",
            MemGap { .. } => "console desc overlaps unbacked memory gap",
        };
        f.write_str(s)
    }
}

/// Outcome of one chain's service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConsoleChain {
    /// Head descriptor index (the used-ring `id`).
    pub head: u16,
    /// Validated descriptor count in the chain.
    pub descs: usize,
    /// RX: bytes written into the guest's buffers. TX: bytes emitted to
    /// the sink.
    pub bytes: u64,
}

/// Outcome of one service step — `doorbell`/`service_rx`/`service_tx`
/// consume at most one chain per call (the transport's convention; the
/// VMM loops until `chain` comes back `None`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConsoleStep {
    /// The queue that ran ([`Q_RX`] or [`Q_TX`]).
    pub qid: u16,
    /// The consumed chain, or `None` when nothing was runnable — RX:
    /// no staged input or no posted buffers; TX: ring empty.
    pub chain: Option<ConsoleChain>,
    /// The interrupt decision the completion produced (`None` =
    /// suppressed by EVENT_IDX/NO_INTERRUPT, or no chain ran). The VMM
    /// owns the actual `SYS_VM_INJECT_INTERRUPT` call.
    pub irq: Option<InjectDecision>,
}

/// The virtio-console model: the transport core plus the port-0 input
/// staging FIFO. PCI config, negotiation, I/O BAR decode, doorbell
/// dispatch and MSI-X are all the 31.1 transport's; this type adds the
/// §5.3 device shape and the RX/TX data mechanics.
#[derive(Debug)]
pub struct VirtioConsole<'a> {
    dev: VirtioPciDevice<'a, CONSOLE_NQ>,
    rx_pending: [u8; RX_PENDING_CAP],
    rx_len: usize,
    mem_gap: Option<(u64, u64)>,
}

impl<'a> VirtioConsole<'a> {
    /// Build the device: PCI id `0x1043`, communication-controller class
    /// code, the §5.3.4 cfg image, `CONSOLE_FEATURES` on top of the
    /// transport set, and both queues' max `queue_max_size`.
    #[must_use]
    pub fn new(cfg: &'a ConsoleDeviceCfg, queue_max_size: u16, ram_len: u64) -> Self {
        Self {
            dev: VirtioPciDevice::new(
                CONSOLE_PCI_ID,
                CONSOLE_CLASS,
                cfg.image(),
                CONSOLE_FEATURES,
                queue_max_size,
                ram_len,
            ),
            rx_pending: [0; RX_PENDING_CAP],
            rx_len: 0,
            mem_gap: None,
        }
    }

    /// Declare a `[lo, hi)` GPA gap the memory view does not back --
    /// request descriptors overlapping it fail `MemGap` at service
    /// time. Leg-side injection; the model needs no other coverage
    /// knowledge (the sibling models' convention verbatim).
    pub fn set_mem_gap(&mut self, lo: u64, hi: u64) {
        self.mem_gap = Some((lo, hi));
    }

    /// The transport core, read-only — status byte, feature masks, ISR,
    /// BAR bases, queue engines, `queue_notify_gpa`.
    #[must_use]
    pub fn transport(&self) -> &VirtioPciDevice<'a, CONSOLE_NQ> {
        &self.dev
    }

    /// Bytes of staged console input awaiting a posted RX buffer.
    #[must_use]
    pub fn rx_pending_len(&self) -> usize {
        self.rx_len
    }

    // ── guest-facing surfaces (the exit-driven paths) ────────────────

    /// PCI config-space read — forwarded verbatim.
    pub fn cfg_read(&self, offset: u16, size: u8) -> Result<u32, VirtioPciError> {
        self.dev.cfg_read(offset, size)
    }

    /// PCI config-space write — forwarded verbatim (BAR probe/base and
    /// MSI-X enable are transport semantics; the console layer adds
    /// nothing to them).
    pub fn cfg_write(&mut self, offset: u16, size: u8, value: u32) -> Result<bool, VirtioPciError> {
        self.dev.cfg_write(offset, size, value)
    }

    /// I/O BAR read — forwarded verbatim (ISR clear-on-read included).
    pub fn io_read(&mut self, port: u16, size: u8) -> Result<u32, VirtioPciError> {
        self.dev.io_read(port, size)
    }

    /// I/O BAR write — the transport handles every rule; the model adds
    /// one: a status-0 reset drops staged console input with the rest of
    /// the session state (input is bound to a live session, not to a
    /// device back at ACK-less reset).
    pub fn io_write(&mut self, port: u16, size: u8, value: u32) -> Result<(), VirtioPciError> {
        let was = self.dev.device_status();
        let r = self.dev.io_write(port, size, value);
        if was != 0 && self.dev.device_status() == 0 {
            self.rx_len = 0;
        }
        r
    }

    /// Stage host→guest console input. Stages `min(free, offered)`;
    /// returns `Err(RxPendingFull { staged, offered })` when the FIFO
    /// could not take it all — the refused tail is never silent.
    ///
    /// Staged bytes are served by the next `service_rx`/`doorbell` call
    /// — the VMM calls `service_rx` when input arrives and lets
    /// `doorbell` cover the buffer-posted side. No device-state gate:
    /// staging before DRIVER_OK is the VMM's policy call.
    pub fn push_rx(&mut self, bytes: &[u8]) -> Result<usize, ConsoleError> {
        let free = RX_PENDING_CAP - self.rx_len;
        let n = free.min(bytes.len());
        self.rx_pending[self.rx_len..self.rx_len + n].copy_from_slice(&bytes[..n]);
        self.rx_len += n;
        if n < bytes.len() {
            return Err(ConsoleError::RxPendingFull {
                staged: n,
                offered: bytes.len(),
            });
        }
        Ok(n)
    }

    /// The notify-BAR `Npf` — decode the queue, run its one-chain
    /// service. `qid` is `< CONSOLE_NQ` by `notify_decode` construction,
    /// so non-RX is TX.
    pub fn doorbell(
        &mut self,
        mem: &mut GuestMem,
        gpa: u64,
        sink: &mut impl ConsoleSink,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<ConsoleStep, ConsoleError> {
        let qid = self
            .dev
            .notify_decode(gpa)
            .map_err(ConsoleError::Transport)?;
        if qid == Q_RX {
            self.service_rx(mem, scratch)
        } else {
            self.service_tx(mem, sink, scratch)
        }
    }

    /// Serve the receiveq: if input is staged and a chain is posted,
    /// fill the chain's writable descriptors in order (a descriptor may
    /// be partially filled; the chain completes with the bytes written),
    /// drain the FIFO, complete the chain, evaluate the interrupt.
    /// At most one chain per call — the VMM loops.
    pub fn service_rx(
        &mut self,
        mem: &mut GuestMem,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<ConsoleStep, ConsoleError> {
        // A kick/service on a queue the driver never enabled is a
        // routed violation — checked before the empty-wire early-out
        // so it can never hide behind `rx_len() == 0` (net.rs sibling
        // order: NotifyUnconfiguredQueue + NEEDS_RESET first).
        if self.dev.queue_engine(Q_RX).is_none() {
            return Err(self.fail(ConsoleError::Transport(
                VirtioPciError::NotifyUnconfiguredQueue { qid: Q_RX },
            )));
        }
        if self.rx_len == 0 {
            return Ok(Self::idle(Q_RX));
        }
        let chain = match self.pop(Q_RX, mem, scratch)? {
            Some(c) => c,
            None => return Ok(Self::idle(Q_RX)),
        };
        let descs = self.chain_descs(&chain, scratch)?;
        // Direction gate: every data descriptor must be device-writable.
        // No byte is written before the whole chain passes.
        for d in Self::data_descs(descs) {
            if !d.writable {
                return Err(self.fail(ConsoleError::RxDescNotWritable { index: d.index }));
            }
        }
        if let Some((lo, hi)) = self.mem_gap {
            for d in Self::data_descs(descs) {
                if d.addr < hi && d.addr + u64::from(d.len) > lo {
                    return Err(self.fail(ConsoleError::MemGap { index: d.index }));
                }
            }
        }
        let mut consumed = 0usize;
        for d in Self::data_descs(descs) {
            if consumed >= self.rx_len {
                break;
            }
            let n = (d.len as usize).min(self.rx_len - consumed);
            if n == 0 {
                continue;
            }
            mem.copy_in(d.addr, &self.rx_pending[consumed..consumed + n])
                .map_err(|source| self.fail(ConsoleError::Payload { source }))?;
            consumed += n;
        }
        self.rx_pending.copy_within(consumed..self.rx_len, 0);
        self.rx_len -= consumed;
        // `consumed` ≤ RX_PENDING_CAP — the u32 cast cannot truncate.
        let irq = self.complete_and_raise(Q_RX, mem, &chain, consumed as u32)?;
        Ok(ConsoleStep {
            qid: Q_RX,
            chain: Some(ConsoleChain {
                head: chain.head,
                descs: chain.len,
                bytes: consumed as u64,
            }),
            irq,
        })
    }

    /// Serve the transmitq: pop one chain, gate every data descriptor on
    /// device-readable, then stream the payload to the sink in
    /// [`TX_CHUNK`] pieces and complete the chain (used len 0 — the
    /// device writes nothing back). At most one chain per call.
    pub fn service_tx(
        &mut self,
        mem: &mut GuestMem,
        sink: &mut impl ConsoleSink,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<ConsoleStep, ConsoleError> {
        let chain = match self.pop(Q_TX, mem, scratch)? {
            Some(c) => c,
            None => return Ok(Self::idle(Q_TX)),
        };
        let descs = self.chain_descs(&chain, scratch)?;
        for d in Self::data_descs(descs) {
            if d.writable {
                return Err(self.fail(ConsoleError::TxDescWritable { index: d.index }));
            }
        }
        if let Some((lo, hi)) = self.mem_gap {
            for d in Self::data_descs(descs) {
                if d.addr < hi && d.addr + u64::from(d.len) > lo {
                    return Err(self.fail(ConsoleError::MemGap { index: d.index }));
                }
            }
        }
        let mut emitted = 0u64;
        let mut chunk = [0u8; TX_CHUNK];
        for d in Self::data_descs(descs) {
            let mut off = 0u64;
            while off < u64::from(d.len) {
                // `addr + off` cannot overflow: addr+len was validated.
                let n = (u64::from(d.len) - off).min(TX_CHUNK as u64) as usize;
                mem.copy_out(d.addr + off, &mut chunk[..n])
                    .map_err(|source| self.fail(ConsoleError::Payload { source }))?;
                sink.emit(&chunk[..n]);
                off += n as u64;
                emitted += n as u64;
            }
        }
        let irq = self.complete_and_raise(Q_TX, mem, &chain, 0)?;
        Ok(ConsoleStep {
            qid: Q_TX,
            chain: Some(ConsoleChain {
                head: chain.head,
                descs: chain.len,
                bytes: emitted,
            }),
            irq,
        })
    }

    // ── internals ────────────────────────────────────────────────────

    fn idle(qid: u16) -> ConsoleStep {
        ConsoleStep {
            qid,
            chain: None,
            irq: None,
        }
    }

    /// Pop one validated chain off `qid`'s avail ring — the transport's
    /// doorbell semantics mirrored: unconfigured queue is
    /// `NotifyUnconfiguredQueue` + `NEEDS_RESET`; engine violations are
    /// `Queue(..)` + `NEEDS_RESET`.
    fn pop(
        &mut self,
        qid: u16,
        mem: &GuestMem,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<Option<AvailChain>, ConsoleError> {
        if self.dev.needs_reset() {
            return Err(ConsoleError::Transport(VirtioPciError::DeviceNeedsReset));
        }
        if self.dev.queue_engine(qid).is_none() {
            return Err(self.fail(ConsoleError::Transport(
                VirtioPciError::NotifyUnconfiguredQueue { qid },
            )));
        }
        match self.dev.queue_engine_mut(qid) {
            Some(e) => match e.pop_avail(mem, scratch) {
                Ok(chain) => Ok(chain),
                Err(e) => Err(self.fail(ConsoleError::Transport(VirtioPciError::Queue(e)))),
            },
            // Checked live above; fail closed rather than panic.
            None => Err(self.fail(ConsoleError::Transport(
                VirtioPciError::NotifyUnconfiguredQueue { qid },
            ))),
        }
    }

    /// The validated-descriptor prefix of `scratch` for `chain` —
    /// `pop`/`walk_chain` bounded `chain.len` to the scratch length
    /// (`ScratchTooSmall` otherwise), so this is a re-check, not trust.
    fn chain_descs<'s>(
        &mut self,
        chain: &AvailChain,
        scratch: &'s [Option<ValidatedDesc>],
    ) -> Result<&'s [Option<ValidatedDesc>], ConsoleError> {
        scratch.get(..chain.len).ok_or_else(|| {
            self.fail(ConsoleError::Transport(VirtioPciError::Queue(
                VirtqError::ScratchTooSmall {
                    need: chain.len,
                    have: scratch.len(),
                },
            )))
        })
    }

    /// Iterate the chain's data descriptors — every validated desc
    /// except an indirect table's outer shell. The engine pushes the
    /// shell into scratch as the last `TableKind::Direct` entry
    /// immediately before the table's `Indirect` entries, so the shell
    /// is exactly that last `Direct` desc iff any `Indirect` desc
    /// exists (spec §2.7.5.3: the shell's `addr`/`len` name the table
    /// itself — never data bytes — and its `WRITE` flag carries no
    /// direction meaning). A `Direct` desc ahead of the shell is legal
    /// chain data in a mixed chain and stays.
    fn data_descs(descs: &[Option<ValidatedDesc>]) -> impl Iterator<Item = ValidatedDesc> + '_ {
        let shell = if descs
            .iter()
            .flatten()
            .any(|d| d.table == TableKind::Indirect)
        {
            descs
                .iter()
                .rposition(|d| matches!(d, Some(d) if d.table == TableKind::Direct))
        } else {
            None
        };
        descs
            .iter()
            .enumerate()
            .filter_map(move |(i, d)| if Some(i) == shell { None } else { *d })
    }

    /// Complete the chain (`written` bytes reported to the driver) then
    /// evaluate the queue's interrupt suppression — the IRQ decision the
    /// VMM turns into `SYS_VM_INJECT_INTERRUPT`.
    fn complete_and_raise(
        &mut self,
        qid: u16,
        mem: &mut GuestMem,
        chain: &AvailChain,
        written: u32,
    ) -> Result<Option<InjectDecision>, ConsoleError> {
        let r = self
            .dev
            .queue_engine_mut(qid)
            .map(|e| e.complete(mem, chain, written));
        match r {
            Some(Ok(_)) => {}
            Some(Err(e)) => {
                return Err(self.fail(ConsoleError::Transport(VirtioPciError::Queue(e))));
            }
            None => {
                return Err(self.fail(ConsoleError::Transport(
                    VirtioPciError::NotifyUnconfiguredQueue { qid },
                )));
            }
        }
        self.dev
            .raise_queue_irq(mem, qid)
            .map_err(ConsoleError::Transport)
    }

    /// Fail with `NEEDS_RESET` latched; the caller returns the error.
    fn fail(&mut self, e: ConsoleError) -> ConsoleError {
        self.dev.set_needs_reset();
        e
    }
}
