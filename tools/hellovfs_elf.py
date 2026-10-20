#!/usr/bin/env python3
"""Deterministic freestanding ELF64 for the lane-20 `run vfs:hellovfs` gate.

Hand-encoded x86-64, no libc, no build system: the bytes are the artifact.
The image is the honest "never in the initramfs" payload the storage-d2-shell
gate spawns from the mounted VRD1FS volume:

    _start:                       ; RDI = argv page VA, RSI = argv len (merged
        mov  r14, rdi             ; lane argv ABI; 0/0 on the legacy path)
        mov  r15, rsi
        lea  rdi, [rip+banner]
        mov  esi, banner_len
        mov  eax, 4               ; SYS_PRINT(ptr, len)
        syscall
        test r15, r15             ; argv echo only when a tail was staged
        je   exit
        lea  rdi, [rip+argvlabel]
        mov  esi, argvlabel_len
        mov  eax, 4
        syscall
        mov  rdi, r14             ; SYS_PRINT(argv page, argv len)
        mov  rsi, r15
        mov  eax, 4
        syscall
        lea  rdi, [rip+nl]
        mov  esi, 2
        mov  eax, 4
        syscall
exit:   mov  eax, 49              ; SYS_PROCESS_EXIT never taken in the gate:
        syscall                   ; the binary PARKS instead (below), so the
                                  ; `tasks` row stays LIVE and `kill` reaps.

Parking (not exiting): SYS_PRINT output is asynchronous to the shell reply,
so an immediate exit lets the ~250ms row sweep reap the task before the
scripted `tasks` step reads the table -- the same observable lifecycle
`hello` shows under spawn-srv (its exec-goodbye has no receiver on this
branch, so it parks too). The park loop is a SYS_YIELD spin:

park:   mov  eax, 0               ; SYS_YIELD
        syscall
        jmp  park

Every frame the ELF must satisfy `init/src/elfplan.rs::ElfImage::parse` is
asserted here before the bytes are emitted -- a contract violation refuses
to produce an image rather than shipping one the ring-3 loader would reject.
"""
import hashlib
import struct
import sys
from pathlib import Path

# Shared syscall numbers (shared/src/syscall_abi.rs).
SYS_YIELD = 0
SYS_PRINT = 4
SYS_PROCESS_EXIT = 49

IMAGE_BASE = 0x400000  # p_vaddr: nonzero, user-half, page-congruent
EHDR_SIZE = 64
PHDR_SIZE = 56

BANNER = b"[hellovfs] running from VRD1FS volume\r\n"
ARGV_LABEL = b"argv: "
NEWLINE = b"\r\n"


def _enc():
    """Assemble code+strings, return the flat image bytes."""
    # Instruction offsets inside the code block (code starts at file offset
    # EHDR_SIZE + PHDR_SIZE = 120 == entry point vaddr - IMAGE_BASE).
    o_syscall_1 = 23
    o_je = 28          # `je rel8` offset; next insn at 30
    o_label_lea_next = 37
    o_nl_lea_next = 69
    o_park = 81        # terminal SYS_YIELD spin (see module docstring)
    o_strings = 90     # o_park + 9 bytes of park loop
    off_banner = o_strings
    off_argvlabel = o_strings + len(BANNER)
    off_nl = off_argvlabel + len(ARGV_LABEL)

    rel_je = o_park - (o_je + 2)
    assert 0 <= rel_je <= 127, rel_je
    disp_banner = off_banner - 13          # rip after `lea` = o6+7 = 13
    disp_argvlabel = off_argvlabel - o_label_lea_next
    disp_nl = off_nl - o_nl_lea_next
    assert all(-2**31 <= d < 2**31 for d in (disp_banner, disp_argvlabel, disp_nl))

    code = bytes([
        # mov r14, rdi ; mov r15, rsi  (save the argv descriptor)
        0x49, 0x89, 0xFE,
        0x49, 0x89, 0xF7,
        # lea rdi, [rip+banner]
        0x48, 0x8D, 0x3D,
    ]) + struct.pack("<i", disp_banner) + bytes([
        # mov esi, banner_len ; mov eax, SYS_PRINT ; syscall
        0xBE,
    ]) + struct.pack("<I", len(BANNER)) + bytes([
        0xB8, 0x04, 0x00, 0x00, 0x00,
        0x0F, 0x05,
        # test r15, r15 ; je exit
        0x4D, 0x85, 0xFF,
        0x74, rel_je,
        # lea rdi, [rip+argvlabel]
        0x48, 0x8D, 0x3D,
    ]) + struct.pack("<i", disp_argvlabel) + bytes([
        # mov esi, argvlabel_len ; mov eax, SYS_PRINT ; syscall
        0xBE,
    ]) + struct.pack("<I", len(ARGV_LABEL)) + bytes([
        0xB8, 0x04, 0x00, 0x00, 0x00,
        0x0F, 0x05,
        # mov rdi, r14 ; mov rsi, r15 ; mov eax, SYS_PRINT ; syscall
        0x4C, 0x89, 0xF7,
        0x4C, 0x89, 0xFE,
        0xB8, 0x04, 0x00, 0x00, 0x00,
        0x0F, 0x05,
        # lea rdi, [rip+nl]
        0x48, 0x8D, 0x3D,
    ]) + struct.pack("<i", disp_nl) + bytes([
        # mov esi, 2 ; mov eax, SYS_PRINT ; syscall
        0xBE, 0x02, 0x00, 0x00, 0x00,
        0xB8, 0x04, 0x00, 0x00, 0x00,
        0x0F, 0x05,
    ])

    park = bytes([
        0xB8, 0x00, 0x00, 0x00, 0x00,   # mov eax, SYS_YIELD
        0x0F, 0x05,                     # syscall
        0xEB, 0xF7,                     # jmp park (-9: 5+2=7 bytes back, jmp
                                        # itself is 2 -> rel8 = -9)
    ])
    code = code + park

    assert len(code) == o_strings, (len(code), o_strings)
    body = code + BANNER + ARGV_LABEL + NEWLINE

    # Rip-relative displacement self-checks: recompute what the processor
    # would use and assert each lands on its string.
    assert 13 + disp_banner == off_banner
    assert o_label_lea_next + disp_argvlabel == off_argvlabel
    assert o_nl_lea_next + disp_nl == off_nl
    # Opcode spot checks at the fixed offsets.
    assert code[o_syscall_1:o_syscall_1 + 2] == b"\x0f\x05"
    assert code[o_je] == 0x74 and code[o_je + 1] == rel_je
    return body


def build_elf() -> bytes:
    """Return the full ELF64 image bytes (deterministic, contract-checked)."""
    body = _enc()
    entry = IMAGE_BASE + EHDR_SIZE + PHDR_SIZE
    filesz = len(body)

    ehdr = bytes([
        0x7F, 0x45, 0x4C, 0x46,   # ELF magic
        2, 1, 1, 0,               # class64, LSB, version, osabi
    ]) + b"\x00" * 8
    ehdr += struct.pack("<HH", 2, 0x3E)          # ET_EXEC, EM_X86_64
    ehdr += struct.pack("<I", 1)                 # e_version
    ehdr += struct.pack("<Q", entry)             # e_entry
    ehdr += struct.pack("<Q", EHDR_SIZE)         # e_phoff
    ehdr += struct.pack("<Q", 0)                 # e_shoff
    ehdr += struct.pack("<I", 0)                 # e_flags
    ehdr += struct.pack("<H", EHDR_SIZE)         # e_ehsize
    ehdr += struct.pack("<H", PHDR_SIZE)         # e_phentsize
    ehdr += struct.pack("<H", 1)                 # e_phnum
    ehdr += struct.pack("<HHH", 0, 0, 0)         # shentsize/shnum/shstrndx
    assert len(ehdr) == EHDR_SIZE

    phdr = struct.pack("<II", 1, 5)              # PT_LOAD, R|X
    phdr += struct.pack("<QQQ", 0, IMAGE_BASE, IMAGE_BASE)  # off, vaddr, paddr
    phdr += struct.pack("<QQQ", filesz, filesz, 0x1000)     # filesz, memsz, align
    assert len(phdr) == PHDR_SIZE

    image = ehdr + phdr + body

    # --- elfplan contract mirror (init/src/elfplan.rs::ElfImage::parse) ---
    assert len(image) >= 64
    assert image[0:4] == b"\x7fELF"
    assert image[4] == 2 and image[5] == 1
    assert struct.unpack_from("<H", image, 18)[0] == 0x3E
    entry_v = struct.unpack_from("<Q", image, 24)[0]
    phoff = struct.unpack_from("<Q", image, 32)[0]
    phentsize = struct.unpack_from("<H", image, 54)[0]
    phnum = struct.unpack_from("<H", image, 56)[0]
    assert entry_v != 0 and entry_v < 0x0000_8000_0000_0000
    assert phnum > 0 and phentsize >= PHDR_SIZE
    assert phoff + phentsize * phnum <= len(image)
    p_type, p_flags = struct.unpack_from("<II", image, 64)
    p_offset, p_vaddr = struct.unpack_from("<QQ", image, 64 + 8)
    p_filesz, p_memsz = struct.unpack_from("<QQ", image, 64 + 32)
    assert p_type == 1 and p_vaddr != 0
    assert p_offset + p_filesz <= len(image)
    assert p_filesz <= p_memsz
    assert p_vaddr + p_memsz <= 0x0000_8000_0000_0000
    assert p_memsz > 0
    # Disk-entry honesty: the whole image must fit the volume's created-entry
    # ceiling class (2 KiB) so one bounded READ serves it in the gate.
    assert len(image) <= 2048, len(image)
    return image


NAME = "hellovfs"


def main() -> None:
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("target/d1/hellovfs.elf")
    out.parent.mkdir(parents=True, exist_ok=True)
    image = build_elf()
    out.write_bytes(image)
    print(f"path={out}")
    print(f"entry=0x{IMAGE_BASE + EHDR_SIZE + PHDR_SIZE:x}")
    print(f"bytes={len(image)}")
    print(f"sha256={hashlib.sha256(image).hexdigest()}")


if __name__ == "__main__":
    main()