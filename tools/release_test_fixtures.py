"""Synthetic payloads for release tooling tests; these are not boot evidence."""

import io
import struct
import tarfile
from pathlib import Path

import build_d1_disk as d1
import manifest
import release_artifacts as release


TOOLS = Path(__file__).resolve().parent
DEFAULT_COMPOSITION = (TOOLS.parent / "manifest/userland.toml").read_bytes()


def pe_image(stamp=12345, guid=b"x" * 16):
    data = bytearray(2048)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 0x3c, 128)
    data[128:132] = b"PE\0\0"
    struct.pack_into("<HHI", data, 132, 0x8664, 1, stamp)
    struct.pack_into("<H", data, 148, 240)
    struct.pack_into("<H", data, 152, 0x20b)
    struct.pack_into("<H", data, 220, 10)
    struct.pack_into("<I", data, 260, 16)
    struct.pack_into("<II", data, 312, 0x1100, 28)
    data[392:400] = b".text\0\0\0"
    struct.pack_into("<IIII", data, 400, 1024, 0x1000, 1024, 512)
    data[512:528] = b"fixture PE code!"
    struct.pack_into("<I", data, 772, stamp)
    struct.pack_into("<IIII", data, 780, 2, 32, 0x1140, 832)
    data[832:836] = b"RSDS"
    data[836:852] = guid
    struct.pack_into("<I", data, 852, 1)
    data[856:864] = b"pdb.pdb\0"
    return bytes(data)


def header(root, profile="assistant", **overrides):
    values = {
        "source_commit": "0" * 39 + "1", "source_tree_dirty": "no",
        "release_format": release.FORMAT,
        "composition_sha256": release.sha(root / "metadata/userland.toml"),
        "model_sha256": release.digest(d1.model_gguf()) if profile == "assistant" else "none",
        "toolchain_channel": "nightly-2026-09-02 (rust-toolchain.toml pin verbatim)",
        "rust_toolchain_toml_sha256": "1" * 64, "rustc_version": "rustc fixture",
        "cargo_lock_sha256": "2" * 64, "kernel_features": release.KERNEL_FEATURES,
        "init_features": release.INIT_FEATURES, "profile": profile,
        "qemu_version": "QEMU fixture", "ovmf_fd": "fixture.fd sha256=" + "3" * 64,
        "buildroot": "2026.08 tarball_sha256=" + "4" * 64 + " reproducible=BR2_REPRODUCIBLE",
        "linux_guest_kernel": "7.1.13", "host": "Linux fixture",
        "inputs": "host-supplied pinned by hash/version — never shipped",
    }
    values.update(overrides)
    return "# VeridianOS test fixture; packaging evidence only\n" + "".join(
        f"# {key}={value}\n" for key, value in values.items()
    )


def pack_tar(root, entries=None, mutate=None):
    if entries is None:
        pins, _ = release.parse_manifest((root / "MANIFEST.sha256").read_text())
        entries = [member["elf"] for member in release.roster(root / "metadata/userland.toml", pins["profile"])]
    with tarfile.open(root / "esp/EFI/veridian/initramfs.tar", "w", format=tarfile.USTAR_FORMAT) as archive:
        for index, name in enumerate(entries):
            payload = (root / "userland" / name).read_bytes()
            entry = tarfile.TarInfo(name)
            entry.size = len(payload)
            entry.mode = 0o755
            if mutate:
                payload = mutate(index, entry, payload)
                entry.size = len(payload)
            archive.addfile(entry, io.BytesIO(payload))


def bundle(root, profile="assistant", composition=None, **pins):
    root = Path(root)
    for path in release.FIXED:
        (root / path).parent.mkdir(parents=True, exist_ok=True)
    snapshot = root / "metadata/userland.toml"
    snapshot.write_bytes(DEFAULT_COMPOSITION if composition is None else composition)
    selected = release.roster(snapshot, profile)
    (root / "userland").mkdir(exist_ok=True)
    for member in selected:
        (root / "userland" / member["elf"]).write_bytes(b"\x7fELF fixture " + member["package"].encode())
    for path in release.FIXED - {"metadata/userland.toml", "esp/EFI/veridian/initramfs.tar", "disks/d1.img"}:
        (root / path).write_bytes(b"fixture " + path.encode())
    pe = root / "esp/EFI/BOOT/BOOTX64.EFI"
    pe.write_bytes(pe_image())
    release.normalize_pe(pe)
    (root / "disks/d1.img").write_bytes(d1.build_image(with_model=profile == "assistant"))
    pack_tar(root, [member["elf"] for member in selected])
    release.write(root, header(root, profile, **pins))
    return root


def resign(root, **changes):
    """Update recorded checksums without semantic validation, for bad bundles."""
    file = root / "MANIFEST.sha256"
    pins, _ = release.parse_manifest(file.read_text())
    pins.update(changes)
    content = "".join(f"# {key}={value}\n" for key, value in pins.items())
    content += "".join(release.encode_record(path, release.sha(root / path)) + "\n"
                       for path in sorted(release.inventory(root), key=lambda path: path.encode("utf-8")))
    file.write_bytes(content.encode("utf-8"))


def tree_bytes(root):
    return {path.relative_to(root).as_posix(): path.read_bytes()
            for path in root.rglob("*") if path.is_file()}
