#!/usr/bin/env python3
"""V3D authentic negative control matrix.

Each control:
  1. copies the committed V3D tree (plus its read-only V3C authority) into a
     fresh temporary sandbox;
  2. applies a REAL byte/structural mutation to one contract artifact;
  3. executes the COPIED full verifier (tools/verify-d3-contract.py) against
     the mutated sandbox — the verifier has no knowledge of mutation names;
  4. requires a nonzero exit code AND the expected gate reported as FAIL.

Writes contracts/../logs run output and V3D-negative-controls.result.tsv.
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

ROOT = Path(__file__).resolve().parents[1]                     # V3D
VS = ROOT.parent


def sha(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def _read(p: Path) -> str:
    return p.read_text(encoding="utf-8")


def _write(p: Path, text: str) -> None:
    p.write_text(text, encoding="utf-8")


def _replace_once(p: Path, old: str, new: str) -> None:
    t = _read(p)
    assert old in t, f"mutation target absent: {old[:60]!r}"
    _write(p, t.replace(old, new, 1))


# ----------------------------------------------------------------- mutators
def m_swap_header(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-NORMALIZATION-RULES.tsv",
                  "normalization_action", "normalization_act1on")


def m_blank_required(v: Path):
    p = v / "contracts/SNAPSHOT-STATE-COMPONENTS.tsv"
    lines = _read(p).splitlines()
    hdr = lines[0].split("\t")
    mi = hdr.index("model_counterpart")
    cells = lines[1].split("\t")
    cells[mi] = ""
    lines[1] = "\t".join(cells)
    _write(p, "\n".join(lines) + "\n")


def m_duplicate_key(v: Path):
    p = v / "contracts/SNAPSHOT-STATE-COMPONENTS.tsv"
    lines = _read(p).splitlines()
    _write(p, "\n".join(lines + [lines[1]]) + "\n")


def m_bad_enum(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-STATE-COMPONENTS.tsv",
                  "binding slot\tdurable\tpid binding persists",
                  "binding slot\tquantum-foam\tpid binding persists")


def m_bad_key_pattern(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-OBSERVATION-POINTS.tsv", "SOP-001", "OBS-001")


def m_add_row(v: Path):
    p = v / "contracts/SNAPSHOT-DIFFERENTIAL-RULES.tsv"
    hdr = _read(p).splitlines()[0].split("\t")
    ghost = ["SDR-015", "ghost-rule", "digest_framework", "exact-map-equality", "m", "l",
             "SNR-020", "content", "fatal", "L2", "injected"]
    assert len(ghost) == len(hdr)
    _write(p, _read(p).rstrip("\n") + "\n" + "\t".join(ghost) + "\n")


def m_delete_row(v: Path):
    p = v / "contracts/SNAPSHOT-NORMALIZATION-RULES.tsv"
    lines = [l for l in _read(p).splitlines() if not l.startswith("SNR-024\t")]
    _write(p, "\n".join(lines) + "\n")


def m_unsort(v: Path):
    p = v / "contracts/SNAPSHOT-STATE-COMPONENTS.tsv"
    lines = _read(p).splitlines()
    lines[1], lines[2] = lines[2], lines[1]
    _write(p, "\n".join(lines) + "\n")


def m_corrupt_schema(v: Path):
    p = v / "schemas/D3-SCHEMAS.json"
    _write(p, _read(p)[:-40] + "\n")


def m_noncanonical_json(v: Path):
    p = v / "schemas/D3-SCHEMAS.json"
    obj = json.loads(_read(p))
    scrambled = {k: obj[k] for k in reversed(list(obj))}
    _write(p, json.dumps(scrambled, indent=2, sort_keys=False, ensure_ascii=True) + "\n")


def m_drop_file_coverage(v: Path):
    p = v / "contracts/SNAPSHOT-STATE-COMPONENTS.tsv"
    lines = [l for l in _read(p).splitlines() if not l.startswith("SSC-036\t")]
    _write(p, "\n".join(lines) + "\n")


def m_pointer_leak(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-STATE-COMPONENTS.tsv",
                  "pid binding persists until cleanup unbind",
                  "pid binding persists; captured host address 0x7ffddeadbeef00 in snapshot field; cleanup unbind")


def m_volatile_uncovered(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-STATE-COMPONENTS.tsv",
                  "SSC-030\terror.VfsError_domain\tsrc/error.rs\tVfsError\tstatic-domain\tnot applicable\t40 VfsError variants\tstatic",
                  "SSC-030\terror.VfsError_domain\tsrc/error.rs\tVfsError\tstatic-domain\tnot applicable\t40 VfsError variants\tephemeral")


def m_dangle_snr(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-NORMALIZATION-RULES.tsv",
                  "SNR-005\texclude-fd-slot-indices\tpositional-index\tSSC-014",
                  "SNR-005\texclude-fd-slot-indices\tpositional-index\tSSC-999")


def m_remove_snr_dep(v: Path):
    p = v / "contracts/SNAPSHOT-NORMALIZATION-RULES.tsv"
    lines = [l for l in _read(p).splitlines() if not l.startswith("SNR-020\t")]
    _write(p, "\n".join(lines) + "\n")


def m_inv035_whole_deleted_required(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-OBSERVATION-POINTS.tsv",
                  "SSC-004 (the acknowledged record only); SSC-017 (completed move tracking entries only)",
                  "SSC-004; SSC-017 (completed move tracking entries only)")


def m_inv035_unobserved_deletion(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-STATE-COMPONENTS.tsv",
                  "ACK-DELETE;CLEANUP-TERMINAL-RECEIPTS;CANCEL-COMMIT-DELETE",
                  "GHOST-DELETE-EVENT")


def m_sdr_gap(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-DIFFERENTIAL-RULES.tsv",
                  "SDR-014\tdigest-determinism\tdigest_framework",
                  "SDR-014\tdigest-determinism\tghost_section")


def m_if_misalign(v: Path):
    p = v / "contracts/D3-SNAPSHOT-INTERFACE-SPEC.tsv"
    lines = _read(p).splitlines()
    hdr = lines[0].split("\t")
    ai = hdr.index("adapter_operation")
    for i, l in enumerate(lines[1:], 1):
        cells = l.split("\t")
        if cells[0] == "D3-IF-005":
            cells[ai] = "OfferCopy only"
            lines[i] = "\t".join(cells)
    _write(p, "\n".join(lines) + "\n")


def m_fake_l1_source(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-STATE-COMPONENTS.tsv",
                  "CLEANUP-NAMESPACE-UNBIND\tL1-DIRECT-001\tL1",
                  "CLEANUP-NAMESPACE-UNBIND\tL1-DIRECT-999\tL1")


def m_l2_span_claim(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-NORMALIZATION-RULES.tsv",
                  "DELIVERY-RECEIPT-LIFECYCLE LIFE-03/09/11; CLEANUP unbind (VAL-INV-035)",
                  "DELIVERY-RECEIPT-LIFECYCLE LIFE-03/09/11; CLEANUP unbind (VAL-INV-035) see server.rs:4915")


def m_bad_counterpart(v: Path):
    _replace_once(v / "contracts/SNAPSHOT-STATE-COMPONENTS.tsv",
                  "process_context_binding_map", "Magic Oracle Of Truth")


def m_impl_injection(v: Path):
    _replace_once(v / "contracts/D3-SNAPSHOT-INTERFACE-SPEC.tsv",
                  "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-010",
                  "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-010; impl VfsSnapshotProvider for RealVfsAdapter { fn capture_pre_op() { done } }")


def m_pycache_injection(v: Path):
    d = v / "tools/__pycache__"
    d.mkdir(parents=True, exist_ok=True)
    (d / "verify-d3-contract.cpython-314.pyc").write_bytes(b"\x00junk")


def m_premature_complete(v: Path):
    p = v / "D3-DECISION.tsv"
    _replace_once(p,
                  "D3-contract-definition\tD3 snapshot contract definition\tINCOMPLETE\tPENDING\t",
                  "D3-contract-definition\tD3 snapshot contract definition\tCONTRACT-COMPLETE\tPASS\tpremature declaration without evidence; ")


CONTROLS = [
    ("swap-header-column", "V3D-C02", m_swap_header),
    ("blank-required-field", "V3D-C03", m_blank_required),
    ("duplicate-component-key", "V3D-C04", m_duplicate_key),
    ("outside-enum-domain", "V3D-C05", m_bad_enum),
    ("broken-key-pattern", "V3D-C06", m_bad_key_pattern),
    ("ghost-row-addition", "V3D-C07", m_add_row),
    ("rule-row-removal", "V3D-C07", m_delete_row),
    ("canonical-order-broken", "V3D-C08", m_unsort),
    ("schema-corruption", "V3D-C01", m_corrupt_schema),
    ("schema-noncanonical-bytes", "V3D-C09", m_noncanonical_json),
    ("drop-file-coverage", "V3D-C10", m_drop_file_coverage),
    ("host-pointer-leak", "V3D-C11", m_pointer_leak),
    ("volatile-without-scrub", "V3D-C11", m_volatile_uncovered),
    ("dangling-snr-component", "V3D-C12", m_dangle_snr),
    ("remove-snr-sdr-dependency", "V3D-C12", m_remove_snr_dep),
    ("inv035-whole-deleted-required", "V3D-C13", m_inv035_whole_deleted_required),
    ("inv035-unobserved-deletion", "V3D-C13", m_inv035_unobserved_deletion),
    ("sdr-section-gap", "V3D-C14", m_sdr_gap),
    ("interface-v3c-misalignment", "V3D-C15", m_if_misalign),
    ("fake-l1-authority", "V3D-C16", m_fake_l1_source),
    ("l2-live-span-claim", "V3D-C16", m_l2_span_claim),
    ("nondeterministic-counterpart", "V3D-C17", m_bad_counterpart),
    ("implementation-injection", "V3D-C18", m_impl_injection),
    ("pycache-injection", "V3D-C19", m_pycache_injection),
    ("premature-d3-complete", "V3D-C20", m_premature_complete),
]


def run_control(name: str, gate: str, mutate) -> dict:
    tmp = Path(tempfile.mkdtemp(prefix=f"v3d-neg-{name}-"))
    sandbox = tmp / "validation-sandbox"
    try:
        shutil.copytree(VS / "V3D", sandbox / "V3D",
                        ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
        shutil.copytree(V3C_DIR, sandbox / "V3C",
                        ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "logs"))
        v = sandbox / "V3D"
        # identify the target file before mutation for hashing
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
        r = subprocess.run([sys.executable, str(v / "tools/verify-d3-contract.py")],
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


V3C_DIR = VS / "V3C"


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
    out_tsv = ROOT / "logs/V3D-negative-controls.result.tsv"
    out_tsv.parent.mkdir(parents=True, exist_ok=True)
    out_tsv.write_text("\n".join(lines) + "\n", encoding="utf-8")
    passed = len(results) - len(failures)
    print(f"NEGATIVE-CONTROL RESULT: {passed}/{len(results)} rejected-as-expected, failures={len(failures)}")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
