#!/usr/bin/env python3
"""manifest.py — Track U.7 composition-manifest reader (A-U7-MANIFEST).

Parses `manifest/userland.toml` — the restricted-TOML grammar the
file itself documents (a `schema = "..."` line plus `[[member]]`
tables of string-valued `key = "value"` pairs) — WITHOUT tomllib,
serde, or any third-party parser. Host-side only: the manifest's
consumer is the TCG runner (and, later, the U10 quickstart), never
a domain.

Two emittable shapes:

  python3 tools/manifest.py members
      one `name|kind|elf|package|run|features|optional` line per
      member — the runner evals this into its build/stage loop.

  python3 tools/manifest.py check
      validates the grammar AND the declared roster: every expected
      member present, every `program` carries a `run` operand and a
      `user-<run>.elf` staging name, no duplicate names/elfs. Exit 0
      on a clean manifest, 1 with diagnostics on stderr otherwise.

Anything outside the grammar — a bare key outside a member, a
non-string value, an unrecognised key — is a hard parse error so a
typo can never stage the wrong image silently.
The schema may be declared only once. Staging fields cannot contain
the row separator `|` or NUL; notes are not staging fields.

Both commands accept --manifest PATH. It takes precedence over
USERLAND_MANIFEST; without either override, the default manifest is
resolved relative to this script's repository, not the working directory.
"""

import argparse
import os
import sys
from pathlib import Path

REQUIRED_KEYS = {"name", "kind", "elf", "package"}
KNOWN_KEYS = REQUIRED_KEYS | {"run", "features", "optional", "note"}
KINDS = {"init", "service", "program"}

# The roster a userland profile must declare — the pin's contract:
# pm-owner + the service domains + the spawnable programs.
EXPECTED = {
    "init": "init",
    "registry": "service",
    "virtio_blk_driver": "service",
    "vfs_server": "service",
    "tmpfs": "service",
    "console": "service",
    "shell": "service",
    "bootcheck": "service",
    "pm": "service",
    "assistant": "service",
    "hello": "program",
    "bye": "program",
    "filereader": "program",
    "fetch": "program",
    "ask": "program",
    "bench": "program",
    "bulkread": "program",
    "fsbind": "program",
    "fsprobe": "program",
    "pmprobe": "program",
    "echo": "program",
}


def parse(path):
    """Parse the restricted grammar → (schema, [member-dicts]).
    Raises ValueError on any grammar violation."""
    schema = None
    members = []
    cur = None
    with open(path, "r", encoding="utf-8") as f:
        for lineno, raw in enumerate(f, 1):
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            if line == "[[member]]":
                cur = {}
                members.append(cur)
                continue
            if "=" not in line:
                raise ValueError(f"{path}:{lineno}: expected key = \"value\", got: {line!r}")
            key, _, value = line.partition("=")
            key = key.strip()
            value = value.strip()
            if not (len(value) >= 2 and value.startswith('"') and value.endswith('"')):
                raise ValueError(
                    f"{path}:{lineno}: non-string value for {key!r}: {value!r} "
                    "(the manifest's grammar is string-valued keys only)"
                )
            value = value[1:-1]
            if cur is None:
                if key != "schema":
                    raise ValueError(
                        f"{path}:{lineno}: key {key!r} outside any [[member]] and not schema"
                    )
                if schema is not None:
                    raise ValueError(f"{path}:{lineno}: duplicate schema")
                schema = value
            else:
                if key not in KNOWN_KEYS:
                    raise ValueError(
                        f"{path}:{lineno}: unrecognised member key {key!r} "
                        f"(known: {sorted(KNOWN_KEYS)})"
                    )
                if key in cur:
                    raise ValueError(f"{path}:{lineno}: duplicate key {key!r} in member")
                if key != "note" and ("|" in value or "\x00" in value):
                    raise ValueError(
                        f"{path}:{lineno}: unrepresentable staging value for {key!r}: "
                        "contains '|' or NUL"
                    )
                cur[key] = value
    if schema != "userland-1":
        raise ValueError(f"{path}: schema must be \"userland-1\", got {schema!r}")
    return schema, members


def check(path):
    """Grammar + roster validation; returns a list of problems ([] = clean)."""
    problems = []
    try:
        _, members = parse(path)
    except (OSError, ValueError) as e:
        return [str(e)]
    seen_names = set()
    seen_elfs = set()
    kinds_by_name = {}
    for m in members:
        missing = REQUIRED_KEYS - m.keys()
        if missing:
            problems.append(f"member {m.get('name', '?')}: missing keys {sorted(missing)}")
            continue
        name, kind, elf, package = m["name"], m["kind"], m["elf"], m["package"]
        empty = sorted(key for key in REQUIRED_KEYS if not m[key].strip())
        if empty:
            problems.append(f"member {name or '?'}: empty required values {empty}")
        optional = m.get("optional", "no")
        if optional not in {"yes", "no"}:
            problems.append(f"{name}: bad optional {optional!r} (expected 'yes' or 'no')")
        if name in seen_names:
            problems.append(f"duplicate member name {name!r}")
        seen_names.add(name)
        kinds_by_name.setdefault(name, kind)
        if elf in seen_elfs:
            problems.append(f"duplicate staged elf {elf!r}")
        seen_elfs.add(elf)
        if kind not in KINDS:
            problems.append(f"{name}: bad kind {kind!r} (expected one of {sorted(KINDS)})")
        if kind == "program":
            run = m.get("run", "")
            if not run:
                problems.append(f"{name}: program member needs a run operand")
            elif elf != f"user-{run}.elf":
                problems.append(
                    f"{name}: run={run!r} but elf={elf!r} — the pm door resolves "
                    f"user-<run>.elf (M-U-1a)"
                )
        if kind == "init" and elf.endswith(".elf") and "/" not in elf:
            problems.append(
                f"{name}: init member stages at an ESP path (e.g. EFI/veridian/init.elf), "
                "not an initramfs member name"
            )
    for name, kind in EXPECTED.items():
        if name not in seen_names:
            problems.append(f"expected member {name!r} (kind {kind}) not declared")
        else:
            # Incomplete members already have diagnostics and cannot
            # supply the kind of a later complete member with that name.
            actual = kinds_by_name[name]
            if actual != kind:
                problems.append(f"member {name!r}: kind {actual!r}, expected {kind!r}")
    return problems


def main(argv):
    parser = argparse.ArgumentParser(
        prog="manifest.py",
        description="Read or validate the VeridianOS userland composition manifest.",
        epilog="Exit status: 0 success, 1 manifest error, 2 command-line error.",
    )
    parser.add_argument(
        "command", nargs="?", choices=("check", "members"), default="check",
        help="check the grammar and roster (default), or print staging rows",
    )
    parser.add_argument(
        "--manifest", metavar="PATH",
        help="manifest file; overrides USERLAND_MANIFEST (default: this repository's manifest/userland.toml)",
    )
    args = parser.parse_args(argv[1:])
    path = args.manifest
    if path is None:
        path = os.environ.get(
            "USERLAND_MANIFEST",
            str(Path(__file__).resolve().parent.parent / "manifest" / "userland.toml"),
        )
    cmd = args.command
    if cmd == "members":
        try:
            _, members = parse(path)
        except (OSError, ValueError) as e:
            print(f"manifest.py: {e}", file=sys.stderr)
            return 1
        for m in members:
            print(
                "|".join(
                    [
                        m.get("name", ""),
                        m.get("kind", ""),
                        m.get("elf", ""),
                        m.get("package", ""),
                        m.get("run", ""),
                        m.get("features", ""),
                        m.get("optional", "no"),
                    ]
                )
            )
        return 0
    if cmd == "check":
        problems = check(path)
        for p in problems:
            print(f"manifest.py: {p}", file=sys.stderr)
        if problems:
            return 1
        print(f"manifest.py: {path} parses; all {len(EXPECTED)} expected members declared")
        return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
