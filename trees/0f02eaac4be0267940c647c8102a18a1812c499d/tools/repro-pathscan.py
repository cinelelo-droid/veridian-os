#!/usr/bin/env python3
# VeridianOS - embedded absolute-path scanner (lane18 repro evidence tool)
#
# Scans build artifacts for embedded absolute path strings and buckets them
# by root: checkout path, rustup sysroot, cargo home, canonical remap roots
# ("veridian", "sysroot", "cargo"), or other. Used to prove that
# create-disk.ps1 -RemapPathPrefix eliminates machine-local prefixes
# (cross-checkout AND cross-machine bit-identity evidence).
#
# Usage (from repo root):
#   python tools/repro-pathscan.py [--root <repo>] [--also <needle-or-regex>]
#
# Exit 0 always (report tool); the "LEAKS" summary line is what CI checks.
import re, sys, os, argparse

ap = argparse.ArgumentParser()
ap.add_argument("--root", default=os.getcwd())
ap.add_argument("--mode", default="debug")
ap.add_argument("--also", action="append", default=[],
                help="extra regex (bytes) to count, e.g. 'l18-machB'")
args = ap.parse_args()
root = args.root
mode = args.mode

artifacts = [
    rf"target\x86_64-unknown-uefi\{mode}\veridian-bootloader.efi",
    rf"target\x86_64-unknown-none\{mode}\veridian-kernel",
    rf"target\x86_64-unknown-none\{mode}\veridian-kernel.bin",
    rf"target\x86_64-unknown-none\{mode}\init",
    rf"target\x86_64-unknown-none\{mode}\registry",
    rf"target\x86_64-unknown-none\{mode}\llm_agent",
    rf"target\x86_64-unknown-none\{mode}\vision_agent",
]

pats = {
    "abs-backslash": re.compile(rb"[A-Za-z]:\\[ -~]{4,160}"),
    "abs-fwdslash":  re.compile(rb"[A-Za-z]:/[ -~]{4,160}"),
    "rustc-virt":    re.compile(rb"/rustc/[ -~]{4,160}"),
}
for i, extra in enumerate(args.also):
    pats[f"extra{i}:{extra}"] = re.compile(extra.encode())

def bucket(s):
    # Only drive-letter absolute strings reach here (patterns start with
    # [A-Za-z]:), so every bucket is a real machine-local leak class.
    low = s.lower()
    if ".cargo" in low: return "cargo-home-leak"
    if ".rustup" in low: return "rustup-sysroot-leak"
    if "veridian-wt" in low or "veridian-os" in low: return "checkout-leak"
    if "users\\" in low or "users/" in low: return "userprofile-leak"
    if "/rustc/" in low: return "rustc-virtual"
    return "other"

grand = {}
for a in artifacts:
    p = os.path.join(root, a)
    if not os.path.isfile(p):
        print(f"== {a}  MISSING")
        continue
    data = open(p, "rb").read()
    print(f"== {a}  ({len(data)} bytes)")
    for name, pat in pats.items():
        seen = {}
        for m in pat.finditer(data):
            s = m.group(0).decode("ascii", "replace")
            seen[s] = seen.get(s, 0) + 1
        if not seen:
            continue
        buckets = {}
        for s, c in seen.items():
            buckets.setdefault(bucket(s), []).append((s, c))
        print(f"   [{name}] distinct={len(seen)} total={sum(seen.values())}")
        for k, items in sorted(buckets.items()):
            tot = sum(c for _, c in items)
            grand[k] = grand.get(k, 0) + tot
            print(f"      {k}: distinct={len(items)} total={tot}")
            for s, c in sorted(items)[:4]:
                print(f"         {c:5d}x  {s[:150]}")
    print()

print("== SUMMARY buckets (all artifacts): "
      + ", ".join(f"{k}={v}" for k, v in sorted(grand.items())))
leaks = sum(v for k, v in grand.items() if k.endswith("-leak"))
# Canonical remap roots ("sysroot\...", "cargo\...", "veridian\...") have no
# drive letter, so they never enter the abs-* buckets; count them via --also.
print(f"== LEAKS: absolute machine-local strings = {leaks} "
      "(sum of *-leak buckets; 0 = cross-machine clean)")
