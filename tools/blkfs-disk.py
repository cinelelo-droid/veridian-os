#!/usr/bin/env python3
"""Place files (programs included) in the persistent `disk:` region of an image.

The region is what the `blkfs` domain mounts: sectors 8192..16384 of the 8 MiB
virtio-blk image, format of crates/blkfs-core (two CRC-protected table slots,
one fixed extent per file). Run it only while no QEMU uses the image.

  tools/blkfs-disk.py ls   IMG
  tools/blkfs-disk.py put  IMG FILE [NAME] [--exec]   NAME defaults to the file name
  tools/blkfs-disk.py get  IMG NAME OUT
  tools/blkfs-disk.py rm   IMG NAME
  tools/blkfs-disk.py format IMG [--files N]          erases the table

`put` formats a region that was never formatted, and refuses a damaged one.
`--exec` also checks what the system will accept from `run disk:NAME`: name
charset and length, file size, and an x86-64 static ELF.

In the system: `run disk:NAME [args]`, or just `NAME [args]`.
Exit codes: 0 ok, 1 refused (reason on stderr).
"""
import argparse
import os
import re
import struct
import sys
import time
import zlib

SECTOR = 512
REGION_LBA, REGION_SECTORS = 8192, 8192
MAGIC, VERSION = b"VBLKFS2\0", 1
HEADER, ENTRY, NAME_MAX = 40, 48, 32
FILES_DEFAULT, FILES_LIMIT = 16, 16
EXEC_MAX = 128 * 1024          # pm/src/disk_image.rs IMAGE_MAX
EXEC_NAME = re.compile(rb"[A-Za-z0-9_-][A-Za-z0-9_.-]{0,22}\Z")  # spawn_disk_file


class Refused(Exception):
    pass


def geometry(max_files):
    slot = -(-(HEADER + max_files * ENTRY) // SECTOR)
    return slot, (REGION_SECTORS - 2 * slot) // max_files


class Disk:
    def __init__(self, path):
        self.f = open(path, "r+b")
        need = (REGION_LBA + REGION_SECTORS) * SECTOR
        if os.fstat(self.f.fileno()).st_size < need:
            raise Refused(f"image smaller than {need} bytes: no disk: region")

    def read(self, lba, count):
        self.f.seek((REGION_LBA + lba) * SECTOR)
        return self.f.read(count * SECTOR)

    def write(self, lba, data):
        data += bytes(-len(data) % SECTOR)
        self.f.seek((REGION_LBA + lba) * SECTOR)
        self.f.write(data)
        self.f.flush()
        os.fsync(self.f.fileno())

    def decode(self, lba, slot):
        raw = self.read(lba, slot)
        if raw[:8] != MAGIC:
            return None
        ver, gen, total, files, ss, fs, crc = struct.unpack_from("<IQIIIII", raw, 8)
        if (ver != VERSION or ss != slot or total != REGION_SECTORS
                or not 1 <= files <= FILES_LIMIT or geometry(files) != (ss, fs)
                or zlib.crc32(raw[:36] + bytes(4) + raw[40:]) != crc):
            return None
        table = []
        for i in range(files):
            used, nl, length, fgen, name, mtime = struct.unpack_from(
                "<BBxxII32sI", raw, HEADER + i * ENTRY)
            table.append([name[:nl] if used else None, length, fgen, mtime])
        return gen, files, ss, fs, table

    def mount(self, format_blank=False):
        found, magic = [], False
        for slot in (1, 2):
            for which, lba in ((0, 0), (1, slot)):
                magic |= self.read(lba, 1)[:8] == MAGIC
                d = self.decode(lba, slot)
                if d:
                    found.append((d[0], which, d))
        if not found:
            if magic:
                raise Refused("the disk: region is damaged (no valid table); use `format` to erase it")
            if not format_blank:
                raise Refused("the disk: region was never formatted")
            return self.format(FILES_DEFAULT)
        self.gen, self.active, (_, self.files, self.ss, self.fs, self.table) = max(
            found, key=lambda t: t[0])

    def format(self, files):
        self.files, (self.ss, self.fs) = files, geometry(files)
        self.write(0, bytes(max(4, 2 * self.ss) * SECTOR))
        self.gen, self.active, self.table = 0, 1, [[None, 0, 0, 0] for _ in range(files)]
        self.commit()

    def commit(self):
        raw = bytearray(self.ss * SECTOR)
        struct.pack_into("<8sIQIIIII", raw, 0, MAGIC, VERSION, self.gen + 1,
                         REGION_SECTORS, self.files, self.ss, self.fs, 0)
        for i, (name, length, fgen, mtime) in enumerate(self.table):
            if name is not None:
                struct.pack_into("<BBxxII32sI", raw, HEADER + i * ENTRY,
                                 1, len(name), length, fgen, name, mtime)
        struct.pack_into("<I", raw, 36, zlib.crc32(raw))
        self.active ^= 1
        self.write(self.active * self.ss, bytes(raw))
        self.gen += 1

    def find(self, name):
        return next((i for i, e in enumerate(self.table) if e[0] == name), None)

    def data_lba(self, i):
        return 2 * self.ss + i * self.fs

    def put(self, name, data):
        if len(data) > self.fs * SECTOR:
            raise Refused(f"file too large: {len(data)} > {self.fs * SECTOR} bytes per file")
        i = self.find(name)
        if i is None:
            i = self.find(None)
            if i is None:
                raise Refused(f"too many files (table holds {self.files})")
            self.table[i][2] = (self.table[i][2] + 1) & 0xFFFFFFFF
        else:
            # Same order as the running system: never a table that describes
            # half-replaced data.
            self.table[i][1] = 0
            self.commit()
        self.write(self.data_lba(i), data)
        # Entry tail: modification time in Unix seconds (0 = unknown).
        self.table[i] = [name, len(data), self.table[i][2], int(time.time())]
        self.commit()


def check_name(name):
    raw = name.encode()
    if (not 1 <= len(raw) <= NAME_MAX or re.search(rb"[\x00-\x20/:\x7f-\xff]", raw)
            or raw == b".."):
        raise Refused(f"bad disk: name {name!r}")
    return raw


def check_exec(name, data):
    if not EXEC_NAME.match(name):
        raise Refused("program names are 1..23 bytes of [A-Za-z0-9_.-], not starting with '.'")
    if len(data) > EXEC_MAX:
        raise Refused(f"program too large: {len(data)} > {EXEC_MAX} bytes (strip it?)")
    if len(data) < 64 or data[:7] != b"\x7fELF\x02\x01\x01" or data[16:20] != b"\x02\0\x3e\0":
        raise Refused("not a static x86-64 ELF executable")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for cmd, args in (("ls", []), ("put", ["file"]), ("get", ["name", "out"]), ("rm", ["name"]), ("format", [])):
        p = sub.add_parser(cmd)
        p.add_argument("img")
        for a in args:
            p.add_argument(a)
        if cmd == "put":
            p.add_argument("name", nargs="?")
            p.add_argument("--exec", action="store_true", dest="is_exec")
        if cmd == "format":
            p.add_argument("--files", type=int, default=FILES_DEFAULT, choices=range(1, FILES_LIMIT + 1))
    a = ap.parse_args()
    d = Disk(a.img)
    if a.cmd == "format":
        d.format(a.files)
        return
    if a.cmd == "put":
        name = check_name(a.name or os.path.basename(a.file))
        with open(a.file, "rb") as f:
            data = f.read()
        if a.is_exec:
            check_exec(name, data)
        d.mount(format_blank=True)
        d.put(name, data)
        print(f"disk:{name.decode()} {len(data)} bytes")
        return
    d.mount()
    if a.cmd == "ls":
        for name, length, _, _ in d.table:
            if name is not None:
                print(f"{length:8d} {name.decode(errors='replace')}")
        print(f"{sum(e[0] is not None for e in d.table)}/{d.files} files, {d.fs * SECTOR} bytes max each")
        return
    i = d.find(check_name(a.name))
    if i is None:
        raise Refused(f"no such file: {a.name}")
    if a.cmd == "get":
        with open(a.out, "wb") as f:
            f.write(d.read(d.data_lba(i), d.fs)[:d.table[i][1]])
    else:
        d.table[i][:2] = [None, 0]
        d.commit()


if __name__ == "__main__":
    try:
        main()
    except (Refused, OSError) as e:
        sys.exit(f"blkfs-disk: {e}")
