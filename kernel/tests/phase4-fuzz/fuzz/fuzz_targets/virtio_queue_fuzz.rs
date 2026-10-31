#![no_main]

use libfuzzer_sys::fuzz_target;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct FuzzSplitDesc {
    pub addr: u64,
    pub len: u32,
    pub flags: u16,
    pub next: u16,
}

fuzz_target!(|data: &[u8]| {
    if data.len() < 16 {
        return;
    }

    let mut descs = [FuzzSplitDesc::default(); 8];
    for (i, chunk) in data.chunks_exact(16).take(8).enumerate() {
        let addr = u64::from_le_bytes(chunk[0..8].try_into().unwrap());
        let len = u32::from_le_bytes(chunk[8..12].try_into().unwrap());
        let flags = u16::from_le_bytes(chunk[12..14].try_into().unwrap());
        let next = u16::from_le_bytes(chunk[14..16].try_into().unwrap());
        descs[i] = FuzzSplitDesc { addr, len, flags, next };
    }

    // Traverse descriptor chain bounds checking for cycle detection
    let mut visited = [false; 8];
    let mut curr = 0usize;
    let mut depth = 0;
    while depth < 8 && curr < 8 {
        if visited[curr] {
            break; // Cycle detected
        }
        visited[curr] = true;
        let desc = descs[curr];
        if (desc.flags & 1) != 0 {
            curr = desc.next as usize;
            depth += 1;
        } else {
            break;
        }
    }
});
