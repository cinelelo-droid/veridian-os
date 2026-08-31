#![no_main]

use libfuzzer_sys::fuzz_target;
use phase5_fuzz::platform::adapters::error::AdapterError;
use phase5_fuzz::platform::adapters::pci_config::{
    PciConfigAccess, PciConfigRequest,
};
use phase5_fuzz::platform::adapters::pci_dma::PciConfigLayout;
use phase5_fuzz::platform::adapters::pci_config::PciLocation;

/// Fuzz-backed PCI config space: maps the fuzz input as a 4096-byte page.
struct FuzzConfigSpace {
    page: [u8; 4096],
}

impl FuzzConfigSpace {
    fn new(data: &[u8]) -> Self {
        let mut page = [0xFFu8; 4096];
        let len = data.len().min(4096);
        page[..len].copy_from_slice(&data[..len]);
        FuzzConfigSpace { page }
    }
}

impl PciConfigAccess for FuzzConfigSpace {
    fn read(
        &self,
        request: PciConfigRequest,
        buffer: &mut [u8],
    ) -> core::result::Result<(), AdapterError> {
        let off = request.offset() as usize;
        let end = off + buffer.len();
        if end > self.page.len() {
            buffer.fill(0xFF);
            return Ok(());
        }
        buffer.copy_from_slice(&self.page[off..end]);
        Ok(())
    }
}

fuzz_target!(|data: &[u8]| {
    if data.len() < 64 {
        return;
    }
    // Fuzz the PCI config space read path + capability chain walk with
    // arbitrary config space data. Fail-closed: malformed capability chains
    // (cycles, out-of-bounds) must be handled without panic.
    let space = FuzzConfigSpace::new(data);

    // PciLocation::try_new signature may vary; use the fabric-level helper
    // to get a valid location. If construction fails, just return.
    let loc = match PciLocation::try_new(0, 0, 0, 0) {
        Ok(l) => l,
        Err(_) => return,
    };

    // Read vendor/device ID at offset 0
    let mut buf = [0u8; 4];
    let req = match PciConfigRequest::try_new(loc, PciConfigLayout::Ecam, 0) {
        Ok(r) => r,
        Err(_) => return,
    };
    let _ = space.read(req, &mut buf);

    // Walk standard capabilities (offset 0x34 points to first cap)
    let mut cap_off = 0x34u8;
    let mut visited = [false; 256];
    let mut count = 0u16;
    while cap_off != 0 && count < 256 {
        if visited[cap_off as usize] {
            break; // cycle detected — fail-closed
        }
        visited[cap_off as usize] = true;
        count += 1;

        let mut cap_buf = [0u8; 2];
        let cap_req = match PciConfigRequest::try_new(loc, PciConfigLayout::Ecam, cap_off as u16)
        {
            Ok(r) => r,
            Err(_) => break,
        };
        if space.read(cap_req, &mut cap_buf).is_err() {
            break;
        }
        cap_off = cap_buf[1]; // next cap pointer
    }
});
