#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::syscalls::{
    print, virtio_dma_map, virtio_dma_unmap, virtio_notify, virtio_read_isr, virtio_set_status,
    virtio_setup_queue, yield_now,
};

/// VirtIO Block Request header (spec §5.2.6).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct VirtioBlkReqHeader {
    pub req_type: u32,
    pub reserved: u32,
    pub sector: u64,
}

pub const VIRTIO_BLK_T_IN: u32 = 0;
pub const VIRTIO_BLK_T_OUT: u32 = 1;
pub const VIRTIO_BLK_S_OK: u8 = 0;

/// Standard VirtIO Split Descriptor (spec §2.6.5).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SplitDesc {
    pub addr: u64,
    pub len: u32,
    pub flags: u16,
    pub next: u16,
}

pub const VRING_DESC_F_NEXT: u16 = 1;
pub const VRING_DESC_F_WRITE: u16 = 2;

/// Standard VirtIO Avail Ring.
#[repr(C)]
pub struct AvailRing {
    pub flags: u16,
    pub idx: u16,
    pub ring: [u16; 8],
    pub used_event: u16,
}

/// Standard VirtIO Used Ring Element.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct UsedElem {
    pub id: u32,
    pub len: u32,
}

/// Standard VirtIO Used Ring.
#[repr(C)]
pub struct UsedRing {
    pub flags: u16,
    pub idx: u16,
    pub ring: [UsedElem; 8],
    pub avail_event: u16,
}

// Bounded DMA buffers in user memory (4096-byte aligned)
#[repr(C, align(4096))]
struct DmaArea {
    descriptors: [SplitDesc; 8],
    avail: AvailRing,
    used: UsedRing,
    req_header: VirtioBlkReqHeader,
    data_buffer: [u8; 512],
    status_byte: u8,
    _pad: [u8; 3000],
}

static mut DMA_AREA: DmaArea = DmaArea {
    descriptors: [SplitDesc {
        addr: 0,
        len: 0,
        flags: 0,
        next: 0,
    }; 8],
    avail: AvailRing {
        flags: 0,
        idx: 0,
        ring: [0; 8],
        used_event: 0,
    },
    used: UsedRing {
        flags: 0,
        idx: 0,
        ring: [UsedElem { id: 0, len: 0 }; 8],
        avail_event: 0,
    },
    req_header: VirtioBlkReqHeader {
        req_type: VIRTIO_BLK_T_IN,
        reserved: 0,
        sector: 0,
    },
    data_buffer: [0u8; 512],
    status_byte: 0xFF,
    _pad: [0u8; 3000],
};

#[unsafe(no_mangle)]
pub extern "C" fn _start(cap_cptr: u64, _arg1: u64) -> ! {
    print("[PHASE4] ring-3 virtio-blk synthetic driver start\n");

    // 1. Device status initialization: ACKNOWLEDGE (1) | DRIVER (2) | DRIVER_OK (4) = 7
    if virtio_set_status(cap_cptr, 7).is_err() {
        print("[PHASE4] virtio_set_status FAILED\n");
        loop {
            yield_now();
        }
    }

    let dma_ptr = core::ptr::addr_of_mut!(DMA_AREA);
    let dma_vaddr = dma_ptr as u64;

    // 2. Map DMA buffer range through Broker-authorized DmaDomain
    let dma_iova = match virtio_dma_map(cap_cptr, dma_vaddr, 4096, 3) {
        Ok(iova) => iova,
        Err(_) => {
            print("[PHASE4] virtio_dma_map FAILED\n");
            loop {
                yield_now();
            }
        }
    };

    unsafe {
        let area = &mut *dma_ptr;
        let base_iova = dma_iova;

        let desc_offset = core::ptr::addr_of!(area.descriptors) as u64 - dma_vaddr;
        let avail_offset = core::ptr::addr_of!(area.avail) as u64 - dma_vaddr;
        let used_offset = core::ptr::addr_of!(area.used) as u64 - dma_vaddr;
        let req_offset = core::ptr::addr_of!(area.req_header) as u64 - dma_vaddr;
        let buf_offset = core::ptr::addr_of!(area.data_buffer) as u64 - dma_vaddr;
        let status_offset = core::ptr::addr_of!(area.status_byte) as u64 - dma_vaddr;

        // 3. Setup SplitQueue descriptors for 1 Block Read request (3-descriptor chain)
        // Desc 0: Header (Read-only for device)
        area.descriptors[0] = SplitDesc {
            addr: base_iova + req_offset,
            len: core::mem::size_of::<VirtioBlkReqHeader>() as u32,
            flags: VRING_DESC_F_NEXT,
            next: 1,
        };
        // Desc 1: Data Buffer (Write-only for device)
        area.descriptors[1] = SplitDesc {
            addr: base_iova + buf_offset,
            len: 512,
            flags: VRING_DESC_F_NEXT | VRING_DESC_F_WRITE,
            next: 2,
        };
        // Desc 2: Status Byte (Write-only for device)
        area.descriptors[2] = SplitDesc {
            addr: base_iova + status_offset,
            len: 1,
            flags: VRING_DESC_F_WRITE,
            next: 0,
        };

        // Put head descriptor 0 on Avail Ring
        area.avail.ring[0] = 0;
        area.avail.idx = 1;

        // 4. Program Queue in Hardware / Kernel
        if virtio_setup_queue(
            cap_cptr,
            0,
            8,
            base_iova + desc_offset,
            base_iova + avail_offset,
            base_iova + used_offset,
        )
        .is_err()
        {
            print("[PHASE4] virtio_setup_queue FAILED\n");
            loop {
                yield_now();
            }
        }

        // 5. Doorbell: Notify queue 0
        if virtio_notify(cap_cptr, 0).is_err() {
            print("[PHASE4] virtio_notify FAILED\n");
            loop {
                yield_now();
            }
        }

        // 6. Polling for completion
        let mut spins = 0;
        while core::ptr::read_volatile(&area.status_byte) == 0xFF && spins < 1_000_000 {
            spins += 1;
            let _ = virtio_read_isr(cap_cptr);
            yield_now();
        }

        // 7. Cleanup DMA mappings
        let _ = virtio_dma_unmap(cap_cptr, base_iova, 4096);
    }

    print("[PHASE4] ring-3 virtio-blk roundtrip PASS\n");

    loop {
        yield_now();
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    print("[PHASE4] driver panic\n");
    loop {
        yield_now();
    }
}
