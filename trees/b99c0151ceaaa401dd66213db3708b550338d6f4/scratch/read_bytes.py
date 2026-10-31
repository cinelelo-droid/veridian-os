import sys
import struct

def read_elf_bytes(elf_path, target_vaddr, count=32):
    with open(elf_path, 'rb') as f:
        elf = f.read()

    # e_phoff is at offset 32
    e_phoff = struct.unpack_from('<Q', elf, 32)[0]
    e_phentsize = struct.unpack_from('<H', elf, 54)[0]
    e_phnum = struct.unpack_from('<H', elf, 56)[0]

    for i in range(e_phnum):
        ph_offset = e_phoff + i * e_phentsize
        p_type = struct.unpack_from('<I', elf, ph_offset)[0]
        if p_type == 1: # PT_LOAD
            p_offset = struct.unpack_from('<Q', elf, ph_offset + 8)[0]
            p_vaddr = struct.unpack_from('<Q', elf, ph_offset + 16)[0]
            p_filesz = struct.unpack_from('<Q', elf, ph_offset + 32)[0]
            
            if p_vaddr <= target_vaddr < p_vaddr + p_filesz:
                file_offset = p_offset + (target_vaddr - p_vaddr)
                bytes_read = elf[file_offset : file_offset + count]
                print(f"Virtual Address: {target_vaddr:#x}")
                print(f"File Offset: {file_offset:#x}")
                print(f"Raw Bytes (hex): {bytes_read.hex()}")
                # Format nicely
                print("Raw Bytes (spaced): " + " ".join(f"{b:02x}" for b in bytes_read))
                return
    print("Address not found in any loadable segment")

if __name__ == '__main__':
    read_elf_bytes(sys.argv[1], int(sys.argv[2], 16))
