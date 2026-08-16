SQ = chr(39)

# 1) PMM: unified, capacity-free reservation clipping
p = "kernel/src/mm/pmm.rs"
s = open(p).read()
start_marker = "            let mut ranges = [(kernel_start_phys, kernel_end_phys); 32];"
end_marker = """            for i in 0..range_count {
                let (res_start, res_end) = ranges[i];
                if start < res_end && end > res_start {
                    if start >= res_start && end <= res_end {
                        start = end; // fully reserved; nothing to add
                    } else if start < res_start && end > res_end {
                        let num_frames = ((res_start - start) / PAGE_SIZE) as usize;
                        self.total_frames += num_frames;
                        self.add_region(start, res_start);
                        start = res_end;
                    } else if end > res_end {
                        start = res_end;
                    } else {
                        end = res_start;
                    }
                }
            }
"""
i0 = s.index(start_marker)
i1 = s.index(end_marker) + len(end_marker)
replacement = (
    "            // Unified reservation clipping (C-7 fail-closed): EVERY\n"
    "            // reservation is processed — kernel image, caller-supplied\n"
    "            // explicit ranges, and ALL non-Usable map labels — through a\n"
    "            // chained iterator with NO fixed capacity, so no range can be\n"
    "            // silently dropped regardless of memory-map entry count.\n"
    "            let mut range_iter = core::iter::once((kernel_start_phys, kernel_end_phys))\n"
    "                .chain(extra_reserved.iter().copied())\n"
    "                .chain(\n"
    "                    regions\n"
    "                        .iter()\n"
    "                        .filter(|r| {\n"
    "                            r.kind != veridian_shared::boot_info::MemoryRegionKind::Usable\n"
    "                        })\n"
    "                        .map(|r| (r.start, r.start + r.size)),\n"
    "                );\n"
    "            while let Some((res_start, res_end)) = range_iter.next() {\n"
    "                if start < res_end && end > res_start {\n"
    "                    if start >= res_start && end <= res_end {\n"
    "                        start = end; // fully reserved; nothing to add\n"
    "                    } else if start < res_start && end > res_end {\n"
    "                        let num_frames = ((res_start - start) / PAGE_SIZE) as usize;\n"
    "                        self.total_frames += num_frames;\n"
    "                        self.add_region(start, res_start);\n"
    "                        start = res_end;\n"
    "                    } else if end > res_end {\n"
    "                        start = res_end;\n"
    "                    } else {\n"
    "                        end = res_start;\n"
    "                    }\n"
    "                }\n"
    "            }\n"
)
s = s[:i0] + replacement + s[i1:]
open(p, "w").write(s)
print("pmm unified clipping")

# 2) shared BootInfo::add_reserved -> bool (recorded or not)
p2 = "shared/src/boot_info.rs"
t = open(p2).read()
old = """    /// Record an explicit reserved physical range (bootloader allocations).
    /// Silently drops beyond capacity — callers must keep the budget honest.
    pub fn add_reserved(&mut self, start: u64, end: u64) {
        if (self.reserved_count as usize) < self.reserved_ranges.len() && end > start {
            self.reserved_ranges[self.reserved_count as usize] = (start, end);
            self.reserved_count += 1;
        }
    }"""
new = """    /// Record an explicit reserved physical range (bootloader allocations).
    /// Returns false when the bounded array is full (C-7: callers must treat
    /// a false return as a boot-stopping fault — dropping a live range is
    /// NOT fail-closed).
    pub fn add_reserved(&mut self, start: u64, end: u64) -> bool {
        if (self.reserved_count as usize) < self.reserved_ranges.len() && end > start {
            self.reserved_ranges[self.reserved_count as usize] = (start, end);
            self.reserved_count += 1;
            true
        } else {
            false
        }
    }"""
assert t.count(old) == 1, "add_reserved"
t = t.replace(old, new)
open(p2, "w").write(t)
print("bootinfo add_reserved bool")

# 3) bootloader: fail-closed assertions on every recording site
p3 = "bootloader/src/main.rs"
u = open(p3).read()
u = u.replace(
    "        PendingReservedSink::push(phys, phys + pages as u64 * 4096);",
    "        PendingReservedSink::push(phys, phys + pages as u64 * 4096);",
)
old_drain = """    boot_info.reserved_count = 0;
    unsafe {
        let base = &raw const PENDING_RESERVED;
        for i in 0..(*base).len() {
            let slot = &raw const (*base)[i];
            if (*slot).1 > (*slot).0 {
                boot_info.add_reserved((*slot).0, (*slot).1);
            }
        }
    }
    log::info!("[BOOT] Reserved ranges recorded: {}", boot_info.reserved_count);"""
new_drain = """    boot_info.reserved_count = 0;
    unsafe {
        let base = &raw const PENDING_RESERVED;
        for i in 0..(*base).len() {
            let slot = &raw const (*base)[i];
            if (*slot).1 > (*slot).0 {
                assert!(
                    boot_info.add_reserved((*slot).0, (*slot).1),
                    "[BOOT] reserved_ranges capacity exceeded — refusing to boot (C-7 fail-closed)"
                );
            }
        }
    }
    log::info!("[BOOT] Reserved ranges recorded: {}", boot_info.reserved_count);"""
assert u.count(old_drain) == 1, "drain"
u = u.replace(old_drain, new_drain)
old_exit = """        boot_info.add_reserved(start, end);
    }"""
new_exit = """        assert!(
            boot_info.add_reserved(start, end),
            "[BOOT] reserved_ranges capacity exceeded for exit-map buffer (C-7 fail-closed)"
        );
    }"""
assert u.count(old_exit) == 1, "exit map add"
u = u.replace(old_exit, new_exit)
open(p3, "w").write(u)
print("bootloader fail-closed asserts")
