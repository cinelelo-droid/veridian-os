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
      - IPC fastpath "20:" return never restores R8/R9/R10 (kernel scratch);
        loads RAX/RSI/RDI/RDX from CPU_LOCAL (arch/x86_64/syscall.rs).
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
    print(f"asm-syscall-clobber-check: {len(rows)} syscall asm blocks scanned")
    status = "ok" if failed == 0 else "FAILED"
    print(f"test result: {status}. {passed} passed; {failed} failed; 0 ignored; 0 measured; 0 filtered out")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
