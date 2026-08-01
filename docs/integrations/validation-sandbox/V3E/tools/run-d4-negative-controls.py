#!/usr/bin/env python3
"""V3E authentic negative control matrix (25 controls, gates V3E-C01..C20).

Each control:
  1. copies the committed V3E tree (plus its read-only V3C and V3D
     authorities) into a fresh temporary sandbox;
  2. applies a REAL byte/structural mutation to one contract artifact;
  3. executes the COPIED full verifier (tools/verify-d4-contract.py) against
     the mutated sandbox — the verifier has no knowledge of mutation names;
  4. requires a nonzero exit code AND the expected gate reported as FAIL.

Writes logs/V3E-negative-controls.result.tsv.
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]                     # V3E
VS = ROOT.parent
V3C_DIR = VS / "V3C"
V3D_DIR = VS / "V3D"


def sha(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def _read(p: Path) -> str:
    return p.read_text(encoding="utf-8")


def _write(p: Path, text: str) -> None:
    p.write_text(text, encoding="utf-8")


def _replace_once(p: Path, old: str, new: str) -> None:
    t = _read(p)
    assert old in t, f"mutation target absent: {old[:80]!r}"
    _write(p, t.replace(old, new, 1))


# ----------------------------------------------------------------- mutators
def m_swap_header(v: Path):
    _replace_once(v / "contracts/D4-STALE-HANDLE-MAP.tsv", "result_kind", "result_k1nd")


def m_blank_required(v: Path):
    p = v / "contracts/D4-ID-MAPPING-CATALOGUE.tsv"
    lines = _read(p).splitlines()
    hdr = lines[0].split("\t")
    mi = hdr.index("model_counterpart")
    cells = lines[1].split("\t")
    cells[mi] = ""
    lines[1] = "\t".join(cells)
    _write(p, "\n".join(lines) + "\n")


def m_duplicate_key(v: Path):
    p = v / "contracts/D4-ID-MAPPING-CATALOGUE.tsv"
    lines = _read(p).splitlines()
    _write(p, "\n".join(lines + [lines[1]]) + "\n")


def m_bad_enum(v: Path):
    _replace_once(v / "contracts/D4-ID-MAPPING-CATALOGUE.tsv",
                  "value-identity\tdurable-until-cleanup\tD4-SHM-001",
                  "value-identity\tquantum-foam\tD4-SHM-001")


def m_bad_key_pattern(v: Path):
    _replace_once(v / "contracts/D4-STALE-HANDLE-MAP.tsv",
                  "D4-SHM-001\tProcessId", "SHM-001\tProcessId")


def m_add_row(v: Path):
    p = v / "contracts/D4-ID-MAPPING-CATALOGUE.tsv"
    hdr = _read(p).splitlines()[0].split("\t")
    ghost = ["D4-IDM-017", "GhostId", "ghost key", "bidirectional", "none", "GhostId(pub u64)",
             "GhostTable", "value-identity", "never-retired", "none", "none", "none",
             "V3E-SURVEY-b230fc12", "L1", "injected"]
    assert len(ghost) == len(hdr)
    _write(p, _read(p).rstrip("\n") + "\n" + "\t".join(ghost) + "\n")


def m_delete_row(v: Path):
    p = v / "contracts/D4-ALLOCATION-GENERATION-RULES.tsv"
    lines = [l for l in _read(p).splitlines() if not l.startswith("D4-AGR-013\t")]
    _write(p, "\n".join(lines) + "\n")


def m_unsort(v: Path):
    p = v / "contracts/D4-ID-MAPPING-CATALOGUE.tsv"
    lines = _read(p).splitlines()
    lines[1], lines[2] = lines[2], lines[1]
    _write(p, "\n".join(lines) + "\n")


def m_corrupt_schema(v: Path):
    p = v / "schemas/D4-SCHEMAS.json"
    _write(p, _read(p)[:-40] + "\n")


def m_noncanonical_json(v: Path):
    p = v / "schemas/D4-SCHEMAS.json"
    obj = json.loads(_read(p))
    scrambled = {k: obj[k] for k in reversed(list(obj))}
    _write(p, json.dumps(scrambled, indent=2, sort_keys=False, ensure_ascii=True) + "\n")


def m_drop_coverage(v: Path):
    p = v / "contracts/D4-ID-MAPPING-CATALOGUE.tsv"
    lines = [l for l in _read(p).splitlines() if not l.startswith("D4-IDM-012\t")]
    _write(p, "\n".join(lines) + "\n")


def m_cast_injection(v: Path):
    _replace_once(v / "contracts/D4-ID-MAPPING-CATALOGUE.tsv",
                  "move-completion releases the source handle reservation",
                  "move-completion releases the source handle reservation; the adapter translates the raw value as u32 during lookup")


def m_positional_index(v: Path):
    _replace_once(v / "contracts/D4-ALLOCATION-GENERATION-RULES.tsv",
                  "the retired-fd occurrence rule is D4-SHM-010",
                  "the retired-fd occurrence rule is D4-SHM-010; an adapter could use slot index as id during lookup")


def m_dangle_agr(v: Path):
    _replace_once(v / "contracts/D4-ALLOCATION-GENERATION-RULES.tsv",
                  "D4-AGR-003\tdelegation-id-allocation\tDelegationId",
                  "D4-AGR-003\tdelegation-id-allocation\tGhostId")


def m_orphan_shm(v: Path):
    _replace_once(v / "contracts/D4-ID-MAPPING-CATALOGUE.tsv",
                  "durable-until-cleanup\tD4-SHM-001\tD4-IF-001",
                  "durable-until-cleanup\tD4-SHM-002\tD4-IF-001")


def m_fake_disc(v: Path):
    _replace_once(v / "contracts/D4-STALE-HANDLE-MAP.tsv",
                  "vfs-error\tBadHandle\t-17\tBadHandle",
                  "vfs-error\tBadHandle\t-18\tBadHandle")


def m_ghost_variant(v: Path):
    _replace_once(v / "contracts/D4-STALE-HANDLE-MAP.tsv",
                  "vfs-error\tMountNotFound\t-31",
                  "vfs-error\tStaleHandle\t-31")


def m_counter_ghost(v: Path):
    _replace_once(v / "contracts/D4-ALLOCATION-GENERATION-RULES.tsv",
                  "VfsClient.next_request_id", "VfsClient.next_ghost_id")


def m_if_misalign(v: Path):
    p = v / "contracts/D4-INTERFACE-SPEC.tsv"
    lines = _read(p).splitlines()
    hdr = lines[0].split("\t")
    li = hdr.index("lookup_direction_v3c")
    for i, l in enumerate(lines[1:], 1):
        cells = l.split("\t")
        if cells[0] == "D4-IF-005":
            cells[li] = "bidirectional (diverged from V3C canonical text)"
            lines[i] = "\t".join(cells)
    _write(p, "\n".join(lines) + "\n")


def m_fake_l1(v: Path):
    _replace_once(v / "contracts/D4-ID-MAPPING-CATALOGUE.tsv",
                  "V3E-SURVEY-b230fc12", "V3E-SURVEY-deadbeef")


def m_l2_span(v: Path):
    _replace_once(v / "contracts/D4-STALE-HANDLE-MAP.tsv",
                  "a reference to a removed context maps to NotFound per the V3C interface row",
                  "a reference to a removed context maps to NotFound per the V3C interface row see security.rs:512")


def m_bad_token(v: Path):
    _replace_once(v / "contracts/D4-ID-MAPPING-CATALOGUE.tsv",
                  "process_id (model entities)", "Magic Oracle Of Truth")


def m_impl_injection(v: Path):
    _replace_once(v / "contracts/D4-INTERFACE-SPEC.tsv",
                  "unknown object -> NotFound before mutation; duplicate (pid, model_object) -> AlreadyExists",
                  "unknown object -> NotFound before mutation; duplicate (pid, model_object) -> AlreadyExists; impl IdsRegistry for RealVfsAdapter { resolved }")


def m_pycache_injection(v: Path):
    d = v / "tools/__pycache__"
    d.mkdir(parents=True, exist_ok=True)
    (d / "verify-d4-contract.cpython-314.pyc").write_bytes(b"\x00junk")


def m_premature_complete(v: Path):
    _replace_once(v / "D4-DECISION.tsv",
                  "D4-contract-definition\tD4 deterministic model/live id-mapping contract\tINCOMPLETE\tPENDING\tawaiting verifier-gated closeout evidence",
                  "D4-contract-definition\tD4 deterministic model/live id-mapping contract\tCONTRACT-COMPLETE\tPASS\tpremature declaration without evidence; ")


CONTROLS = [
    ("swap-header-column", "V3E-C02", m_swap_header),
    ("blank-required-field", "V3E-C03", m_blank_required),
    ("duplicate-mapping-key", "V3E-C04", m_duplicate_key),
    ("outside-enum-domain", "V3E-C05", m_bad_enum),
    ("broken-key-pattern", "V3E-C06", m_bad_key_pattern),
    ("ghost-row-addition", "V3E-C07", m_add_row),
    ("rule-row-removal", "V3E-C07", m_delete_row),
    ("canonical-order-broken", "V3E-C08", m_unsort),
    ("schema-corruption", "V3E-C01", m_corrupt_schema),
    ("schema-noncanonical-bytes", "V3E-C09", m_noncanonical_json),
    ("drop-coverage-row", "V3E-C10", m_drop_coverage),
    ("numeric-cast-injection", "V3E-C11", m_cast_injection),
    ("positional-index-substitution", "V3E-C11", m_positional_index),
    ("dangling-agr-ref", "V3E-C12", m_dangle_agr),
    ("orphan-shm-row", "V3E-C12", m_orphan_shm),
    ("fake-error-discriminant", "V3E-C13", m_fake_disc),
    ("ghost-error-variant", "V3E-C13", m_ghost_variant),
    ("counter-without-agr", "V3E-C14", m_counter_ghost),
    ("interface-v3c-misalignment", "V3E-C15", m_if_misalign),
    ("fake-l1-authority", "V3E-C16", m_fake_l1),
    ("l2-live-span-claim", "V3E-C16", m_l2_span),
    ("nondeterministic-token", "V3E-C17", m_bad_token),
    ("implementation-injection", "V3E-C18", m_impl_injection),
    ("pycache-injection", "V3E-C19", m_pycache_injection),
    ("premature-d4-complete", "V3E-C20", m_premature_complete),
]


def run_control(name: str, gate: str, mutate) -> dict:
    tmp = Path(tempfile.mkdtemp(prefix=f"v3e-neg-{name}-"))
    sandbox = tmp / "validation-sandbox"
    try:
        shutil.copytree(ROOT, sandbox / "V3E",
                        ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
        shutil.copytree(V3C_DIR, sandbox / "V3C",
                        ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "logs"))
        shutil.copytree(V3D_DIR, sandbox / "V3D",
                        ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "logs"))
        v = sandbox / "V3E"
        before_all = {p: sha(p) for p in sorted(v.rglob("*")) if p.is_file()}
        mutate(v)
        after_all = {p: sha(p) for p in sorted(v.rglob("*")) if p.is_file()}
        changed = [p for p in after_all if before_all.get(p) != after_all[p]]
        new_files = [p for p in after_all if p not in before_all]
        assert changed or new_files, "mutation changed nothing"
        mutated_rel = (changed + new_files)[0].relative_to(v).as_posix()
        before_hash = before_all.get(changed[0], "new-file") if changed else "new-file"
        after_hash = after_all[changed[0]] if changed else after_all[new_files[0]]
        env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
        r = subprocess.run([sys.executable, str(v / "tools/verify-d4-contract.py")],
                           capture_output=True, text=True, cwd=str(v), env=env, timeout=300)
        out = r.stdout + "\n" + r.stderr
        fail_lines = [l for l in out.splitlines() if l.startswith("FAIL ")]
        failed_gates = {l.split()[1] for l in fail_lines}
        ok = r.returncode != 0 and gate in failed_gates
        return {
            "control": name, "expected_gate": gate, "exit_code": r.returncode,
            "expected_gate_failed": "yes" if gate in failed_gates else "no",
            "all_failed_gates": ";".join(sorted(failed_gates)) or "none",
            "mutated_file": mutated_rel, "before_sha256": before_hash, "after_sha256": after_hash,
            "verdict": "REJECTED-AS-EXPECTED" if ok else "NOT-REJECTED",
        }
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main() -> int:
    results = []
    for name, gate, mutate in CONTROLS:
        res = run_control(name, gate, mutate)
        results.append(res)
        print(f"{'PASS' if res['verdict'] == 'REJECTED-AS-EXPECTED' else 'FAIL'} "
              f"{name}: expected {gate} exit={res['exit_code']} failed={res['all_failed_gates']}")
    failures = [r for r in results if r["verdict"] != "REJECTED-AS-EXPECTED"]
    header = ["control", "expected_gate", "exit_code", "expected_gate_failed",
              "all_failed_gates", "mutated_file", "before_sha256", "after_sha256", "verdict"]
    lines = ["\t".join(header)] + ["\t".join(str(r[h]) for h in header) for r in results]
    out_tsv = ROOT / "logs/V3E-negative-controls.result.tsv"
    out_tsv.parent.mkdir(parents=True, exist_ok=True)
    out_tsv.write_text("\n".join(lines) + "\n", encoding="utf-8")
    passed = len(results) - len(failures)
    print(f"NEGATIVE-CONTROL RESULT: {passed}/{len(results)} rejected-as-expected, failures={len(failures)}")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
