p = 'init/src/main.rs'
d = open(p, 'r', encoding='utf-8', newline='').read()
old = (
    "        while let Some(c_val) = con_shmem_pop(shell_c2p) {\n"
    "            let c = c_val as u8;\n"
    "            // Mirror the shell's output onto COM1 so a headless\n"
    "            // `-serial stdio` boot sees the console transcript too.\n"
    "            // '\\r' is skipped: the kernel serial writer already expands\n"
    "            // '\\n' to \"\\r\\n\" for terminal compatibility.\n"
    "            if c != b'\\r' && ser_len < 128 {\n"
    "                unsafe {\n"
    "                    asm_write_u8((ser_ptr as usize + ser_len) as *mut u8, c);\n"
    "                }\n"
    "                ser_len += 1;\n"
    "\n"
    "            }\n"
)
new = (
    "        while let Some(c_val) = con_shmem_pop(shell_c2p) {\n"
    "            let c = c_val as u8;\n"
    "            // Mirror the shell's output onto COM1 so a headless\n"
    "            // `-serial stdio` boot sees the console transcript too.\n"
    "            // '\\r' is skipped: the kernel serial writer already expands\n"
    "            // '\\n' to \"\\r\\n\" for terminal compatibility. The stage is\n"
    "            // flushed at 128 and again after the loop: the pop-loop\n"
    "            // keeps consuming while the producer refills, so a burst\n"
    "            // larger than the queue's depth (dmesg's ~830 B window +\n"
    "            // trailer + prompt) would otherwise overrun the stage and\n"
    "            // its tail bytes would be drawn to the framebuffer but\n"
    "            // never mirrored to COM1 — the scripted-shell gate watched\n"
    "            // exactly that eat the 'dmesg: last' trailer twice.\n"
    "            if c != b'\\r' {\n"
    "                unsafe {\n"
    "                    asm_write_u8((ser_ptr as usize + ser_len) as *mut u8, c);\n"
    "                }\n"
    "                ser_len += 1;\n"
    "                if ser_len == 128 {\n"
    "                    console_srv_print(ser_ptr, ser_len);\n"
    "                    ser_len = 0;\n"
    "                }\n"
    "            }\n"
)
assert d.count(old) == 1, d.count(old)
open(p, 'w', encoding='utf-8', newline='').write(d.replace(old, new))
print('patched')
