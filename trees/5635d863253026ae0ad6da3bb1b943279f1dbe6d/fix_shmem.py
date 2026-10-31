import re
import os

filepath = r"c:\Users\leo1l\.gemini\antigravity\scratch\veridian-os\init\src\main.rs"
with open(filepath, 'r') as f:
    content = f.read()

# Add inline asm functions
asm_funcs = """
#[inline(always)]
unsafe fn asm_read_u64(ptr: *const u64) -> u64 {
    let val: u64;
    core::arch::asm!(
        "mov {}, [{}]",
        out(reg) val,
        in(reg) ptr,
        options(nostack, preserves_flags, readonly)
    );
    val
}

#[inline(always)]
unsafe fn asm_write_u64(ptr: *mut u64, val: u64) {
    core::arch::asm!(
        "mov [{}], {}",
        in(reg) ptr,
        in(reg) val,
        options(nostack, preserves_flags)
    );
}

#[repr(C)]"""
content = content.replace("#[repr(C)]\nstruct ShmemQueue", asm_funcs + "\nstruct ShmemQueue")

# Replace push
push_target = """    let idx = (write % 128) as usize;
    unsafe {
        let ptr = &raw mut q.data[idx];
        core::ptr::write_volatile(ptr, val);
    }"""
push_replacement = """    let idx = (write % 128) as usize;
    unsafe {
        let base_ptr = &raw mut q.data as *mut u64;
        let ptr = (base_ptr as usize + idx * 8) as *mut u64;
        asm_write_u64(ptr, val);
    }"""
content = content.replace(push_target, push_replacement)

# Replace pop
pop_target = """    let idx = (read % 128) as usize;
    let val = unsafe {
        let ptr = &raw const q.data[idx];
        core::ptr::read_volatile(ptr)
    };"""
pop_replacement = """    let idx = (read % 128) as usize;
    let val = unsafe {
        let base_ptr = &raw const q.data as *const u64;
        let ptr = (base_ptr as usize + idx * 8) as *const u64;
        asm_read_u64(ptr)
    };"""
content = content.replace(pop_target, pop_replacement)

with open(filepath, 'w') as f:
    f.write(content)
