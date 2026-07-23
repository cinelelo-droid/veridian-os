#!/usr/bin/env python3
"""VFS-1D matrix plan emitter — single source of truth for matrix lanes.

Reads a packages JSON and emits one TSV row per non-selected package:

    package <TAB> lane <TAB> cargo arguments...

The lane logic is IDENTICAL to tools/normalize-matrix.py lane_for(), so the
runner executes exactly the commands the normalizer attributes to each row.
The selected package (veridian-vfs-proto) is excluded (gated separately).

Example:

python3 tools/matrix-plan.py --packages-json BASELINE-PACKAGES.json
"""
import argparse, json, sys

SELECTED = "veridian-vfs-proto"

def lane_for(pkg):
    if pkg["name"] == "veridian-bootloader":
        return "boot-uefi", ["check", "-p", "veridian-bootloader", "--target", "x86_64-unknown-uefi"]
    deps = set(pkg.get("workspace_deps", []))
    if deps & {"goblin", "serde_json"}:
        return "host-only", ["check", "-p", pkg["name"]]
    return "bare-metal", ["check", "-p", pkg["name"], "--target", "x86_64-unknown-none"]

def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--packages-json", required=True)
    args = ap.parse_args()
    packages = json.load(open(args.packages_json))["members"]
    for pkg in packages:
        if pkg["name"] == SELECTED:
            continue
        lane, carg = lane_for(pkg)
        print("\t".join([pkg["name"], lane] + carg))

if __name__ == "__main__":
    main()
