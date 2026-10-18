#!/usr/bin/env python3
"""Lane-01 console mirror fix: stop dropping mirrored bytes past the
first 128B stage when one c2p drain pass consumes more than the queue's
depth (producer refills as we pop). `dmesg`'s ~800B burst was silently
dropped from COM1 under IPC flood — flush the stage mid-pass instead."""
import sys

path = "init/src/main.rs"
data = open(path, "rb").read()

old = (
    b"        // substring the scripted-shell gate waits for. Stage up to 128\r\n"
    b"        // bytes (the queue's depth), mirror the whole burst in ONE\r\n"
    b"        // SYS_PRINT, then run the unchanged per-byte framebuffer glyph\r\n"
    b"        // pass. `MaybeUninit` + raw-pointer writes avoid a memset/libc\r\n"
    b"        // call that would jump into unmapped .text from this payload.\r\n"
    b"        let mut ser_raw = core::mem::MaybeUninit::<[u8; 128]>::uninit();\r\n"
    b"        let ser_ptr = ser_raw.as_mut_ptr() as *mut u8;\r\n"
    b"        let mut ser_len = 0usize;\r\n"
    b"        while let Some(c_val) = con_shmem_pop(shell_c2p) {\r\n"
    b"            let c = c_val as u8;\r\n"
    b"            // Mirror the shell's output onto COM1 so a headless\r\n"
    b"            // `-serial stdio` boot sees the console transcript too.\r\n"
    b"            // '\\r' is skipped: the kernel serial writer already expands\r\n"
    b"            // '\\n' to \"\\r\\n\" for terminal compatibility.\r\n"
    b"            if c != b'\\r' && ser_len < 128 {\r\n"
    b"                unsafe {\r\n"
    b"                    asm_write_u8((ser_ptr as usize + ser_len) as *mut u8, c);\r\n"
    b"                }\r\n"
    b"                ser_len += 1;\r\n"
    b"            }\r\n"
)

new = (
    b"        // substring the scripted-shell gate waits for. Stage up to 128\r\n"
    b"        // bytes (the queue's depth), mirror each full stage in ONE\r\n"
    b"        // SYS_PRINT, then run the unchanged per-byte framebuffer glyph\r\n"
    b"        // pass. `MaybeUninit` + raw-pointer writes avoid a memset/libc\r\n"
    b"        // call that would jump into unmapped .text from this payload.\r\n"
    b"        let mut ser_raw = core::mem::MaybeUninit::<[u8; 128]>::uninit();\r\n"
    b"        let ser_ptr = ser_raw.as_mut_ptr() as *mut u8;\r\n"
    b"        let mut ser_len = 0usize;\r\n"
    b"        while let Some(c_val) = con_shmem_pop(shell_c2p) {\r\n"
    b"            let c = c_val as u8;\r\n"
    b"            // Mirror the shell's output onto COM1 so a headless\r\n"
    b"            // `-serial stdio` boot sees the console transcript too.\r\n"
    b"            // '\\r' is skipped: the kernel serial writer already expands\r\n"
    b"            // '\\n' to \"\\r\\n\" for terminal compatibility.\r\n"
    b"            // Lane-01 klog fix: one drain pass can consume far more\r\n"
    b"            // than 128 bytes when the producer refills the queue as we\r\n"
    b"            // pop (the burst keeps the ring non-empty), so the old\r\n"
    b"            // `ser_len < 128` cap silently dropped every mirrored byte\r\n"
    b"            // past the first stage - `dmesg`'s tail vanished from COM1\r\n"
    b"            // under IPC flood. Flush the stage when it fills and keep\r\n"
    b"            // staging: same <=128B-per-print batching, nothing lost.\r\n"
    b"            if c != b'\\r' {\r\n"
    b"                if ser_len == 128 {\r\n"
    b"                    console_srv_print(ser_ptr, ser_len);\r\n"
    b"                    ser_len = 0;\r\n"
    b"                }\r\n"
    b"                unsafe {\r\n"
    b"                    asm_write_u8((ser_ptr as usize + ser_len) as *mut u8, c);\r\n"
    b"                }\r\n"
    b"                ser_len += 1;\r\n"
    b"            }\r\n"
)

n = data.count(old)
print("anchor count:", n)
if n != 1:
    sys.exit(1)

data = data.replace(old, new)
open(path, "wb").write(data)
print("patched ok")
