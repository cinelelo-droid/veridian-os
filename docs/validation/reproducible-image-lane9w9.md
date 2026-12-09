# Reproducible bootable image build + hash pin — Lane 9 Wave-9

Date: 2026-12-09. Branch: `orch/lane9-repro`. Host-side only (no QEMU on
this machine: `command -v qemu-system-x86_64` is empty). No kernel/init
production code, syscall/ABI files, or slot gate touched: build script +
pin file + this doc only. Image contents unchanged.

## 1. Existing bootable-image build path (as found on `origin/solo-integration`)

- **Canonical deterministic image:** `tools/build_d1_disk.py` → 8 MiB raw
  disk image (`target/d1/storage-d1.img`): magic `VRD1FS\0\0`, LBA 0
  superblock + 6×80-byte directory slots, contiguous sector-aligned contents
  (`hello.txt`, `about.txt`, `multisector.bin`). Ratified by
  `docs/ring0/decisions/ADR-0006-D1-FIXED-LAYOUT-BLOCK-FS.md` and specified
  in `kernel/docs/phase7/D1-FIXED-LAYOUT-FS.md`.
- **Bootloader build:** `cargo build -p veridian-bootloader --target
  x86_64-unknown-uefi` (see `tools/run-phase4-virtio.sh:build_disk` and
  `tools/create-disk.ps1` steps 1–2). Produces `BOOTX64.EFI`.
- **Disk layout at boot:** QEMU consumes an ESP *directory* via
  `-drive format=raw,file=fat:rw:$ESP_DIR` (with
  `EFI/BOOT/BOOTX64.EFI`, `EFI/veridian/{kernel.bin,init.elf,initramfs.tar}`)
  plus the D1 raw image as a virtio-blk backend
  (`-drive file=$BLK_DISK,if=none,id=testdrv,format=raw`
  `-device virtio-blk-pci,drive=testdrv,...`). `tools/create-disk.ps1`
  (Windows-only) does not emit a byte-pinned file image — it writes zeros
  and defers to QEMU fat-directory mode.
- **This lane pins the D1 raw image**, the only bootable-image artifact in
  the repo that exists as a byte-exact file built host-side.

## 2. Nondeterminism audit (every source considered, fix recorded)

| Source | Finding in `tools/build_d1_disk.py` | Fix |
|---|---|---|
| Timestamps (mtime, FAT dates, tar headers) | None: image is a zero-initialised `bytearray` with only magic, counters, and content bytes packed in | No code change needed; wrapper pins `TZ=UTC`, `SOURCE_DATE_EPOCH=0` as hermetic belt-and-braces |
| File ordering | None: `FILES` is a fixed tuple, entries packed at fixed offsets | No change |
| UUIDs / random GUIDs | None: no UUID, no `random`/`uuid`/`os.urandom` anywhere in the builder | No change |
| Absolute paths / usernames | None: builder takes only the output path argv and embeds zero path bytes | No change |
| Locale / float formatting | None: `struct.pack` little-endian integers only; no locale-dependent formatting | Wrapper pins `LC_ALL=C` anyway |
| Hash-seed / dict order | None: no dict iteration, no `hash()`; verified with `PYTHONHASHSEED=random` | Wrapper pins `PYTHONHASHSEED=0`, `PYTHONNOUSERSITE=1` |
| Toolchain variance | Builder is pure Python 3 stdlib; output is rustc-independent | Environment still recorded in the pin file |

Proven env-independent: builds under `TZ=Pacific/Kiritimati`,
`SOURCE_DATE_EPOCH=9999999999`, and `LC_ALL=tr_TR.UTF-8` all hash to the
same digest (see §4).

**Explicitly out of scope (honest non-pins):** the full UEFI ESP path is
NOT byte-pinned — GNU `tar` embeds mtime/uid/gid in `initramfs.tar`
(`tools/run-phase4-virtio.sh` calls bare `tar --format=ustar -cf`),
`tools/generate_dummy.py` output depends on the nurturing Python, and rustc
artifact builds embed paths. Normalising those would change boot inputs, so
per lane rules they are documented here, not fudged.

## 3. Reproduce

```sh
tools/build-image.sh [output]   # default: target/d1/storage-d1.img
```

The script removes prior outputs (clean state), pins the environment,
builds, rebuilds to a temp file, aborts on any digest mismatch, and prints
`path`, `bytes`, `sha256`, `reproducible=twice-byte-identical`, plus the
exact `python`/`rustc`/`host`/`source_date_epoch`.

## 4. Double-build evidence (clean state, this machine)

- Build A (`tools/build_d1_disk.py /tmp/lane9w9-a.img`):
  `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`
- Build B (`tools/build_d1_disk.py /tmp/lane9w9-b.img`):
  `e4af856c7bfdc38f81c8b18be8187db9888c33d1199a84aa0f07fadc668a5f4a`
  (`cmp`: byte-identical)
- `tools/build-image.sh` run 1 → same digest, `reproducible=twice-byte-identical`
- `tools/build-image.sh` run 2 (after `rm -f target/d1/storage-d1.img`) →
  same digest, `reproducible=twice-byte-identical`
- Matches the ADR-0006 expected hash `e4af85…5f4a`: no drift since ratification.

Build environment: `Python 3.12.3`, `rustc 1.100.0-nightly (5db7f4be8
2026-09-01)`, host `x86_64-unknown-linux-gnu`, Ubuntu 7.0.0-43-generic
x86_64. Expected pin: `tools/image-sha256.pin`.

## 5. QEMU boot command that will consume this image (command line only)

Verified by reading `tools/run-phase4-virtio.sh` (build at `build_disk`,
QEMU argv at `qemu_args`, OVMF lookup at `find_ovmf_args`); no flags
invented. QEMU is not installed here, so this is UNVALIDATED BY BOOT.
Produce the inputs first (requires the cross targets + OVMF, unavailable
here beyond the image itself):

```sh
tools/run-phase4-virtio.sh --storage-d1 --run-root <DIR> [--accel tcg]
```

which builds the kernel with features `pci-program,iommu-program,storage-d1`,
writes the D1 image to `<DIR>/disks/test_blk.img`, stages the ESP dir at
`<DIR>/esp`, and then runs the equivalent of:

```sh
qemu-system-x86_64 \
  -accel kvm -cpu host,migratable=off -machine q35 -m 256M -smp 1 \
  -serial stdio -no-reboot -no-shutdown \
  -drive format=raw,file=fat:rw:<DIR>/esp \
  -device intel-iommu,dma-translation=on \
  -drive file=<DIR>/disks/test_blk.img,if=none,id=testdrv,format=raw \
  -device virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=<DIR>/ovmf/OVMF_VARS-phase4.fd \
  -display none
```

Notes read from the script (not invented): without KVM use `--accel tcg`
(CPU becomes `max`); `--iommu none` drops the `intel-iommu` device and the
`iommu_platform=on` property; OVMF code/vars fall back through
`/usr/share/OVMF/OVMF_CODE{,_4M}.fd`, `OVMF_VARS{,_4M}.fd`, then `-bios
/usr/share/ovmf/OVMF.fd | /usr/share/qemu/OVMF.fd | target/ovmf/OVMF.fd`.
The D1 boot gate then requires `[D1] VFS read "hello.txt" =
VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk` on the serial log.

## 6. Status

- IMPLEMENTED: yes (`tools/build-image.sh`, `tools/image-sha256.pin`, this doc).
- BUILT: yes — image built 4× from clean state (2× direct, 2× via wrapper).
- TESTED: yes — byte-identical digests asserted by the script on every run.
- BOOTED: **unvalidated** (no QEMU on this machine; no boot run attempted).
