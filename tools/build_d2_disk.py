#!/usr/bin/env python3
"""Deterministic VRD2FS v1 image builder (D2 persistent-storage phase).

Mirrors `crates/veridian-d2fs::mkfs` byte-for-byte — the
`python_mkfs_image_mounts` host test pins the parity by building an
image here and mounting it with the production backend.

Geometry (kernel/docs/phase7/D2-PERSISTENT-FS.md):
  LBA 0,1   superblock copies (identical, CRC32 over bytes 0..96)
  LBA 2..   inode table: inode_count x 128 B inodes (4 per sector)
  then      allocation bitmap, 1 bit per data block, exact cover
  then      journal (default 64 blocks)
  then      data region

Root directory = inode slot 1, empty. Deterministic: fixed default
uuid, zero-filled image; every run prints the image SHA-256 (and
per-file content hashes with --file).
"""
import argparse
import hashlib
import struct
import sys
from pathlib import Path

SECTOR = 512
INODE_SIZE = 128
MAGIC = b"VRD2FS\0\0"
FORMAT_VERSION = 1
DEFAULT_SIZE_MIB = 8
DEFAULT_INODES = 256
DEFAULT_JOURNAL = 64
DEFAULT_UUID = 0x325F4E4149524956  # "VIRIAN_2" little-endian


def crc32(data: bytes) -> int:
    crc = 0xFFFFFFFF
    for byte in data:
        crc ^= byte
        for _ in range(8):
            mask = -(crc & 1) & 0xFFFFFFFF
            crc = (crc >> 1) ^ (0xEDB88320 & mask)
    return crc ^ 0xFFFFFFFF


def build_superblock(sb: dict) -> bytes:
    img = bytearray(SECTOR)
    img[0:8] = MAGIC
    struct.pack_into("<I", img, 8, sb["format_version"])
    struct.pack_into("<I", img, 12, sb["block_bytes"])
    struct.pack_into("<Q", img, 16, sb["total_blocks"])
    struct.pack_into("<Q", img, 24, sb["inode_table_start"])
    struct.pack_into("<I", img, 32, sb["inode_count"])
    struct.pack_into("<Q", img, 40, sb["bitmap_start"])
    struct.pack_into("<Q", img, 48, sb["bitmap_blocks"])
    struct.pack_into("<Q", img, 56, sb["journal_start"])
    struct.pack_into("<Q", img, 64, sb["journal_blocks"])
    struct.pack_into("<Q", img, 72, sb["data_start"])
    struct.pack_into("<I", img, 80, sb["root_inode"])
    struct.pack_into("<I", img, 84, sb["flags"])
    struct.pack_into("<Q", img, 88, sb["fs_uuid"])
    struct.pack_into("<I", img, 96, crc32(bytes(img[:96])))
    return bytes(img)


def encode_root_inode() -> bytes:
    img = bytearray(INODE_SIZE)
    struct.pack_into("<I", img, 0, 1)  # ino (self)
    # generation 0, type at byte 8 = 2 (dir), link_count at 12 = 1
    img[8] = 2
    struct.pack_into("<I", img, 12, 1)
    struct.pack_into("<I", img, 112, crc32(bytes(img[:112])))
    return bytes(img)


def geometry(total_blocks: int, inode_count: int, journal_blocks: int) -> dict:
    inode_table_start = 2
    inode_table_blocks = (inode_count * INODE_SIZE + 511) // 512
    bitmap_start = inode_table_start + inode_table_blocks
    data_start_hint = bitmap_start + journal_blocks
    bitmap_needed = (total_blocks - data_start_hint + 7) // 8
    bitmap_blocks = (bitmap_needed + 511) // 512
    journal_start = bitmap_start + bitmap_blocks
    data_start = journal_start + journal_blocks
    return {
        "format_version": FORMAT_VERSION,
        "block_bytes": SECTOR,
        "total_blocks": total_blocks,
        "inode_table_start": inode_table_start,
        "inode_count": inode_count,
        "bitmap_start": bitmap_start,
        "bitmap_blocks": bitmap_blocks,
        "journal_start": journal_start,
        "journal_blocks": journal_blocks,
        "data_start": data_start,
        "root_inode": 1,
        "flags": 0,
        "fs_uuid": 0,  # filled by the caller
    }


def build_image(size_mib: int, inode_count: int, journal_blocks: int, fs_uuid: int) -> bytes:
    total_blocks = size_mib * 1024 * 1024 // SECTOR
    sb = geometry(total_blocks, inode_count, journal_blocks)
    sb["fs_uuid"] = fs_uuid
    if not sb["data_start"] < sb["total_blocks"]:
        raise SystemExit("geometry does not fit the requested image size")
    image = bytearray(total_blocks * SECTOR)
    # Root directory inode at slot 1 (bytes 128..256 of the first table
    # sector); everything else stays zero.
    table_sector = sb["inode_table_start"]
    root = encode_root_inode()
    image[table_sector * SECTOR + 128 : table_sector * SECTOR + 256] = root
    sb_img = build_superblock(sb)
    image[0:SECTOR] = sb_img
    image[SECTOR : 2 * SECTOR] = sb_img
    return bytes(image)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("output", type=Path, help="image path to write")
    ap.add_argument("--size-mib", type=int, default=DEFAULT_SIZE_MIB)
    ap.add_argument("--inodes", type=int, default=DEFAULT_INODES)
    ap.add_argument("--journal-blocks", type=int, default=DEFAULT_JOURNAL)
    ap.add_argument(
        "--seed",
        type=lambda s: int(s, 0),
        default=DEFAULT_UUID,
        help="fs uuid (default: the deterministic D2 uuid)",
    )
    args = ap.parse_args()
    image = build_image(args.size_mib, args.inodes, args.journal_blocks, args.seed)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_bytes(image)
    print(f"D2 image: {args.output}")
    print(f"  size={len(image)} bytes ({args.size_mib} MiB) blocks={len(image)//SECTOR}")
    print(f"  image sha256={hashlib.sha256(image).hexdigest()}")
    print(f"  fs_uuid=0x{args.seed:016x} inodes={args.inodes} journal={args.journal_blocks}")


if __name__ == "__main__":
    main()
