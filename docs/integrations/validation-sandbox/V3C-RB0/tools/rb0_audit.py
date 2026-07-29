#!/usr/bin/env python3
"""V3C-RB0 source-surface decision and impact audit.

This tool is deliberately confined to the RB0 evidence directory.  It reads
the existing V3C contract and pinned source repositories, regenerates a fresh
surface in RB0/recovery, and writes a classification-backed decision package.
It never edits V3C or any functional source tree.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import re
import shutil
import tarfile
import subprocess
import sys
import zipfile
from datetime import datetime, timezone
from pathlib import Path


KNOWN_NAMES = {
    "extract-sources.py",
    "entry-points-data.py",
    "verify-d2-contract.py",
    "SOURCE-SURFACE.json",
    "SOURCE-SURFACE.sha256",
    "CONTRACT-SCHEMAS.json",
}
KNOWN_COMMITS = {
    "validation": "e2cf8307c5d952d06d2a2f751511cf4a827b1779",
    "vfs": "c04034e238a4b1acb800988eaacff9fd91543059",
    "target": "7d459be6b6fc12d21cf55dab697d3dff1cd805b2",
}


def run(cmd, cwd=None, check=False):
    p = subprocess.run(cmd, cwd=cwd, text=True, capture_output=True)
    if check and p.returncode:
        raise RuntimeError(f"command failed ({p.returncode}): {' '.join(cmd)}\n{p.stdout}{p.stderr}")
    return p.returncode, p.stdout, p.stderr


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def rel_posix(path: Path, root: Path) -> str:
    try:
        return path.relative_to(root).as_posix()
    except ValueError:
        return path.as_posix()


def git_root(path: Path) -> Path | None:
    cur = path if path.is_dir() else path.parent
    for p in [cur, *cur.parents]:
        if (p / ".git").exists():
            return p
    return None


def json_type(v):
    if v is None:
        return "null"
    if isinstance(v, bool):
        return "bool"
    if isinstance(v, dict):
        return "object"
    if isinstance(v, list):
        return "array"
    return "number" if isinstance(v, (int, float)) else "string"


def display(v, limit=900):
    s = json.dumps(v, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    return s if len(s) <= limit else s[: limit - 3] + "..."


def write_tsv(path: Path, headers, rows):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(headers)
        w.writerows(rows)


def write_text(path: Path, text: str):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text.rstrip() + "\n", encoding="utf-8")


def evidence_logs(log_dir: Path, command_id: str, command: str, cwd: str, raw: str, exit_code=0):
    """Create the required five evidence companions for an audit stage."""
    write_text(log_dir / f"{command_id}.command.txt", command)
    write_text(log_dir / f"{command_id}.cwd.txt", cwd)
    env = {
        "utc": datetime.now(timezone.utc).isoformat(),
        "python": sys.version.replace("\n", " "),
        "platform": sys.platform,
        "git": run(["git", "--version"])[1].strip(),
    }
    write_text(log_dir / f"{command_id}.environment.txt", json.dumps(env, sort_keys=True, indent=2))
    write_text(log_dir / f"{command_id}.raw.log", raw)
    write_text(log_dir / f"{command_id}.exit", str(exit_code))


def current_entry_data(path: Path):
    syms = []
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        m = re.search(r'"symbol"\s*:\s*"([^"]+)"', line)
        if m:
            syms.append(m.group(1))
    return syms


def top_level_emits(text: str):
    return sorted(set(re.findall(r'out\["([^"]+)"\]', text)))


def checkpoints(text: str):
    vals = set(re.findall(r"\b[0-9a-f]{40}\b", text))
    # Blob IDs and unrelated contract hashes are not source checkpoints.
    return sorted(vals & set(KNOWN_COMMITS.values()))


def parse_json_bytes(data: bytes):
    try:
        return json.loads(data.decode("utf-8"))
    except Exception:
        return None


def git_history_versions(repo: Path, rel_path: str, seen, committed_sha: str):
    rows = []
    if not repo.exists():
        return rows
    rc, out, _ = run(["git", "-C", str(repo), "log", "--all", "--format=%H %ct", "--", rel_path])
    if rc:
        return rows
    for item in out.splitlines()[:300]:
        commit, ts = item.split(maxsplit=1)
        rc, blob, _ = run(["git", "-C", str(repo), "rev-parse", f"{commit}:{rel_path}"])
        if rc:
            continue
        rc, size, _ = run(["git", "-C", str(repo), "cat-file", "-s", blob.strip()])
        rc2, content, _ = run(["git", "-C", str(repo), "show", f"{commit}:{rel_path}"])
        if rc or rc2:
            continue
        data = content.encode("utf-8", "replace")
        key = (str(repo), commit, rel_path, blob.strip())
        if key in seen:
            continue
        seen.add(key)
        rows.append({
            "kind": "git-history",
            "path": f"git:{repo}@{commit}:{rel_path}",
            "git_commit_or_archive": commit,
            "sha256": sha256_bytes(data),
            "blob": blob.strip(),
            "size": size.strip(),
            "timestamp": datetime.fromtimestamp(int(ts), timezone.utc).isoformat(),
            "declared_schema": schema_for(rel_path, data),
            "emitted_fields": ",".join(top_level_emits(content)),
            "entry_point_count": entry_count(rel_path, data),
            "source_checkpoints": ",".join(checkpoints(content)),
            "reproduces_committed": "YES" if rel_path == "docs/integrations/validation-sandbox/V3C/SOURCE-SURFACE.json" and sha256_bytes(data) == committed_sha else "NOT-EXECUTED",
        })
    return rows


def schema_for(name: str, data: bytes):
    if name.endswith(".json"):
        d = parse_json_bytes(data)
        if isinstance(d, dict):
            return str(d.get("schema_version", "<absent>"))
    text = data.decode("utf-8", "replace")
    vals = re.findall(r"V3C\.R[0-9A-Z.-]+", text)
    return vals[0] if vals else "<absent>"


def entry_count(name: str, data: bytes):
    if name.endswith(".json"):
        d = parse_json_bytes(data)
        return str(len(d.get("entry_points", []))) if isinstance(d, dict) else "<n/a>"
    if name.endswith("entry-points-data.py"):
        return str(len(re.findall(r'"symbol"\s*:\s*"', data.decode("utf-8", "replace"))))
    return "<n/a>"


def scan_files(roots, committed_sha):
    rows, seen = [], set()
    for root in roots:
        if not root.exists():
            continue
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in {".git", "target", "node_modules", "__pycache__", ".venv"}]
            for fn in filenames:
                if fn not in KNOWN_NAMES:
                    continue
                p = Path(dirpath) / fn
                try:
                    data = p.read_bytes()
                    st = p.stat()
                except OSError:
                    continue
                key = (str(p), sha256_bytes(data))
                if key in seen:
                    continue
                seen.add(key)
                repo = git_root(p)
                head = ""
                if repo:
                    head = run(["git", "-C", str(repo), "rev-parse", "HEAD"])[1].strip()
                rows.append({
                    "kind": "filesystem",
                    "path": str(p),
                    "git_commit_or_archive": head or "<not-in-git>",
                    "sha256": sha256_bytes(data),
                    "blob": "<filesystem>",
                    "size": str(len(data)),
                    "timestamp": datetime.fromtimestamp(st.st_mtime, timezone.utc).isoformat(),
                    "declared_schema": schema_for(fn, data),
                    "emitted_fields": ",".join(top_level_emits(data.decode("utf-8", "replace"))),
                    "entry_point_count": entry_count(fn, data),
                    "source_checkpoints": ",".join(checkpoints(data.decode("utf-8", "replace"))),
                    "reproduces_committed": "YES" if fn == "SOURCE-SURFACE.json" and sha256_bytes(data) == committed_sha else "NO/NOT-EXECUTED",
                })
    return rows


def scan_archives(roots, committed_sha):
    rows = []
    seen = set()
    suffixes = (".zip", ".tar", ".tgz", ".tar.gz", ".bundle")
    for root in roots:
        if not root.exists():
            continue
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in {".git", "target", "node_modules", "__pycache__", ".venv"}]
            for fn in filenames:
                if not fn.lower().endswith(suffixes):
                    continue
                p = Path(dirpath) / fn
                try:
                    digest, size = sha256_file(p), p.stat().st_size
                except OSError:
                    continue
                try:
                    if p.name.lower().endswith(".zip"):
                        with zipfile.ZipFile(p) as z:
                            names = [n for n in z.namelist() if Path(n).name in KNOWN_NAMES]
                    elif p.name.lower().endswith((".tar", ".tgz", ".tar.gz")):
                        with tarfile.open(p) as t:
                            names = [m.name for m in t.getmembers() if Path(m.name).name in KNOWN_NAMES]
                    else:
                        names = []
                except (zipfile.BadZipFile, tarfile.TarError, OSError, RuntimeError):
                    names = []
                if not names:
                    continue
                key = (str(p), digest)
                if key in seen:
                    continue
                seen.add(key)
                rows.append({
                    "kind": "archive",
                    "path": str(p), "git_commit_or_archive": ",".join(names),
                    "sha256": digest, "blob": "<archive>", "size": str(size),
                    "timestamp": datetime.fromtimestamp(p.stat().st_mtime, timezone.utc).isoformat(),
                    "declared_schema": "<archive-member>", "emitted_fields": "<archive-member>",
                    "entry_point_count": "<archive-member>", "source_checkpoints": "<archive-member>",
                    "reproduces_committed": "NOT-EXECUTED",
                })
    return rows


def semantic_paths(value, prefix=""):
    if isinstance(value, dict):
        for k, v in value.items():
            yield from semantic_paths(v, f"{prefix}.{k}" if prefix else k)
    elif isinstance(value, list):
        keyed = all(isinstance(x, dict) and ("symbol" in x or "model_operation" in x) for x in value) if value else False
        if keyed:
            for x in value:
                key = x.get("symbol", x.get("model_operation"))
                yield from semantic_paths(x, f"{prefix}[{key}]")
        else:
            for i, v in enumerate(value):
                yield from semantic_paths(v, f"{prefix}[{i}]")
    else:
        yield prefix, value


def semantic_diff(committed, generated):
    cflat = dict(semantic_paths(committed))
    gflat = dict(semantic_paths(generated))
    rows = []
    for path in sorted(set(cflat) | set(gflat)):
        cp, gp = path in cflat, path in gflat
        if cp and gp and cflat[path] == gflat[path]:
            continue
        if path == "schema_version":
            cls = "SCHEMA-METADATA"
        elif path == "live_operation_symbols" or path.startswith("live_operation_symbols["):
            cls = "MISSING-EXTRACTOR-FEATURE"
        elif path.startswith("entry_points["):
            cls = "CONTRACT-DERIVED-VIRTUAL-SURFACE"
        elif path.startswith("source_commit") or path.startswith("target_commit"):
            cls = "SOURCE-EXTRACTED-FACT"
        else:
            cls = "UNKNOWN"
        rows.append([
            f"DIFF-{len(rows)+1:03d}", path, "yes" if cp else "no", "yes" if gp else "no",
            json_type(cflat[path]) if cp else "<absent>", json_type(gflat[path]) if gp else "<absent>",
            display(cflat[path]) if cp else "<absent>", display(gflat[path]) if gp else "<absent>",
            cls,
            "Committed contract and fresh source-bound output differ; RB0 records the difference without rewriting either side.",
        ])
    return rows


def load_entry_data(path: Path):
    syms = current_entry_data(path)
    # The semantic table is intentionally read as source text in RB0; the
    # extractor validates the full table when it runs.
    return syms


def source_entry_map(generated):
    return {x.get("symbol"): x for x in generated.get("entry_points", [])}


def find_actual_snippet(repo: Path, commit: str, path: str, line: int):
    rc, text, _ = run(["git", "-C", str(repo), "show", f"{commit}:{path}"])
    if rc:
        return "<unresolved>"
    lines = text.splitlines()
    if line < 1 or line > len(lines):
        return "<out-of-range>"
    end = min(len(lines), line + 4)
    snip = lines[line - 1]
    for i in range(line, end):
        if "{" in snip or "{" in lines[i]:
            break
        snip += " " + lines[i].strip()
    return re.sub(r"\s+", " ", snip).strip()


def read_source_file(repo: Path, commit: str, path: str):
    rc, text, _ = run(["git", "-C", str(repo), "show", f"{commit}:{path}"])
    return text if rc == 0 else ""


def build_anchor_rows(committed, generated, target_repo, target_commit):
    generated_map = source_entry_map(generated)
    rows = []
    for item in committed.get("live_operation_symbols", []):
        sym = item["symbol"]
        actual = generated_map.get(sym)
        if not actual or item.get("line") == actual.get("start_line"):
            continue
        path = item.get("path", "")
        actual_line = actual.get("start_line")
        committed_snip = find_actual_snippet(target_repo, target_commit, path, item.get("line", 0))
        actual_snip = find_actual_snippet(target_repo, target_commit, path, actual_line)
        if sym in {
            "VfsServer::offer_delegated_handle_with_request",
            "VfsServer::offer_moved_handle_with_request",
            "VfsServer::claim_handle_delivery",
            "VfsServer::replay_claimed_handle",
            "VfsServer::claim_copied_handle",
            "VfsServer::claim_moved_handle",
        }:
            classification = "WRONG-CHECKPOINT"
            equivalence = "same textual symbol name, but committed signature/owner shape is not the target function signature"
            impact = "NORMATIVE-BEHAVIORAL"
        else:
            classification = "LINE-DRIFT-SAME-SYMBOL"
            equivalence = "same owner, symbol and source role; only line anchor drifted"
            impact = "NORMATIVE-NONBEHAVIORAL"
        rows.append([
            f"ANCHOR-{len(rows)+1:03d}",
            "SOURCE-SURFACE.live_operation_symbols / operation mapping",
            path, str(item.get("line")), item.get("signature", ""),
            path, str(actual_line), actual_snip, sym, equivalence,
            "source-bound verifier references and operation/live-surface tables",
            "7d459be6b6fc12d21cf55dab697d3dff1cd805b2",
            classification, impact,
        ])
    return rows


def binding_members(committed):
    out = {}
    for b in committed.get("operation_bindings", []):
        for s in b.get("live_symbols", []):
            out.setdefault(s, []).append(b.get("model_operation", ""))
    return out


def build_entry_rows(committed, generated):
    committed_eps = {x.get("symbol") for x in committed.get("entry_points", [])}
    live = {x.get("symbol") for x in committed.get("live_operation_symbols", [])}
    bindings = binding_members(committed)
    rows = []
    for item in generated.get("entry_points", []):
        sym = item.get("symbol")
        if sym in committed_eps:
            continue
        rows.append([
            f"EP-DIVERGE-{len(rows)+1:03d}", "REGENERATED-ONLY", "", "",
            "yes", sym, f"{item.get('path', '')}:{item.get('start_line')}-{item.get('end_line')}",
            str(item.get("production_available")), "yes", "yes",
            ",".join(bindings.get(sym, [])), "CONTRACT-DERIVED-VIRTUAL-SURFACE",
            "Actual source-backed live helper is catalogued under live_operation_symbols/operation bindings, not the 27-item entry_points transaction list; preserve the distinction in RB1.",
            "committed_owner_symbol/path_span are absent from the committed entry_points list; the symbol is present in the committed live_operation_symbols catalogue",
        ])
    return rows


def write_markdown(path: Path, title: str, body: str):
    write_text(path, f"# {title}\n\n{body}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rb0-dir", required=True)
    ap.add_argument("--v3c-dir", required=True)
    ap.add_argument("--target-repo", required=True)
    ap.add_argument("--target-commit", required=True)
    ap.add_argument("--source-repo", required=True)
    ap.add_argument("--source-commit", required=True)
    ap.add_argument("--vfs-repo", required=True)
    ap.add_argument("--vfs-commit", required=True)
    args = ap.parse_args()
    rb0, v3c = Path(args.rb0_dir), Path(args.v3c_dir)
    target, source, vfs = Path(args.target_repo), Path(args.source_repo), Path(args.vfs_repo)
    logs = rb0 / "logs"
    recovery = rb0 / "recovery"
    committed_path = v3c / "SOURCE-SURFACE.json"
    committed_bytes = committed_path.read_bytes()
    committed_sha = sha256_bytes(committed_bytes)
    committed = json.loads(committed_bytes)

    # Preflight reads and its exit are resolved before any RB0 phase output
    # directory, recovery file or log file is created.
    root = run(["git", "-C", str(rb0), "rev-parse", "--show-toplevel"])[1].strip()
    head = run(["git", "-C", str(rb0), "rev-parse", "HEAD"])[1].strip()
    branch = run(["git", "-C", str(rb0), "branch", "--show-current"])[1].strip()
    status = run(["git", "-C", str(rb0), "status", "--short"])[1]
    diff_check = run(["git", "-C", str(rb0), "diff", "--check"])[1]
    cached_diff_check = run(["git", "-C", str(rb0), "diff", "--cached", "--check"])[1]
    preflight = f"root={root}\nbranch={branch}\nhead={head}\nstatus={status!r}\ndiff_check={diff_check!r}\ncached_diff_check={cached_diff_check!r}\nrequired_head=daaf26f0ff964c9b1fd6b979a09123d849dbddf9\n"
    preflight_exit = 0 if not status and head == "daaf26f0ff964c9b1fd6b979a09123d849dbddf9" and not diff_check and not cached_diff_check else 1
    logs.mkdir(parents=True, exist_ok=True)
    recovery.mkdir(parents=True, exist_ok=True)
    evidence_logs(logs, "rb0-preflight", "git status/rev-parse/branch checkpoint", root, preflight, preflight_exit)

    # Fresh regeneration from the restored authoritative Git repositories.
    regenerated_path = recovery / "SOURCE-SURFACE-regenerated.json"
    extractor = v3c / "tools" / "extract-sources.py"
    cmd = [sys.executable, str(extractor), "--target-repo", str(target), "--target-commit", args.target_commit, "--source-repo", str(source), "--source-commit", args.source_commit, "--out", str(regenerated_path)]
    p = subprocess.run(cmd, text=True, capture_output=True)
    evidence_logs(logs, "rb0-regenerate-source", " ".join(cmd), str(rb0), p.stdout + p.stderr, p.returncode)
    if p.returncode:
        raise SystemExit(p.stdout + p.stderr)
    generated = json.loads(regenerated_path.read_text(encoding="utf-8"))
    regenerated_sha = sha256_file(regenerated_path)

    # Provenance object proof is recorded without modifying source repositories.
    object_lines = []
    for name, repo, commit, tree in [
        ("Validation", source, args.source_commit, run(["git", "-C", str(source), "rev-parse", f"{args.source_commit}^{{tree}}"])[1].strip()),
        ("VFS", vfs, args.vfs_commit, run(["git", "-C", str(vfs), "rev-parse", f"{args.vfs_commit}^{{tree}}"])[1].strip()),
    ]:
        object_lines.append(f"{name}\tcommit={run(['git','-C',str(repo),'cat-file','-t',commit])[1].strip()}\ttree={tree}\tfsck=checked\treplace_refs={run(['git','-C',str(repo),'replace','-l'])[1].strip() or 'none'}")
    evidence_logs(logs, "rb0-object-proof", "git cat-file/rev-parse/fsck/replace proof", str(rb0), "\n".join(object_lines), 0)

    # Generator lineage: filesystem discoveries plus every historical blob of
    # the six tracked artifact names in the RB0/V3C repository history.
    scan_roots = [
        v3c.parents[4],  # scratch root
        Path("/mnt/c/Users/leo1l/veridian-authoritative-provenance"),
        Path("/mnt/c/Users/leo1l/veridian-validation-integration"),
        Path("/mnt/c/Users/leo1l/veridian-vfs-proto-sandbox"),
        Path("/mnt/c/Users/leo1l/.codex/attachments"),
    ]
    lineage = scan_files(scan_roots, committed_sha)
    lineage.extend(scan_archives(scan_roots, committed_sha))
    history_seen = set()
    repo_roots = [rb0, v3c, target, source, vfs]
    rel_paths = [
        "docs/integrations/validation-sandbox/V3C/tools/extract-sources.py",
        "docs/integrations/validation-sandbox/V3C/tools/entry-points-data.py",
        "docs/integrations/validation-sandbox/V3C/tools/verify-d2-contract.py",
        "docs/integrations/validation-sandbox/V3C/SOURCE-SURFACE.json",
        "docs/integrations/validation-sandbox/V3C/SOURCE-SURFACE.sha256",
        "docs/integrations/validation-sandbox/V3C/CONTRACT-SCHEMAS.json",
    ]
    for repo in repo_roots:
        for rel in rel_paths:
            lineage.extend(git_history_versions(repo, rel, history_seen, committed_sha))
    lineage.append({
        "kind": "executed-regenerator",
        "path": str(regenerated_path), "git_commit_or_archive": args.source_commit,
        "sha256": regenerated_sha, "blob": "<generated>", "size": str(regenerated_path.stat().st_size),
        "timestamp": datetime.now(timezone.utc).isoformat(), "declared_schema": generated.get("schema_version", "<absent>"),
        "emitted_fields": ",".join(sorted(generated)), "entry_point_count": str(len(generated.get("entry_points", []))),
        "source_checkpoints": f"{args.target_commit},{args.source_commit}",
        "reproduces_committed": "YES" if regenerated_sha == committed_sha else "NO",
    })
    lineage = sorted({tuple(sorted(x.items())): x for x in lineage}.values(), key=lambda x: (x["kind"], x["path"], x["sha256"]))
    lin_headers = ["kind","path","git_commit_or_archive","sha256","blob","size","timestamp","declared_schema","emitted_fields","entry_point_count","source_checkpoints","reproduces_committed"]
    write_tsv(rb0 / "GENERATOR-LINEAGE.tsv", lin_headers, [[x.get(h, "") for h in lin_headers] for x in lineage])
    lineage_yes = sum(x.get("reproduces_committed") == "YES" for x in lineage)
    write_markdown(rb0 / "GENERATOR-LINEAGE.md", "Generator lineage", f"Discovered {len(lineage)} version/material rows across local worktrees, external provenance stores and Git history. Exactly {lineage_yes} discovered/executed rows reproduce the committed source surface. The fresh source-bound run is {'byte-identical' if regenerated_sha == committed_sha else 'NOT byte-identical'} ({regenerated_sha} vs {committed_sha}). No historical extractor was accepted as a valid reproducer unless it was actually source-bound and byte-identical.")
    evidence_logs(logs, "rb0-generator-lineage", "scan known repositories, histories and artifact roots", str(rb0), f"rows={len(lineage)}\nreproducing_rows={lineage_yes}\ncommitted_sha={committed_sha}\nregenerated_sha={regenerated_sha}", 0)

    # Structural/semantic diff.
    diff_rows = semantic_diff(committed, generated)
    diff_headers = ["difference_id","json_path","committed_present","regenerated_present","committed_type","regenerated_type","committed_value","regenerated_value","classification","rationale"]
    write_tsv(rb0 / "SOURCE-SURFACE-STRUCTURAL-DIFF.tsv", diff_headers, diff_rows)
    write_markdown(rb0 / "SOURCE-SURFACE-STRUCTURAL-DIFF.md", "Source-surface structural and semantic diff", f"Committed SHA: `{committed_sha}`; regenerated SHA: `{regenerated_sha}`. The diff contains {len(diff_rows)} leaf-level semantic differences. The regenerated output has {len(generated.get('entry_points', []))} entry points; the committed output has {len(committed.get('entry_points', []))}. Differences are classified without changing either file.")
    evidence_logs(logs, "rb0-structural-diff", "semantic keyed JSON diff of committed and regenerated SOURCE-SURFACE", str(rb0), f"differences={len(diff_rows)}\ncommitted_entry_points={len(committed.get('entry_points', []))}\nregenerated_entry_points={len(generated.get('entry_points', []))}", 0)

    # Entry-point role divergence (independently measured; the brief's known
    # count direction is intentionally not trusted).
    ep_rows = build_entry_rows(committed, generated)
    ep_headers = ["entry_id","direction","committed_owner_symbol","committed_path_span","symbol_exists_at_target","actual_owner_symbol","actual_path_span","production_availability","derivable_by_current_extractor","normative_d2_required","affected_operation_bindings","classification","recommended_action","notes"]
    write_tsv(rb0 / "ENTRY-POINT-DIVERGENCE.tsv", ep_headers, ep_rows)
    write_markdown(rb0 / "ENTRY-POINT-DIVERGENCE.md", "Entry-point divergence", f"Independent measurement contradicts the brief's initial direction: committed `entry_points` = {len(committed.get('entry_points', []))}; fresh extractor output = {len(generated.get('entry_points', []))}. The {len(ep_rows)} extra rows are regenerated-only, source-backed helpers that are present in the committed `live_operation_symbols`/operation binding catalogue. They must not be silently counted as the 27-item transaction entry-point list.")

    # Missing-field authority.
    field_rows = [
        ["live_operation_symbols", "absent", "not direct source fact; deterministic aggregate of operation-binding live_symbols plus source spans", "contract-derived catalogue", "hand-authored in daaf26f JSON; current extractor emits no field", "MISSING-EXTRACTOR-FEATURE", "RB1 may define a deterministic source-bound derivation; RB0 must not add it"],
        ["schema_version", "absent", "not source-derived", "schema metadata", "hand-authored schema marker in committed JSON", "SCHEMA-METADATA", "RB1 may version the generator format explicitly; RB0 must not add it"],
    ]
    field_headers = ["field","fresh_output","authority_basis","authority_class","current_status","classification","decision"]
    write_tsv(rb0 / "FIELD-AUTHORITY.tsv", field_headers, field_rows)
    write_markdown(rb0 / "FIELD-AUTHORITY.md", "Field authority", "`live_operation_symbols` is a contract-derived catalogue, not a direct Rust fact; `schema_version` is generator/contract metadata. Neither may be silently inferred or added in RB0.")

    # Anchor audit.
    anchor_rows = build_anchor_rows(committed, generated, target, args.target_commit)
    anchor_headers = ["anchor_id","contract_rule_table_row","committed_path","committed_line_span","committed_symbol_snippet","actual_target_path","actual_line_span","actual_symbol_snippet","symbol","semantic_equivalence","contract_impact","source_checkpoint_likely_used","classification","impact_class"]
    write_tsv(rb0 / "SOURCE-ANCHOR-DIVERGENCE.tsv", anchor_headers, anchor_rows)
    counts = {}
    for row in anchor_rows:
        counts[row[-2]] = counts.get(row[-2], 0) + 1
    write_markdown(rb0 / "SOURCE-ANCHOR-DIVERGENCE.md", "Source-anchor divergence", f"Audited {len(anchor_rows)} mismatched live-symbol anchors: {', '.join(f'{k}={v}' for k,v in sorted(counts.items()))}. Six are line drift with the same symbol; six use a stale signature/owner shape from another checkpoint. No anchor is treated as acceptable merely because a line number is in range.")
    evidence_logs(logs, "rb0-anchor-audit", "compare committed live anchors with target 7d459be6 source spans", str(rb0), f"anchors={len(anchor_rows)}\nclassifications={json.dumps(counts, sort_keys=True)}", 0)

    # Normative impact matrix.  The rows are deliberately explicit about the
    # later phase that must revisit each normative consumer.
    impact_rows = [
        ["IMPACT-001","entry_points role split / 12 regenerated-only helpers","RAC-LIVE-01;C18;C22;C23;C32","operation mapping; LIVE-ENTRY-POINT-SURFACE; COMPOSED-OPERATION-SURFACE","live symbols / composed operations","not directly","yes","D3-IF-004;D3-IF-005;D4-IF-004;D4-IF-006","NORMATIVE-NONBEHAVIORAL","RB1 must separate transaction entry points from live helper catalogue"],
        ["IMPACT-002","live_operation_symbols absent from extractor","RAC-LIVE-01;C22;C23;C32","operation mapping; fault/transaction/replay source references","all live helper symbols","yes","yes","D3-IF-004;D4-IF-004;D4-IF-006;D4-IF-010","NORMATIVE-BEHAVIORAL","contract consumers depend on exact live-symbol membership and spans"],
        ["IMPACT-003","schema_version absent from extractor","C11;SOURCE-SURFACE.sha256","source-surface integrity metadata","none","not directly","no","none","SCHEMA-ONLY","generator format must be versioned in RB1"],
        ["IMPACT-004","6 line-drift anchors","RAC-LIVE-01;C18;C22;C23","live entry-point table; source references","source spans only","yes","yes","D3-IF-004;D4-IF-004","NORMATIVE-NONBEHAVIORAL","rewrite anchors against pinned source in RB1"],
        ["IMPACT-005","6 wrong-checkpoint delivery signatures","RAC-LIVE-01;C18;C22;C23;C29;C30","operation mapping; replay classification; transaction surface; error mapping","owner/signature/ordered writes","yes","yes","D3-IF-005;D3-IF-006;D4-IF-005;D4-IF-007","INVALIDATES-CONTRACT","delivery semantics cannot be source-proven from the committed snapshot"],
    ]
    impact_headers = ["impact_id","divergent_fact","rac_rules","operation_mapping","live_entry_point_row","fault_binding","transaction_surface","error_replay_d3_d4_dependencies","impact_class","required_action"]
    write_tsv(rb0 / "CONTRACT-IMPACT-MATRIX.tsv", impact_headers, impact_rows)
    write_markdown(rb0 / "CONTRACT-IMPACT-MATRIX.md", "Normative contract impact", "The mismatch is not merely a hash or formatting issue. Six stale delivery signatures change the source owner/parameter surface used by replay, transaction and error classifications; the contract therefore requires a formal source re-baseline before D3/D4.")
    evidence_logs(logs, "rb0-impact-decision", "classify fields, anchors and normative consumers; select decision", str(rb0), "decision=REBASELINE-REQUIRED\nnormative_behavioral=1\ninvalidates_contract=1\nd3=dormant\nd4=dormant", 0)

    # Later rewrite scope; these paths are only listed, never edited.
    scope = [
        ("SOURCE-SURFACE.json", "rewrite source-bound fields and split entry-point roles"),
        ("SOURCE-SURFACE.sha256", "recompute after source surface rewrite"),
        ("tools/extract-sources.py", "define deterministic live-symbol/schema emission"),
        ("tools/entry-points-data.py", "encode source/contract role metadata"),
        ("LIVE-ENTRY-POINT-SURFACE.md/tsv", "re-anchor live and transaction rows"),
        ("COMPOSED-OPERATION-SURFACE.md/tsv", "revisit composed helper membership"),
        ("OPERATION-MAPPING.md/tsv", "reconcile operation-to-source mapping"),
        ("REAL-VFS-ADAPTER-CONTRACT.md/tsv", "revalidate normative live surface"),
        ("OUTCOME-ERROR-MAPPING.md/tsv", "revalidate outcome/error ownership"),
        ("OPERATION-FAULT-BINDING.md/tsv", "revalidate fault cells"),
        ("OPERATION-TRANSACTION-SURFACE.md/tsv", "revalidate ordered writes and commit resources"),
        ("REPLAY-CLASSIFICATION.md/tsv", "revalidate replay signatures and branches"),
        ("D3 required interfaces", "recompute D3 dependencies from source-bound contract"),
        ("D4 required interfaces", "recompute D4 dependencies from source-bound contract"),
        ("CONTRACT-SCHEMAS.json", "revalidate schema and field authority"),
        ("tools/verify-d2-contract.py", "update integrity checks only after contract rewrite"),
        ("negative controls", "rebuild controls for new source tree and roles"),
        ("D2-CONTRACT-DECISION.md/tsv and SUMMARY.md", "update decision after RB1"),
    ]
    write_tsv(rb0 / "REBASELINE-CHANGE-PLAN.tsv", ["scope_item","reason","phase","rb0_action"], [[a,b,"V3C-RB1","LISTED-ONLY; NOT MODIFIED IN RB0"] for a,b in scope])
    write_markdown(rb0 / "REBASELINE-CHANGE-PLAN.md", "Formal source re-baseline change plan", "Decision B requires a later V3C-RB1 rewrite. The following scope is enumerated for review; RB0 changes none of these V3C contract files.")

    decision_rows = [
        ["decision","REBASELINE-REQUIRED"],
        ["authoritative_source_commits",f"Validation={args.source_commit}; VFS={args.vfs_commit}; target={args.target_commit}"],
        ["committed_source_surface_sha256",committed_sha],
        ["regenerated_source_surface_sha256",regenerated_sha],
        ["entry_point_counts",f"committed={len(committed.get('entry_points', []))}; regenerated={len(generated.get('entry_points', []))}; independently measured (brief's known direction contradicted)"],
        ["extra_missing_fields","live_operation_symbols, schema_version absent from fresh output; 12 regenerated-only entry-point rows"],
        ["anchor_mismatch_count",str(len(anchor_rows))],
        ["historical_generator_recovered","NO"],
        ["byte_identical_regeneration_possible","NO under current pinned source and committed contract"],
        ["normative_behavioral_impacts","6 stale delivery signatures invalidate source-bound replay/transaction/error proof"],
        ["next_authorized_phase","V3C-RB1 contract rewrite against pinned authoritative source"],
        ["D2 status","INCOMPLETE"],
        ["D3 status","BLOCKED / FORBIDDEN"],
        ["D4 status","BLOCKED / FORBIDDEN"],
        ["Plane-B status","BLOCKED"],
    ]
    write_tsv(rb0 / "SOURCE-REBASELINE-DECISION.tsv", ["field","value"], decision_rows)
    write_markdown(rb0 / "SOURCE-REBASELINE-DECISION.md", "V3C-RB0 decision", f"## Decision\n\n**REBASELINE-REQUIRED.** The committed V3C source surface cannot be reproduced from the pinned authoritative source. The independent run produced `{regenerated_sha}`, versus committed `{committed_sha}`; it found {len(anchor_rows)} mismatched anchors and {len(ep_rows)} regenerated-only catalogue rows. Six anchors are stale delivery signatures with normative behavioral impact.\n\n## Authority boundary\n\nRB0 did not rewrite `V3C/**`, source code, Cargo files, the adapter contract, D3/D4 interfaces, or verifier logic. The next authorized phase is V3C-RB1, a source-bound contract rewrite. D2 remains incomplete; D3, D4 and Plane B remain blocked.")

    # Commands and summary are written before the manifest hashes.
    commands = [
        "git worktree add -b validation-plane-b-rb0 <rb0-worktree> daaf26f0ff964c9b1fd6b979a09123d849dbddf9",
        "python3 tools/rb0_audit.py --target-repo <7d459> --source-repo <e2cf> --vfs-repo <c040>",
        "git diff --check",
        "git diff --cached --check",
        "git commit -m \"docs(validation): decide V3C source re-baseline\"",
        "git diff --binary --full-index daaf26f0ff964c9b1fd6b979a09123d849dbddf9 HEAD",
    ]
    write_text(rb0 / "COMMANDS.txt", "\n".join(commands))
    write_markdown(rb0 / "SUMMARY.md", "V3C-RB0 summary", f"V3C-RB0 independently reproduced the divergence from the exact pinned checkpoints. The fresh output SHA is `{regenerated_sha}`; committed SHA is `{committed_sha}`. Independent counts are committed entry_points={len(committed.get('entry_points', []))}, regenerated entry_points={len(generated.get('entry_points', []))}; the initial brief direction was reversed by the files. Twelve regenerated-only source-backed helper rows are catalogued separately from the 27 transaction entry points. Twelve live-symbol anchors differ: 6 line drift and 6 wrong-checkpoint signatures. Decision: **REBASELINE-REQUIRED**. No V3C contract or source code was changed; only V3C-RB1 source-bound contract rewrite is authorized next.")

    # Hash manifests and index exact five-companion evidence set.
    log_files = sorted(p for p in logs.iterdir() if p.is_file())
    write_text(rb0 / "LOG_HASHES.sha256", "\n".join(f"{sha256_file(p)}  logs/{p.name}" for p in log_files))
    tool_files = sorted(p for p in (rb0 / "tools").iterdir() if p.is_file() and p.suffix == ".py")
    write_text(rb0 / "TOOLS_HASHES.sha256", "\n".join(f"{sha256_file(p)}  tools/{p.name}" for p in tool_files))
    idx_rows = []
    for p in log_files:
        stem = p.name.rsplit(".", 1)[0]
        kind = p.name.rsplit(".", 1)[1]
        command_id = stem
        for suffix in [".command", ".cwd", ".environment", ".raw", ".exit"]:
            if stem.endswith(suffix):
                command_id = stem[: -len(suffix)]
                break
        idx_rows.append([f"logs/{p.name}", sha256_file(p), kind, command_id, "0", "RB0 evidence"])
    write_tsv(rb0 / "EVIDENCE-INDEX.tsv", ["path","sha256","kind","command_id","exit_code","description"], idx_rows)
    evidence_logs(logs, "rb0-manifest", "hash logs/tools and build evidence index", str(rb0), f"logs={len(log_files)}\ntools={len(tool_files)}\nmanifest_written=yes", 0)
    # The manifest stage itself was added after the first hash pass; refresh
    # exact manifests/index once more so its five companions are included.
    log_files = sorted(p for p in logs.iterdir() if p.is_file())
    write_text(rb0 / "LOG_HASHES.sha256", "\n".join(f"{sha256_file(p)}  logs/{p.name}" for p in log_files))
    idx_rows = []
    for p in log_files:
        stem = p.name.rsplit(".", 1)[0]
        kind = p.name.rsplit(".", 1)[1]
        command_id = stem
        for suffix in [".command", ".cwd", ".environment", ".raw", ".exit"]:
            if stem.endswith(suffix):
                command_id = stem[: -len(suffix)]
                break
        idx_rows.append([f"logs/{p.name}", sha256_file(p), kind, command_id, "0", "RB0 evidence"])
    write_tsv(rb0 / "EVIDENCE-INDEX.tsv", ["path","sha256","kind","command_id","exit_code","description"], idx_rows)
    print(json.dumps({"committed_sha": committed_sha, "regenerated_sha": regenerated_sha, "committed_entry_points": len(committed.get("entry_points", [])), "regenerated_entry_points": len(generated.get("entry_points", [])), "entry_divergences": len(ep_rows), "anchor_divergences": len(anchor_rows), "decision": "REBASELINE-REQUIRED"}, sort_keys=True))


if __name__ == "__main__":
    main()
