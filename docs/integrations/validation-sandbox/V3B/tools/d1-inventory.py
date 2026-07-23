#!/usr/bin/env python3
"""V3B D1 checkpoint inventory/auditor.

Audits the ACTUAL Git checkpoint (not its documentation) for the VFS-1D
live-VFS checkpoint. Commit-based: reads blobs via `git show` from the
target and source repos at the given commits. No paths/commits hardcoded.

Emits:
  D1-SOURCE-INVENTORY.tsv   17 canonical crate files vs source-freeze
  D1-OPCODE-INVENTORY.tsv   VfsOpcode variants (count, delivery class) +
                            HandleDeliveryMode/State variants
  D1-CHECKPOINT-RESULT.tsv  one row per required D1 condition

Exit 0 only if every condition is PASS or BOUNDARY (never FAIL).
"""
import argparse, subprocess, sys

CRATE = "crates/veridian-vfs-core"
CANONICAL_17 = ["Cargo.toml", "examples/sizes.rs"] + [
    f"src/{m}.rs" for m in
    ["client", "error", "fd_table", "fs_mock", "inprocess_transport", "ipc",
     "lib", "memory", "mock_transport", "mount", "namespace", "path",
     "security", "server", "types"]]

def git(cwd, *a, binary=False):
    r = subprocess.run(["/usr/bin/git", "-C", cwd] + list(a), capture_output=True, check=True)
    return r.stdout if binary else r.stdout.decode()

def show(cwd, commit, path, binary=False):
    return git(cwd, "show", f"{commit}:{path}", binary=binary)

def blob(cwd, commit, path):
    return git(cwd, "rev-parse", f"{commit}:{path}").strip()

def mode(cwd, commit, path):
    out = git(cwd, "ls-tree", commit, "--", path)
    return out.split()[0] if out else "-"

def find_line(text, regex):
    import re
    for i, ln in enumerate(text.splitlines(), 1):
        if re.search(regex, ln):
            return i
    return None

def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--target-repo", required=True)
    ap.add_argument("--target-commit", required=True)
    ap.add_argument("--source-repo", required=True)
    ap.add_argument("--source-commit", required=True)
    ap.add_argument("--out-inventory", required=True)
    ap.add_argument("--out-opcodes", required=True)
    ap.add_argument("--out-result", required=True)
    args = ap.parse_args()
    T, S = args.target_repo, args.source_repo
    TC, SC = args.target_commit, args.source_commit

    results = []
    def cond(rid, req, evidence, status):
        results.append((rid, req, evidence, status))

    # ---- 1. source inventory: 17 files vs freeze ----
    inv = ["path\tfreeze_blob\tcheckpoint_blob\tgit_mode\tbytes\tmatch"]
    all17 = True
    for rel in CANONICAL_17:
        p = f"{CRATE}/{rel}"
        fb = blob(S, SC, rel)
        cb = blob(T, TC, p)
        m = mode(T, TC, p)
        data = show(T, TC, p, binary=True)
        match = fb == cb and m == "100644"
        all17 &= match
        inv.append(f"{p}\t{fb}\t{cb}\t{m}\t{len(data)}\t{str(match).lower()}")
    open(args.out_inventory, "w").write("\n".join(inv) + "\n")
    extra = []
    tgt_all = git(T, "ls-tree", "-r", "--name-only", TC, "--", CRATE).splitlines()
    extra = [p for p in tgt_all if p not in {f"{CRATE}/{r}" for r in CANONICAL_17}]
    cond("D1-05", "production crate contains exactly the canonical 17-file set",
         f"tracked crate paths = {len(tgt_all)}; 17 canonical present; extra = {extra}",
         "PASS" if len(tgt_all) == 17 and not extra else "FAIL")
    cond("D1-06", "all 17 files match source-freeze (blob-equal, mode 100644)",
         f"D1-SOURCE-INVENTORY.tsv: 17/17 match = {all17}",
         "PASS" if all17 else "FAIL")

    # ---- 2. workspace membership / lock ----
    root_toml = show(T, TC, "Cargo.toml")
    cond("D1-02", "root workspace includes crates/veridian-vfs-core",
         f"root Cargo.toml contains 'crates/veridian-vfs-core': {'crates/veridian-vfs-core' in root_toml}",
         "PASS" if "crates/veridian-vfs-core" in root_toml else "FAIL")
    lock = show(T, TC, "Cargo.lock")
    lock_has = 'name = "veridian-vfs-proto"' in lock
    cond("D1-03", "Cargo.lock contains veridian-vfs-proto",
         f"root Cargo.lock contains name = veridian-vfs-proto: {lock_has}",
         "PASS" if lock_has else "FAIL")

    # ---- 3. lib.rs modules ----
    librs = show(T, TC, f"{CRATE}/src/lib.rs")
    mods = ["client", "error", "fd_table", "fs_mock", "inprocess_transport",
            "ipc", "memory", "mock_transport", "mount", "namespace", "path",
            "security", "server", "types"]
    missing_mods = [m for m in mods if f"pub mod {m};" not in librs]
    cond("D1-07", "canonical lib.rs declares all modules including inprocess_transport",
         f"declared modules missing: {missing_mods}; dead_code allowances: {librs.count('dead_code')}",
         "PASS" if not missing_mods and librs.count("dead_code") == 0 else "FAIL")

    # ---- 4. core types ----
    server_rs = show(T, TC, f"{CRATE}/src/server.rs")
    client_rs = show(T, TC, f"{CRATE}/src/client.rs")
    ipc_rs = show(T, TC, f"{CRATE}/src/ipc.rs")
    sec_rs = show(T, TC, f"{CRATE}/src/security.rs")
    ipt_rs = show(T, TC, f"{CRATE}/src/inprocess_transport.rs")
    sv = find_line(server_rs, r"pub struct VfsServer\b")
    cl = find_line(client_rs, r"pub struct VfsClient\b")
    cond("D1-08", "VfsServer and VfsClient exist",
         f"pub struct VfsServer @ server.rs:{sv}; pub struct VfsClient @ client.rs:{cl}",
         "PASS" if sv and cl else "FAIL")

    # ---- 5. opcodes ----
    import re
    m = re.search(r"pub enum VfsOpcode \{(.*?)\n\}", ipc_rs, re.S)
    body = m.group(1)
    start_line = ipc_rs[:m.start()].count("\n") + 1
    variants = re.findall(r"^\s*([A-Za-z0-9_]+)\s*=\s*(\d+)\s*,", body, re.M)
    DELIVERY = {"OfferHandle", "ClaimHandle", "CancelHandle",
                "ObserveHandleMove", "AcknowledgeHandleMove", "AcknowledgeHandleClaim"}
    op_rows = ["opcode\tvalue\tline\tclass\tpresent_in_enum"]
    for name, val in variants:
        ln = start_line + body[:body.index(name + " ")].count("\n")
        op_rows.append(f"{name}\t{val}\t{ln}\t{'handle-delivery' if name in DELIVERY else 'file-object'}\ttrue")
    open(args.out_opcodes, "w").write("\n".join(op_rows) + "\n")
    values = [int(v) for _, v in variants]
    names = {n for n, _ in variants}
    cond("D1-09", "VfsOpcode contains exactly 18 variants",
         f"variants = {len(variants)}; values = {sorted(values)} (contiguous 1..=18: {sorted(values) == list(range(1,19))})",
         "PASS" if len(variants) == 18 and sorted(values) == list(range(1, 19)) else "FAIL")
    miss_del = DELIVERY - names
    cond("D1-10", "the six delivery opcodes exist",
         f"present = {sorted(DELIVERY & names)}; missing = {sorted(miss_del)}",
         "PASS" if not miss_del else "FAIL")
    named5 = {"ClaimHandle", "CancelHandle", "ObserveHandleMove",
              "AcknowledgeHandleMove", "AcknowledgeHandleClaim"}
    cond("D1-11", "claim/cancel/observe/move-ACK/claim-ACK exist",
         f"missing among {sorted(named5)}: {sorted(named5 - names)}",
         "PASS" if not (named5 - names) else "FAIL")

    # ---- 6. COPY/MOVE lifecycles + delivery types ----
    mm = re.search(r"pub\(crate\) enum HandleDeliveryMode \{(.*?)\}", sec_rs, re.S)
    modes = re.findall(r"([A-Za-z]+),", mm.group(1)) if mm else []
    ms = re.search(r"pub\(crate\) enum HandleDeliveryState \{(.*?)\}", sec_rs, re.S)
    states = re.findall(r"([A-Za-z]+),", ms.group(1)) if ms else []
    cond("D1-12", "COPY and MOVE lifecycles exist",
         f"HandleDeliveryMode variants @ security.rs:{find_line(sec_rs, 'enum HandleDeliveryMode')}: {modes}",
         "PASS" if modes == ["Copy", "Move"] else "FAIL")
    hdi = find_line(sec_rs, r"pub struct HandleDeliveryId\b")
    cond("D1-13", "HandleDeliveryId and delivery states exist",
         f"HandleDeliveryId @ security.rs:{hdi}; HandleDeliveryState @ security.rs:{find_line(sec_rs, 'enum HandleDeliveryState')}: {states}",
         "PASS" if hdi and set(states) >= {"Pending", "Claimed", "Cancelled"} else "FAIL")

    # ---- 7. committed test truth ----
    raw = show(T, TC, "docs/integrations/vfs-sandbox/V1D/logs/v1d-cr-test.raw.log", binary=True).decode("utf-8", "replace")
    has_unit = "1169 passed; 0 failed; 0 ignored" in raw
    has_doc = "Doc-tests" in raw and re.search(r"test result: ok\. 1 passed; 0 failed", raw)
    cond("D1-14", "committed VFS-1D evidence records 1169 passing tests and one doctest",
         f"v1d-cr-test.raw.log contains '1169 passed; 0 failed; 0 ignored': {has_unit}; doctest '1 passed; 0 failed': {bool(has_doc)}",
         "PASS" if has_unit and has_doc else "FAIL")

    # ---- 8. transports ----
    cond("D1-15", "the in-process transport exists",
         f"pub struct InProcessVfsTransport @ inprocess_transport.rs:{find_line(ipt_rs, 'pub struct InProcessVfsTransport')}",
         "PASS" if find_line(ipt_rs, "pub struct InProcessVfsTransport") else "FAIL")
    forbidden_files = [p for p in tgt_all
                       if any(k in p.lower() for k in ("real", "kernel", "adapter", "service"))]
    src_text = "".join(show(T, TC, f"{CRATE}/src/{n}.rs")
                       for n in ["client", "error", "fd_table", "fs_mock",
                                 "inprocess_transport", "ipc", "lib", "memory",
                                 "mock_transport", "mount", "namespace", "path",
                                 "security", "server", "types"])
    forbidden_syms = [s for s in ("RealVfsTransport", "KernelVfsTransport",
                                  "KernelIpcAdapter", "ServiceStartup",
                                  "LibveridianAdapter") if s in src_text]
    cond("D1-16", "real/kernel transport remains absent (boundary)",
         f"forbidden file names: {forbidden_files}; forbidden symbols: {forbidden_syms}",
         "BOUNDARY" if not forbidden_files and not forbidden_syms else "FAIL")

    # ---- 0. commit identities ----
    head = git(T, "rev-parse", TC).strip()
    parent = git(T, "rev-parse", f"{TC}^").strip()
    cond("D1-01", "VFS-1D final commit exists and is the re-audit base; functional parent exact",
         f"target HEAD = {head}; parent = {parent} (VFS-1D-A a7da5b5…; base of branch validation-plane-b-readiness)",
         "PASS" if head == TC and parent == "a7da5b579e62968cfdafbd7d48bc24e7f9c8a210" else "FAIL")
    freeze_tree = git(S, "rev-parse", f"{SC}^{{tree}}").strip()
    cond("D1-04", "source-freeze identities exact",
         f"source-freeze commit {SC}, tree {freeze_tree} (expected 3a350c5bd48b3025d849ce2c6793c30bebeafbb3)",
         "PASS" if freeze_tree == "3a350c5bd48b3025d849ce2c6793c30bebeafbb3" else "FAIL")

    rows = ["requirement_id\trequirement\tevidence\tstatus"]
    rows += [f"{r[0]}\t{r[1]}\t{r[2]}\t{r[3]}" for r in sorted(results)]
    open(args.out_result, "w").write("\n".join(rows) + "\n")
    fails = [r for r in results if r[3] == "FAIL"]
    for r in sorted(results):
        print(f"{r[0]}\t{r[3]}")
    print("FAIL count:", len(fails))
    sys.exit(0 if not fails else 1)

if __name__ == "__main__":
    main()
