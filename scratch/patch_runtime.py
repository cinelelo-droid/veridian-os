import sys

file_path = "init/src/runtime.rs"
with open(file_path, "r") as f:
    lines = f.readlines()

def replace_const(name, val):
    global lines
    for i in range(len(lines)):
        if lines[i].startswith(f"pub(crate) const {name}: u64 ="):
            lines[i] = f"pub(crate) const {name}: u64 = {val};\n"

replace_const("CPTR_ECHO_ENDPOINT", 32)
replace_const("CPTR_ECHO_TCB", 33)
replace_const("CPTR_ECHO_CSPACE_ROOT", 34)
replace_const("CPTR_ECHO_CODE_FRAME_BASE", 35)

replace_const("CPTR_REGISTRY_ENDPOINT", 51)
replace_const("CPTR_REGISTRY_TCB", 52)
replace_const("CPTR_REGISTRY_CSPACE_ROOT", 53)
replace_const("CPTR_REGISTRY_CODE_FRAME_BASE", 54)
replace_const("CPTR_REGISTRY_REPLY_ENDPOINT", 70)

replace_const("CPTR_P7_FAULT_ENDPOINT", 80)
replace_const("CPTR_P7_IOPORT_MINTED", 81)
replace_const("CPTR_P7_IRQ_NOTIF", 82)
replace_const("CPTR_P7_IRQ_CAP", 83)
replace_const("CPTR_P7_FAST_ENDPOINT", 84)
replace_const("CPTR_P7_FAST_TCB", 85)
replace_const("CPTR_AI_TCB", 86)
replace_const("CPTR_POLICY_CAP", 87)

replace_const("CPTR_KB_IOPORT", 90)
replace_const("CPTR_KB_IRQ", 91)
replace_const("CPTR_KB_NOTIF", 92)
replace_const("CPTR_KB_TCB", 93)

replace_const("CPTR_SHMEM_TCB", 95)
replace_const("CPTR_SHMEM_CSPACE_ROOT", 96)
replace_const("CPTR_SHMEM_FRAME", 97)
replace_const("CPTR_SHMEM_CODE_FRAME_BASE", 98)
replace_const("CPTR_SHMEM_NOTIF_P2C", 114)
replace_const("CPTR_SHMEM_NOTIF_C2P", 115)


with open(file_path, "w") as f:
    f.writelines(lines)
print("Patched runtime.rs")
