#!/usr/bin/env python3
"""V3B surface scanner.

Extracts the live-VFS public surface (checkpoint), the canonical model /
adapters / trace / fault surfaces (validation source), and emits a JSON
inventory consumed by tools/surface-tables.py. Commit-based via git show.
No paths/commits hardcoded.
"""
import argparse, json, re, subprocess, sys

def show(cwd, commit, path):
    r = subprocess.run(["/usr/bin/git", "-C", cwd, "show", f"{commit}:{path}"],
                       capture_output=True)
    return r.stdout.decode("utf-8", "replace") if r.returncode == 0 else None

def lines_with(text, regex):
    out = []
    if text is None:
        return out
    rx = re.compile(regex)
    for i, ln in enumerate(text.splitlines(), 1):
        if rx.search(ln):
            out.append((i, ln.strip()))
    return out

def enum_block(text, name_regex):
    m = re.search(name_regex + r"\s*\{(.*?)\n\}", text, re.S)
    if not m:
        return None, None, []
    start = text[:m.start()].count("\n") + 1
    body = m.group(1)
    simple = re.findall(r"^\s*([A-Za-z0-9_]+)\s*(?:=\s*(-?\d+))?\s*,", body, re.M)
    tupled = re.findall(r"^\s*([A-Za-z0-9_]+)\s*\([^)]*\)\s*,", body, re.M)
    struct_like = re.findall(r"^\s*([A-Za-z0-9_]+)\s*\{", body, re.M)
    seen = []
    for n, v in simple:
        kind = "value" if v is not None else "unit"
        seen.append((n, v, kind))
    for n in tupled:
        seen.append((n, None, "tuple"))
    for n in struct_like:
        seen.append((n, None, "struct"))
    return start, body, seen

def struct_fields(text, name_regex):
    m = re.search(name_regex + r"\s*\{(.*?)\n\}", text, re.S)
    if not m:
        return None, []
    start = text[:m.start()].count("\n") + 1
    fields = re.findall(r"^\s*pub(?:\(crate\))?\s+([A-Za-z0-9_]+)\s*:\s*([^,\n]+)", m.group(1), re.M)
    return start, [(n, t.strip()) for n, t in fields]

def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--target-repo", required=True)
    ap.add_argument("--target-commit", required=True)
    ap.add_argument("--source-repo", required=True)
    ap.add_argument("--source-commit", required=True)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    T, S = args.target_repo, args.source_repo
    TC, SC = args.target_commit, args.source_commit
    VP = "crates/veridian-vfs-core/src"
    MV = "crates/veridian-vfs-model/src"
    out = {"target_commit": TC, "source_commit": SC, "live": {}, "model": {},
           "adapters": {}, "trace": {}, "fault": {}}

    # ---------- LIVE ----------
    ipc = show(T, TC, f"{VP}/ipc.rs")
    st, _, variants = enum_block(ipc, r"pub enum VfsOpcode")
    out["live"]["opcodes"] = [{"name": n, "value": v, "line": st} for n, v, k in variants if k == "value"]
    err = show(T, TC, f"{VP}/error.rs")
    st, _, ev = enum_block(err, r"pub enum VfsError")
    out["live"]["errors"] = [{"name": n, "value": v} for n, v, k in ev if k == "value"]
    client = show(T, TC, f"{VP}/client.rs")
    out["live"]["client_methods"] = [(i, ln) for i, ln in lines_with(client, r"^    pub fn ")]
    server = show(T, TC, f"{VP}/server.rs")
    out["live"]["server_methods"] = [(i, ln) for i, ln in lines_with(server, r"^    pub fn ")]
    out["live"]["server_getters"] = [(i, ln) for i, ln in out["live"]["server_methods"]
                                     if re.search(r"->\s*&", ln)]
    ids = {}
    for f in ["types.rs", "security.rs", "ipc.rs", "mount.rs", "namespace.rs",
              "server.rs", "fd_table.rs"]:
        txt = show(T, TC, f"{VP}/{f}")
        for i, ln in lines_with(txt, r"pub struct [A-Za-z0-9_]+\(pub [a-z0-9]+\)|pub struct [A-Za-z0-9_]+\((u64|i32|u32)\)"):
            ids[f"{f}:{i}"] = ln
    out["live"]["id_types"] = ids
    sec = show(T, TC, f"{VP}/security.rs")
    for name in ["HandleDeliveryMode", "HandleDeliveryState"]:
        st, body, vs = enum_block(sec, rf"pub\(crate\) enum {name}")
        out["live"][name] = {"line": st, "variants": [n for n, _, _ in vs]}
    st, fields = struct_fields(sec, r"pub\(crate\) struct HandleDeliveryRecord")
    out["live"]["HandleDeliveryRecord"] = {"line": st, "fields": fields}
    m = re.search(r"pub struct VfsServer\b", server)
    out["live"]["VfsServer_line"] = server[:m.start()].count("\n") + 1 if m else None
    m = re.search(r"pub struct VfsClient\b", client)
    out["live"]["VfsClient_line"] = client[:m.start()].count("\n") + 1 if m else None
    ipt = show(T, TC, f"{VP}/inprocess_transport.rs")
    m = re.search(r"pub struct InProcessVfsTransport\b", ipt)
    out["live"]["InProcessVfsTransport_line"] = ipt[:m.start()].count("\n") + 1 if m else None

    # ---------- MODEL ----------
    ops = show(S, SC, f"{MV}/operations.rs")
    st, body, vs = enum_block(ops, r"pub enum VfsOperation")
    out["model"]["operations"] = {"line": st, "variants": [(n, k) for n, _, k in vs]}
    st, body, vs = enum_block(ops, r"pub enum VfsOutcome")
    out["model"]["outcomes"] = {"line": st, "variants": [n for n, _, _ in vs]}
    state = show(S, SC, f"{MV}/state.rs")
    st, fields = struct_fields(state, r"pub struct VfsSnapshot")
    out["model"]["snapshot_fields"] = {"line": st, "fields": fields}
    ent = show(S, SC, f"{MV}/entities.rs")
    eids = {}
    for i, ln in lines_with(ent, r"pub struct [A-Za-z0-9_]+\("):
        eids[f"entities.rs:{i}"] = ln
    out["model"]["id_types"] = eids
    for name in ["HandleEntry", "HandleDeliveryRecord"]:
        st, fields = struct_fields(ent, rf"pub struct {name}")
        out["model"][name] = {"line": st, "fields": fields}
    ref = show(S, SC, f"{MV}/reference.rs")
    m = re.search(r"pub struct VfsStateMachineModel\b", ref)
    out["model"]["VfsStateMachineModel_line"] = ref[:m.start()].count("\n") + 1 if m else None

    # ---------- ADAPTERS ----------
    ad = show(S, SC, "crates/veridian-adapters/src/lib.rs")
    out["adapters"]["exists_in_target"] = show(T, TC, "crates/veridian-adapters/src/lib.rs") is not None
    st, fields = struct_fields(ad, r"pub trait SystemAdapter")
    trait_methods = lines_with(ad, r"^\s+fn (map_operation|map_outcome|map_snapshot|ignored_fields)")
    out["adapters"]["SystemAdapter"] = {"line": st, "methods": trait_methods}
    contracts = lines_with(ad, r"pub trait [A-Za-z]+Contract")
    out["adapters"]["contract_traits"] = contracts
    bodies = {}
    for i, ln in contracts:
        m = re.match(r"pub trait ([A-Za-z]+Contract)", ln)
        if m:
            bodies[m.group(1)] = ln  # full one-liner shows whether body is empty
    out["adapters"]["contract_bodies"] = bodies
    out["adapters"]["concrete_adapter_impls"] = lines_with(ad, r"impl (SystemAdapter|RealVfsAdapterContract) for")
    out["adapters"]["DiffTester"] = lines_with(ad, r"pub struct DiffTester|pub enum DiffMismatch")

    # ---------- TRACE ----------
    for side, repo, commit in (("target", T, TC), ("source", S, SC)):
        sch = show(repo, commit, "crates/veridian-trace/src/schema.rs")
        st, fields = struct_fields(sch, r"pub struct SnapshotDto")
        out["trace"][f"SnapshotDto_{side}"] = {"line": st, "fields": fields}

    # ---------- FAULT ----------
    fj = show(T, TC, "crates/veridian-fault-injection/src/lib.rs")
    out["fault"]["items"] = lines_with(fj, r"pub (struct|enum|trait|fn) ")
    out["fault"]["vfs_fault_points_defined"] = lines_with(fj, r"[Vv]fs")
    sut = show(S, SC, "crates/veridian-validation-core/src/lib.rs")
    out["fault"]["SystemUnderTest_in_source"] = lines_with(sut, r"pub trait SystemUnderTest")

    json.dump(out, open(args.out, "w"), indent=2)
    print("live opcodes:", len(out["live"]["opcodes"]))
    print("live errors:", len(out["live"]["errors"]))
    print("live client methods:", len(out["live"]["client_methods"]))
    print("model operations:", len(out["model"]["operations"]["variants"]))
    print("model outcomes:", len(out["model"]["outcomes"]["variants"]))
    print("adapter contracts:", [b for b in out["adapters"]["contract_bodies"]])
    print("adapters integrated in target:", out["adapters"]["exists_in_target"])
    print("concrete adapter impls in adapters crate:", len(out["adapters"]["concrete_adapter_impls"]))

if __name__ == "__main__":
    main()
