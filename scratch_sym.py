import sys
import struct

elf_path = "target/x86_64-unknown-none/release/init"

def parse_elf_symbols(path):
    with open(path, "rb") as f:
        elf = f.read()
    
    # Verify ELF magic
    if elf[:4] != b"\x7fELF":
        print("Not a valid ELF file")
        return []
    
    # Parse ELF header
    # 64-bit ELF header format
    e_shoff = struct.unpack_from("<Q", elf, 40)[0]
    e_shentsize = struct.unpack_from("<H", elf, 58)[0]
    e_shnum = struct.unpack_from("<H", elf, 60)[0]
    e_shstrndx = struct.unpack_from("<H", elf, 62)[0]
    
    # Read section headers
    sections = []
    for i in range(e_shnum):
        off = e_shoff + i * e_shentsize
        sh_name, sh_type, sh_flags, sh_addr, sh_offset, sh_size, sh_link = struct.unpack_from("<IIQQQQI", elf, off)[:7]
        sections.append({
            'index': i,
            'name_idx': sh_name,
            'type': sh_type,
            'addr': sh_addr,
            'offset': sh_offset,
            'size': sh_size,
            'link': sh_link
        })
        
    # Get section header string table
    shstr_sec = sections[e_shstrndx]
    shstr_off = shstr_sec['offset']
    for sec in sections:
        name_idx = sec['name_idx']
        # Read null-terminated string
        end = elf.find(b'\x00', shstr_off + name_idx)
        sec['name'] = elf[shstr_off + name_idx : end].decode('utf-8', errors='ignore')
        
    # Find symtab and strtab
    symtab_sec = None
    strtab_sec = None
    for sec in sections:
        if sec['name'] == '.symtab':
            symtab_sec = sec
        elif sec['name'] == '.strtab':
            strtab_sec = sec
            
    if not symtab_sec or not strtab_sec:
        print("Symbol table or string table not found")
        return []
        
    # Read symbols
    symbols = []
    sym_size = 24 # 64-bit Elf64_Sym size
    num_syms = symtab_sec['size'] // sym_size
    symtab_off = symtab_sec['offset']
    strtab_off = strtab_sec['offset']
    
    for i in range(num_syms):
        off = symtab_off + i * sym_size
        st_name, st_info, st_other, st_shndx, st_value, st_size = struct.unpack_from("<IBBHQQ", elf, off)
        # Read name
        end = elf.find(b'\x00', strtab_off + st_name)
        name = elf[strtab_off + st_name : end].decode('utf-8', errors='ignore')
        symbols.append({
            'name': name,
            'value': st_value,
            'size': st_size,
            'info': st_info,
            'shndx': st_shndx
        })
    return symbols

symbols = parse_elf_symbols(elf_path)
# Sort symbols by address
symbols = sorted([s for s in symbols if s['value'] > 0], key=lambda x: x['value'])

# Look up some addresses from the logs
target_addrs = [
    0x40087b,
]

for addr in target_addrs:
    # Find symbol enclosing this address
    matching_sym = None
    for sym in symbols:
        if sym['value'] <= addr < sym['value'] + sym['size']:
            matching_sym = sym
            break
    if not matching_sym:
        # Fallback to closest preceding symbol
        preceding = [s for s in symbols if s['value'] <= addr]
        if preceding:
            matching_sym = preceding[-1]
            
    if matching_sym:
        offset = addr - matching_sym['value']
        print(f"Address {hex(addr)} -> {matching_sym['name']} + {hex(offset)} (size: {matching_sym['size']})")
    else:
        print(f"Address {hex(addr)} -> Not found")
