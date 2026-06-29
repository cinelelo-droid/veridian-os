import sys
import struct

def read_elf_symbols(filepath):
    with open(filepath, 'rb') as f:
        e_ident = f.read(16)
        if e_ident[:4] != b'\x7fELF': return
        e_type, e_machine, e_version, e_entry, e_phoff, e_shoff, e_flags, e_ehsize, e_phentsize, e_phnum, e_shentsize, e_shnum, e_shstrndx = struct.unpack('<HHLQQQLHHHHHH', f.read(48))

        f.seek(e_shoff)
        sections = []
        for _ in range(e_shnum):
            sh_name, sh_type, sh_flags, sh_addr, sh_offset, sh_size, sh_link, sh_info, sh_addralign, sh_entsize = struct.unpack('<LLQQQQLLQQ', f.read(64))
            sections.append({'name': sh_name, 'type': sh_type, 'offset': sh_offset, 'size': sh_size, 'link': sh_link, 'entsize': sh_entsize})

        strtab_offset = sections[e_shstrndx]['offset']
        
        symtab = None
        for sec in sections:
            if sec['type'] == 2:  # SHT_SYMTAB
                symtab = sec
                break
        
        if not symtab: return

        strtab = sections[symtab['link']]
        f.seek(strtab['offset'])
        strtab_data = f.read(strtab['size'])

        f.seek(symtab['offset'])
        num_syms = symtab['size'] // symtab['entsize']
        syms = []
        for _ in range(num_syms):
            st_name, st_info, st_other, st_shndx, st_value, st_size = struct.unpack('<LBBHQQ', f.read(24))
            if st_value == 0: continue
            name = strtab_data[st_name:].split(b'\0')[0].decode('utf-8', errors='replace')
            syms.append((st_value, name))

        syms.sort()
        for val, name in syms:
            print(f"{val:016x} {name}")

if __name__ == '__main__':
    read_elf_symbols(sys.argv[1])
