import os

bin_path = r"target/x86_64-unknown-none/release/veridian-kernel.bin"
if not os.path.exists(bin_path):
    print("Binary not found")
    exit(1)

with open(bin_path, "rb") as f:
    data = f.read()

# Search for CLI, XOR AX,AX (31 C0 or 33 C0), MOV DS,AX (8E D8), MOV ES, AX (8E C0), MOV SS, AX (8E D0)
signatures = [
    bytes([0xfa, 0x31, 0xc0, 0x8e, 0xd8, 0x8e, 0xc0, 0x8e, 0xd0]),
    bytes([0xfa, 0x33, 0xc0, 0x8e, 0xd8, 0x8e, 0xc0, 0x8e, 0xd0]),
]

found = -1
for sig in signatures:
    idx = data.find(sig)
    if idx != -1:
        found = idx
        print(f"Found signature at offset: {hex(found)}")
        break

if found == -1:
    print("Signature not found")
    exit(1)

# Dump first 256 bytes of the trampoline
trampoline = data[found:found+256]
print("Trampoline bytes (hex):")
for i in range(0, len(trampoline), 16):
    line = trampoline[i:i+16]
    hex_str = " ".join(f"{b:02X}" for b in line)
    ascii_str = "".join(chr(b) if 32 <= b < 127 else "." for b in line)
    print(f"{hex(i):>4}: {hex_str:<48} | {ascii_str}")
