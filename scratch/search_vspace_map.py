with open("kernel/src/syscall/mod.rs", "r", encoding="utf-8") as f:
    lines = f.readlines()

for i, line in enumerate(lines):
    if "SYS_VSPACE_MAP_FRAME => {" in line or "SYS_VSPACE_MAP_FRAME" in line:
        print(f"Line {i+1}: {line.strip()}")
        # print next 30 lines
        for j in range(1, 40):
            if i + j < len(lines):
                print(f"  {i+1+j}: {lines[i+j].rstrip()}")
