//! Typed interrupt sources and deterministic, bounded interrupt routing.
//!
//! This module models policy only. It does not program an interrupt
//! controller, write an MSI payload, access an APIC/GIC register, or perform
//! any real hardware operation.

use crate::platform::error::{PlatformError, Result};
use crate::platform::topology::{CpuTopology, LogicalProcessor};

/// A validated PCI bus/device/function identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PciBdf {
    segment: u16,
    bus: u8,
    device: u8,
    function: u8,
}

impl PciBdf {
    /// Construct a PCI BDF, rejecting device or function values outside PCI's
    /// architectural ranges.
    pub const fn new(segment: u16, bus: u8, device: u8, function: u8) -> Result<Self> {
        if device > 31 || function > 7 {
            return Err(PlatformError::InvalidPciBdf);
        }
        Ok(Self {
            segment,
            bus,
            device,
            function,
        })
    }

    /// Return the PCI segment group.
    #[must_use]
    pub const fn segment(self) -> u16 {
        self.segment
    }

    /// Return the PCI bus number.
    #[must_use]
    pub const fn bus(self) -> u8 {
        self.bus
    }

    /// Return the PCI device number.
    #[must_use]
    pub const fn device(self) -> u8 {
        self.device
    }

    /// Return the PCI function number.
    #[must_use]
    pub const fn function(self) -> u8 {
        self.function
    }
}

/// A CPU interrupt-vector identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Vector(u8);

impl Vector {
    /// Construct a vector identity without interpreting it as hardware state.
    #[must_use]
    pub const fn new(value: u8) -> Self {
        Self(value)
    }

    /// Return the vector number.
    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }
}

/// A high-level interrupt source identity.
///
/// MSI and MSI-X sources carry only the device identity and logical message
/// selector. Raw message addresses and payload data are intentionally absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InterruptSource {
    /// A legacy ISA line number.
    LegacyIsaLine {
        /// Legacy line identifier.
        line: u16,
    },
    /// A PCI MSI message selector for one device.
    PciMsi {
        /// Device producing the message.
        bdf: PciBdf,
        /// Logical message index within the MSI allocation.
        message: u16,
    },
    /// A PCI MSI-X table entry for one device.
    PciMsiX {
        /// Device producing the message.
        bdf: PciBdf,
        /// MSI-X table entry selector.
        table_entry: u16,
    },
}

/// A source-to-processor/vector interrupt route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    source: InterruptSource,
    processor: LogicalProcessor,
    vector: Vector,
}

impl Route {
    /// Construct a route policy record.
    #[must_use]
    pub const fn new(source: InterruptSource, processor: LogicalProcessor, vector: Vector) -> Self {
        Self {
            source,
            processor,
            vector,
        }
    }

    /// Return the interrupt source.
    #[must_use]
    pub const fn source(self) -> InterruptSource {
        self.source
    }

    /// Return the logical processor target.
    #[must_use]
    pub const fn processor(self) -> LogicalProcessor {
        self.processor
    }

    /// Return the CPU vector target.
    #[must_use]
    pub const fn vector(self) -> Vector {
        self.vector
    }
}

/// A fixed-capacity interrupt routing table.
///
/// Every route is validated against the supplied [`CpuTopology`]. The table
/// rejects duplicate sources and checks every existing route before accepting
/// a new processor/vector pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InterruptRouter<const MAX_ROUTES: usize> {
    routes: [Option<Route>; MAX_ROUTES],
    count: usize,
}

impl<const MAX_ROUTES: usize> InterruptRouter<MAX_ROUTES> {
    /// Construct an empty routing table.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            routes: [None; MAX_ROUTES],
            count: 0,
        }
    }

    /// Return the number of installed routes.
    #[must_use]
    pub const fn route_count(self) -> usize {
        self.count
    }

    /// Add a route after validating its processor and target vector pair.
    pub fn add_route<const MAX_PROCESSORS: usize>(
        &mut self,
        topology: &CpuTopology<MAX_PROCESSORS>,
        route: Route,
    ) -> Result<()> {
        if !topology.contains(route.processor()) {
            return Err(PlatformError::InvalidProcessor);
        }
        if self
            .routes
            .iter()
            .flatten()
            .any(|existing| existing.source() == route.source())
        {
            return Err(PlatformError::DuplicateInterruptSource);
        }
        if self.routes.iter().flatten().any(|existing| {
            existing.processor() == route.processor() && existing.vector() == route.vector()
        }) {
            return Err(PlatformError::VectorCollision);
        }
        let slot = self
            .routes
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(PlatformError::InterruptRouteCapacityExceeded)?;
        *slot = Some(route);
        self.count += 1;
        Ok(())
    }

    /// Remove and return a route by source.
    pub fn remove_route(&mut self, source: InterruptSource) -> Result<Route> {
        let slot = self
            .routes
            .iter_mut()
            .find(|entry| entry.is_some_and(|route| route.source() == source))
            .ok_or(PlatformError::InterruptRouteNotFound)?;
        let route = slot.take().ok_or(PlatformError::InterruptRouteNotFound)?;
        self.count -= 1;
        Ok(route)
    }

    /// Resolve a source to its current route, if registered.
    #[must_use]
    pub fn resolve_route(&self, source: InterruptSource) -> Option<Route> {
        self.routes
            .iter()
            .flatten()
            .find(|route| route.source() == source)
            .copied()
    }

    /// Iterate routes in slot order without allocating.
    pub fn iter_routes(&self) -> impl Iterator<Item = &Route> + '_ {
        self.routes.iter().flatten()
    }
}

impl<const MAX_ROUTES: usize> Default for InterruptRouter<MAX_ROUTES> {
    fn default() -> Self {
        Self::new()
    }
}

// ─── Phase 36.5 / A-36-3: authored INTx redirection ──────────────────

/// Trigger mode a firmware interrupt-source override declares — or an
/// authored line's resolved value. `Conforms` is firmware vocabulary
/// ("conforms to the bus's spec"); it resolves at authoring time and is
/// never stored on an authored record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IrqTrigger {
    /// Firmware defers to the bus convention (resolved at authoring).
    Conforms,
    /// Edge-triggered.
    Edge,
    /// Level-triggered.
    Level,
}

/// Polarity a firmware interrupt-source override declares — or an
/// authored line's resolved value. Same `Conforms` rule as
/// [`IrqTrigger`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IrqPolarity {
    /// Firmware defers to the bus convention (resolved at authoring).
    Conforms,
    /// Active-high.
    ActiveHigh,
    /// Active-low.
    ActiveLow,
}

/// A MADT interrupt-source override reduced to platform terms
/// (mirrors `acpi::madt::InterruptOverride`; this module stays
/// `crate::acpi`-free, so the boundary maps the firmware type verbatim
/// — `Conforms` flags included). An override asserts that the ISA bus
/// source `source_irq` is routed as `gsi` with the declared
/// polarity/trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IrqSourceOverride {
    /// The bus the source rides (always 0 — ISA — in practice).
    pub bus: u8,
    /// The ISA IRQ the override names.
    pub source_irq: u8,
    /// The global system interrupt the source is routed as.
    pub gsi: u32,
    /// Declared polarity (`Conforms` resolved by the author).
    pub polarity: IrqPolarity,
    /// Declared trigger mode (`Conforms` resolved by the author).
    pub trigger: IrqTrigger,
}

/// The resolved IOAPIC-redirection record one authored interrupt source
/// carries (A-36-3): destination, trigger, polarity — every `Conforms`
/// already resolved against the conforming default, so consumers never
/// see firmware's deferral marker. Stamped onto the device record's
/// declared source by the DMAR-join IRQ pass and delivered on the
/// claim-minted `Interrupt` cap's record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthoredIrqConfig {
    /// Physical destination APIC id (RTE hi bits 31:24) — the BSP on
    /// the single-IOAPIC UP shape this phase covers.
    pub dest: u8,
    /// Resolved polarity — never `Conforms`.
    pub polarity: IrqPolarity,
    /// Resolved trigger mode — never `Conforms`.
    pub trigger: IrqTrigger,
}
