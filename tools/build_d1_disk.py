#!/usr/bin/env python3
import argparse
import hashlib
import struct
import sys
from pathlib import Path

# Lane-20: the freestanding `run vfs:hellovfs` payload is generated
# here (not checked in as bytes) so the image stays fully
# deterministic -- the generator asserts its own elfplan contract.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import hellovfs_elf

SECTOR_SIZE = 512
IMAGE_SIZE = 8 * 1024 * 1024
MAGIC = b"VRD1FS\0\0"
MAX_ENTRIES = 6
ENTRY_SIZE = 80
# ADR-0008 (PLAN-PHASE9 9.4): the superblock's reserved u32 (offset 12) is
# the writable-entry mask — bit i marks entry i as writable (write-in-place,
# fixed length). D1 readers that predate the mask stay read-only; D2 writers
# refuse unmasked entries fail-closed.
WRITABLE_MASK = 1 << 3  # entry 3 (scratch.bin)
# Round-2 extension: the u64 at superblock offset 496 (16 + 6*80) records
# the device extent in sectors, so the mounted `df`/`vfsfree` probe can
# report capacity/free-tail honestly. Pre-extension images carry 0 there,
# which readers treat as "capacity unknown", never zero sectors. Bytes
# 504..512 stay reserved and zero-checked.
TOTAL_SECTORS_OFFSET = 16 + MAX_ENTRIES * ENTRY_SIZE  # 496
TOTAL_SECTORS = IMAGE_SIZE // SECTOR_SIZE  # 16384
FILES = (
    ("hello.txt", b"VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk\n"),
    ("about.txt", b"VERIDIAN-D1-FILE-CONTENT-1 fixed-layout block-backed VFS\n"),
    # The D3 stream contract is exactly 768 bytes, including the prefix.
    ("multisector.bin", (b"VERIDIAN-D1-FILE-CONTENT-2 " + bytes(range(256)) * 3)[:768]),
    # D2's fixed-length writable entry occupies exactly one sector.
    ("scratch.bin", (b"VERIDIAN-D2-SCRATCH-INIT " + b"\x00" * 512)[:512]),
    # Lane-20: the freestanding `run vfs:hellovfs` evidence payload --
    # an executable that was never in the initramfs, host-authored
    # into the volume's data region (read-only: WRITABLE_MASK stays
    # bit 3 / scratch.bin only).
    (hellovfs_elf.NAME, hellovfs_elf.build_elf()),
)


def build_image() -> bytes:
    image = bytearray(IMAGE_SIZE)
    image[:8] = MAGIC
    struct.pack_into("<II", image, 8, len(FILES), WRITABLE_MASK)
    next_lba = 1
    for index, (name, content) in enumerate(FILES):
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
    if TOTAL_SECTORS_OFFSET + 8 > SECTOR_SIZE:
        raise ValueError("D1 total_sectors field overruns the superblock")
    struct.pack_into("<Q", image, TOTAL_SECTORS_OFFSET, TOTAL_SECTORS)
    return bytes(image)


def main() -> None:
    parser = argparse.ArgumentParser(description="Build the deterministic Veridian D1 raw disk image")
    parser.add_argument("output", nargs="?", default="target/d1/storage-d1.img")
    args = parser.parse_args()
    output = Path(args.output)
    output.parent.mkdir(parents=True, exist_ok=True)
    image = build_image()
    output.write_bytes(image)
    digest = hashlib.sha256(image).hexdigest()
    print(f"path={output}")
    print(f"bytes={len(image)}")
    print(f"sha256={digest}")
    for name, content in FILES:
        print(f"file={name} bytes={len(content)} content_sha256={hashlib.sha256(content).hexdigest()}")


if __name__ == "__main__":
    main()
