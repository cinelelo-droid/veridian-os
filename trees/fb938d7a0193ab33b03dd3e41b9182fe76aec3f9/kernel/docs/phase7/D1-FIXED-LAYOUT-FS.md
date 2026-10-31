# D1 fixed-layout block filesystem

Status: ratified for the Phase 7.5 D1 evidence image.

This deliberately small, read-only format proves that the userspace storage path obtains VFS data from real virtio-blk requests. It is not a POSIX filesystem and is not an on-disk ABI commitment beyond D1.

## Image geometry

- Raw image size: 8 MiB.
- Logical sector size: 512 bytes.
- LBA 0: superblock and complete root directory.
- LBA 1 onward: contiguous, sector-aligned file contents.
- All integers are little-endian.

## LBA 0

| Offset | Size | Field |
|---:|---:|---|
| 0 | 8 | Magic `VRD1FS\0\0` |
| 8 | 4 | Entry count, at most 6 |
| 12 | 4 | Reserved, must be zero |
| 16 | 480 | Six 80-byte directory-entry slots |
| 496 | 16 | Reserved, must be zero |

Each directory entry is:

| Offset | Size | Field |
|---:|---:|---|
| 0 | 64 | Non-empty ASCII basename, NUL-terminated and NUL-padded |
| 64 | 8 | First content LBA |
| 72 | 8 | Exact byte length |

Unused entry slots are all zero. Names contain no slash; clients may open either `name` or `/name`. Files occupy `ceil(byte_len / 512)` sectors and may not overlap LBA 0 or the image boundary.

## Canonical fixture

`tools/build_d1_disk.py` deterministically creates the canonical image with `hello.txt`, `about.txt`, and a multi-sector fixture. Every run prints the image SHA-256 and the content SHA-256 for each file. The D1 boot gate reads `hello.txt` and requires the exact marker:

```text
[D1] VFS read "hello.txt" = VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk
```
