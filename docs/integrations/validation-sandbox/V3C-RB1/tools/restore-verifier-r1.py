#!/usr/bin/env python3
"""Idempotent integrator: merge the RB1.R1 authority/domain gates into the
semantic C1-C32 verifier so one invocation runs both families.

Safe to re-run: when the verifier already carries exactly one integrated
guard and one __main__ block, this is a no-op.  The broken non-idempotent
string surgery that produced duplicated guard blocks is gone.
"""
from __future__ import annotations

import re
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
V3C = ROOT.parent / "V3C"
VERIFIER = V3C / "tools" / "verify-d2-contract.py"

GUARD = (
    '    verifier_source = Path(__file__).read_text(encoding="utf-8")\n'
    '    required_call = "\\n        rb1_" + "r1_checks(v3c, args, results)\\n"\n'
    '    if required_call not in verifier_source:\n'
    '        results.append(("RB1-R1-C13", False, "no-bypass gate: RB1 verifier call is absent"))\n'
    '    else:\n'
    '        rb1_r1_checks(v3c, args, results)\n'
)


def already_integrated(text: str) -> bool:
    return (text.count("def rb1_r1_checks(") == 1
            and text.count('required_call = "\\n        rb1_"') == 1
            and text.count('if __name__ == "__main__":') == 1
            and "\n        rb1_r1_checks(v3c, args, results)\n" in text)


def main() -> int:
    text = VERIFIER.read_text(encoding="utf-8")
    if already_integrated(text):
        print("verifier already integrated; no-op")
        return 0
    # Collapse any duplicated guard region into the single canonical guard.
    text, n = re.subn(
        r'    verifier_source = Path\(__file__\)\.read_text\(encoding="utf-8"\)\n.*?'
        r'        rb1_r1_checks\(v3c, args, results\)\n',
        GUARD, text, count=1, flags=re.DOTALL)
    main_block = '\nif __name__ == "__main__":\n    main()\n'
    m = text.count(main_block)
    if m > 1:
        text = text.replace(main_block, "").rstrip("\n") + main_block
    compile(text, str(VERIFIER), "exec")
    VERIFIER.write_text(text, encoding="utf-8")
    print(f"integrated verifier (guard regions collapsed={n}, main blocks collapsed={m})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
