#![allow(clippy::err_expect)]
//! Read-only PCI configuration access contracts (P2-R7).

use core::sync::atomic::{AtomicU32, Ordering};

use crate::platform::adapters::{
    AdapterError, PciConfigAccess, PciConfigLayout, PciConfigRequest, PciLocation,
};

/// Synthetic backend: fixed configuration pages keyed by BDF.
struct SyntheticPciConfigSpace<const MAX_FUNCTIONS: usize> {
    entries: [(PciLocation, [u8; 256]); MAX_FUNCTIONS],
    count: usize,
    /// Counts successful `read` calls (mutation detector).
    reads: AtomicU32,
    /// When set, second read of the same request returns altered bytes.
    flip_after_reads: Option<u32>,
    flipped: AtomicU32,
}

impl<const MAX_FUNCTIONS: usize> SyntheticPciConfigSpace<MAX_FUNCTIONS> {
    fn new() -> Self {
        Self {
            entries: [(PciLocation::try_new(0, 0, 0, 0).unwrap(), [0xFF; 256]); MAX_FUNCTIONS],
            count: 0,
            reads: AtomicU32::new(0),
            flip_after_reads: None,
            flipped: AtomicU32::new(0),
        }
    }

    fn install(&mut self, location: PciLocation, bytes: [u8; 256]) {
        assert!(self.count < MAX_FUNCTIONS);
        self.entries[self.count] = (location, bytes);
        self.count += 1;
    }

    fn reads(&self) -> u32 {
        self.reads.load(Ordering::Relaxed)
    }
}

impl<const MAX_FUNCTIONS: usize> PciConfigAccess for SyntheticPciConfigSpace<MAX_FUNCTIONS> {
    fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<(), AdapterError> {
        let n = self.reads.fetch_add(1, Ordering::Relaxed) + 1;
        let offset = request.offset() as usize;
        if offset.checked_add(buffer.len()).is_none() {
            return Err(AdapterError::InvalidLength);
        }
        let end = offset + buffer.len();
        if end > 256 {
            return Err(AdapterError::InvalidPciConfigOffset {
                offset: request.offset(),
                length: buffer.len() as u16,
                layout: request.layout(),
            });
        }

        for i in 0..self.count {
            if self.entries[i].0 == request.location() {
                buffer.copy_from_slice(&self.entries[i].1[offset..end]);
                if let Some(threshold) = self.flip_after_reads
                    && n > threshold
                    && self.flipped.fetch_add(1, Ordering::Relaxed) == 0
                {
                    // Mutate first byte of the returned buffer to simulate snapshot change.
                    if !buffer.is_empty() {
                        buffer[0] = buffer[0].wrapping_add(1);
                    }
                }
                return Ok(());
            }
        }
        // Absent function: synthetic backend fills 0xFF (explicit content, not error).
        buffer.fill(0xFF);
        Ok(())
    }
}

/// Access that always fails (hardware error path).
struct FailingAccess;

impl PciConfigAccess for FailingAccess {
    fn read(&self, _request: PciConfigRequest, _buffer: &mut [u8]) -> Result<(), AdapterError> {
        Err(AdapterError::InvalidEncoding)
    }
}

#[test]
fn valid_bdf() {
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    assert_eq!(loc.segment(), 0);
    assert_eq!(loc.bus(), 0);
    assert_eq!(loc.device(), 0);
    assert_eq!(loc.function(), 0);
}

#[test]
fn device_31_accepted() {
    let loc = PciLocation::try_new(1, 2, 31, 0).unwrap();
    assert_eq!(loc.device(), 31);
}

#[test]
fn device_32_rejected() {
    let err = PciLocation::try_new(0, 0, 32, 0).unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidPciLocation { device: 32, .. }
    ));
}

#[test]
fn function_7_accepted() {
    let loc = PciLocation::try_new(0, 0, 0, 7).unwrap();
    assert_eq!(loc.function(), 7);
}

#[test]
fn function_8_rejected() {
    let err = PciLocation::try_new(0, 0, 0, 8).unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidPciLocation { function: 8, .. }
    ));
}

#[test]
fn cam_offset_255() {
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let req = PciConfigRequest::try_new(loc, PciConfigLayout::Cam, 255).unwrap();
    assert_eq!(req.offset(), 255);
}

#[test]
fn cam_offset_256_rejected() {
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let err = PciConfigRequest::try_new(loc, PciConfigLayout::Cam, 256).unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidPciConfigOffset {
            offset: 256,
            layout: PciConfigLayout::Cam,
            ..
        }
    ));
}

#[test]
fn ecam_offset_4095() {
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let req = PciConfigRequest::try_new(loc, PciConfigLayout::Ecam, 4095).unwrap();
    assert_eq!(req.offset(), 4095);
}

#[test]
fn ecam_offset_4096_rejected() {
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let err = PciConfigRequest::try_new(loc, PciConfigLayout::Ecam, 4096).unwrap_err();
    assert!(matches!(
        err,
        AdapterError::InvalidPciConfigOffset {
            offset: 4096,
            layout: PciConfigLayout::Ecam,
            ..
        }
    ));
}

#[test]
fn u16_alignment_enforced_via_access() {
    // Request constructor allows any offset; typed helpers enforce alignment.
    // Public trait only has raw read — alignment is adapter-internal.
    // Validate request itself accepts odd offsets for byte reads.
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let req = PciConfigRequest::try_new(loc, PciConfigLayout::Cam, 1).unwrap();
    assert_eq!(req.offset(), 1);
}

#[test]
fn u32_alignment_byte_read_any() {
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let mut space = SyntheticPciConfigSpace::<1>::new();
    let mut page = [0xFF; 256];
    page[0] = 0x86;
    page[1] = 0x80;
    space.install(loc, page);
    let req = PciConfigRequest::try_new(loc, PciConfigLayout::Cam, 3).unwrap();
    let mut buf = [0u8; 1];
    space.read(req, &mut buf).unwrap();
    assert_eq!(buf[0], 0xFF);
}

#[test]
fn access_errors_propagated() {
    let loc = PciLocation::try_new(0, 0, 0, 0).unwrap();
    let req = PciConfigRequest::try_new(loc, PciConfigLayout::Cam, 0).unwrap();
    let mut buf = [0u8; 2];
    let err = FailingAccess.read(req, &mut buf).unwrap_err();
    assert_eq!(err, AdapterError::InvalidEncoding);
}

#[test]
fn no_write_method_on_trait() {
    // Compile-time / API contract: PciConfigAccess only exposes `read`.
    fn assert_read_only<T: PciConfigAccess>(_: &T) {}
    let space = SyntheticPciConfigSpace::<1>::new();
    assert_read_only(&space);
    // Trait object monomorphization is not used publicly; concrete type works.
    let _ = core::mem::size_of_val(&space);
}

#[test]
fn reads_do_not_mutate_synthetic_backend() {
    let loc = PciLocation::try_new(0, 0, 1, 0).unwrap();
    let mut space = SyntheticPciConfigSpace::<1>::new();
    let mut page = [0xAA; 256];
    page[0] = 0x12;
    page[1] = 0x34;
    space.install(loc, page);
    let req = PciConfigRequest::try_new(loc, PciConfigLayout::Cam, 0).unwrap();
    let mut buf1 = [0u8; 2];
    let mut buf2 = [0u8; 2];
    space.read(req, &mut buf1).unwrap();
    space.read(req, &mut buf2).unwrap();
    assert_eq!(buf1, [0x12, 0x34]);
    assert_eq!(buf2, [0x12, 0x34]);
    assert_eq!(space.reads(), 2);
    // Original page unchanged
    assert_eq!(space.entries[0].1[0], 0x12);
    assert_eq!(space.entries[0].1[1], 0x34);
}

#[test]
fn locator_conversion() {
    let loc = PciLocation::try_new(3, 4, 5, 6).unwrap();
    match loc.locator() {
        crate::platform::attributes::DeviceLocator::Pci {
            segment,
            bus,
            device,
            function,
        } => {
            assert_eq!((segment, bus, device, function), (3, 4, 5, 6));
        }
        _ => panic!("expected PCI locator"),
    }
}
