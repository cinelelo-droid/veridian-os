# Reproducible ESP initramfs.tar build + hash pin — Lane 9

Date: 2026-12-09. Branch: `orch2/lane9-ci2`, from `d964dba47`. Host-side
only (no QEMU on this machine). The builder draft was preserved as WIP
`1affb6a8c`; this lane cherry-picked it, supplied the doc and pin it
referenced but did not contain, and proved the double-build below.
Build script + pin + this doc only; no boot-path code changed.

## 1. Artifact and builder

`tools/build-esp.sh` builds `EFI/veridian/initramfs.tar` (consumed by
the kernel ustar walker in `kernel/src/component/ustar.rs`) with
normalised archive metadata:

| Flag | Effect |
|---|---|
| `--format=ustar` | ustar magic at offset 257; no pax extended headers |
| `--sort=name` + explicit `LC_ALL=C sort` | member order fixed (GNU tar does not reorder an explicit file list) |
| `--mtime=@$SOURCE_DATE_EPOCH` (default 0) | fixed mtime for every member |
| `--owner=0 --group=0 --numeric-owner` | uid/gid 0, no uname/gname |
| `--mode=0644` | fixed mode bits |

The script builds twice from clean state: build 2 uses freshly copied
inputs (new mtimes) passed in reverse order, so metadata or ordering
leakage aborts the run. It prints `path`, `bytes`, `sha256`,
`sha256_build2`, `payload.<name>` digests, and the pinned environment
(`LC_ALL=C`, `TZ=UTC`, `SOURCE_DATE_EPOCH`, tar and rustc versions).

## 2. Canonical payloads

The pin covers the default `tools/run-phase4-virtio.sh` ESP set (debug
build, no `--with-virtio-driver`): `registry.elf`, `llm_agent.elf`,
`vision_agent.elf`, `dummy.safetensors`. The optional
`virtio_blk_driver.elf` is excluded: it is release-only and
feature-dependent (`storage-d1`), so it has no single canonical form
to pin. `BOOTX64.EFI`, `kernel.bin`, and `init.elf` are also out of
scope; this pin covers `initramfs.tar` only.

Payload build commands (run from the repo root, exactly as in
`tools/run-phase4-virtio.sh:build_disk`):

```sh
export RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
cargo build -p registry --target x86_64-unknown-none
cargo build --bin llm_agent --manifest-path llm_agent/Cargo.toml --target x86_64-unknown-none
cargo build --bin vision_agent --manifest-path vision_agent/Cargo.toml --target x86_64-unknown-none
python3 tools/generate_dummy.py   # writes target/dummy.safetensors
```

Stage the four files under their `.elf` names (plus
`dummy.safetensors`) in one directory, then run the builder.

## 3. Payload-generation evidence (same host, path, toolchain)

Each agent was rebuilt from clean (`cargo clean -p <agent> --target
x86_64-unknown-none`, then the §2 command) and compared byte-for-byte:

| Payload | Bytes | SHA-256 (both builds) |
|---|---|---|
| `registry.elf` | 4,483,792 | `2c74a35264c411dee628c81587a5e95a8b2eb066dda65dad936416afe1676407` |
| `llm_agent.elf` | 5,892,992 | `c1baec480a7e8db8b04bce12fdc50565da75007fbd8e3f3131a053dcc6cdf873` |
| `vision_agent.elf` | 5,266,736 | `7b5eea237aa74ad6232530eef8714e3c0ff3f466c059fb06effc1cc2f862ef47` |
| `dummy.safetensors` | 1,152 | `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526` |

`dummy.safetensors` was generated twice into separate directories;
`cmp` reports identical. Agent rebuilds: `cmp` identical for all
three. Honest ceiling: this proves generation reproducibility for
this checkout path, host, and pinned toolchain
(`rustc 1.100.0-nightly 5db7f4be8`). Rustc ELFs can embed source
paths, so cross-path or cross-host generation reproducibility is
not claimed; the pin detects such drift instead (§5).

## 4. Archive double-build evidence

Three external runs of the builder (each internally double-building)
over the §2 stage all produced the same archive:

```text
bytes=15656960
sha256=7c8f6dc001e7ef4ef665d211873e3b0a6431e0700eca3bba4241b02723f98827
reproducible=twice-byte-identical
```

Both archives `cmp`-identical. Extracting each archive and comparing
every member against the stage files gives `stage == run1 == run2`
for all four payloads, so payload bytes survive the archive verbatim
and only metadata was normalised. `tar -tvf` shows `0/0` owner,
mode `0644`, mtime at the epoch for every member. Archive size
15,656,960 bytes is within the 100MB disk limit; proof artifacts
were deleted after capture.

## 5. Pin and verify

`tools/esp-sha256.pin` records the archive `sha256` and `bytes`, one
`payload.<name>=` digest per payload, and the environment
(`source_date_epoch`, tar, rustc, host). Verify with:

```sh
tools/build-esp.sh --check-pin OUTPUT.tar STAGE_DIR
```

This rebuilds twice, then aborts on any archive or payload digest
mismatch against the pin. Observed: `pin=match (tools/esp-sha256.pin)`,
rc 0.

## 6. Relation to build-image.sh and the boot runners

`tools/build-image.sh` (Lane 9 Wave-9 D1 disk image) is on this base
and re-verified green beside this work (digest matches
`tools/image-sha256.pin`). The D1 image and the ESP tar are different
artifacts. A future `esp` step in `build-image.sh` should call
`tools/build-esp.sh` so the tar flags live in one place.

Closure (waves 5-12, Lane 6): the eight bare
`tar --format=ustar -cf` call sites in the boot runners
(`run-phase4-virtio.sh`, `run-iommu-kvm.sh`, `run-qemu-linux-kvm.sh`
×2 branches of one construction, `run-r02b-ilc-kvm.sh`,
`run-r02bi3a-kvm.sh`, `run-r02bi3af-kvm.sh`, `run-r02bi3ar2-kvm.sh`)
were all migrated to `tools/build-esp.sh`, preserving stage dir and
member lists; `tools/test_run_phase4_esp.sh` section 3 asserts zero
bare-tar sites remain in `tools/run-*.sh`. No migration work remains
in the runners.

Post-migration audit (wave 13, Lane 6 boot12): every other
tar/cpio/image construction in `tools/` was inventoried and pinned
by fixture section 6. The single bare `initramfs.tar` site left is
`tools/create-disk.ps1` (PowerShell/Windows `tar` from `target/`
with `$initramfsEntries` member sets): payload-identical in shape to
the migrated runners, but not migrated, because `build-esp.sh`
requires GNU tar flags (`--sort`/`--numeric-owner`/`--mode`), bash
and `sha256sum`, which the Windows PowerShell path does not
guarantee (its FAT ESP image is likewise a 64 MiB zero-filled
placeholder relying on QEMU `fat:rw:directory` mode, not an
`mkfs`/`mtools` construction). No `tools/` script constructs a cpio
archive; `run-qemu-linux-kvm.sh` only validates the Linux newc
payload read-only (magic `070701`). The D1 image
(`build-image.sh` + `build_d1_disk.py`) remains a separate,
already twice-built reproducible artifact.

## 7. Status

- IMPLEMENTED: yes (`tools/build-esp.sh`, `tools/esp-sha256.pin`, this doc).
- TESTED: yes — payload clean-rebuilds identical (§3); archive
  triple-run identical with payload extraction compared (§4);
  `--check-pin` match (§5).
- BOOTED: **unvalidated** (no QEMU on this machine; no boot run attempted).
