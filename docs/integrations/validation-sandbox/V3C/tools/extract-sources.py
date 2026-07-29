#!/usr/bin/env python3
"""V3C source fact extractor.

Extracts the exact live-VFS and model surfaces the D2 contract must cover,
at pinned commits (via git show). Emits sources.json consumed when authoring
the contract tables and by tools/verify-d2-contract.py (for the
source-path/line existence checks). No paths/commits hardcoded.

Extracts:
  * all 40 VfsError variants (name, value, line)
  * all per-opcode request/response structs with every pub field
  * all 18 VfsServer handle_* entry points (name, line, signature)
  * the 12 model VfsOperation reference arms with the VfsOutcome set each
    arm can return
  * administrative live entry points (cleanup_process, create_context*,
    bind/update/unbind_process_credentials, revoke_security_context,
    bump_epoch, register_handle_as_fd, bind_process/unbind_process)
"""
import argparse, json, re, subprocess, sys

def show(cwd, commit, path):
    r = subprocess.run(["/usr/bin/git", "-C", cwd, "show", f"{commit}:{path}"],
                       capture_output=True, check=True)
    return r.stdout.decode("utf-8", "replace")

def struct_at(text, line_no):
    """Return (name, fields[(name,type,line)]) for the struct starting near line_no."""
    lines = text.splitlines()
    i = line_no - 1
    m = re.match(r"pub struct ([A-Za-z0-9_]+)", lines[i])
    if not m:
        return None, []
    name = m.group(1)
    fields = []
    j = i + 1
    while j < len(lines) and not lines[j].startswith("}"):
        fm = re.match(r"\s*pub(?:\(crate\))?\s+([A-Za-z0-9_]+)\s*:\s*(.+?),?\s*$", lines[j])
        if fm:
            fields.append([fm.group(1), fm.group(2).strip(), j + 1])
        j += 1
    return name, fields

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
    out = {"target_commit": TC, "source_commit": SC}

    # ---- errors ----
    err = show(T, TC, f"{VP}/error.rs")
    elines = err.splitlines()
    m = re.search(r"pub enum VfsError \{", err)
    start = err[:m.start()].count("\n") + 1
    errors = []
    for i in range(start, len(elines)):
        em = re.match(r"\s+([A-Za-z0-9_]+) = (-?\d+),", elines[i])
        if em:
            errors.append({"name": em.group(1), "value": int(em.group(2)), "line": i + 1})
        if elines[i].startswith("}"):
            break
    out["errors"] = errors

    # ---- ipc structs ----
    ipc = show(T, TC, f"{VP}/ipc.rs")
    ipc_lines = ipc.splitlines()
    structs = {}
    for i, ln in enumerate(ipc_lines, 1):
        sm = re.match(r"pub struct ([A-Za-z0-9_]+(Request|Response|Header))", ln)
        if sm:
            name, fields = struct_at(ipc, i)
            structs[name] = {"line": i, "fields": fields}
    out["ipc_structs"] = structs

    # ---- opcodes ----
    m = re.search(r"pub enum VfsOpcode \{(.*?)\n\}", ipc, re.S)
    opc = dict(re.findall(r"([A-Za-z0-9_]+)\s*=\s*(\d+),", m.group(1)))
    out["opcodes"] = {k: int(v) for k, v in opc.items()}

    # ---- server handlers ----
    srv = show(T, TC, f"{VP}/server.rs")
    srv_lines = srv.splitlines()
    handlers = {}
    for i, ln in enumerate(srv_lines, 1):
        hm = re.match(r"\s+pub fn (handle_[a-z_]+)\((.*)$", ln)
        if hm:
            sig = ln.strip()
            j = i
            while "->" not in sig and j < len(srv_lines):
                sig += " " + srv_lines[j].strip(); j += 1
            handlers[hm.group(1)] = {"line": i, "signature": re.sub(r"\s+", " ", sig)}
    out["handlers"] = handlers
    # per-handler VfsError usage (body = handler line .. next top-level item)
    handler_errors = {}
    hlines = sorted(h["line"] for h in handlers.values())
    for name, h in handlers.items():
        st = h["line"]
        nxt = min([x for x in hlines if x > st] + [len(srv_lines) + 1])
        body = "\n".join(srv_lines[st - 1:nxt - 1])
        handler_errors[name] = sorted(set(re.findall(r"VfsError::([A-Za-z0-9_]+)", body)))
    out["handler_errors"] = handler_errors
    admin = {}
    for pat in ["cleanup_process", "bind_process_credentials", "update_process_credentials",
                "unbind_process_credentials", "resolve_credentials", "resolve_security_context",
                "revoke_security_context", "remove_security_context", "revoke_process_context",
                "bind_process", "unbind_process"]:
        for i, ln in enumerate(srv_lines, 1):
            if re.match(rf"\s+pub fn {pat}\(", ln):
                admin[pat] = i
                break
    sec = show(T, TC, f"{VP}/security.rs")
    sec_lines = sec.splitlines()
    for pat in ["create_context", "create_shared_context", "create_private_context",
                "update_context", "resolve_context", "bump_epoch", "current_epoch",
                "bind_process_context", "rebind_process_context", "unbind_process_context",
                "resolve_process_context"]:
        for i, ln in enumerate(sec_lines, 1):
            if re.match(rf"\s+pub fn {pat}\(", ln):
                admin[f"security::{pat}"] = i
                break
    client = show(T, TC, f"{VP}/client.rs")
    client_lines = client.splitlines()
    for pat in ["register_handle_as_fd", "offer_handle", "offer_handle_move",
                "recover_handle_move_offer", "claim_handle", "cancel_handle",
                "observe_handle_move", "set_next_request_id"]:
        for i, ln in enumerate(client_lines, 1):
            if re.match(rf"\s+pub fn {pat}\(", ln) and pat not in ("offer_handle",) or \
               (pat == "offer_handle" and re.match(r"\s+pub fn offer_handle\(", ln)):
                admin[f"client::{pat}"] = i
                break
    out["admin_entry_points"] = admin
    cr_line = None
    for i, ln in enumerate(srv_lines, 1):
        if re.match(r"pub struct CleanupReport", ln):
            cr_line = i
            break
    out["cleanup_report"] = {"line": cr_line, "fields": struct_at(srv, cr_line)[1] if cr_line else []}

    # ---- model reference arms (inside reference_transition only) ----
    ref = show(S, SC, f"{MV}/reference.rs")
    ref_lines = ref.splitlines()
    fn_start = next(i for i, ln in enumerate(ref_lines, 1)
                    if ln.startswith("pub fn reference_transition"))
    fn_end = next((i for i, ln in enumerate(ref_lines[fn_start:], fn_start + 1)
                   if ln.startswith("pub fn ") or ln.startswith("#[cfg(test)]")
                   or ln.startswith("impl ") or ln.startswith("pub struct ")),
                  len(ref_lines))
    arms = {}
    arm_starts = []
    seen_names = set()
    for i, ln in enumerate(ref_lines, 1):
        if fn_start <= i < fn_end:
            am = re.match(r"\s+VfsOperation::([A-Za-z0-9_]+)", ln)
            if am and am.group(1) not in seen_names:
                arm_starts.append((am.group(1), i))
                seen_names.add(am.group(1))
    for idx, (name, st) in enumerate(arm_starts):
        en = arm_starts[idx + 1][1] - 1 if idx + 1 < len(arm_starts) else fn_end
        body = "\n".join(ref_lines[st - 1:en])
        outcomes = sorted(set(re.findall(r"VfsOutcome::([A-Za-z0-9_]+)", body)))
        arms[name] = {"start": st, "end": en, "outcomes": outcomes}
    out["model_arms"] = arms

    # ---- model outcomes / operations lists ----
    ops = show(S, SC, f"{MV}/operations.rs")
    m = re.search(r"pub enum VfsOutcome \{(.*?)\n\}", ops, re.S)
    out["model_outcomes"] = re.findall(r"^\s*([A-Za-z0-9_]+)", m.group(1), re.M)
    m = re.search(r"pub enum VfsOperation \{(.*?)\n\}", ops, re.S)
    body = m.group(1)
    names = re.findall(r"^\s*([A-Za-z0-9_]+)\s*(?:\(|\{|,)", body, re.M)
    out["model_operations"] = sorted(set(names))

    # ---- trace SnapshotDto (foundation crate, byte-identical both trees) ----
    trace = {}
    for side, repo, commit in (("target", T, TC), ("source", S, SC)):
        sch = show(repo, commit, "crates/veridian-trace/src/schema.rs")
        sch_lines = sch.splitlines()
        dto_line = next(i for i, ln in enumerate(sch_lines, 1)
                        if re.match(r"pub struct SnapshotDto", ln))
        st, fields = struct_at(sch, dto_line)
        trace[f"SnapshotDto_{side}"] = {"line": st, "fields": fields}
    out["trace"] = trace

    # ---- canonical fault-controller surface (foundation crate, == e2cf8307) ----
    fij = show(T, TC, "crates/veridian-fault-injection/src/lib.rs")
    fij_lines = fij.splitlines()
    def enum_variants(name_regex):
        m = re.search(name_regex + r"\s*\{(.*?)\n\}", fij, re.S)
        if not m:
            return None, []
        st = fij[:m.start()].count("\n") + 1
        return st, re.findall(r"^\s*([A-Za-z0-9_]+)\s*,", m.group(1), re.M)
    ph_line, phases = enum_variants(r"pub enum FaultPhase")
    dec_line, decisions = enum_variants(r"pub enum FaultDecision")
    fault = {
        "FaultPhase": {"line": ph_line, "variants": phases},
        "FaultDecision": {"line": dec_line, "variants": decisions},
        "FaultPointId_fields": [f[0] for f in struct_at(fij, next(
            i for i, ln in enumerate(fij_lines, 1) if ln.startswith("pub struct FaultPointId")))[1]],
        "InjectedFault_fields": [f[0] for f in struct_at(fij, next(
            i for i, ln in enumerate(fij_lines, 1) if ln.startswith("pub struct InjectedFault")))[1]],
        "FaultController_check_line": next(
            i for i, ln in enumerate(fij_lines, 1) if re.match(r"\s+pub fn check\(", ln)),
        "RollbackCheck_line": next(
            i for i, ln in enumerate(fij_lines, 1) if ln.startswith("pub trait RollbackCheck")),
        "CampaignReport_fields": [f[0] for f in struct_at(fij, next(
            i for i, ln in enumerate(fij_lines, 1) if ln.startswith("pub struct CampaignReport")))[1]],
    }
    out["fault_controller"] = fault
    out["cleanup_report_field_count"] = len(out["cleanup_report"]["fields"])
    out["snapshot_dto_field_count"] = len(out["trace"]["SnapshotDto_target"]["fields"])

    # ---- curated live entry points, validated at the pinned commit ----
    import importlib.util, os
    spec = importlib.util.spec_from_file_location(
        "entry_points_data",
        os.path.join(os.path.dirname(os.path.abspath(__file__)), "entry-points-data.py"))
    epd = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(epd)

    def brace_end(lines, start_idx):
        depth = 0
        seen = False
        for i in range(start_idx, len(lines)):
            for ch in lines[i]:
                if ch == "{":
                    depth += 1; seen = True
                elif ch == "}":
                    depth -= 1
                    if seen and depth == 0:
                        return i + 1  # 1-based inclusive
        return None

    file_cache = {}
    blob_cache = {}
    def file_at(path):
        if path not in file_cache:
            r = subprocess.run(["/usr/bin/git", "-C", T, "show", f"{TC}:{path}"],
                               capture_output=True, check=True)
            file_cache[path] = r.stdout.decode("utf-8", "replace")
            blob_cache[path] = subprocess.run(
                ["/usr/bin/git", "-C", T, "rev-parse", f"{TC}:{path}"],
                capture_output=True, check=True).stdout.decode().strip()
        return file_cache[path]

    curated_entries = list(epd.ENTRY_POINTS) + list(epd.HELPER_SOURCE_FACTS)
    direct_entry_count = len(epd.ENTRY_POINTS)
    entries_out = []
    ep_errors = []
    for e in curated_entries:
        text = file_at(e["path"])
        lines = text.splitlines()
        m = re.search(e["name_regex"], text, re.M | re.S)
        if not m:
            ep_errors.append(f"{e['symbol']}: name_regex not found in {e['path']}")
            continue
        start = text[:m.start()].count("\n") + 1
        end = brace_end(lines, start - 1)
        body = "\n".join(lines[start - 1:end]) if end else ""
        for marker in e["body_markers"]:
            if not re.search(marker, body, re.S):
                ep_errors.append(f"{e['symbol']}: body marker missing: {marker}")
        # cfg attribute must appear on the 1-3 lines preceding the signature
        pre = "\n".join(lines[max(0, start - 4):start - 1])
        cfg_actual = "test" if "#[cfg(test)]" in pre else None
        if cfg_actual != e["cfg"]:
            ep_errors.append(f"{e['symbol']}: cfg expected {e['cfg']!r}, found {cfg_actual!r}")
        if e.get("cfg_marker_before") and e["cfg_marker_before"] not in pre:
            ep_errors.append(f"{e['symbol']}: cfg_marker_before missing")
        # write-order assertions
        for wo in e.get("write_order_assert", []):
            first, second = wo.split(" BEFORE ")
            p1, p2 = body.find(first), body.find(second)
            if p1 < 0 or p2 < 0 or p1 > p2:
                ep_errors.append(f"{e['symbol']}: write order violated: {wo}")
        # production_available consistency
        if e["production_available"] and cfg_actual == "test":
            ep_errors.append(f"{e['symbol']}: marked production_available but is #[cfg(test)]")
        signature = lines[start - 1].strip()
        j = start
        while "{" not in signature and j < len(lines):
            signature += " " + lines[j].strip()
            j += 1
        signature = re.sub(r"\s+", " ", signature.split("{", 1)[0].strip())
        snippet_digest = __import__("hashlib").sha256(
            "\n".join(lines[start - 1:end]).encode("utf-8")
        ).hexdigest()
        entries_out.append({
            "symbol": e["symbol"],
            "path": e["path"],
            "blob": blob_cache[e["path"]],
            "start_line": start,
            "end_line": end,
            "signature": signature,
            "snippet_digest": snippet_digest,
            "body_markers": e["body_markers"],
            "visibility": e["visibility"],
            "cfg": cfg_actual,
            "production_available": e["production_available"],
            "params": e["params"],
            "returns": e["returns"],
            "success_forms": e["success_forms"],
            "error_exits": e["error_exits"],
            "state_reads": e["state_reads"],
            "ordered_writes": e["ordered_writes"],
            "replay_branches": e["replay_branches"],
            "model_operations": e["model_operations"],
            "production_note": e.get("production_note"),
        })
    if ep_errors:
        raise SystemExit("entry-point validation failed:\n  " + "\n  ".join(ep_errors))
    out["schema_version"] = "V3C.RB1-source-authority-1"
    out["authority_model"] = {
        "source_layer": "L0/L1",
        "direct_entry_count": direct_entry_count,
        "helper_source_fact_count": len(entries_out) - direct_entry_count,
        "derived_surface_is_external": True,
    }
    out["entry_points"] = entries_out[:direct_entry_count]
    out["supporting_source_facts"] = entries_out[direct_entry_count:]

    # ---- exact model-operation bindings (V3C.R3) ----
    # This is deliberately separate from the live symbol catalogue: one
    # model operation may be a fully ordered composition of several public
    # live calls, or a frozen future surface with explicit state owners.
    bindings = []
    for binding in getattr(epd, "MODEL_BINDINGS", []):
        text_binding = json.dumps(binding, sort_keys=True)
        if "..." in binding.get("signature", "") or "VfsResult<...>" in text_binding:
            raise SystemExit(f"model binding contains an unspecified signature: {binding.get('model_operation')}")
        bindings.append(binding)
    out["operation_bindings"] = bindings

    json.dump(out, open(args.out, "w"), indent=2, sort_keys=True)
    open(args.out, "a").write("\n")
    print("errors:", len(errors))
    print("ipc structs:", len(structs))
    print("opcodes:", len(out["opcodes"]))
    print("handlers:", len(handlers))
    print("admin entry points:", len(admin))
    print("model arms:", len(arms))
    print("model outcomes:", len(out["model_outcomes"]))
    print("model operations:", len(out["model_operations"]))
    for name, a in sorted(arms.items()):
        print(f"  {name}: {a['outcomes']}")

if __name__ == "__main__":
    main()
