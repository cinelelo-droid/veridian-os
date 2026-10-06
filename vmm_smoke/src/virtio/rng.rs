//! virtio-rng device model -- spec sec 5.5 (lane `w13-virtio-rng`,
//! `docs/adr/W13_VIRTIO_RNG.md`).
//!
//! One requestq (queue 0 -- the only queue the spec assigns), no
//! device-specific configuration and no device feature bits (spec
//! sec 5.5.1: "None currently defined" for both), and the sec 5.5.6
//! requestq fill/drain service on top of the 31.1 PCI transport and
//! the split-virtqueue engine. No second virtqueue implementation
//! exists here.
//!
//! Requestq semantics: the guest posts device-writable descriptor
//! chains ("empty" buffers for the device to fill with entropy);
//! the device fills each posted span through [`RngBackend::fill`]
//! and completes the chain with `used.len` = bytes written
//! guest-side. Queue-empty idles (posted or not, an empty avail
//! ring is never a violation); a device-readable descriptor on the
//! requestq is a routed protocol violation -- a named [`RngError`]
//! plus `DEVICE_NEEDS_RESET`, the same two-class split the hostile
//! suite pins on console/vsock/blk/net. A backend short-fill is an
//! execution outcome, not a violation: the chain completes with
//! what the source delivered (a drained source returns its rest
//! pending, and `used.len` tells the driver exactly what landed).
//!
//! The entropy itself is the caller's through [`RngBackend`] --
//! `fill` for bytes the source produces. The K leg binds
//! `W13Entropy`: a seeded xorshift64* PRNG keyed off the named
//! constant `W13_RNG_SEED` -- deterministic and NON-CRYPTOGRAPHIC,
//! named verbatim in the ADR/lane doc (a real entropy feed is a
//! parked leg; nothing here claims hardware entropy). Host pins
//! bind scripted sources.
//!
//! `no_std`, `forbid(unsafe_code)`, no alloc -- entropy streams
//! descriptor-by-descriptor in [`CHUNK`]-size chunks through a stack
//! bounce buffer; nothing here prints. Evidence class H (host pins
//! `r_w13_virtio_rng`); the guest probe leg is attempted verbatim in
//! `kernel/logs/w13-virtio-rng/` or parked with its blocker named in
//! `docs/tracku/W13_VIRTIO_RNG.md`.

#![forbid(unsafe_code)]

use super::guestmem::{GuestMem, MemError};
use super::pci::{InjectDecision, VirtioPciDevice, VirtioPciError};
use super::queue::{AvailChain, TableKind, ValidatedDesc, VirtqError};

/// virtio device id for entropy (spec sec 5.5).
pub const VIRTIO_DEV_RNG: u16 = 4;
/// Non-transitional PCI device id (`0x1040 + virtio id`).
pub const RNG_PCI_ID: u16 = 0x1040 + VIRTIO_DEV_RNG;
/// PCI class code in the transport's `{class,subclass,prog_if}`
/// packing: unclassified / "others" -- what QEMU exposes for
/// virtio-rng (`PCI_CLASS_OTHERS` 0xff00; entropy has no spec-
/// assigned class).
pub const RNG_CLASS: u32 = 0xFF_00_00;

/// Queue count -- the single requestq (the spec assigns exactly
/// one queue: index 0, the "request queue").
pub const RNG_NQ: usize = 1;
/// Queue index of the requestq.
pub const Q_REQ: u16 = 0;

/// Every per-device feature this model offers -- the empty set.
/// Spec sec 5.5.1: "Device configuration: none currently defined.
/// Device feature bits: none currently defined." The offered mask
/// the transport sees is [`super::pci::TRANSPORT_FEATURES`] alone.
pub const RNG_FEATURES: u64 = 0;

/// Device-cfg image byte length (spec sec 5.5.1: no device-specific
/// configuration exists for entropy, so the image is zero bytes --
/// the DEVICE_CFG capability reports length 0 and every past-end
/// read returns the defined zeros).
pub const RNG_CFG_LEN: usize = 0;

/// Chunk bound for entropy streaming -- one bounce-buffer fill;
/// each `copy_in` is bounded by both the desc tail and this stack
/// buffer (the hwrng request shape is small -- Linux posts
/// 128-byte buffers -- but the bound is on the write path, not
/// the request).
pub const CHUNK: usize = 512;

/// Device-cfg image -- the sec 5.5.1 empty layout: no fields at all.
/// The struct exists so the leg/pins hold a typed cfg object the
/// same way the blk/net models do; its image is zero bytes.
#[derive(Debug)]
pub struct RngDeviceCfg {
    img: [u8; RNG_CFG_LEN],
}

impl RngDeviceCfg {
    /// Build the image -- there are no fields to set.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            img: [0u8; RNG_CFG_LEN],
        }
    }

    /// The raw image bytes (what the transport serves at
    /// `DEVCFG_OFF`) -- empty by spec.
    #[must_use]
    pub fn image(&self) -> &[u8; RNG_CFG_LEN] {
        &self.img
    }
}

impl Default for RngDeviceCfg {
    fn default() -> Self {
        Self::new()
    }
}

/// The entropy source -- where filled bytes come from.
/// Implemented by the leg's `W13Entropy` (the seeded xorshift64*
/// PRNG -- deterministic, NON-CRYPTOGRAPHIC, named verbatim in the
/// ADR) and by pin scripts. `dst` is already bounds- and
/// direction-validated before a call lands: the returned count is
/// the bytes actually produced (`<= dst.len()`; 0 = the source
/// has nothing right now -- a drained source, never a violation).
pub trait RngBackend {
    /// Fill `dst` with entropy -- returns bytes written.
    fn fill(&mut self, dst: &mut [u8]) -> usize;
}

/// Named rng-model errors. Transport-layer failures carry the
/// transport's [`VirtioPciError`] through unchanged -- including
/// which side of the routed/unroutable line they sit on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RngError {
    /// Transport-layer failure (notify decode, queue engine, MSI-X).
    /// `NEEDS_RESET` state is whatever the transport's own rule
    /// latched.
    Transport(VirtioPciError),
    /// A requestq descriptor is device-readable -- requestq buffers
    /// are device-writable only (sec 5.5.6: the driver posts buffers
    /// the device fills). A readable desc is unfillable, hence a
    /// routed violation rather than a skip.
    DescNotWritable {
        /// Ring/table index of the offending entry.
        index: u16,
    },
    /// A guest-memory copy failed inside a descriptor the engine
    /// had already bounds-validated -- unreachable under a
    /// consistent `GuestMem`, named anyway (never a panic path).
    Payload {
        /// The guest-memory bounds failure.
        source: MemError,
    },
    /// The descriptor overlaps the leg-injected coverage gap -- a
    /// GPA range inside `ram_len` that the VMM's memory view does
    /// not back (the linux_leg flat window's index-0 hole).
    /// Filling it would write through a scratch stand-in, so the
    /// chain fails routed instead.
    MemGap {
        /// Ring/table index of the overlapping entry.
        index: u16,
    },
}

impl core::fmt::Display for RngError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        use RngError::*;
        let s = match self {
            Transport(_) => "transport error",
            DescNotWritable { .. } => "rng requestq desc not device-writable",
            Payload { .. } => "rng payload copy failed",
            MemGap { .. } => "rng desc overlaps unbacked memory gap",
        };
        f.write_str(s)
    }
}

/// Outcome of one chain's service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RngChain {
    /// Head descriptor index (the used-ring `id`).
    pub head: u16,
    /// Validated descriptor count in the chain (shell included).
    pub descs: usize,
    /// The queue that ran (always [`Q_REQ`] -- one queue exists).
    pub qid: u16,
    /// Entropy bytes written guest-side.
    pub bytes: u64,
}

/// Outcome of one service step -- `doorbell`/`service` consume at
/// most one chain per call (the transport's convention; the VMM
/// loops until `chain` comes back `None`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RngStep {
    /// The queue that ran (always [`Q_REQ`]).
    pub qid: u16,
    /// The consumed chain, or `None` when nothing was posted.
    pub chain: Option<RngChain>,
    /// The interrupt decision the completion produced (`None` =
    /// suppressed by EVENT_IDX/NO_INTERRUPT, or no chain ran). The
    /// VMM owns the actual `SYS_VM_INJECT_INTERRUPT` call.
    pub irq: Option<InjectDecision>,
}

/// The virtio-rng model: the transport core plus the sec 5.5.6
/// requestq fill state machine. PCI config, negotiation, I/O BAR
/// decode, doorbell dispatch and MSI-X are all the 31.1
/// transport's; this type adds the entropy device shape.
#[derive(Debug)]
pub struct VirtioRng<'a> {
    dev: VirtioPciDevice<'a, RNG_NQ>,
    /// Leg-injected coverage gap `[lo, hi)` -- a GPA range the
    /// memory view does not back even though the descriptor
    /// engine's `ram_len` bound admits it (the linux_leg flat
    /// window's index-0 hole). `None` = complete coverage.
    mem_gap: Option<(u64, u64)>,
}

impl<'a> VirtioRng<'a> {
    /// Build the device: PCI id `0x1044`, unclassified class code,
    /// the empty sec 5.5.1 cfg image, no per-device features on top of
    /// the transport set, and the requestq's max `queue_max_size`.
    #[must_use]
    pub fn new(cfg: &'a RngDeviceCfg, queue_max_size: u16, ram_len: u64) -> Self {
        Self {
            dev: VirtioPciDevice::new(
                RNG_PCI_ID,
                RNG_CLASS,
                cfg.image(),
                RNG_FEATURES,
                queue_max_size,
                ram_len,
            ),
            mem_gap: None,
        }
    }

    /// Declare a `[lo, hi)` GPA gap the memory view does not back --
    /// request descriptors overlapping it fail `MemGap` at service
    /// time. Leg-side injection; the model needs no other coverage
    /// knowledge.
    pub fn set_mem_gap(&mut self, lo: u64, hi: u64) {
        self.mem_gap = Some((lo, hi));
    }

    /// The transport core, read-only -- status byte, feature masks,
    /// ISR, BAR bases, queue engines, `queue_notify_gpa`.
    #[must_use]
    pub fn transport(&self) -> &VirtioPciDevice<'a, RNG_NQ> {
        &self.dev
    }

    // -- guest-facing surfaces (the exit-driven paths) ------------

    /// PCI config-space read -- forwarded verbatim.
    pub fn cfg_read(&self, offset: u16, size: u8) -> Result<u32, VirtioPciError> {
        self.dev.cfg_read(offset, size)
    }

    /// PCI config-space write -- forwarded verbatim (BAR probe/base
    /// and MSI-X enable are transport semantics; the rng layer adds
    /// nothing to them).
    pub fn cfg_write(&mut self, offset: u16, size: u8, value: u32) -> Result<bool, VirtioPciError> {
        self.dev.cfg_write(offset, size, value)
    }

    /// I/O BAR read -- forwarded verbatim (ISR clear-on-read
    /// included).
    pub fn io_read(&mut self, port: u16, size: u8) -> Result<u32, VirtioPciError> {
        self.dev.io_read(port, size)
    }

    /// I/O BAR write -- forwarded verbatim (the model keeps no
    /// session-bound state a reset could drop, so the status-0 write
    /// needs no extra arm).
    pub fn io_write(&mut self, port: u16, size: u8, value: u32) -> Result<(), VirtioPciError> {
        self.dev.io_write(port, size, value)
    }

    /// The notify-BAR `Npf` -- decode the queue, run its one-chain
    /// service. `qid` is `< RNG_NQ` by `notify_decode` construction,
    /// so it is always [`Q_REQ`].
    pub fn doorbell(
        &mut self,
        mem: &mut GuestMem,
        gpa: u64,
        backend: &mut impl RngBackend,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<RngStep, RngError> {
        let _qid = self.dev.notify_decode(gpa).map_err(RngError::Transport)?;
        self.service(mem, backend, scratch)
    }

    /// Serve the requestq: pop one validated chain, check the
    /// sec 5.5.6 buffer shape (every real descriptor device-writable),
    /// fill each posted span from `backend` chunked through the
    /// bounce buffer, complete with `used.len` = bytes written
    /// guest-side, evaluate the interrupt. A backend short-fill ends
    /// the chain early -- the source is drained, the driver gets
    /// exactly what landed (never a fabricated rest). At most one
    /// chain per call -- the VMM loops.
    pub fn service(
        &mut self,
        mem: &mut GuestMem,
        backend: &mut impl RngBackend,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<RngStep, RngError> {
        let chain = match self.pop(mem, scratch)? {
            Some(c) => c,
            None => return Ok(Self::idle()),
        };
        let descs = self.chain_descs(&chain, scratch)?;
        // Direction + gap gates -- the whole chain is checked
        // before a byte moves, so a violation never leaves a
        // partial fill.
        for d in Self::request_descs(descs) {
            if !d.writable {
                return Err(self.fail(RngError::DescNotWritable { index: d.index }));
            }
        }
        if let Some((lo, hi)) = self.mem_gap {
            for d in Self::request_descs(descs) {
                if d.addr < hi && d.addr + u64::from(d.len) > lo {
                    return Err(self.fail(RngError::MemGap { index: d.index }));
                }
            }
        }
        // Fill: each desc's span in CHUNK slices; a `fill` short
        // read means the source drained mid-chain -- the chain
        // still completes, with exactly what the source gave.
        let mut buf = [0u8; CHUNK];
        let mut filled = 0u64;
        'fill: for d in Self::request_descs(descs) {
            let mut at = 0u64;
            while at < u64::from(d.len) {
                let n = (u64::from(d.len) - at).min(CHUNK as u64) as usize;
                let got = backend.fill(&mut buf[..n]);
                if got == 0 {
                    break 'fill;
                }
                let put = got.min(n);
                mem.copy_in(d.addr + at, &buf[..put])
                    .map_err(|source| self.fail(RngError::Payload { source }))?;
                filled += put as u64;
                at += put as u64;
                if got < n {
                    break 'fill;
                }
            }
        }
        let irq = self.complete_and_raise(mem, &chain, filled as u32)?;
        Ok(RngStep {
            qid: Q_REQ,
            chain: Some(RngChain {
                head: chain.head,
                descs: chain.len,
                qid: Q_REQ,
                bytes: filled,
            }),
            irq,
        })
    }

    // -- internals ------------------------------------------------

    fn idle() -> RngStep {
        RngStep {
            qid: Q_REQ,
            chain: None,
            irq: None,
        }
    }

    /// Pop one validated chain off the requestq -- the transport's
    /// doorbell semantics mirrored: unconfigured queue is
    /// `NotifyUnconfiguredQueue` + `NEEDS_RESET`; engine violations
    /// are `Queue(..)` + `NEEDS_RESET`.
    fn pop(
        &mut self,
        mem: &GuestMem,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<Option<AvailChain>, RngError> {
        if self.dev.needs_reset() {
            return Err(RngError::Transport(VirtioPciError::DeviceNeedsReset));
        }
        if self.dev.queue_engine(Q_REQ).is_none() {
            return Err(self.fail(RngError::Transport(
                VirtioPciError::NotifyUnconfiguredQueue { qid: Q_REQ },
            )));
        }
        match self.dev.queue_engine_mut(Q_REQ) {
            Some(e) => match e.pop_avail(mem, scratch) {
                Ok(chain) => Ok(chain),
                Err(e) => Err(self.fail(RngError::Transport(VirtioPciError::Queue(e)))),
            },
            // Checked live above; fail closed rather than panic.
            None => Err(self.fail(RngError::Transport(
                VirtioPciError::NotifyUnconfiguredQueue { qid: Q_REQ },
            ))),
        }
    }

    /// The validated-descriptor prefix of `scratch` for `chain` --
    /// `pop`/`walk_chain` bounded `chain.len` to the scratch length
    /// (`ScratchTooSmall` otherwise), so this is a re-check, not
    /// trust.
    fn chain_descs<'s>(
        &mut self,
        chain: &AvailChain,
        scratch: &'s [Option<ValidatedDesc>],
    ) -> Result<&'s [Option<ValidatedDesc>], RngError> {
        scratch.get(..chain.len).ok_or_else(|| {
            self.fail(RngError::Transport(VirtioPciError::Queue(
                VirtqError::ScratchTooSmall {
                    need: chain.len,
                    have: scratch.len(),
                },
            )))
        })
    }

    /// Iterate the chain's real descriptors -- every validated desc
    /// except an indirect table's outer shell (same construction as
    /// the blk/net models: the engine pushes the shell as a
    /// `TableKind::Direct` entry immediately before the table's
    /// `Indirect` entries, so the shell is exactly the last
    /// `Direct` desc iff any `Indirect` desc exists).
    fn request_descs<'s>(
        descs: &'s [Option<ValidatedDesc>],
    ) -> impl Iterator<Item = ValidatedDesc> + 's {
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

    /// Complete the chain (`written` bytes reported to the driver)
    /// then evaluate the queue's interrupt suppression -- the IRQ
    /// decision the VMM turns into `SYS_VM_INJECT_INTERRUPT`.
    fn complete_and_raise(
        &mut self,
        mem: &mut GuestMem,
        chain: &AvailChain,
        written: u32,
    ) -> Result<Option<InjectDecision>, RngError> {
        let r = self
            .dev
            .queue_engine_mut(Q_REQ)
            .map(|e| e.complete(mem, chain, written));
        match r {
            Some(Ok(_)) => {}
            Some(Err(e)) => return Err(self.fail(RngError::Transport(VirtioPciError::Queue(e)))),
            None => {
                return Err(self.fail(RngError::Transport(
                    VirtioPciError::NotifyUnconfiguredQueue { qid: Q_REQ },
                )));
            }
        }
        self.dev
            .raise_queue_irq(mem, Q_REQ)
            .map_err(RngError::Transport)
    }

    /// Fail with `NEEDS_RESET` latched; the caller returns the error.
    fn fail(&mut self, e: RngError) -> RngError {
        self.dev.set_needs_reset();
        e
    }
}
