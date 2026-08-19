#![no_main]

use libfuzzer_sys::fuzz_target;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FuzzPciCap {
    pub cap_vndr: u8,
    pub cap_next: u8,
    pub cap_len: u8,
    pub cfg_type: u8,
    pub bar: u8,
    pub offset: u32,
    pub length: u32,
}

fuzz_target!(|data: &[u8]| {
    if data.len() < 64 {
        return;
    }

    // Fuzz PCI capability list parsing
    let mut cap_ptr = data[0x34] as usize;
    let mut visited = [false; 256];
    let mut count = 0;

    while cap_ptr != 0 && cap_ptr + 2 <= data.len() && count < 48 {
        if visited[cap_ptr] {
            break; // Loop detection
        }
        visited[cap_ptr] = true;
        count += 1;

        let cap_id = data[cap_ptr];
        let next_ptr = data[cap_ptr + 1] as usize;

        if cap_id == 0x09 && cap_ptr + 16 <= data.len() {
            // VirtIO vendor capability
            let cfg_type = data[cap_ptr + 3];
            let bar = data[cap_ptr + 4];
            let offset = u32::from_le_bytes(data[cap_ptr + 8..cap_ptr + 12].try_into().unwrap());
            let length = u32::from_le_bytes(data[cap_ptr + 12..cap_ptr + 16].try_into().unwrap());
            let _ = (cfg_type, bar, offset, length);
        }

        cap_ptr = next_ptr;
    }
});
