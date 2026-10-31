//! Contract demonstration adapter only — **not** a firmware format.
//!
//! The `VPA0` layout is a minimal synthetic fixture used to exercise
//! [`crate::platform::adapters::PlatformDescriptionAdapter`], [`crate::platform::adapters::ByteCursor`], and fragment
//! emission. It is not ACPI, Device Tree, UEFI, SBI, PCI, or any future
//! stable ABI. Do not treat the byte layout as permanent.

use crate::platform::adapters::contract::{AdapterOutput, AdapterReport, PlatformDescriptionAdapter};
use crate::platform::adapters::cursor::ByteCursor;
use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::fragment::{AdapterFragmentBuilder, FragmentId};
use crate::platform::adapters::input::AdapterInput;
use crate::platform::attributes::{ArchitectureClass, EnabledState};
use crate::platform::node::CpuNode;
use crate::platform::{FirmwareSource, PlatformNode, Provenance};

/// Magic bytes for the demonstration fixture (`"VPA0"`).
pub const VPA0_MAGIC: [u8; 4] = *b"VPA0";

/// Supported demonstration format version.
pub const VPA0_VERSION: u16 = 1;

/// Demonstration adapter that emits synthetic CPUs from a `VPA0` fixture.
///
/// Emits no relations. Used only for contract tests and the host example.
/// Input is always [`AdapterInput`]; the VPA0 payload lives in `bytes`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoundaryFixtureAdapter;

impl BoundaryFixtureAdapter {
    /// Creates the demonstration adapter.
    pub const fn new() -> Self {
        BoundaryFixtureAdapter
    }

    /// Firmware source claimed by this demonstration adapter.
    ///
    /// Inherent helper avoids ambiguity when multiple
    /// [`PlatformDescriptionAdapter`] impls exist for different input types.
    pub const fn source_kind(self) -> FirmwareSource {
        FirmwareSource::Synthetic
    }
}

impl PlatformDescriptionAdapter<AdapterInput<'_>> for BoundaryFixtureAdapter {
    fn source(&self) -> FirmwareSource {
        self.source_kind()
    }

    fn adapt<const MAX_NODES: usize, const MAX_RELATIONS: usize>(
        &self,
        fragment_id: FragmentId,
        input: AdapterInput<'_>,
    ) -> Result<AdapterOutput<MAX_NODES, MAX_RELATIONS>> {
        if input.source() != self.source_kind() {
            return Err(AdapterError::ProvenanceMismatch);
        }

        let mut builder = AdapterFragmentBuilder::<MAX_NODES, MAX_RELATIONS>::try_new(
            fragment_id,
            self.source_kind(),
            input.source_instance(),
        )?;

        let mut cursor = ByteCursor::new(input.bytes());
        let magic = cursor.take(4)?;
        if magic != VPA0_MAGIC {
            return Err(AdapterError::InvalidHeader);
        }

        let version = cursor.read_u16_le()?;
        if version != VPA0_VERSION {
            return Err(AdapterError::UnsupportedVersion {
                version: u32::from(version),
            });
        }

        let cpu_count = cursor.read_u16_le()?;
        let mut report = AdapterReport::default();

        // All CPUs from one input share provenance.source_object from the input.
        // Semantic identity remains distinct via logical_index / hardware_id.
        let provenance = Provenance {
            source: input.source(),
            source_instance: input.source_instance(),
            source_object: input.source_object(),
        };

        for i in 0..cpu_count {
            let logical = u32::from(i);
            let node = PlatformNode::Cpu(CpuNode::new(
                logical,
                u64::from(logical) + 0x1000,
                EnabledState::Enabled,
                i == 0,
                ArchitectureClass::Synthetic,
                provenance,
            ));

            let before = builder.node_count();
            let _id = builder.add_node(node)?;
            if builder.node_count() == before {
                report.record_node_reused()?;
            } else {
                report.record_node_emitted()?;
            }
        }

        let fragment = builder.finalize()?;
        Ok(AdapterOutput::new(fragment, report))
    }
}

/// Builds a minimal valid `VPA0` buffer for `cpu_count` synthetic CPUs.
///
/// Host/test helper. Not part of a stable ABI.
pub fn encode_vpa0(cpu_count: u16) -> [u8; 8] {
    let mut buf = [0u8; 8];
    buf[0..4].copy_from_slice(&VPA0_MAGIC);
    buf[4..6].copy_from_slice(&VPA0_VERSION.to_le_bytes());
    buf[6..8].copy_from_slice(&cpu_count.to_le_bytes());
    buf
}
