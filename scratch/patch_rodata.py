import sys

file_path = "init/src/main.rs"
with open(file_path, "r") as f:
    content = f.read()

# For registry-srv
target_reg = """        let target_vaddr = reg_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, reg_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX {
            fail!("[init-tx] reg vspace map failed\\n");
        }
    }"""

reg_rodata = """        let target_vaddr = reg_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, reg_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX {
            fail!("[init-tx] reg vspace map failed\\n");
        }
    }

    let rodata_start = core::ptr::addr_of!(__rodata_start) as u64;
    let rodata_end = core::ptr::addr_of!(__rodata_end) as u64;
    let rodata_start_page = rodata_start & !0xFFF;
    let rodata_end_page = (rodata_end + 0xFFF) & !0xFFF;
    let rodata_pages = ((rodata_end_page - rodata_start_page) / 0x1000) as usize;

    for page_idx in 0..rodata_pages {
        let frame_slot = CPTR_REGISTRY_CODE_FRAME_BASE + reg_pages as u64 + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] reg rodata frame retype failed\\n");
        }
        let local_map = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map, FRAME_MAP_WRITE) == u64::MAX {
            fail!("[init-tx] reg rodata frame map failed\\n");
        }
        unsafe {
            copy_page(
                local_map as *mut u8,
                (rodata_start_page + page_idx as u64 * 0x1000) as *const u8,
            );
        }
        if frame_unmap(frame_slot) == u64::MAX {
            fail!("[init-tx] reg rodata frame unmap failed\\n");
        }
        let target_vaddr = rodata_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, reg_vspace, target_vaddr, 0) == u64::MAX {
            fail!("[init-tx] reg rodata vspace map failed\\n");
        }
    }"""

content = content.replace(target_reg, reg_rodata)

# For echo-srv
target_echo = """        let target_vaddr = echo_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, echo_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX {
            fail!("[init-tx] echo vspace map failed\\n");
        }
    }"""

echo_rodata = """        let target_vaddr = echo_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, echo_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX {
            fail!("[init-tx] echo vspace map failed\\n");
        }
    }

    let rodata_start = core::ptr::addr_of!(__rodata_start) as u64;
    let rodata_end = core::ptr::addr_of!(__rodata_end) as u64;
    let rodata_start_page = rodata_start & !0xFFF;
    let rodata_end_page = (rodata_end + 0xFFF) & !0xFFF;
    let rodata_pages = ((rodata_end_page - rodata_start_page) / 0x1000) as usize;

    for page_idx in 0..rodata_pages {
        let frame_slot = CPTR_ECHO_CODE_FRAME_BASE + echo_pages as u64 + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] echo rodata frame retype failed\\n");
        }
        let local_map = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map, FRAME_MAP_WRITE) == u64::MAX {
            fail!("[init-tx] echo rodata frame map failed\\n");
        }
        unsafe {
            copy_page(
                local_map as *mut u8,
                (rodata_start_page + page_idx as u64 * 0x1000) as *const u8,
            );
        }
        if frame_unmap(frame_slot) == u64::MAX {
            fail!("[init-tx] echo rodata frame unmap failed\\n");
        }
        let target_vaddr = rodata_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, echo_vspace, target_vaddr, 0) == u64::MAX {
            fail!("[init-tx] echo rodata vspace map failed\\n");
        }
    }"""

content = content.replace(target_echo, echo_rodata)

# For shmem_srv
target_shmem = """        let target_vaddr = payload_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, new_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX {
            fail!("[init-tx] shmem child vspace map failed\\n");
        }
    }"""

shmem_rodata = """        let target_vaddr = payload_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, new_vspace, target_vaddr, FRAME_MAP_EXEC) == u64::MAX {
            fail!("[init-tx] shmem child vspace map failed\\n");
        }
    }

    let rodata_start = core::ptr::addr_of!(__rodata_start) as u64;
    let rodata_end = core::ptr::addr_of!(__rodata_end) as u64;
    let rodata_start_page = rodata_start & !0xFFF;
    let rodata_end_page = (rodata_end + 0xFFF) & !0xFFF;
    let rodata_pages = ((rodata_end_page - rodata_start_page) / 0x1000) as usize;

    for page_idx in 0..rodata_pages {
        let frame_slot = CPTR_SHMEM_CODE_FRAME_BASE + shmem_pages as u64 + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] shmem rodata frame retype failed\\n");
        }
        let local_map = TEST_FRAME_VADDR + (page_idx as u64 * 0x1000);
        if frame_map(frame_slot, local_map, FRAME_MAP_WRITE) == u64::MAX {
            fail!("[init-tx] shmem rodata frame map failed\\n");
        }
        unsafe {
            copy_page(
                local_map as *mut u8,
                (rodata_start_page + page_idx as u64 * 0x1000) as *const u8,
            );
        }
        if frame_unmap(frame_slot) == u64::MAX {
            fail!("[init-tx] shmem rodata frame unmap failed\\n");
        }
        let target_vaddr = rodata_start_page + (page_idx as u64 * 0x1000);
        if vspace_map_frame(frame_slot, new_vspace, target_vaddr, 0) == u64::MAX {
            fail!("[init-tx] shmem rodata vspace map failed\\n");
        }
    }"""

content = content.replace(target_shmem, shmem_rodata)

with open(file_path, "w") as f:
    f.write(content)
print("Patched main.rs")
