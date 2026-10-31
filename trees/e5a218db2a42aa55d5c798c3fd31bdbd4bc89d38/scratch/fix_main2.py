import sys
import re

file_path = "init/src/main.rs"
with open(file_path, "r") as f:
    content = f.read()

# Fix reg_rodata
content = content.replace(
    """    for page_idx in 0..rodata_pages {
        let frame_slot = 300 + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] reg rodata frame retype failed\\n");""",
    """    for page_idx in 0..rodata_pages {
        let frame_slot = 200 + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] reg rodata frame retype failed\\n");"""
)

# Fix echo_rodata
content = content.replace(
    """    for page_idx in 0..rodata_pages {
        let frame_slot = 300 + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] echo rodata frame retype failed\\n");""",
    """    for page_idx in 0..rodata_pages {
        let frame_slot = 300 + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] echo rodata frame retype failed\\n");"""
)

# Fix shmem_rodata
content = content.replace(
    """    for page_idx in 0..rodata_pages {
        let frame_slot = 240 + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] shmem rodata frame retype failed\\n");""",
    """    for page_idx in 0..rodata_pages {
        let frame_slot = 400 + page_idx as u64;
        if retype_frame_4k_into(frame_slot) == u64::MAX {
            fail!("[init-tx] shmem rodata frame retype failed\\n");"""
)

with open(file_path, "w") as f:
    f.write(content)
print("Fixed main.rs")
