#!/usr/bin/env python3
"""V3E deterministic ID-surface survey (L0/L1).

Extracts, from the PINNED target commit, the complete identifier surface of
the live VFS crate crates/veridian-vfs-core relevant to Gate D4:

  * L0 facts: file path, git blob sha, byte length (git facts only)
  * L1 facts: ID newtype declarations (anchored `pub struct Name(..)`),
    raw u64 identifier fields, allocation counter fields within their owning
    structs, overflow/increment semantic markers, capacity constants, and
    the full VfsError variant/discriminant set — all by strict anchored
    regex over `git show` content (no spans, no bodies, fully reproducible)

Per-file ID-role classifications are curated L2 contract judgments recorded
with an explicit basis; the survey SELF-CHECKS that every curated ID type,
counter, capacity, and semantic marker actually appears in the pinned
source.  Outputs (deterministic, canonically sorted):

  surfaces/V3E-ID-SURFACE-INVENTORY.tsv
  surfaces/V3E-ID-SURFACE-INVENTORY.json
  surfaces/V3E-ID-SURFACE-INVENTORY.sha256

The pinned commit is the V3C source authority target commit 7d459be6.
"""
from __future__ import annotations

import hashlib
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]                      # V3E
OUT = ROOT / "surfaces"
TARGET_REPO = Path("/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-vfs-integration-worktree")
TARGET_COMMIT = "7d459be6b6fc12d21cf55dab697d3dff1cd805b2"
CRATE = "crates/veridian-vfs-core"

# Curated L1 ID-newtype expectations: file -> {TypeName: inner_primitive}.
ID_TYPES_EXPECTED = {
    "src/types.rs": {"ProcessId": "u64", "FileDescriptor": "i32", "VfsHandle": "u64"},
    "src/security.rs": {"PrincipalId": "u64", "SecurityContextId": "u64", "SecurityEpoch": "u64",
                        "DelegationId": "u64", "HandleDeliveryId": "u64", "GroupId": "u64"},
    "src/server.rs": {"DriverHandle": "u64"},
    "src/mount.rs": {"MountId": "u64", "FsDriverId": "u64"},
    "src/namespace.rs": {"NamespaceId": "u64"},
    "src/ipc.rs": {"PathId": "u64"},
}
# Raw (non-newtype) identifier fields carried by framing DTOs.
RAW_ID_FIELDS = {"src/ipc.rs": {"request_id": "u64"}}
# Allocation counters: file -> {Owner.field: primitive}.
COUNTERS_EXPECTED = {
    "src/security.rs": {"SecurityContextTable.next_id": "u64", "SecurityContextEntry.epoch": "SecurityEpoch"},
    "src/server.rs": {"DelegationTable.next_id": "u64", "HandleDeliveryTable.next_id": "u64",
                      "OpenFileTable.next_handle": "u64", "MockFsDriver.next_handle": "u64"},
    "src/mount.rs": {"MountRegistry.next_id": "u64"},
    "src/namespace.rs": {"NamespaceTable.next_namespace_id": "u64"},
    "src/client.rs": {"VfsClient.next_request_id": "u64"},
}
# Increment/overflow semantics: file -> {Owner.field: (token, required marker text)}.
COUNTER_SEMANTIC_MARKERS = {
    "src/security.rs": {
        "SecurityContextTable.next_id": ("checked-add-monotonic", "self.next_id.checked_add(1)"),
        "SecurityContextEntry.epoch": ("epoch-monotonic-checked-add", "checked_add(1)"),
    },
    "src/server.rs": {
        "DelegationTable.next_id": ("checked-add-monotonic", "checked_add"),
        "HandleDeliveryTable.next_id": ("checked-add-monotonic", "checked_add"),
        "OpenFileTable.next_handle": ("checked-add-monotonic", "checked_add"),
        "MockFsDriver.next_handle": ("checked-add-monotonic", "checked_add"),
    },
    "src/mount.rs": {"MountRegistry.next_id": ("wrapping-add-monotonic", "self.next_id.wrapping_add(1)")},
    "src/namespace.rs": {"NamespaceTable.next_namespace_id": ("saturating-monotonic", "unwrap_or")},
    "src/client.rs": {"VfsClient.next_request_id": ("strict-monotonic-no-reuse", "rid == u64::MAX")},
}
CAPACITIES_EXPECTED = {
    "src/security.rs": {"VFS_MAX_SECURITY_CONTEXTS": "64", "VFS_MAX_SUPPLEMENTARY_GROUPS": "8",
                        "VFS_MAX_DELEGATIONS": "128", "VFS_MAX_HANDLE_DELIVERIES": "128"},
    "src/server.rs": {"VFS_MAX_PROCESS_NAMESPACES": "64", "VFS_MAX_DRIVERS": "8",
                      "VFS_MAX_DRIVER_HANDLES": "128", "VFS_MAX_OPEN_FILES": "256"},
    "src/fd_table.rs": {"MAX_FD_COUNT": "64"},
    "src/mount.rs": {"VFS_MAX_MOUNTS": "32"},
}
CLASSIFICATION = {
    "Cargo.toml": ("crate-manifest", "manifest; no identifier surface"),
    "examples/sizes.rs": ("example", "compile-time size prints; no identifier surface"),
    "src/client.rs": ("request-id-allocator-domain",
                      "VfsClient.next_request_id strict monotonic allocator; D4-DEPENDENT per V3C IGNORED-FIELDS (D4-IF-007)"),
    "src/error.rs": ("error-domain",
                     "static 40-variant VfsError domain; the closed stale-translation error vocabulary for D4"),
    "src/fd_table.rs": ("positional-slot-domain",
                        "FdSlot state machine over MAX_FD_COUNT slots; positional slot indices FORBIDDEN as identity per V3C IGNORED-FIELDS (D4-IF-006)"),
    "src/fs_mock.rs": ("test-fixture-driver", "mock filesystem backing store; fixture state only"),
    "src/inprocess_transport.rs": ("transport-ephemeral", "in-process transport queues; no identifier surface"),
    "src/ipc.rs": ("transport-framing-ids",
                   "VfsMessageHeader.request_id raw u64 field (monotonic per client); PathId newtype in DTO position"),
    "src/lib.rs": ("crate-root", "re-exports and wiring; no identifier surface"),
    "src/memory.rs": ("memory-fixture", "host-memory emulation fixture; no identifier surface"),
    "src/mock_transport.rs": ("test-fixture-driver", "scripted reply fixture; no identifier surface"),
    "src/mount.rs": ("fixture-topology-ids",
                     "MountId/FsDriverId fixture topology identities; MountRegistry.next_id wrapping_add semantics"),
    "src/namespace.rs": ("fixture-topology-ids",
                         "NamespaceId fixture topology identity; next_namespace_id saturating semantics; single fixture namespace per scenario"),
    "src/path.rs": ("path-normalization", "stateless path normalization; no identifier surface"),
    "src/security.rs": ("identity-and-allocation-core",
                        "SecurityContextId/SecurityEpoch/DelegationId/HandleDeliveryId/PrincipalId/GroupId declarations; SecurityContextTable.next_id checked_add; next_id FORBIDDEN as comparison data per V3C IGNORED-FIELDS"),
    "src/server.rs": ("allocation-and-table-core",
                      "DelegationTable/HandleDeliveryTable/OpenFileTable monotonic counters; DriverHandle driver-scoped identity; cleanup barrier"),
    "src/types.rs": ("identity-value-types",
                     "ProcessId/VfsHandle/FileDescriptor identity newtypes; raw cross-side equality is D4-dependent per V3C IGNORED-FIELDS"),
}

RE_VARIANT = re.compile(r"^\s+([A-Z][A-Za-z0-9]*) = (-(?:[1-9][0-9]*|0)),", re.M)
RE_CONST = re.compile(r"pub(?:\(crate\))?\s+const\s+([A-Z][A-Z0-9_]*)\s*:\s*usize\s*=\s*(\d+)\s*;", re.M)
RE_STRUCT = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?struct\s+([A-Za-z_][A-Za-z0-9_]*)", re.M)


def git(*args: str) -> str:
    r = subprocess.run(["git", "-C", str(TARGET_REPO), *args], capture_output=True, text=True)
    if r.returncode:
        raise SystemExit(f"git {' '.join(args[:3])} failed: {r.stderr[-600:]}")
    return r.stdout


def git_bytes(*args: str) -> bytes:
    r = subprocess.run(["git", "-C", str(TARGET_REPO), *args], capture_output=True)
    if r.returncode:
        raise SystemExit(f"git {' '.join(args[:3])} failed: {r.stderr[-600:].decode(errors='replace')}")
    return r.stdout


def struct_body(text: str, name: str) -> str:
    m = re.search(rf"\bstruct\s+{re.escape(name)}(?:<[^>]*>)?\s*\{{", text)
    if not m:
        return ""
    depth, i = 0, m.end() - 1
    for i in range(m.end() - 1, len(text)):
        if text[i] == "{":
            depth += 1
        elif text[i] == "}":
            depth -= 1
            if depth == 0:
                return text[m.end():i]
    return text[m.end():]


def main() -> int:
    head = git("rev-parse", "HEAD").strip()
    if head != TARGET_COMMIT:
        print(f"NOTE: target worktree HEAD is {head}; surveying pinned commit {TARGET_COMMIT} via git show")
    rels = sorted(p[len(CRATE) + 1:]
                  for p in git("ls-tree", "-r", "--name-only", TARGET_COMMIT, "--", CRATE + "/").splitlines() if p)
    unknown = sorted(set(rels) - set(CLASSIFICATION))
    missing = sorted(set(CLASSIFICATION) - set(rels))
    if unknown or missing:
        raise SystemExit(f"catalogue drift: unknown={unknown} missing={missing}")

    texts, rows, error_variants = {}, [], {}
    for rel in rels:
        full = f"{CRATE}/{rel}"
        blob = git("rev-parse", f"{TARGET_COMMIT}:{full}").strip()
        data = git_bytes("show", f"{TARGET_COMMIT}:{full}")
        text = data.decode("utf-8", errors="replace")
        texts[rel] = text

        # L1 self-checking extraction: ID newtypes
        id_tokens = []
        for name, inner in sorted(ID_TYPES_EXPECTED.get(rel, {}).items()):
            m = re.search(rf"^pub struct {re.escape(name)}\((pub\s+)?(u64|i32)\)", text, re.M)
            if not m:
                raise SystemExit(f"{rel}: expected ID newtype {name} not declared as pub struct")
            if m.group(2) != inner:
                raise SystemExit(f"{rel}: {name} inner type {m.group(2)} != curated {inner}")
            id_tokens.append(f"{name}:{inner}")
        for name, inner in sorted(RAW_ID_FIELDS.get(rel, {}).items()):
            if not re.search(rf"^\s*pub {re.escape(name)}: {re.escape(inner)},", text, re.M):
                raise SystemExit(f"{rel}: expected raw id field {name}: {inner} not declared")
            id_tokens.append(f"raw-field:{name}:{inner}")

        # counters within owning structs
        counter_tokens = []
        for owner_field, prim in sorted(COUNTERS_EXPECTED.get(rel, {}).items()):
            owner, field = owner_field.split(".")
            body = struct_body(text, owner)
            if not re.search(rf"^\s*(?:pub(?:\([^)]*\))?\s+)?{re.escape(field)}\s*:\s*{re.escape(prim)}\s*,", body, re.M):
                raise SystemExit(f"{rel}: counter {owner_field}: {prim} not found in struct body")
            token, marker = COUNTER_SEMANTIC_MARKERS[rel][owner_field]
            if marker not in text:
                raise SystemExit(f"{rel}: semantic marker {marker!r} for {owner_field} absent")
            counter_tokens.append(f"{owner_field}:{prim}:{token}")

        # capacity constants
        cap_tokens = []
        consts = dict(RE_CONST.findall(text))
        for name, value in sorted(CAPACITIES_EXPECTED.get(rel, {}).items()):
            if consts.get(name) != value:
                raise SystemExit(f"{rel}: capacity {name}={consts.get(name)} != curated {value}")
            cap_tokens.append(f"{name}={value}")

        # error variants (error.rs only)
        evc = 0
        if rel == "src/error.rs":
            for vname, disc in RE_VARIANT.findall(text):
                error_variants[vname] = int(disc)
            evc = len(error_variants)
            if evc != 40:
                raise SystemExit(f"error.rs: {evc} variants != 40 (V3C L1 authority count)")

        classification, basis = CLASSIFICATION[rel]
        rows.append({
            "file_path": full,
            "git_blob": blob,
            "bytes": len(data),
            "id_type_declarations": ";".join(id_tokens),
            "counter_declarations": ";".join(counter_tokens),
            "capacity_constants": ";".join(cap_tokens),
            "error_variant_count": evc,
            "id_classification": classification,
            "classification_basis": basis,
            "authority_levels": "L0" if rel == "Cargo.toml" else "L0;L1",
        })

    header = ["file_path", "git_blob", "bytes", "id_type_declarations", "counter_declarations",
              "capacity_constants", "error_variant_count", "id_classification",
              "classification_basis", "authority_levels"]
    tsv_text = "\n".join(["\t".join(header)] + ["\t".join(str(r[h]) for h in header) for r in rows]) + "\n"
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "V3E-ID-SURFACE-INVENTORY.tsv").write_text(tsv_text, encoding="utf-8")

    manifest = {
        "schema_version": "V3E-id-surface-inventory-1",
        "target_repo": str(TARGET_REPO),
        "target_commit": TARGET_COMMIT,
        "crate": CRATE,
        "file_count": len(rows),
        "error_variants": error_variants,
        "all_id_types": sorted({(t.split(":")[1] if t.startswith("raw-field:") else t.split(":")[0])
                                for r in rows for t in r["id_type_declarations"].split(";") if t}),
        "all_counters": sorted({t for r in rows for t in r["counter_declarations"].split(";") if t}),
        "all_capacities": sorted({t for r in rows for t in r["capacity_constants"].split(";") if t}),
        "files": rows,
    }
    js = json.dumps(manifest, indent=2, sort_keys=True, ensure_ascii=True) + "\n"
    (OUT / "V3E-ID-SURFACE-INVENTORY.json").write_text(js, encoding="utf-8")
    digests = {
        "V3E-ID-SURFACE-INVENTORY.tsv": hashlib.sha256(tsv_text.encode()).hexdigest(),
        "V3E-ID-SURFACE-INVENTORY.json": hashlib.sha256(js.encode()).hexdigest(),
    }
    (OUT / "V3E-ID-SURFACE-INVENTORY.sha256").write_text(
        "".join(f"{digests[k]}  {k}\n" for k in sorted(digests)), encoding="utf-8")

    print(f"SURVEY PASS files={len(rows)} id_types={len(manifest['all_id_types'])} "
          f"counters={len(manifest['all_counters'])} capacities={len(manifest['all_capacities'])} "
          f"error_variants={len(error_variants)}")
    print(f"  pinned commit: {TARGET_COMMIT}")
    print(f"  id types: {';'.join(manifest['all_id_types'])}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
