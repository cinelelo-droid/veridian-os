#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    vrd1fs_elf_fuzz::targets::kernel_elf(data);
});
