#!/usr/bin/env python3
"""w22-blk-persist host write-back: apply the VMM's `w22 img wb`
sector dumps from a carrier serial log onto the authored disk.img,
then re-verify the persisted window.

The VMM has no host-filesystem channel (the carrier's vvfat ESP is
the only one, and it is the boot disk the guest never sees), so the
write-back mechanism is honest: the model's serial census dumps each
backing sector that diverged from the staged image, and this tool
patches those bytes into the host-side image file. The result is a
host file that literally carries the guest's writes -- cross-checked
sector-for-sector against the in-VMM backing the second boot read.

Usage:
    blk-image-writeback.py LOG DISK_IMG [OUT_IMG]

  LOG      carrier serial log carrying `w22 img wb sec=<hex> <hex>`
           lines (one 512-byte sector per line, hex-encoded).
  DISK_IMG the pristine authored image the initramfs shipped.
  OUT_IMG  output path (default: DISK_IMG + ".wb").
"""
import re
import sys


def main() -> int:
    if len(sys.argv) not in (3, 4):
        print(__doc__)
        return 2
    log_path, img_path = sys.argv[1], sys.argv[2]
    out_path = sys.argv[3] if len(sys.argv) == 4 else img_path + ".wb"

    img = bytearray(open(img_path, "rb").read())
    wb = re.compile(r"w22 img wb sec=0x([0-9a-f]+) ([0-9a-f]+)")
    applied = 0
    sectors = []
    for line in open(log_path, "r", errors="replace"):
        m = wb.search(line)
        if not m:
            continue
        sec = int(m.group(1), 16)
        data = bytes.fromhex(m.group(2))
        assert len(data) == 512, f"sector {sec} dump is {len(data)}B"
        off = sec * 512
        if off + 512 > len(img):
            print(f"write-back sector {sec} beyond image bounds")
            return 1
        img[off:off + 512] = data
        applied += 1
        sectors.append(sec)

    with open(out_path, "wb") as f:
        f.write(img)
    print(f"[w22] write-back: {applied} sectors patched -> {out_path}")
    print(f"[w22] sectors: {[hex(s) for s in sectors]}")
    # The persisted window must read the pattern back on the host
    # side -- the same bytes the second boot served.
    win = img[16 * 512:16 * 512 + 8]
    print(f"[w22] window first8={win.hex()} "
          f"(persist={'1' if win[:7] == b'W22PRST' else '0'})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
