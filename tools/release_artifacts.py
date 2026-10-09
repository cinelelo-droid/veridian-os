#!/usr/bin/env python3
"""Offline integrity and publication for the VeridianOS release set.

This validates packaging and recorded inputs. It does not authenticate a
release, execute its payloads, or prove that the recorded compiler ran.
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import stat
import struct
import sys
import tarfile
import tempfile
from pathlib import Path, PurePosixPath

import build_d1_disk as d1
import manifest as composition


FORMAT = "veridian-release-1"
KERNEL_FEATURES = "r02b-i1-logical-topology,pci-program,iommu-program-confirm"
INIT_FEATURES = "blk-conf-profile"
ROOTS = {"esp", "userland", "disks", "linux-guest", "metadata"}
INTERNAL = {"cargo-target", "build-stage"}
FIXED = {
    "esp/EFI/BOOT/BOOTX64.EFI", "esp/EFI/veridian/kernel.bin",
    "esp/EFI/veridian/init.elf", "esp/EFI/veridian/initramfs.tar",
    "disks/d1.img", "linux-guest/bzImage", "linux-guest/initramfs.cpio",
    "vmm_smoke.elf", "metadata/userland.toml",
}
SOURCE_PINS = {"source_commit", "source_tree_dirty"}
REQUIRED_PINS = SOURCE_PINS | {
    "release_format", "composition_sha256", "model_sha256", "profile",
    "toolchain_channel", "rust_toolchain_toml_sha256", "rustc_version",
    "cargo_lock_sha256", "kernel_features", "init_features", "qemu_version",
    "buildroot", "linux_guest_kernel", "host", "inputs",
}
HEX = re.compile(r"[0-9a-f]{64}\Z")


class ReleaseError(ValueError):
    pass


def require(condition, message):
    if not condition:
        raise ReleaseError(message)


def sha(path):
    digest = hashlib.sha256()
    with open(path, "rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def roster(path, profile):
    problems = composition.check(path)
    require(not problems, "invalid composition: " + "; ".join(problems))
    _, members = composition.parse(path)
    init = [member for member in members if member["kind"] == "init"]
    require(len(init) == 1, "release requires exactly one init member")
    expected = {"name": "init", "package": "init", "elf": "EFI/veridian/init.elf",
                "features": INIT_FEATURES}
    require(all(init[0].get(key) == value for key, value in expected.items()),
            "unsupported init recipe: release requires init at EFI/veridian/init.elf with blk-conf-profile")
    require(profile in {"assistant", "no-assistant"}, "unknown release profile")
    selected = []
    for member in members:
        if member["kind"] == "init":
            continue
        name = member["elf"]
        require(name not in {".", "..", "initramfs.tar"} and "/" not in name
                and not any(char in name for char in "\r\n")
                and len(name.encode("utf-8")) <= 100,
                f"unsupported initramfs member name: {name!r} (flat ustar names required)")
        if member["name"] == "assistant" and profile == "no-assistant":
            require(member.get("optional", "no") == "yes",
                    "--no-assistant requires an optional assistant member")
            continue
        selected.append(member)
    return selected


def atomic_write(path, data, mode=0o644):
    path = Path(path)
    fd, temporary = tempfile.mkstemp(prefix="." + path.name + ".", dir=path.parent)
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        os.chmod(temporary, mode)
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def pe_fields(data):
    """Locate COFF/debug TimeDateStamp and RSDS GUID fields with bounds checks."""
    require(len(data) >= 64 and data[:2] == b"MZ", "bootloader is not a DOS/PE image")
    offset = struct.unpack_from("<I", data, 0x3c)[0]
    require(offset >= 64 and offset + 24 <= len(data)
            and data[offset:offset + 4] == b"PE\0\0", "invalid PE signature/header bounds")
    machine, count = struct.unpack_from("<HH", data, offset + 4)
    opt_size = struct.unpack_from("<H", data, offset + 20)[0]
    opt = offset + 24
    require(machine == 0x8664 and count > 0 and opt_size >= 168
            and opt + opt_size + 40 * count <= len(data), "invalid x86_64 PE optional/section headers")
    require(struct.unpack_from("<H", data, opt)[0] == 0x20b
            and struct.unpack_from("<H", data, opt + 68)[0] == 10,
            "bootloader must be a PE32+ EFI application")
    stamps = [(offset + 8, 4)]
    sections = []
    for index in range(count):
        base = opt + opt_size + index * 40
        virtual_size, va, size, start = struct.unpack_from("<IIII", data, base + 8)
        require(start + size <= len(data), "PE section exceeds file bounds")
        sections.append((virtual_size, va, size, start))
    directories = struct.unpack_from("<I", data, opt + 108)[0]
    if directories <= 6:
        return stamps
    rva, size = struct.unpack_from("<II", data, opt + 112 + 6 * 8)
    require(bool(rva) == bool(size) and size % 28 == 0, "invalid PE debug directory")
    if not rva:
        return stamps
    start = None
    for _, va, raw_size, raw_start in sections:
        if va <= rva and rva + size <= va + raw_size:
            start = raw_start + rva - va
            break
    require(start is not None, "PE debug directory is not backed by a section")
    for index in range(size // 28):
        entry = start + index * 28
        typ, length, _, ptr = struct.unpack_from("<IIII", data, entry + 12)
        require(ptr + length <= len(data), "PE debug record exceeds file bounds")
        stamps.append((entry + 4, 4))
        if typ == 2 and data[ptr:ptr + 4] == b"RSDS":
            require(length >= 24, "truncated RSDS debug record")
            stamps.append((ptr + 4, 16))
    return stamps


def normalize_pe(path):
    path = Path(path)
    require(path.is_file() and not path.is_symlink(), "PE input must be a regular file")
    data = bytearray(path.read_bytes())
    for start, length in pe_fields(data):
        data[start:start + length] = bytes(length)
    atomic_write(path, data, stat.S_IMODE(path.stat().st_mode))


def encode_record(path, checksum):
    # GNU sha256sum escapes backslashes and newlines, and marks the line
    # with a leading backslash. Spaces are literal, never shell operands.
    if "\\" in path or "\n" in path:
        path = path.replace("\\", "\\\\").replace("\n", "\\n")
        return "\\" + checksum + "  " + path
    return checksum + "  " + path


def decode_record(line):
    escaped = line.startswith("\\")
    if escaped:
        line = line[1:]
    require(len(line) >= 67 and HEX.fullmatch(line[:64]) and line[64:66] == "  ",
            "malformed checksum record")
    path = line[66:]
    if escaped:
        output = []
        index = 0
        while index < len(path):
            char = path[index]
            index += 1
            if char == "\\":
                require(index < len(path) and path[index] in "\\n", "invalid checksum path escape")
                char = "\n" if path[index] == "n" else "\\"
                index += 1
            output.append(char)
        path = "".join(output)
    parts = PurePosixPath(path).parts
    require(parts and not path.startswith("/") and all(part not in {".", ".."} for part in parts)
            and str(PurePosixPath(path)) == path and "\x00" not in path,
            f"invalid checksum path: {path!r}")
    require(parts[0] in ROOTS or path == "vmm_smoke.elf",
            f"checksum outside shipped roots: {path!r}")
    return path, line[:64]


def parse_manifest(text):
    require(text.endswith("\n"), "manifest must end with a newline")
    pins, records = {}, {}
    for line in text[:-1].split("\n"):
        require(bool(line), "empty manifest line")
        if line.startswith("#"):
            key, separator, value = line[2:].partition("=") if line.startswith("# ") else ("", "", "")
            if separator:
                require(re.fullmatch(r"[a-z][a-z0-9_]*", key) is not None and value.strip(), "invalid input pin")
                require(key not in pins, f"duplicate input pin: {key}")
                pins[key] = value
        else:
            path, checksum = decode_record(line)
            require(path not in records, f"duplicate checksum path: {path!r}")
            records[path] = checksum
    require(REQUIRED_PINS <= pins.keys(), "missing input pins: " + ", ".join(sorted(REQUIRED_PINS - pins.keys())))
    require(pins["release_format"] == FORMAT, "unsupported release format; create a new release output")
    for key in ("composition_sha256", "rust_toolchain_toml_sha256", "cargo_lock_sha256"):
        require(HEX.fullmatch(pins[key]), f"invalid hash pin: {key}")
    require(re.fullmatch(r"[0-9a-f]{40,64}", pins["source_commit"]), "invalid source_commit pin")
    require(pins["source_tree_dirty"] in {"yes", "no"}, "invalid source_tree_dirty pin")
    require(pins["kernel_features"] == KERNEL_FEATURES and pins["init_features"] == INIT_FEATURES,
            "unsupported release compiler profile")
    firmware = pins.keys() & {"ovmf_fd", "ovmf_code", "ovmf_vars"}
    require(firmware in ({"ovmf_fd"}, {"ovmf_code", "ovmf_vars"}), "incomplete or ambiguous OVMF pins")
    for key in firmware:
        require(re.search(r" sha256=[0-9a-f]{64}\Z", pins[key]), f"invalid firmware hash pin: {key}")
    require(re.search(r" tarball_sha256=[0-9a-f]{64} reproducible=BR2_REPRODUCIBLE\Z", pins["buildroot"]),
            "invalid Buildroot input pin")
    return pins, records


def inventory(root):
    root = Path(root)
    require(root.is_dir() and not root.is_symlink(), "release root must be a directory, not a symlink")
    paths = set()
    for entry in root.iterdir():
        require(not entry.is_symlink(), f"symlink in release root: {entry.name}")
        if entry.name in INTERNAL:
            require(entry.is_dir(), f"internal build path is not a directory: {entry.name}")
            continue
        if entry.name == "MANIFEST.sha256":
            require(entry.is_file(), "MANIFEST.sha256 must be a regular file")
            continue
        require(entry.name in ROOTS or entry.name == "vmm_smoke.elf", f"unrecorded root entry: {entry.name}")
        if entry.name in ROOTS:
            require(entry.is_dir(), f"shipped root is not a directory: {entry.name}")
            for current, dirs, files in os.walk(entry, followlinks=False):
                for name in dirs + files:
                    child = Path(current) / name
                    require(not child.is_symlink(), f"symlink in shipped tree: {child.relative_to(root)}")
                for name in files:
                    child = Path(current) / name
                    require(child.is_file(), f"nonregular shipped entry: {child.relative_to(root)}")
                    paths.add(child.relative_to(root).as_posix())
        else:
            require(entry.is_file(), "vmm_smoke.elf must be a regular file")
            paths.add(entry.name)
    return paths


def check_tar(root, selected):
    names = [member["elf"] for member in selected]
    with tarfile.open(root / "esp/EFI/veridian/initramfs.tar", "r:") as archive:
        entries = archive.getmembers()
        require([entry.name for entry in entries] == names, "initramfs membership/order differs from composition")
        for entry in entries:
            archive.fileobj.seek(entry.offset + 257)
            require(archive.fileobj.read(8) == b"ustar\x0000", "initramfs must use the ustar format")
            require(entry.isreg() and entry.uid == entry.gid == entry.mtime == 0
                    and not entry.pax_headers, f"initramfs metadata is not normalized: {entry.name!r}")
            stream = archive.extractfile(entry)
            hasher = hashlib.sha256()
            for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                hasher.update(chunk)
            require(hasher.hexdigest() == sha(root / "userland" / entry.name),
                    f"initramfs bytes differ from staged member: {entry.name!r}")


def check_disk(path, model_hash):
    data = path.read_bytes()
    require(len(data) >= d1.IMAGE_SIZE and len(data) % d1.SECTOR_SIZE == 0 and data[:8] == d1.MAGIC,
            "invalid D1 image size or magic")
    count, mask = struct.unpack_from("<II", data, 8)
    expected = list(d1.FILES)
    if model_hash != "none":
        require(HEX.fullmatch(model_hash), "invalid model_sha256 pin")
        expected.append(("model.gguf", None))
    require(count == len(expected) and mask == d1.WRITABLE_MASK, "D1 file count/writable mask differs from profile")
    lba = 1
    for index, (name, content) in enumerate(expected):
        offset = 16 + index * d1.ENTRY_SIZE
        require(data[offset:offset + 64] == name.encode("ascii").ljust(64, b"\0"), "D1 directory name/padding mismatch")
        start, size = struct.unpack_from("<QQ", data, offset + 64)
        require(start == lba and size > 0 and start * 512 + size <= len(data), "D1 directory extent exceeds image or overlaps")
        payload = data[start * 512:start * 512 + size]
        require(payload == content if content is not None else digest(payload) == model_hash,
                f"D1 payload mismatch: {name}")
        lba += (size + 511) // 512
        require(not any(data[start * 512 + size:lba * 512]), "D1 file sector padding is not zero")
    require(not any(data[16 + count * d1.ENTRY_SIZE:512]) and not any(data[lba * 512:]),
            "D1 unused directory/image padding is not zero")


def validate_payloads(root, pins, records):
    root = Path(root)
    paths = inventory(root)
    require(paths == records.keys(), "checksum coverage mismatch: missing="
            + repr(sorted(paths - records.keys())) + " absent=" + repr(sorted(records.keys() - paths)))
    for path, checksum in records.items():
        require((root / path).stat().st_size > 0, f"empty shipped artifact: {path!r}")
        require(sha(root / path) == checksum, f"checksum mismatch: {path!r}")
    snapshot = root / "metadata/userland.toml"
    require(sha(snapshot) == pins["composition_sha256"], "composition snapshot hash differs from input pin")
    selected = roster(snapshot, pins["profile"])
    expected = FIXED | {"userland/" + member["elf"] for member in selected}
    require(paths == expected, "release layout differs from selected composition")
    assistant = any(member["name"] == "assistant" for member in selected)
    require((pins["model_sha256"] != "none") == assistant, "model input pin differs from assistant profile")
    data = (root / "esp/EFI/BOOT/BOOTX64.EFI").read_bytes()
    require(all(not any(data[start:start + size]) for start, size in pe_fields(data)), "PE timestamp/GUID is not normalized")
    check_tar(root, selected)
    check_disk(root / "disks/d1.img", pins["model_sha256"])
    return {"format": FORMAT, "profile": pins["profile"], "artifacts": len(records), "members": len(selected)}


def check(root):
    root = Path(root)
    inventory(root)  # Reject symlinks before opening a manifest.
    path = root / "MANIFEST.sha256"
    require(path.is_file(), "missing MANIFEST.sha256")
    pins, records = parse_manifest(path.read_bytes().decode("utf-8"))
    return validate_payloads(root, pins, records), pins, records


def write(root, header):
    root = Path(root)
    pins, header_records = parse_manifest(header)
    require(not header_records, "write expects an input-pin header without checksum records")
    records = {path: sha(root / path) for path in sorted(inventory(root), key=lambda path: path.encode("utf-8"))}
    result = validate_payloads(root, pins, records)
    content = header + "".join(encode_record(path, checksum) + "\n" for path, checksum in records.items())
    atomic_write(root / "MANIFEST.sha256", content.encode("utf-8"))
    return result


def compare(reference, rebuilt):
    _, old_pins, old_records = check(reference)
    result, new_pins, new_records = check(rebuilt)
    paths = sorted(path for path in old_records.keys() | new_records.keys()
                   if old_records.get(path) != new_records.get(path))
    keys = sorted(key for key in (old_pins.keys() | new_pins.keys()) - SOURCE_PINS
                  if old_pins.get(key) != new_pins.get(key))
    require(not paths and not keys, f"DRIFT: artifacts={paths!r} input_pins={keys!r}")
    result["source_changed"] = any(old_pins[key] != new_pins[key] for key in SOURCE_PINS)
    return result


def destination(path, source_root=None):
    path = Path(os.path.abspath(path))
    # Reject symlink ancestors too: publication must address the reviewed
    # directory, and cannot silently redirect through a caller-created link.
    require(not any(parent.is_symlink() for parent in (path, *path.parents)), "release destination contains a symlink")
    if source_root:
        source = Path(source_root).resolve()
        require(path != source and path not in source.parents, "release destination contains the source repository")
    require(path.parent != path, "release destination cannot be a filesystem root")
    if path.exists():
        require(path.is_dir(), "release destination is not a directory")
        if any(path.iterdir()):
            check(path)
    return path


def publish(staging, output):
    staging = Path(os.path.abspath(staging))
    output = destination(output)
    require(staging != output and staging.parent == output.parent, "publication requires a distinct sibling staging directory")
    result, _, _ = check(staging)
    backup = None
    if output.exists():
        backup = Path(tempfile.mkdtemp(prefix=output.name + ".previous.", dir=output.parent))
        backup.rmdir()
        os.rename(output, backup)
    try:
        os.rename(staging, output)
    except OSError:
        if backup is not None:
            os.rename(backup, output)
        raise
    if backup is not None:
        shutil.rmtree(backup)
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    for name in ("check", "write", "normalize-pe", "destination"):
        command = sub.add_parser(name)
        command.add_argument("path", type=Path)
        command.add_argument("--json", action="store_true")
        if name == "destination":
            command.add_argument("--source-root", type=Path)
    profile = sub.add_parser("profile")
    profile.add_argument("path", type=Path)
    profile.add_argument("--profile", choices=("assistant", "no-assistant"), required=True)
    profile.add_argument("--json", action="store_true")
    for name, operands in (("compare", ("reference", "rebuilt")), ("publish", ("staging", "output"))):
        command = sub.add_parser(name)
        for operand in operands:
            command.add_argument(operand, type=Path)
        command.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    try:
        if args.command == "check":
            result = check(args.path)[0]
        elif args.command == "write":
            result = write(args.path, sys.stdin.buffer.read().decode("utf-8"))
        elif args.command == "normalize-pe":
            normalize_pe(args.path)
            result = {"normalized": str(args.path)}
        elif args.command == "destination":
            result = {"destination": str(destination(args.path, args.source_root))}
        elif args.command == "profile":
            members = roster(args.path, args.profile)
            result = {"members": len(members), "assistant": any(member["name"] == "assistant" for member in members)}
        elif args.command == "compare":
            result = compare(args.reference, args.rebuilt)
        else:
            result = publish(args.staging, args.output)
    except (OSError, ValueError, tarfile.TarError, UnicodeError, struct.error) as error:
        if args.json:
            print(json.dumps({"ok": False, "error": str(error)}, ensure_ascii=False))
        else:
            print(f"release_artifacts.py: {error}", file=sys.stderr)
        return 1
    print(json.dumps({"ok": True, **result}, ensure_ascii=False) if args.json else f"[RELEASE-CHECK] {args.command}: PASS {result}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
