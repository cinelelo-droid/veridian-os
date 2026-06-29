with open("kernel/src/syscall/mod.rs", "r", encoding="utf-8") as f:
    lines = f.readlines()

for i, line in enumerate(lines):
    if "SYS_SEND" in line or "SYS_RECV" in line or "SYS_CALL" in line or "SYS_REPLY_RECV" in line or "sys_tcb_migrate" in line:
        print(f"Line {i+1}: {line.strip()}")
