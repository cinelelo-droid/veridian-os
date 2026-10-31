import sys

path = 'init/src/main.rs'
raw = open(path, 'rb').read()
NL = b'\r\n'

def j(lines):
    return NL.join(lines)

ESC = b'\\r\\n'  # the 4-char Rust escape sequence as it appears in source

# 1. shell_rand function — before the TAB completion doc comment.
anchor = b'/// Lane-01 TAB completion: completes the name argument of `run` and'
assert raw.count(anchor) == 1, "anchor1"
rand_fn = j([
 b'/// Lane-08 `rand`: kernel entropy pool reader (SYS_GET_RANDOM - the',
 b'/// virtio-rng consumer surface). Drains 32 bytes (drain semantics -',
 b'/// each byte is served once, so two `rand` calls never repeat) and',
 b'/// renders them hex. `rand: n=0` is the honest empty-pool verdict: no',
 b'/// device armed at boot, or the pool drained with no refill landing -',
 b'/// never fabricated bytes. The buffer stays tiny: the shell runs on',
 b'/// one 4 KiB stack page.',
 b'const SHELL_RAND_LEN: u64 = 32;',
 b'',
 b'#[inline(never)]',
 b'#[unsafe(link_section = ".shell.text")]',
 b'fn shell_rand(shell_shmem: *mut SharedBuffer) {',
 b'    let mut rbuf = core::mem::MaybeUninit::<[u8; SHELL_RAND_LEN as usize]>::uninit();',
 b'    let buf = rbuf.as_mut_ptr() as *mut u8;',
 b'    let ret = shell_syscall(SYS_GET_RANDOM, buf as u64, SHELL_RAND_LEN, 0, 0, 0);',
 b'    if ret == u64::MAX {',
 b'        shell_write_str(',
 b'            shell_shmem,',
 b'            &raw const *b"rand: failed' + ESC + b'" as *const u8,',
 b'            13,',
 b'        );',
 b'        return;',
 b'    }',
 b'    shell_write_str(shell_shmem, &raw const *b"rand: n=" as *const u8, 8);',
 b'    shell_print_u64(shell_shmem, ret);',
 b'    if ret == 0 {',
 b'        shell_write_str(',
 b'            shell_shmem,',
 b'            &raw const *b" (pool empty)' + ESC + b'" as *const u8,',
 b'            15,',
 b'        );',
 b'        return;',
 b'    }',
 b'    shell_write_str(shell_shmem, &raw const *b" h=" as *const u8, 3);',
 b'    let mut i = 0usize;',
 b'    while i < ret as usize {',
 b'        let b = unsafe { asm_read_u8((buf as usize + i) as *const u8) };',
 b'        let hi = b >> 4;',
 b'        let lo = b & 0x0F;',
 b'        let hc = if hi < 10 { b\'0\' + hi } else { b\'a\' + (hi - 10) };',
 b'        let lc = if lo < 10 { b\'0\' + lo } else { b\'a\' + (lo - 10) };',
 b'        if !shell_write_char(shell_shmem, hc) {',
 b'            return;',
 b'        }',
 b'        if !shell_write_char(shell_shmem, lc) {',
 b'            return;',
 b'        }',
 b'        i += 1;',
 b'    }',
 b'    shell_write_str(shell_shmem, &raw const *b"' + ESC + b'" as *const u8, 2);',
 b'}',
 b'',
])
raw = raw.replace(anchor, rand_fn + anchor, 1)

# 2. dispatch arm — after the dmesg-arg else block, before the final `} else {`.
anchor2 = j([
 b'        if digits {',
 b'            shell_dmesg(shell_shmem, 0, n);',
 b'        } else {',
 b'            shell_write_str(',
 b'                shell_shmem,',
 b'                &raw const *b"usage: dmesg [-c|n]' + ESC + b'" as *const u8,',
 b'                21,',
 b'            );',
 b'        }',
 b'    } else {',
])
assert raw.count(anchor2) == 1, "anchor2 %d" % raw.count(anchor2)
block2 = anchor2[:-len(NL + b'    } else {')] + j([
 b'    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"rand" as *const u8, 4) {',
 b'        shell_rand(shell_shmem);',
 b'    } else {',
])
raw = raw.replace(anchor2, block2, 1)

# 3. help topic — after the dmesg topic block.
anchor3 = j([
 b'    } else if raw_eq(topic_ptr, topic_len, &raw const *b"dmesg" as *const u8, 5) {',
 b'        shell_write_str(',
 b'            shell_shmem,',
 b'            &raw const *b"  dmesg - kernel log ring tail (768B); \'dmesg n\' last n lines, \'-c\' drains without printing' + ESC + b'  usage: dmesg [-c|n]' + ESC + b'" as *const u8,',
 b'            116,',
 b'        );',
 b'    } else {',
])
assert raw.count(anchor3) == 1, "anchor3 %d" % raw.count(anchor3)
block3 = anchor3[:-len(NL + b'    } else {')] + j([
 b'    } else if raw_eq(topic_ptr, topic_len, &raw const *b"rand" as *const u8, 4) {',
 b'        shell_write_str(',
 b'            shell_shmem,',
 b'            &raw const *b"  rand - drain 32 bytes of kernel entropy (SYS_GET_RANDOM); hex render' + ESC + b'  usage: rand' + ESC + b'" as *const u8,',
 b'            92,',
 b'        );',
 b'    } else {',
])
raw = raw.replace(anchor3, block3, 1)

# 4. summary help line — after the dmesg summary line.
anchor4 = j([
 b'        shell_write_str(',
 b'            shell_shmem,',
 b'            &raw const *b"  dmesg [-c|n]  Kernel log ring (last 768B / n lines; -c clears)' + ESC + b'" as *const u8,',
 b'            66,',
 b'        );',
])
assert raw.count(anchor4) == 1, "anchor4 %d" % raw.count(anchor4)
block4 = anchor4 + j([
 b'        shell_write_str(',
 b'            shell_shmem,',
 b'            &raw const *b"  rand          Drain 32 bytes of kernel entropy (hex)' + ESC + b'" as *const u8,',
 b'            57,',
 b'        );',
])
raw = raw.replace(anchor4, block4, 1)

open(path, 'wb').write(raw)
print("done")
