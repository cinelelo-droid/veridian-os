#!/usr/bin/env python3
"""asm-syscall-clobber-check.py — source pin for userland `syscall` inline asm.

Every inline-asm block in a userland crate whose template executes the x86_64
`syscall` instruction must tell the compiler about EVERY register the kernel
may change on the way back to ring 3. A register the kernel writes but the
asm declares as plain `in("rN")` (or does not mention at all) lets release
codegen keep a live value there across the syscall — the bug class behind
init's spawn_srv_reply_recv #PF (R13 omitted, R8/R9/R10/R12 input-only;
fixed for that one wrapper in a9ec12614, audited repo-wide by Hark lane B4).

The kernel table below is authoritative for integration/native-alpha
79dbdf69c (see /workspace/work/laneB4/REPORT.md for the full citation list):

  * every syscall: RAX (return value) and RCX/R11 (SYSRET loads RIP/RFLAGS)
    -- kernel/src/arch/x86_64/syscall.rs syscall_entry slowpath + "20:".
  * SYS_CALL (33) / SYS_REPLY_RECV (34): RDX RSI RDI R8 R9 R10 R12 R13 R14.
      - IPC fastpath "20:" return zeroes R8/R9/R10 (B5; before B5 they held
        kernel scratch); loads RAX/RSI/RDI/RDX from CPU_LOCAL.
      - SYS_CALL slowpath delivery rewrites the REPLY_RECV receiver frame
        RAX RDX RSI RDI R8 R9 R10 R12 R13 R14 (syscall/mod.rs ~3934-3950);
        SYS_REPLY_RECV rewrites the SYS_CALL client frame RAX RDX R8 R9 R10
        R12 R13 R14 (~4389-4412) and its own RDX RSI RDI R8 R9 R12.
  * SYS_VCPU_RUN (52): RDX R8 R9 (syscall/mod.rs SYS_VCPU_RUN arm).
  * SYS_DMA_DOMAIN_GETFAULT (66): RSI RDX R10.
  RBX, RBP, R15 are preserved by every path.

A block whose syscall number cannot be resolved statically (a generic
`syscall(num, ..)` wrapper) is held to the union of all rows.

Escape hatch: a comment `clobber-audit: allow(<reg>[,<reg>..]) <reason>` in
the 4 lines above the `asm!` waives those registers for that block (e.g. a
template that saves/restores them itself). Prefer declaring an output.

The script also pins the kernel side: if any SyscallFrame field outside the
known written set is assigned in kernel/src (so the table above went stale)
it fails and asks for the table to be updated.

Lane B5 additions (base 6aa9f5209):
  * INPUT check: KERNEL_READS lists the registers beyond RDI/RSI/RDX/R10/R8
    that each syscall READS (R9, R12-R15). A block must set each one
    (in/inout); generic blocks are held to the union. Escape hatch:
    `clobber-audit: allow-input(<reg>) <reason>`. KERNEL-INPUT-PIN fails if
    a dispatcher arm starts reading one of those regs without a table row.
  * KERNEL-SYSRET: every sysretq/iretq in kernel/src must define every GPR
    (iretq: all but RSP) in its straight-line window since the last
    call/jmp/sysret — otherwise kernel scratch reaches ring 3 (the pre-B5 IPC
    fastpath "20:" returned R8/R9/R10 unrestored; first ring-3 entry carried
    RCX/RDX/R8-R11 from execute_switch).

Output ends with a libtest-style "test result:" line so tools/host-tests.sh
can count it. Exit 0 = clean.
"""
import os
import re
import sys

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))

SYSRET = {"rcx", "r11"}
IPC_WRITTEN = {"rax", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r12", "r13", "r14"}
KERNEL_WRITTEN = {
    33: IPC_WRITTEN,  # SYS_CALL
    34: IPC_WRITTEN,  # SYS_REPLY_RECV
    52: {"rax", "rdx", "r8", "r9"},  # SYS_VCPU_RUN
    66: {"rax", "rsi", "rdx", "r10"},  # SYS_DMA_DOMAIN_GETFAULT
}
DEFAULT_WRITTEN = {"rax"}
UNION_WRITTEN = set().union(*KERNEL_WRITTEN.values(), DEFAULT_WRITTEN)

# Inputs the kernel READS beyond the base argument registers (RDI RSI RDX R10
# R8). A block executing one of these syscalls must SET every listed register
# (in/inout/inlateout) — a register left unset carries whatever the compiler
# had there (Hark lane B5, I-1: SYS_WAIT arms a bounded deadline from R15, so a
# stale R15 from the generic wrapper produced spurious SYS_ERR_IPC_TIMEOUT).
# Source (integration/native-alpha 6aa9f5209, kernel/src/syscall/mod.rs):
#   R15 = optional IPC/notification deadline via arm_ipc_timeout_from_frame
#         (SEND ~590, RECV ~918, WAIT ~2646, CALL ~3837/4001/4078,
#          REPLY_RECV ~4280/4704/4962/5240);
#   R14 = receive out-struct pointer (RECV ~628, CALL via peer ~3906,
#         REPLY_RECV ~4161); R13 forwarded to the peer (CALL ~3949,
#         REPLY_RECV ~4397); R12 = send-caps CPtr array (SEND ~358,
#         CALL ~3538, REPLY_RECV ~4231) / must-be-zero (FAULT_GET_SNAPSHOT
#         ~2723) / FAULT_REPLY operand (~2909); R9 = cap count / rflags /
#         used_iova (SEND, CALL, REPLY_RECV, FAULT_*, VIRTIO_SETUP_QUEUE ~5688).
# Generic blocks (runtime syscall number) are held to the union.
INPUT_REGS = {"r9", "r12", "r13", "r14", "r15"}
KERNEL_READS = {
    "SYS_SEND": {"r9", "r12", "r15"},
    "SYS_RECV": {"r14", "r15"},
    "SYS_WAIT": {"r15"},
    "SYS_CALL": {"r9", "r12", "r13", "r14", "r15"},
    "SYS_REPLY_RECV": {"r9", "r12", "r13", "r14", "r15"},
    "SYS_TCB_FAULT_GET_SNAPSHOT": {"r9", "r12"},
    "SYS_TCB_FAULT_REPLY": {"r9", "r12"},
    "SYS_VIRTIO_SETUP_QUEUE": {"r9"},
}
UNION_READS = set().union(*KERNEL_READS.values())
# clobber_abi("C"/"sysv64"/"system"/"efiapi"?) caller-saved GPRs (x86_64 SysV)
CLOBBER_ABI_GPRS = {"rax", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11"}

SKIP_DIRS = {"target", "target-host-tests", ".git", "kernel", "node_modules", "wt"}

ALIASES = {}
for r64, r32, r16, r8_ in [("rax", "eax", "ax", "al"), ("rbx", "ebx", "bx", "bl"),
                           ("rcx", "ecx", "cx", "cl"), ("rdx", "edx", "dx", "dl"),
                           ("rsi", "esi", "si", "sil"), ("rdi", "edi", "di", "dil"),
                           ("rbp", "ebp", "bp", "bpl")]:
    for a in (r64, r32, r16, r8_):
        ALIASES[a] = r64
for n in range(8, 16):
    for suf in ("", "d", "w", "b"):
        ALIASES[f"r{n}{suf}"] = f"r{n}"


def norm(reg):
    return ALIASES.get(reg.lower(), reg.lower())


def strip_comments_keep_strings(src):
    """Blank out // and /* */ comments (keeping newlines) but keep string
    literal text intact; returns the cleaned source."""
    out = []
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i))
            i = j
        elif src.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth += 1; j += 2
                elif src.startswith("*/", j):
                    depth -= 1; j += 2
                else:
                    j += 1
            out.append("".join(ch if ch == "\n" else " " for ch in src[i:j]))
            i = j
        elif c == '"' or (c == "r" and re.match(r'r#*"', src[i:i + 10]) and (i == 0 or not (src[i - 1].isalnum() or src[i - 1] == "_"))):
            j = skip_string(src, i)
            out.append(src[i:j])
            i = j
        elif c == "'":
            m = re.match(r"'(\\.|[^\\'])'", src[i:i + 12]) or re.match(r"'\\u\{[0-9a-fA-F]+\}'", src[i:i + 14])
            if m:
                out.append(m.group(0)); i += len(m.group(0))
            else:
                out.append(c); i += 1  # lifetime
        else:
            out.append(c); i += 1
    return "".join(out)


def skip_string(src, i):
    if src[i] == "r":
        m = re.match(r'r(#*)"', src[i:])
        hashes = m.group(1)
        end = src.find('"' + hashes, i + len(m.group(0)))
        return len(src) if end < 0 else end + 1 + len(hashes)
    j = i + 1
    while j < len(src):
        if src[j] == "\\":
            j += 2; continue
        if src[j] == '"':
            return j + 1
        j += 1
    return j


def split_top(args):
    parts, depth, cur, i = [], 0, [], 0
    while i < len(args):
        c = args[i]
        if c == '"' or (c == "r" and re.match(r'r#*"', args[i:i + 10]) and (i == 0 or not (args[i - 1].isalnum() or args[i - 1] == "_"))):
            j = skip_string(args, i)
            cur.append(args[i:j]); i = j; continue
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        if c == "," and depth == 0:
            parts.append("".join(cur).strip()); cur = []
        else:
            cur.append(c)
        i += 1
    if "".join(cur).strip():
        parts.append("".join(cur).strip())
    return parts


def find_asm_blocks(clean):
    for m in re.finditer(r"\basm!\s*\(", clean):
        start = m.end()
        depth, i = 1, start
        while i < len(clean) and depth:
            c = clean[i]
            if c == '"' or (c == "r" and re.match(r'r#*"', clean[i:i + 10]) and not (clean[i - 1].isalnum() or clean[i - 1] == "_")):
                i = skip_string(clean, i); continue
            if c in "([{":
                depth += 1
            elif c in ")]}":
                depth -= 1
            i += 1
        yield m.start(), clean[start:i - 1]


STR_RE = re.compile(r'r(#*)"(.*?)"\1|"((?:\\.|[^"\\])*)"', re.S)
OPERAND_RE = re.compile(r'^(?:[A-Za-z_]\w*\s*=\s*)?(in|out|lateout|inout|inlateout)\s*\(\s*("?)([\w]+)\2\s*\)\s*(.*)$', re.S)


def template_has_syscall(parts):
    text = []
    for p in parts:
        if OPERAND_RE.match(p) or p.startswith(("options", "clobber_abi", "sym ", "const ")):
            break
        for m in STR_RE.finditer(p):
            text.append(m.group(2) if m.group(2) is not None else m.group(3))
    tmpl = "\n".join(text)
    for line in re.split(r"[\n;]|\\n", tmpl):
        line = line.split("#")[0].split("//")[0].strip()
        if re.fullmatch(r"syscall", line):
            return True
    return False


def load_consts():
    consts = {}
    for path in [os.path.join(REPO, "shared/src/syscall_abi.rs"), os.path.join(REPO, "kernel/src/syscall/abi.rs")]:
        if os.path.exists(path):
            for m in re.finditer(r"\bconst\s+(SYS_\w+)\s*:\s*u64\s*=\s*(0x[0-9a-fA-F_]+|[0-9_]+)\s*;", open(path, encoding="utf-8", errors="replace").read()):
                consts.setdefault(m.group(1), set()).add(int(m.group(2).replace("_", ""), 0))
    return consts


def resolve_nr(expr, local_consts, consts):
    e = expr.strip()
    e = re.sub(r"\s+as\s+u64$", "", e)
    m = re.fullmatch(r"(0x[0-9a-fA-F_]+|[0-9_]+)(?:u64|usize)?", e)
    if m:
        return int(m.group(1).replace("_", ""), 0)
    name = e.split("::")[-1]
    vals = local_consts.get(name) or consts.get(name)
    if vals and len(vals) == 1:
        return next(iter(vals))
    return None


def audit_file(path, consts, rel):
    raw = open(path, encoding="utf-8", errors="replace").read()
    clean = strip_comments_keep_strings(raw)
    local_consts = {}
    for m in re.finditer(r"\bconst\s+(SYS_\w+)\s*:\s*u64\s*=\s*(0x[0-9a-fA-F_]+|[0-9_]+)\s*;", clean):
        local_consts.setdefault(m.group(1), set()).add(int(m.group(2).replace("_", ""), 0))
    raw_lines = raw.split("\n")
    results = []
    for off, body in find_asm_blocks(clean):
        parts = split_top(body)
        if not template_has_syscall(parts):
            continue
        line = clean.count("\n", 0, off) + 1
        declared_out, plain_in, clobber_abi = set(), set(), False
        set_in = set()
        nr_expr = None
        for p in parts:
            p1 = " ".join(p.split())
            if p1.startswith("clobber_abi"):
                clobber_abi = True
                continue
            om = OPERAND_RE.match(p1)
            if not om:
                continue
            kind, quoted, reg, rest = om.group(1), om.group(2), om.group(3), om.group(4)
            if not quoted:
                continue  # register class operand (reg), compiler-allocated
            r = norm(reg)
            if r == "rax" and kind in ("in", "inout", "inlateout"):
                nr_expr = rest.split("=>")[0]
            if kind in ("in", "inout", "inlateout"):
                set_in.add(r)
            if kind == "in":
                plain_in.add(r)
            else:
                declared_out.add(r)
        nr = resolve_nr(nr_expr, local_consts, consts) if nr_expr else None
        written = (KERNEL_WRITTEN.get(nr, DEFAULT_WRITTEN) if nr is not None else UNION_WRITTEN) | SYSRET
        covered = declared_out | (CLOBBER_ABI_GPRS if clobber_abi else set())
        allowed = set()
        for k in range(max(0, line - 5), line):
            am = re.search(r"clobber-audit:\s*allow\(([^)]*)\)", raw_lines[k])
            if am:
                allowed |= {norm(x.strip()) for x in am.group(1).split(",") if x.strip()}
        missing = sorted((written - covered) - allowed, key=lambda r: (len(r), r))
        issues = []
        for r in missing:
            issues.append(f"{r} is kernel-written but declared plain in(\"{r}\")" if r in plain_in
                          else f"{r} is kernel-written but not declared out/lateout/inout")
        reads = (reads_by_nr(consts).get(nr, set()) if nr is not None else UNION_READS)
        allowed_in = set()
        for k in range(max(0, line - 5), line):
            am = re.search(r"clobber-audit:\s*allow-input\(([^)]*)\)", raw_lines[k])
            if am:
                allowed_in |= {norm(x.strip()) for x in am.group(1).split(",") if x.strip()}
        for r in sorted((reads - set_in) - allowed_in, key=lambda r: (len(r), r)):
            issues.append(f"{r} is READ by the kernel for this syscall but never set (add in/inout(\"{r}\"), e.g. 0u64)")
        results.append((rel, line, nr if nr is not None else (nr_expr or "?").strip(), issues))
    return results


def kernel_pin():
    """Fail if the kernel starts writing a SyscallFrame field the table above
    does not know about."""
    known = UNION_WRITTEN
    problems = []
    for dirpath, dirnames, filenames in os.walk(os.path.join(REPO, "kernel/src")):
        for f in filenames:
            if not f.endswith(".rs") or f in ("svm.rs", "vmx.rs"):
                continue  # svm/vmx write guest exit frames, not SyscallFrame
            p = os.path.join(dirpath, f)
            for ln, text in enumerate(open(p, encoding="utf-8", errors="replace"), 1):
                if text.lstrip().startswith("//"):
                    continue
                for m in re.finditer(r"frame\)?\.(rax|rbx|rcx|rdx|rsi|rdi|rbp|r8|r9|r10|r11|r12|r13|r14|r15)\s*=(?!=)", text):
                    if m.group(1) not in known:
                        problems.append(f"{os.path.relpath(p, REPO)}:{ln}: kernel now writes SyscallFrame.{m.group(1)} — update KERNEL_WRITTEN in tools/asm-syscall-clobber-check.py and fix userland asm")
    # The fastpath "20:" return must still be the only path that skips r8-r10;
    # if it starts restoring them the IPC rows could shrink — informational only.
    return problems


_READS_CACHE = {}


def reads_by_nr(consts):
    if not _READS_CACHE:
        for name, regs in KERNEL_READS.items():
            vals = consts.get(name)
            if not vals or len(vals) != 1:
                raise SystemExit(f"cannot resolve {name} for KERNEL_READS")
            _READS_CACHE[next(iter(vals))] = regs
    return _READS_CACHE


def kernel_input_pin():
    """Fail if a dispatcher arm starts reading R9/R12-R15 from the frame
    without being listed in KERNEL_READS (the userland input check would
    then silently miss a register that must be set)."""
    p = os.path.join(REPO, "kernel/src/syscall/mod.rs")
    lines = open(p, encoding="utf-8", errors="replace").read().split("\n")
    arm, problems = None, []
    for ln, text in enumerate(lines, 1):
        m = re.match(r"^        ((?:SYS_\w+\s*\|?\s*)+)=>", text)
        if m:
            arm = [a.strip() for a in m.group(1).split("|") if a.strip()]
        if text.lstrip().startswith("//") or arm is None:
            continue
        found = set(re.findall(r"(?<![\w.])frame\.(r9|r12|r13|r14|r15)\b(?!\s*=[^=])", text))
        if "arm_ipc_timeout_from_frame(frame)" in text:
            found.add("r15")
        for a in arm:
            for r in sorted(found - KERNEL_READS.get(a, set())):
                problems.append(f"kernel/src/syscall/mod.rs:{ln}: {a} now reads SyscallFrame.{r} — add it to KERNEL_READS in tools/asm-syscall-clobber-check.py and set it in userland asm")
    return problems


GPRS = ["rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp",
        "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15"]


def asm_templates(clean):
    """Yield (line, [instr, ..]) for every asm!/naked_asm!/global_asm! block."""
    for m in re.finditer(r"(?<![\w])(?:naked_asm|global_asm|asm)!\s*\(", clean):
        start = m.end()
        depth, i = 1, start
        while i < len(clean) and depth:
            c = clean[i]
            if c == '"':
                i = skip_string(clean, i); continue
            if c in "([{":
                depth += 1
            elif c in ")]}":
                depth -= 1
            i += 1
        instrs = []
        for p in split_top(clean[start:i - 1]):
            if OPERAND_RE.match(" ".join(p.split())) or p.startswith(("options", "clobber_abi", "sym ", "const ")) or re.match(r"^\w+\s*=\s*sym\b", p):
                break
            for sm in STR_RE.finditer(p):
                t = sm.group(2) if sm.group(2) is not None else sm.group(3)
                for ins in re.split(r"\n|;|\\n", t):
                    ins = ins.split("#")[0].split("//")[0].strip()
                    if ins:
                        instrs.append(ins)
        yield clean.count("\n", 0, m.start()) + 1, instrs


def written_reg(ins):
    m = re.match(r"^(pop|mov|movzx|movsx|movabs|lea|xor)\s+([a-z0-9]+)\s*(?:,\s*(.*))?$", ins.lower())
    if not m:
        return None
    op, dst, src = m.group(1), norm(m.group(2)), (m.group(3) or "").strip()
    if dst not in GPRS:
        return None
    if op == "xor" and norm(src) != dst:
        return None  # only self-xor (zeroing) defines a value
    return dst


def sysret_windows(instrs):
    """For every sysretq/iretq yield (index, kind, defined-reg-set, window)."""
    stops = re.compile(r"^(call|sysretq|iretq|jmp|ret)\b")
    for k, ins in enumerate(instrs):
        kind = ins.lower()
        if kind not in ("sysretq", "iretq"):
            continue
        j, labels = k - 1, []
        while j >= 0 and not stops.match(instrs[j].lower()):
            lm = re.match(r"^(\d+):$", instrs[j])
            if lm:
                labels.append((j, lm.group(1)))
            j -= 1
        stop = j
        start = stop
        for li, name in labels:  # nearest-first
            outside = any(re.search(rf"\b{name}f\b", instrs[x]) for x in range(0, stop + 1)) or \
                any(re.search(rf"\b{name}b\b", instrs[x]) for x in range(li + 1, len(instrs)))
            if outside:
                start = max(start, li)
        defined = set()
        if stop >= 0 and instrs[stop].lower().startswith("call"):
            defined.add("rax")  # Rust return value
        for x in range(start + 1, k):
            r = written_reg(instrs[x])
            if r:
                defined.add(r)
        yield k, kind, defined, instrs[start + 1:k]


def kernel_sysret_pin(repo=None):
    """Every SYSRETQ/IRETQ in kernel/src must define every GPR the user can
    observe in its straight-line window (B5, K-1): a register not written
    since the last call/jump returns kernel scratch to ring 3. IRETQ loads RSP
    from its frame, so RSP is exempt there."""
    repo = repo or REPO
    problems, count = [], 0
    for dirpath, dirnames, filenames in os.walk(os.path.join(repo, "kernel/src")):
        for f in sorted(filenames):
            if not f.endswith(".rs"):
                continue
            p = os.path.join(dirpath, f)
            clean = strip_comments_keep_strings(open(p, encoding="utf-8", errors="replace").read())
            if "sysretq" not in clean and "iretq" not in clean:
                continue
            for line, instrs in asm_templates(clean):
                for k, kind, defined, _w in sysret_windows(instrs):
                    count += 1
                    need = set(GPRS) - ({"rsp"} if kind == "iretq" else set())
                    miss = sorted(need - defined, key=lambda r: (len(r), r))
                    if miss:
                        problems.append(f"{os.path.relpath(p, repo)}:{line} asm block, {kind} #{k}: {' '.join(miss)} not defined before return to user (kernel scratch leak)")
    return problems, count


SELF_TEST_BAD = r'''
const SYS_REPLY_RECV: u64 = 34;
fn bad(ep: u64, w: u64) -> u64 {
    let r: u64;
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") SYS_REPLY_RECV => r,
            inout("rdi") ep => _, inout("rsi") w => _, inout("rdx") 0u64 => _,
            in("r10") 0u64, in("r8") 0u64, in("r9") 0u64, in("r12") 0u64,
            inout("r14") 0u64 => _, in("r15") 0u64,
            out("rcx") _,
            options(nostack)
        );
    }
    r
}
fn ok_print(p: u64) { unsafe { core::arch::asm!("syscall", inout("rax") 4u64 => _, in("rdi") p, out("rcx") _, out("r11") _) } }
'''


SELF_TEST_SYSRET = r'''
pub unsafe extern "C" fn e() {
    core::arch::naked_asm!(
        "call {f}",
        "add rsp, 8", "pop rdx", "pop rsi", "pop rdi", "pop rbx", "pop rbp",
        "pop r8", "pop r9", "pop r10", "pop r12", "pop r13", "pop r14", "pop r15",
        "mov r11, [rsp + 8]", "mov rcx, [rsp + 16]", "mov rsp, [rsp]",
        "swapgs", "sysretq",
        "20:",
        "mov rax, gs:[24]", "mov cr3, rax", "mov rsp, gs:[88]",
        "mov rbp, [rsp + 40]", "mov rbx, [rsp + 32]", "mov r12, [rsp + 72]",
        "mov r13, [rsp + 80]", "mov r14, [rsp + 88]", "mov r15, [rsp + 96]",
        "mov rax, gs:[56]", "mov rsi, gs:[64]", "mov rdi, gs:[72]", "mov rdx, gs:[80]",
        "mov r11, [rsp + 112]", "mov rcx, [rsp + 120]", "mov rsp, [rsp + 104]",
        "swapgs", "sysretq",
        f = sym x,
    );
}
'''

SELF_TEST_INPUT = r'''
const SYS_WAIT: u64 = 25;
fn w(n: u64) -> u64 { let r: u64; unsafe { core::arch::asm!("syscall", inout("rax") SYS_WAIT => r, in("rdi") n, out("rcx") _, out("r11") _) } r }
fn w_ok(n: u64) -> u64 { let r: u64; unsafe { core::arch::asm!("syscall", inout("rax") SYS_WAIT => r, in("rdi") n, in("r15") 0u64, out("rcx") _, out("r11") _) } r }
'''


def self_test_b5(consts):
    """KERNEL-SYSRET must flag the pre-B5 fastpath (r8/r9/r10 unrestored)
    but accept the slowpath; the input check must flag a SYS_WAIT block
    that leaves R15 unset (the I-1 shape)."""
    ok = True
    clean = strip_comments_keep_strings(SELF_TEST_SYSRET)
    got = []
    for _line, instrs in asm_templates(clean):
        for k, kind, defined, _w in sysret_windows(instrs):
            got.append(sorted(set(GPRS) - defined))
    if got != [[], ["r10", "r8", "r9"]]:
        print(f"SELF-TEST(sysret) FAILED: {got}")
        ok = False
    import tempfile
    wait_nr = next(iter(consts.get("SYS_WAIT", {25})))
    with tempfile.NamedTemporaryFile("w", suffix=".rs", delete=False) as t:
        t.write(SELF_TEST_INPUT.replace("= 25;", f"= {wait_nr};"))
    try:
        rows = audit_file(t.name, consts, "self-test-input.rs")
    finally:
        os.unlink(t.name)
    if len(rows) != 2 or [i.split()[0] for i in rows[0][3]] != ["r15"] or rows[1][3]:
        print(f"SELF-TEST(input) FAILED: {rows}")
        ok = False
    return ok


def self_test(consts):
    """The checker must flag the pre-a9ec12614 spawn_srv_reply_recv shape
    (plain in r8/r9/r10/r12, r13 omitted) and a missing r11, and must
    accept a SYS_PRINT block with plain in("rdi")."""
    import tempfile
    with tempfile.NamedTemporaryFile("w", suffix=".rs", delete=False) as t:
        t.write(SELF_TEST_BAD)
    try:
        rows = audit_file(t.name, consts, "self-test.rs")
    finally:
        os.unlink(t.name)
    bad = {i.split()[0] for i in rows[0][3]} if rows else set()
    want = {"r8", "r9", "r10", "r12", "r13", "r11"}
    ok = len(rows) == 2 and bad == want and rows[1][3] == []
    if not ok:
        print(f"SELF-TEST FAILED: rows={rows}")
    return ok


def main():
    consts = load_consts()
    rows = []
    for dirpath, dirnames, filenames in os.walk(REPO):
        rel_dir = os.path.relpath(dirpath, REPO)
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS and not d.startswith("target")]
        for f in sorted(filenames):
            if f.endswith(".rs"):
                p = os.path.join(dirpath, f)
                rows.extend(audit_file(p, consts, os.path.relpath(p, REPO)))
    rows.sort()
    verbose = "-v" in sys.argv
    passed = failed = 0
    for rel, line, nr, issues in rows:
        if issues:
            failed += 1
            for i in issues:
                print(f"VIOLATION {rel}:{line} (nr={nr}): {i}")
        else:
            passed += 1
            if verbose:
                print(f"ok        {rel}:{line} (nr={nr})")
    if self_test(consts):
        passed += 1
    else:
        failed += 1
    kp = kernel_pin()
    for k in kp:
        print("KERNEL-PIN " + k)
    if kp:
        failed += 1
    else:
        passed += 1
    if self_test_b5(consts):
        passed += 1
    else:
        failed += 1
    kip = kernel_input_pin()
    for k in kip:
        print("KERNEL-INPUT-PIN " + k)
    if kip:
        failed += 1
    else:
        passed += 1
    ksp, nret = kernel_sysret_pin()
    for k in ksp:
        print("KERNEL-SYSRET " + k)
    if ksp:
        failed += 1
    else:
        passed += 1
    print(f"asm-syscall-clobber-check: {len(rows)} syscall asm blocks scanned; {nret} kernel sysretq/iretq sites pinned")
    status = "ok" if failed == 0 else "FAILED"
    print(f"test result: {status}. {passed} passed; {failed} failed; 0 ignored; 0 measured; 0 filtered out")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
