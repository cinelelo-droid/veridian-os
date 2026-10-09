#!/usr/bin/env python3
import argparse
import hashlib
import struct
from pathlib import Path

SECTOR_SIZE = 512
# Default disk stays 8 MiB so every existing lane's image is
# byte-identical; a real --model-file (G5/G7) grows the image to fit —
# the file table is contiguous from LBA 1, so the size is the table's
# last sector, rounded up to a sector boundary.
IMAGE_SIZE = 8 * 1024 * 1024
MAGIC = b"VRD1FS\0\0"
MAX_ENTRIES = 6
ENTRY_SIZE = 80
# ADR-0008 (PLAN-PHASE9 9.4): the superblock's reserved u32 (offset 12) is
# the writable-entry mask — bit i marks entry i as writable (write-in-place,
# fixed length). D1 readers that predate the mask stay read-only; D2 writers
# refuse unmasked entries fail-closed.
WRITABLE_MASK = 1 << 3  # entry 3 (scratch.bin)
FILES = (
    ("hello.txt", b"VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk\n"),
    ("about.txt", b"VERIDIAN-D1-FILE-CONTENT-1 fixed-layout block-backed VFS\n"),
    # 768 bytes exactly — the driver's dir-scan asserts byte_len == 768
    # (the D3a streaming contract is 1.5 sectors).
    ("multisector.bin", (b"VERIDIAN-D1-FILE-CONTENT-2 " + bytes(range(256)) * 3)[:768]),
    ("scratch.bin", b"VERIDIAN-D2-SCRATCH-INIT " + b"\x00" * (512 - 24)),
)


def model_gguf() -> bytes:
    """G4 staging evidence: a fabricated `model.gguf` the assistant
    domain streams through the vfs door into its declared memory grant
    and hands to `assistant_model::GgufFile::parse` zero-copy. Valid
    GGUF v3: magic + version + tensor_count=0 + one KV pair
    (`general.name` = "g4stub", STRING vtype 8), padded to a 2560-byte
    blob so the pull spans two 2048-byte READ windows (an 8-aligned
    length keeps `staged_words * 8 == byte_len`)."""
    body = bytearray()
    body += struct.pack("<I", 0x46554747)  # "GGUF" magic
    body += struct.pack("<I", 3)  # version
    body += struct.pack("<Q", 0)  # tensor_count
    body += struct.pack("<Q", 1)  # metadata_count
    key = b"general.name"
    body += struct.pack("<Q", len(key)) + key
    body += struct.pack("<I", 8)  # GGUF value type STRING
    val = b"g4stub"
    body += struct.pack("<Q", len(val)) + val
    target = 2560
    if len(body) > target or target % 8:
        raise ValueError("model.gguf stub exceeds its staged window")
    body += b"\x00" * (target - len(body))
    return bytes(body)


def files_with(
    with_model: bool,
    model_file: str | None = None,
    extras: list[tuple[str, bytes]] | None = None,
):
    files = list(FILES)
    if model_file is not None:
        # G5: the REAL GGUF (caller-chosen) staged under the same
        # `model.gguf` name the assistant opens.
        files.append(("model.gguf", Path(model_file).read_bytes()))
    elif with_model:
        files.append(("model.gguf", model_gguf()))
    # Caller-staged extras (e.g. U15's multi-line sort/uniq fixture —
    # the console's rx can't inject a newline into a file, so the
    # image carries it). Appended LAST so every earlier lane's entry
    # indices stay put; bounded by MAX_ENTRIES like the rest.
    for name, content in extras or []:
        files.append((name, content))
    return files


def build_image(
    with_model: bool = False,
    model_file: str | None = None,
    extras: list[tuple[str, bytes]] | None = None,
) -> bytes:
    files = files_with(with_model, model_file, extras)
    if len(files) > MAX_ENTRIES:
        raise ValueError("D1 entry capacity exceeded")
    needed = SECTOR_SIZE + sum(
        len(content) for _, content in files
    ) + len(files) * (SECTOR_SIZE - 1)  # per-file round-up bound
    image_size = IMAGE_SIZE if model_file is None else max(
        IMAGE_SIZE, ((needed + SECTOR_SIZE - 1) // SECTOR_SIZE) * SECTOR_SIZE
    )
    image = bytearray(image_size)
    image[:8] = MAGIC
    struct.pack_into("<II", image, 8, len(files), WRITABLE_MASK)
    next_lba = 1
    for index, (name, content) in enumerate(files):
        encoded = name.encode("ascii")
        if not encoded or len(encoded) > 63:
            raise ValueError(f"invalid D1 file name: {name!r}")
        entry_offset = 16 + index * ENTRY_SIZE
        image[entry_offset : entry_offset + len(encoded)] = encoded
        struct.pack_into("<QQ", image, entry_offset + 64, next_lba, len(content))
        data_offset = next_lba * SECTOR_SIZE
        image[data_offset : data_offset + len(content)] = content
        next_lba += (len(content) + SECTOR_SIZE - 1) // SECTOR_SIZE
    if 16 + MAX_ENTRIES * ENTRY_SIZE > SECTOR_SIZE:
        raise ValueError("D1 directory table does not fit in LBA 0")
    return bytes(image)


def main() -> None:
    parser = argparse.ArgumentParser(description="Build the deterministic Veridian D1 raw disk image")
    parser.add_argument("output", nargs="?", default="target/d1/storage-d1.img")
    # G4: opt-in `model.gguf` staging blob for the assistant's declared
    # weight-grant leg. Default off so every other lane's image stays
    # byte-identical.
    parser.add_argument("--with-model", action="store_true",
                        help="append the fabricated model.gguf entry (G4 assistant staging leg)")
    parser.add_argument("--model-file", metavar="PATH", default=None,
                        help="append a REAL gguf file as model.gguf (G5); takes precedence over --with-model")
    # U15: caller-staged fixture entries (`NAME=PATH`, repeatable) —
    # appended after every earlier entry so existing lanes' images
    # stay byte-identical when the flag is absent.
    parser.add_argument("--extra-file", metavar="NAME=PATH", action="append", default=[],
                        help="append host file PATH under D1 name NAME (repeatable; bounded by MAX_ENTRIES)")
    args = parser.parse_args()
    extras: list[tuple[str, bytes]] = []
    for spec in args.extra_file:
        name, sep, path = spec.partition("=")
        if not sep or not name:
            parser.error(f"--extra-file expects NAME=PATH, got {spec!r}")
        extras.append((name, Path(path).read_bytes()))
    output = Path(args.output)
    output.parent.mkdir(parents=True, exist_ok=True)
    image = build_image(with_model=args.with_model, model_file=args.model_file, extras=extras)
    output.write_bytes(image)
    digest = hashlib.sha256(image).hexdigest()
    print(f"path={output}")
    print(f"bytes={len(image)}")
    print(f"sha256={digest}")
    for name, content in files_with(args.with_model, args.model_file, extras):
        print(f"file={name} bytes={len(content)} content_sha256={hashlib.sha256(content).hexdigest()}")


if __name__ == "__main__":
    main()
