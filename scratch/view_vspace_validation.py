with open("kernel/src/syscall/mod.rs", "r", encoding="utf-8") as f:
    lines = f.readlines()

def print_range(start, end):
    for idx in range(start, end):
        if idx < len(lines):
            print(f"{idx+1}: {lines[idx].rstrip()}")

print_range(2300, 2397)
