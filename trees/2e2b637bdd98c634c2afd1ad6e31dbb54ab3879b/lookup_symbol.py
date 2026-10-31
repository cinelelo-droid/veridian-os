import sys
import struct

def lookup_symbol(elf_path, target_addr):
    with open(elf_path, 'rb') as f:
        elf = f.read()

    # Verify ELF magic
    if elf[:4] != b'\x7fELF':
        print("Not a valid ELF file")
        return

    # Check class (64-bit = 2)
    is_64 = elf[4] == 2
    if not is_64:
        print("Only 64-bit ELF is supported")
        return

    # Parse headers (64-bit offsets)
    e_shoff = struct.unpack_from('<Q', elf, 40)[0]
    e_shentsize = struct.unpack_from('<H', elf, 58)[0]
    e_shnum = struct.unpack_from('<H', elf, 60)[0]
    e_shstrndx = struct.unpack_from('<H', elf, 62)[0]

    # Find .symtab and .strtab sections
    symtab_offset = None
    symtab_size = None
    symtab_entsize = None
    strtab_offset = None

    # Get section header string table
    shstr_offset = struct.unpack_from('<Q', elf, e_shoff + e_shstrndx * e_shentsize + 24)[0]

    def get_str(offset):
        end = elf.find(b'\x00', offset)
        return elf[offset:end].decode('utf-8', errors='ignore')

    for i in range(e_shnum):
        sh_entry = e_shoff + i * e_shentsize
        sh_name_offset = struct.unpack_from('<I', elf, sh_entry)[0]
        sh_type = struct.unpack_from('<I', elf, sh_entry + 4)[0]
        sh_offset = struct.unpack_from('<Q', elf, sh_entry + 24)[0]
        sh_size = struct.unpack_from('<Q', elf, sh_entry + 32)[0]
        sh_entsize = struct.unpack_from('<Q', elf, sh_entry + 56)[0]

        name = get_str(shstr_offset + sh_name_offset)
        if name == '.symtab':
            symtab_offset = sh_offset
            symtab_size = sh_size
            symtab_entsize = sh_entsize
        elif name == '.strtab':
            strtab_offset = sh_offset

    if not symtab_offset or not strtab_offset:
        print("Symbol table or string table not found")
        return

    # Read symbols
    num_symbols = symtab_size // symtab_entsize
    closest_symbol = None
    closest_diff = float('inf')

    for i in range(num_symbols):
        sym_entry = symtab_offset + i * symtab_entsize
        st_name = struct.unpack_from('<I', elf, sym_entry)[0]
        st_info = elf[sym_entry + 4]
        st_value = struct.unpack_from('<Q', elf, sym_entry + 8)[0]
        st_size = struct.unpack_from('<Q', elf, sym_entry + 16)[0]

        # Filter function symbols (STT_FUNC = 2) or any symbols with address
        sym_type = st_info & 0xf
        if st_value == 0:
            continue

        name = get_str(strtab_offset + st_name)

        if st_value <= target_addr < st_value + max(st_size, 1):
            print(f"EXACT MATCH: {name} (value: {st_value:#x}, size: {st_size})")
            return

        if st_value <= target_addr:
            diff = target_addr - st_value
            if diff < closest_diff:
                closest_diff = diff
                closest_symbol = (name, st_value, st_size)

    if closest_symbol:
        name, val, size = closest_symbol
        print(f"CLOSEST MATCH: {name} (value: {val:#x}, size: {size}, diff: {closest_diff})")
    else:
        print("No match found")

if __name__ == '__main__':
    elf_path = sys.argv[1]
    target_addr = int(sys.argv[2], 16)
    lookup_symbol(elf_path, target_addr)
