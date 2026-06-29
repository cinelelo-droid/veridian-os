import sys

file_path = "init/src/main.rs"
with open(file_path, "r") as f:
    content = f.read()

# Fix the reg_pages loop that was accidentally changed
wrong_reg_loop = """    for page_idx in 0..reg_pages {
        let frame_slot = 240 + page_idx as u64;"""
correct_reg_loop = """    for page_idx in 0..reg_pages {
        let frame_slot = CPTR_REGISTRY_CODE_FRAME_BASE + page_idx as u64;"""
content = content.replace(wrong_reg_loop, correct_reg_loop)

# Fix the shmem rodata loop that was missed
wrong_shmem_rodata = """        let frame_slot = CPTR_SHMEM_CODE_FRAME_BASE + shmem_pages as u64 + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] shmem rodata frame retype failed\\n");"""
correct_shmem_rodata = """        let frame_slot = 240 + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] shmem rodata frame retype failed\\n");"""
content = content.replace(wrong_shmem_rodata, correct_shmem_rodata)

with open(file_path, "w") as f:
    f.write(content)
print("Fixed main.rs")
