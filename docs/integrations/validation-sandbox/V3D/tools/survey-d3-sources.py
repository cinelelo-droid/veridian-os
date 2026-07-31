#!/usr/bin/env python3
"""V3D deterministic source survey (L0/L1).

Extracts, from the PINNED target commit, the complete file set of the live
VFS crate crates/veridian-vfs-core and a deterministic type inventory for
every file:

  * L0 facts: file path, git blob sha, byte length (git facts only)
  * L1 facts: public and private top-level type declarations and public
    struct fields, extracted by strict anchored regex over `git show`
    content (no spans, no bodies, fully reproducible)

State-owner classifications are curated L2 contract judgments recorded
with an explicit basis; the survey SELF-CHECKS that every curated
state-owner symbol actually appears in the extracted type inventory.

Outputs (deterministic, canonically sorted):
  surfaces/V3D-SOURCE-INVENTORY.tsv
  surfaces/V3D-SOURCE-INVENTORY.json
  surfaces/V3D-SOURCE-INVENTORY.sha256

The pinned commit is the V3C source authority target commit 7d459be6.
"""
from __future__ import annotations

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]                      # V3D
OUT = ROOT / "surfaces"
TARGET_REPO = Path("/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-vfs-integration-worktree")
TARGET_COMMIT = "7d459be6b6fc12d21cf55dab697d3dff1cd805b2"
CRATE = "crates/veridian-vfs-core"

# Curated L2 state-owner classification keyed by crate-relative path.
# basis strings cite V3C authority where available.
CLASSIFICATION = {
    "Cargo.toml": ("manifest", "none", "crate manifest; dependency and feature surface only; no runtime state"),
    "examples/sizes.rs": ("example", "none", "compile-time size prints; no live state owner"),
    "src/client.rs": ("state-owner-core", "VfsClient",
                      "V3C SOURCE-SURFACE L1 owner VfsClient (6 entry-point facts); owns fd table, request-id allocator, pending delivery claim state"),
    "src/error.rs": ("error-domain", "VfsError",
                     "static error domain (V3C L1: 40 VfsError variants); no mutable state"),
    "src/fd_table.rs": ("state-owner-fd", "FileDescriptorTable;FdEntry;FdSlot",
                        "fd allocation state; slot indices FORBIDDEN as comparison data per V3C IGNORED-FIELDS IF-13 (D4-IF-006 allocation rule)"),
    "src/fs_mock.rs": ("test-fixture-driver", "none",
                       "deterministic mock filesystem driver backing store; fixture state only, never live kernel state"),
    "src/inprocess_transport.rs": ("transport-ephemeral", "InProcessVfsTransport",
                                   "in-process request/response transport; in-flight queue MUST be empty at every declared observation point"),
    "src/ipc.rs": ("ipc-framing", "VfsMessageHeader",
                   "message framing plus request/response DTOs; reserved fields COMPARE-zero and payload_size COMPARE-constant per V3C IGNORED-FIELDS"),
    "src/lib.rs": ("crate-root", "none", "crate root: re-exports and wiring; no owned state"),
    "src/memory.rs": ("memory-fixture", "MockUserMemory;Region",
                      "host-memory emulation fixture; region base addresses are volatile host pointers and MUST be scrubbed"),
    "src/mock_transport.rs": ("test-fixture-driver", "none",
                              "mock transport fixture; deterministic scripted replies; no live state"),
    "src/mount.rs": ("state-owner-mount", "MountTable;MountRegistry;MountEntry",
                     "mount topology state: MountTable/MountRegistry with MountEntry {mount_point, mount_id, driver_id, flags}"),
    "src/namespace.rs": ("state-owner-namespace", "NamespaceTable;NamespaceView",
                         "namespace topology state: NamespaceTable/NamespaceView binding namespaces to mount resolution"),
    "src/path.rs": ("path-normalization", "NormalizedPath;PathKind",
                    "STATELESS path normalization logic (value types only); no persistent cache; re-derivation is deterministic"),
    "src/security.rs": ("state-owner-security", "SecurityContextTable;ProcessSecurityMap;ProcessSecurityBindingTable",
                        "V3C SOURCE-SURFACE L1 owners; shared contexts with epochs, next_id internal counter FORBIDDEN per IGNORED-FIELDS IF-12"),
    "src/server.rs": ("state-owner-core", "VfsServer;ProcessNamespaceMap;HandleDeliveryTable",
                      "V3C SOURCE-SURFACE L1 owners (52 facts); namespaces, open files, delegations, delivery receipts, cleanup barrier"),
    "src/types.rs": ("types-domain", "VfsHandle;ProcessId;FileDescriptor",
                     "identity value types (VfsHandle/ProcessId/FileDescriptor); raw cross-side u64 equality is D4-dependent per V3C IGNORED-FIELDS IF-16/IF-17"),
}

RE_PUB_TYPE = re.compile(r"^(?:pub(?:\(([^)]*)\))?\s+)?(struct|enum|trait|union)\s+([A-Za-z_][A-Za-z0-9_]*)", re.M)
RE_TYPE_ALIAS = re.compile(r"^(?:pub(?:\([^)]*\))?\s+)?type\s+([A-Za-z_][A-Za-z0-9_]*)", re.M)
RE_IMPL = re.compile(r"^impl(?:<[^>]*>)?\s+([A-Za-z_][A-Za-z0-9_]*)", re.M)


def git(*args: str) -> str:
    r = subprocess.run(["git", "-C", str(TARGET_REPO), *args], capture_output=True, text=True)
    if r.returncode:
        raise SystemExit(f"git {' '.join(args[:3])} failed: {r.stderr[-600:]}")
    return r.stdout


def main() -> int:
    head = git("rev-parse", "HEAD").strip()
    if head != TARGET_COMMIT:
        print(f"NOTE: target worktree HEAD is {head}; surveying pinned commit {TARGET_COMMIT} via git show")
    # L0 file set: every file under the crate at the pinned commit
    rels = [p for p in git("ls-tree", "-r", "--name-only", TARGET_COMMIT, "--", CRATE + "/").splitlines() if p]
    rels = sorted(p[len(CRATE) + 1:] for p in rels)
    unknown = [r for r in rels if r not in CLASSIFICATION]
    if unknown:
        raise SystemExit(f"uncatalogued files in crate: {unknown}")
    missing = sorted(set(CLASSIFICATION) - set(rels))
    if missing:
        raise SystemExit(f"classified files absent at pinned commit: {missing}")

    rows = []
    for rel in rels:
        full = f"{CRATE}/{rel}"
        blob = git("rev-parse", f"{TARGET_COMMIT}:{full}").strip()
        data = subprocess.run(["git", "-C", str(TARGET_REPO), "show", f"{TARGET_COMMIT}:{full}"],
                              capture_output=True).stdout
        text = data.decode("utf-8", errors="replace")
        pub_types, priv_types = [], []
        for vis, kind, name in RE_PUB_TYPE.findall(text):
            token = f"{kind}:{name}"
            is_pub = bool(vis) or f"pub {kind} {name}" in text
            (pub_types if is_pub else priv_types).append(token)
        aliases = sorted(set(RE_TYPE_ALIAS.findall(text)))
        impls = sorted(set(RE_IMPL.findall(text)))
        classification, owners, basis = CLASSIFICATION[rel]
        # self-check: curated owner symbols must exist as declared types
        declared = {t.split(":", 1)[1] for t in pub_types + priv_types}
        if owners != "none":
            for sym in owners.split(";"):
                if sym not in declared and sym not in impls:
                    raise SystemExit(f"{rel}: curated owner {sym} not found in extracted inventory {sorted(declared)[:12]}...")
        rows.append({
            "file_path": full,
            "git_blob": blob,
            "bytes": len(data),
            "public_types": ";".join(sorted(set(pub_types))),
            "private_types": ";".join(sorted(set(priv_types))),
            "type_aliases": ";".join(aliases),
            "impl_owners": ";".join(impls),
            "state_owner_symbols": owners,
            "state_classification": classification,
            "classification_basis": basis,
            "authority_levels": "L0" if rel == "Cargo.toml" else "L0;L1",
        })

    header = ["file_path", "git_blob", "bytes", "public_types", "private_types", "type_aliases",
              "impl_owners", "state_owner_symbols", "state_classification", "classification_basis",
              "authority_levels"]
    tsv = ["\t".join(header)]
    for r in rows:
        tsv.append("\t".join(str(r[h]) for h in header))
    OUT.mkdir(parents=True, exist_ok=True)
    tsv_text = "\n".join(tsv) + "\n"
    (OUT / "V3D-SOURCE-INVENTORY.tsv").write_text(tsv_text, encoding="utf-8")

    manifest = {
        "schema_version": "V3D-source-inventory-1",
        "target_repo": str(TARGET_REPO),
        "target_commit": TARGET_COMMIT,
        "crate": CRATE,
        "file_count": len(rows),
        "state_owner_files": sorted(r["file_path"] for r in rows if r["state_classification"].startswith("state-owner")),
        "files": rows,
    }
    js = json.dumps(manifest, indent=2, sort_keys=True, ensure_ascii=True) + "\n"
    (OUT / "V3D-SOURCE-INVENTORY.json").write_text(js, encoding="utf-8")
    digests = {
        "V3D-SOURCE-INVENTORY.tsv": hashlib.sha256(tsv_text.encode()).hexdigest(),
        "V3D-SOURCE-INVENTORY.json": hashlib.sha256(js.encode()).hexdigest(),
    }
    (OUT / "V3D-SOURCE-INVENTORY.sha256").write_text(
        "".join(f"{digests[k]}  {k}\n" for k in sorted(digests)), encoding="utf-8")

    owners_total = sorted({s for r in rows for s in r["state_owner_symbols"].split(";") if s != "none"})
    print(f"SURVEY PASS files={len(rows)} state_owner_files={len(manifest['state_owner_files'])} owner_symbols={len(owners_total)}")
    print(f"  pinned commit: {TARGET_COMMIT}")
    print(f"  owners: {';'.join(owners_total)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
