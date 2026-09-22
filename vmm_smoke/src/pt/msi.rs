//! The message-signaled delivery model (36.4 / A-36-2's vmm half).
//!
//! The INTx chain ([`super::ioapic`]) owns the pin-route → inject →
//! EOI → `IRQ_ACK` choreography for line interrupts. Message-signaled
//! interrupts are a different shape: there is no RTE and no shared
//! line — the kernel's row-77 door mints one `Interrupt` cap per
//! bound device table index and delivers the bound notification when
//! the device's MSI fires through the authored IRTE.
//!
//! This model keeps the per-vector bookkeeping the choreography
//! needs:
//!
//! - **`bind`** — the row-77 verb through [`PtDoor`]: mint the lazy
//!   singleton `Interrupt` cap for `table_index` into `out_slot`,
//!   bound to `notification`/`badge`, returning the authored
//!   remappable `(addr, data)` pair the caller publishes into the
//!   device's MSI/MSI-X entry (the real MSI-X table entry through
//!   the claim's IoMem, or the shadowed MSI cap's fields).
//! - **`program`** — the guest-side programming surface: the vector
//!   the guest's driver meant for that entry. The model records it
//!   per index — `notify` injects what the guest programmed, never
//!   the IRTE's kernel vector. Under the passthrough table policy
//!   (P36-R3) a guest's raw entry lands in the real table and its
//!   data field is the guest vector; on TCG the leg supplies the
//!   vector a guest would have programmed.
//! - **`notify`** — map the accumulated notification badges back to
//!   the bound index and `VM_INJECT` the guest's programmed vector.
//!   An observed badge on an unprogrammed index is
//!   [`NotifyOutcome::Unprogrammed`] — evidence, never a fabricated
//!   injection.
//!
//! MSI is edge semantics: no in-flight tracking, no coalescing — each
//! observed notification injects once. `SYS_IRQ_ACK` on the minted
//! cap is the binding's re-arm (36.3), driven by the caller after the
//! guest's EOI — the model exposes [`Msi::ack`] for it.

#![forbid(unsafe_code)]

use super::PtDoor;

/// Bound vectors the model tracks — MSI supports 32 per function,
/// MSI-X up to 2048; the ptgpu profile binds every table entry of the
/// GPU's vectors=3 surface plus one index per sibling leg (e1000
/// index 0, vblk index 1, input indices 0..1) — 8 is the honest
/// bound across the grown arc.
pub const MAX_MSI_ROUTES: usize = 8;

/// One bound table index's runtime state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Route {
    /// The minted `Interrupt` cap's slot — the `IRQ_ACK` re-arm target.
    cap_slot: u64,
    /// The device table index the mint names.
    table_index: u64,
    /// The badge the bound notification asserts.
    badge: u64,
    /// The authored remappable pair the door returned — what the
    /// caller publishes into the MSI/MSI-X entry.
    addr: u32,
    /// `data` half of the authored pair.
    data: u32,
    /// The guest's programmed vector — the inject target; `None`
    /// until [`Msi::program`] records it.
    vector: Option<u8>,
}

/// Outcome of [`Msi::notify`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotifyOutcome {
    /// A bound badge fired — the guest's programmed `vector` for
    /// `table_index` was injected.
    Injected { table_index: u64, vector: u8 },
    /// A bound badge fired but the guest never programmed the entry —
    /// nothing injected (evidence only).
    Unprogrammed { table_index: u64 },
}

/// The leg refusals — the door's own code carried verbatim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsiError {
    /// `SYS_INTERRUPT_MSI_BIND` refused (typed matrix carried).
    Bind { code: u64 },
    /// `SYS_IRQ_ACK` on the minted cap refused.
    Ack { code: u64 },
    /// `SYS_VM_INJECT_INTERRUPT` refused.
    Inject { code: u64 },
}

impl core::fmt::Display for MsiError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Bind { code } => write!(f, "Bind({code:#x})"),
            Self::Ack { code } => write!(f, "Ack({code:#x})"),
            Self::Inject { code } => write!(f, "Inject({code:#x})"),
        }
    }
}

impl super::PtError for MsiError {}

/// Per-vector message-signaled state for one pt domain. Device-
/// agnostic: each call takes the door for the device it names — the
/// e1000's claim door and the vblk's claim door share one model.
#[derive(Default)]
pub struct Msi {
    /// Bound routes, in bind order.
    routes: [Option<Route>; MAX_MSI_ROUTES],
}

impl Msi {
    /// An empty route table.
    #[must_use]
    pub fn new() -> Self {
        Self {
            routes: [None; MAX_MSI_ROUTES],
        }
    }

    fn route(&self, table_index: u64) -> Option<&Route> {
        self.routes
            .iter()
            .flatten()
            .find(|r| r.table_index == table_index)
    }

    /// The authored pair a bound index carries — `None` if unbound.
    #[must_use]
    pub fn authored(&self, table_index: u64) -> Option<(u32, u32)> {
        self.route(table_index).map(|r| (r.addr, r.data))
    }

    /// The minted cap slot for a bound index — the `IRQ_ACK` target.
    #[must_use]
    pub fn cap_slot(&self, table_index: u64) -> Option<u64> {
        self.route(table_index).map(|r| r.cap_slot)
    }

    /// Whether `table_index` is already bound — the caller's dedupe
    /// evidence (the kernel refuses a rebind itself; the model
    /// mirrors the same answer without spending a door call).
    #[must_use]
    pub fn is_bound(&self, table_index: u64) -> bool {
        self.route(table_index).is_some()
    }

    /// The row-77 bind: `SYS_INTERRUPT_MSI_BIND` through the supplied
    /// device's door — `notification`/`badge` the bound notification,
    /// `out_slot` the minted cap's landing slot. Records the route and
    /// returns the authored `(addr, data)` pair.
    pub fn bind(
        &mut self,
        door: &mut impl PtDoor,
        table_index: u64,
        notification: u64,
        badge: u64,
        out_slot: u64,
    ) -> Result<(u32, u32), MsiError> {
        let (addr, data) = door
            .interrupt_msi_bind(table_index, notification, badge, out_slot)
            .map_err(|code| MsiError::Bind { code })?;
        if let Some(slot) = self.routes.iter_mut().find(|r| r.is_none()) {
            *slot = Some(Route {
                cap_slot: out_slot,
                table_index,
                badge,
                addr,
                data,
                vector: None,
            });
        }
        Ok((addr, data))
    }

    /// Record the guest's programmed vector for a bound index —
    /// called when the VMM-side programming surface observes the
    /// guest's entry data (passthrough table) or supplies it (the TCG
    /// leg's guest-role writes). Returns the authored pair to publish,
    /// `None` when the index was never bound.
    pub fn program(&mut self, table_index: u64, vector: u8) -> Option<(u32, u32)> {
        let route = self
            .routes
            .iter_mut()
            .flatten()
            .find(|r| r.table_index == table_index)?;
        route.vector = Some(vector);
        Some((route.addr, route.data))
    }

    /// The notification leg: for each bound index whose badge sits in
    /// `badges_seen` (the choreo's accumulated notification bits),
    /// `VM_INJECT` the guest's programmed vector. Writes up to
    /// `out.len()` outcomes in route order and returns how many fired
    /// — inject failures surface as the door's code.
    pub fn notify(
        &mut self,
        door: &mut impl PtDoor,
        badges_seen: u64,
        out: &mut [NotifyOutcome],
    ) -> Result<usize, MsiError> {
        let mut n = 0;
        for route in self.routes.iter().flatten() {
            if route.badge & badges_seen == 0 {
                continue;
            }
            if n >= out.len() {
                break;
            }
            out[n] = match route.vector {
                Some(vector) => {
                    door.vm_inject(vector)
                        .map_err(|code| MsiError::Inject { code })?;
                    NotifyOutcome::Injected {
                        table_index: route.table_index,
                        vector,
                    }
                }
                None => NotifyOutcome::Unprogrammed {
                    table_index: route.table_index,
                },
            };
            n += 1;
        }
        Ok(n)
    }

    /// `IRQ_ACK` on a bound index's minted cap — the binding re-arm
    /// (edge semantics; the caller drives it after the guest's EOI).
    /// `None` when the index was never bound.
    pub fn ack(
        &mut self,
        door: &mut impl PtDoor,
        table_index: u64,
    ) -> Option<Result<(), MsiError>> {
        let cap_slot = self.route(table_index)?.cap_slot;
        Some(
            door.irq_ack(cap_slot)
                .map_err(|code| MsiError::Ack { code }),
        )
    }
}
