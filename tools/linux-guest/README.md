# tools/linux-guest — the LDD guest image recipe

Phase 38.6, DQ-38-5(a) ratified (**Buildroot** — discharging DQ-LDD-4's
"decide at 38 entry" and DQ-31-8's carry to the first K-capable phase).
This is the adoption-bridge layer per ARCH-DECISION-3: a stock upstream
Linux guest that lives inside the `vmm` driver domain and re-publishes
the devices it drives over the frozen VB1 wire. It is **build tooling** —
it contains **zero in-kernel device models**; the Phase-7-era in-kernel
Linux-smoke models (`hypervisor-linux-smoke`, `linux-guest-*`,
`guest-control`) stay untouched and their Phase-39 removal boundary
stays clean. The kernel gains nothing for this recipe.

## What it produces

| output | what |
|---|---|
| `target/linux-guest/bzImage` | guest kernel — Buildroot-pinned `linux 7.1.13` (2026.08 `LATEST`), x86_64 defconfig + `linux.fragment`; built-in fallback cmdline `console=tty0 console=ttyS0 console=hvc0` (loader cmdline is appended, not overridden) |
| `target/linux-guest/initramfs.cpio` | uncompressed `newc` rootfs — busybox (static, uClibc) + the `/init` LDD persona + `usr/bin/vsock-probe` |

Consumed verbatim by `tools/run-qemu-linux-kvm.sh --linux-guest-smoke
--linux-kernel-path target/linux-guest/bzImage
--linux-initramfs-path target/linux-guest/initramfs.cpio` — the
expected-outputs shape `kernel/logs/r37-k/NOTES.md` and
`kernel/logs/r38-k/NOTES.md` name. That consumer mode was retired by
Phase 39.4's in-kernel device-model removal; this recipe is kept
test-infrastructure and the record is kept verbatim, never re-run.

## The guest image's device set (R-LDD-3's allowed list, all built-in)

| device | driver | guest-visible as | consumed by leg |
|---|---|---|---|
| virtio-console `0x1043` | `virtio_console` | `hvc0` console → `[VMM][hvc0]` host sink | 31-K1 (banner arrives via hvc0) |
| virtio-vsock `0x1053` | `virtio_vsock` | `AF_VSOCK`, guest CID 3 → host CID 2 :1024 | 31-K2/K3 (VB1 transport) |
| virtio-blk-pci `00:03.0` | `virtio_blk` | `/dev/vda` | 33-K2 (blk export chain) |
| e1000e `00:02.0` | `e1000e` (built-in — the `modprobe` step is a no-op over a bound driver) | `eth0` | 33-K1 (stock probe on INTx) |
| virtio-net class | `virtio_net` | `ethN` | 34-K1 / N1 (AD3 named set) |
| virtio-gpu-pci `4.0` | `virtio_gpu` + `fbcon` | `fb0` framebuffer console | 38-K-1 (display leg) |
| virtio-keyboard/tablet `5.0`/`6.0` | `virtio_input` | `/dev/input/event*` | 38-K-1 (input leg) |

## What's actually packaged (honest record)

- **busybox** — the whole userland core (static uClibc, no loader).
- **`/init`** (`rootfs-overlay/init`) — mounts devtmpfs/proc/sysfs,
  banners `veridian-ldd guest: /init reached (tools/linux-guest r38-6)`
  on the consoles, then `/bin/sh` on the primary console. The
  Buildroot inittab/getty persona stays installed: `init=/sbin/init`
  on the guest cmdline boots the login path instead — the apps-layer
  "terminal of the user's choice" entry point the roadmap's 38.5 names.
- **`usr/bin/vsock-probe`** (`src/vsock-probe.c`, compiled `-static` by
  the post-build hook with the recipe's own cross toolchain) — the
  probe the K legs name: `vsock-probe --peer-cid 2 --peer-port 1024
  --expect-connect [--expect-reply]` emits `[VSOCK-PROBE]`
  socket/connect/tx/rx/done markers.
- **`vbridge` — ABSENT, recorded not staged.** ARCH-DECISION-3 R-LDD-3
  names `vbridge` the only project-authored guest code (the daemon
  exporting functions over the VB1 wire, frozen at R0.12 in
  `shared/src/vbridge_contract.rs`). No standalone guest crate/binary
  exists in the tree today — what exists is the contract consts file
  and `vmm_smoke`'s host-side vb1 model. When a guest crate lands, a
  prebuilt static binary drops in via `VBRIDGE_ELF=/path/to/vbridge
  tools/linux-guest/build.sh` and the post-build hook stages it as
  `usr/bin/vbridge` verbatim. Until then every leg record names the
  daemon absent — never a substituted stub.

## Prerequisites (host)

curl/tar/sha256sum, gcc/g++/make, bison, flex, bc, rsync, cpio, perl,
unzip, file, python3; network reach to `buildroot.org` (the pinned
tarball + Buildroot's package downloads — `FORCE_CHECK_HASHES` on, and
the tarball's sha256 is checked against the pin in `build.sh`).

## Invocation

```bash
tools/linux-guest/build.sh                 # fetch + configure + build (~30-60 min)
tools/linux-guest/build.sh --fetch-only    # tarball fetch + sha256 + extract
tools/linux-guest/build.sh --configured-only  # defconfig applied, compile skipped
tools/linux-guest/build.sh --timeout 1800  # bounded make; partial tree kept, checkpoint reported
tools/linux-guest/build.sh --jobs 8
```

`build.sh` stages the recipe into the Buildroot tree as
`configs/veridian_ldd_defconfig` + `board/veridian-ldd/`
(`linux.fragment`, `post-build.sh`, `rootfs-overlay/`, `src/`), runs
`make veridian_ldd_defconfig`, builds, then validates the outputs with
the same `HdrS`/`070701` checks the runner applies and prints the
expected-outputs record verbatim.

## Boundary

**The image building on a host is evidence-of-recipe (H). The guest
booting under the LDD is K — 38-K-2, recorded run-ready in
`kernel/logs/r38-k/NOTES.md`, never claimed from this box** (no KVM,
TCG lacks `nrip-save`/`invtsc` — DQ-29-1's answer; R-LDD-9 evidence
classes bind). If the Buildroot fetch is unreachable, the honest
record is "recipe complete, build K-parked on fetch" — never a
fabricated artifact. The bare-metal campaign's additions (`amdgpu`,
xHCI-class drivers for the RX 7600 leg) are declared when that leg's
provisioning resolves — they are not in this recipe's pinned set.
