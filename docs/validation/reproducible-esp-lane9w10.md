# Reproducible ESP initramfs.tar build + hash pin — Lane 9

Date: 2026-12-09. Branch: `orch2/lane9-ci2`, from `d964dba47`. Host-side
only (no QEMU on this machine). The builder draft was preserved as WIP
`1affb6a8c`; this lane cherry-picked it, supplied the doc and pin it
referenced but did not contain, and proved the double-build below.
Build script + pin + this doc only; no boot-path code changed.

> **Wave-21 refresh (Lane 1 `orch2/lane1-shell20`, base `320fff5a0`):**
> §§2–4 current-state tables and commands updated to the current
> `tools/esp-sha256.pin` (archive `fbf0f048…`, `bytes=15677440`).
> The original wave-10 §3/§4 evidence is superseded as current state
> (see the §3 superseded note; full original values remain in git
> history at `c55464af8`). §6 waves 5–13 closure paragraphs are a
> dated record and are left unchanged.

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

Payload build commands (canonical main path — run from
`/home/leonardo/veridian-os`, not from a `wt/` worktree; see the
path-binding caveat in §3):

```sh
cd /home/leonardo/veridian-os
export CARGO_TARGET_DIR=/home/leonardo/veridian-os/target
export RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
cargo build -p registry --target x86_64-unknown-none
cargo build --bin llm_agent --manifest-path llm_agent/Cargo.toml --target x86_64-unknown-none
cargo build --bin vision_agent --manifest-path vision_agent/Cargo.toml --target x86_64-unknown-none
python3 tools/generate_dummy.py   # writes target/dummy.safetensors
```

At tip, `tools/run-phase4-virtio.sh:build_disk` (lines 143–150,
plus `generate_dummy.py` at line 165) performs exactly these four payload builds wrapped as
`with_rustflags "-C link-arg=-Tagent.ld …" cargo build … "${release_args[@]}"`;
in the default mode (`build_mode="debug"`, line 8) `release_args`
is empty, so the exported form above is equivalent. The runner
stages with `local target_dir="$cargo_target/x86_64-unknown-none/${build_mode}"`
and `local stage="${run_root:-target-phase4}/build-stage"`, copies
`"${target_dir}/registry"` to `"$stage/registry.elf"` (likewise
`llm_agent`, `vision_agent`), takes `dummy.safetensors` from
`target/dummy.safetensors` (fallback `"$cargo_target/dummy.safetensors"`;
at the canonical path both are
`/home/leonardo/veridian-os/target/dummy.safetensors`), sets
`tar_entries=(registry.elf llm_agent.elf vision_agent.elf dummy.safetensors)`,
and calls
`tools/build-esp.sh "$stage/initramfs.tar" "$stage" "${tar_entries[@]}"`.
Expanded for the default debug/no-`--run-root` case:

```sh
mkdir -p target-phase4/build-stage
cp "${CARGO_TARGET_DIR}/x86_64-unknown-none/debug/registry" target-phase4/build-stage/registry.elf
cp "${CARGO_TARGET_DIR}/x86_64-unknown-none/debug/llm_agent" target-phase4/build-stage/llm_agent.elf
cp "${CARGO_TARGET_DIR}/x86_64-unknown-none/debug/vision_agent" target-phase4/build-stage/vision_agent.elf
cp target/dummy.safetensors target-phase4/build-stage/dummy.safetensors
tools/build-esp.sh target-phase4/build-stage/initramfs.tar target-phase4/build-stage registry.elf llm_agent.elf vision_agent.elf dummy.safetensors
```

## 3. Payload-generation evidence (same host, path, toolchain)

> **Superseded (wave-10 original, not current state):** the original
> §3 table (registry `2c74a352…` 4483792 B, llm_agent `c1baec48…`
> 5892992 B, vision_agent `7b5eea23…` 5266736 B; archive
> `7c8f6dc0…` 15656960 B in §4) described the `c55464af8` pin and
> is superseded by the current pin below. Full original values
> remain in git history; do not use them to verify the current pin.

Current-state table — must match `tools/esp-sha256.pin`
byte-for-byte. Sizes and digests below were recomputed in the
wave-21 refresh from the staged payloads in the shared target
(`/home/leonardo/veridian-os/target/x86_64-unknown-none/debug/registry`,
`…/llm_agent`, `…/vision_agent`, and
`/home/leonardo/veridian-os/target/dummy.safetensors`); the
current pin itself was produced by the wave-19 rebuild
(`754feab3a`, two clean rebuild cycles byte-identical at the
canonical path, `--check-pin` match). The wave-10 method was:
each agent rebuilt from clean (`cargo clean -p <agent> --target
x86_64-unknown-none`, then the §2 command) and compared
byte-for-byte.

| Payload | Bytes | SHA-256 (pin / staged shared target) |
|---|---|---|
| `registry.elf` | 4491552 | `4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca` |
| `llm_agent.elf` | 5903608 | `78e4d0607de50f1cfe0fdad864204d7f9f3c71e617b99010b301c50db68e2771` |
| `vision_agent.elf` | 5270408 | `d09cfc8118b12a7598f9f5b4c752251a4278a61404aee5ee17ff7df6bbeef7ec` |
| `dummy.safetensors` | 1152 | `155b2f7b4f186beeb552c793d4006a14e58ed5c2ff479895c65898074fdd2526` |

`dummy.safetensors` is unchanged from the wave-10 pin. Honest
ceiling (path-binding caveat, preserved): this proves generation
reproducibility only for the canonical checkout path
`/home/leonardo/veridian-os`, this host, and the pinned toolchain
(`rustc 1.100.0-nightly 5db7f4be8`). Rustc ELFs embed source
paths, so payloads built in a `wt/` worktree or any other path
will differ; cross-path or cross-host generation reproducibility
is not claimed. The pin detects such drift instead (§5).

## 4. Archive double-build evidence

Current pin (`tools/esp-sha256.pin` at `320fff5a0`): the wave-19
rebuild (`754feab3a`) produced this archive with `--check-pin`
match, and the wave-21 refresh re-ran
`tools/build-esp.sh --check-pin OUTPUT.tar STAGE_DIR registry.elf llm_agent.elf vision_agent.elf dummy.safetensors`
over copies of the §3 staged shared-target payloads (in `/tmp`,
deleted after capture). The builder's internal double-build
produced:

```text
bytes=15677440
sha256=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8
sha256_build2=fbf0f0486647888943bedf7fe33186fe439382a5885785bb9d6c71a4ece95ff8
reproducible=twice-byte-identical
pin=match (tools/esp-sha256.pin)
```

Both builds `cmp`-identical (`sha256 == sha256_build2`).
Extracting the archive and comparing every member against the
stage files gives `stage == extracted` (`cmp` identical) for all
four payloads, so payload bytes survive the archive verbatim
and only metadata was normalised. `tar -tvf` shows `0/0` owner,
mode `0644` (`-rw-r--r--`), mtime at the epoch
(`1970-01-01 01:00`) for every member. Archive size 15677440
bytes (15,677,440) is within the 100MB disk limit; proof
artifacts were deleted after capture. The wave-10 triple-run
evidence for the superseded archive (`7c8f6dc0…`, 15656960 B)
is preserved in git history at `c55464af8` (see §3 note).

## 5. Pin and verify

`tools/esp-sha256.pin` records the archive `sha256` and `bytes`, one
`payload.<name>=` digest per payload, and the environment
(`source_date_epoch`, tar, rustc, host). Verify with:

```sh
tools/build-esp.sh --check-pin OUTPUT.tar STAGE_DIR registry.elf llm_agent.elf vision_agent.elf dummy.safetensors
```

This rebuilds twice, then aborts on any archive or payload digest
mismatch against the pin. Observed: `pin=match (tools/esp-sha256.pin)`,
rc 0.

## 6. Relation to build-image.sh and the boot runners

> Historical record (waves 5–13): unchanged by the wave-21 refresh;
> not current-state evidence for the §3/§4 pin.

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
- TESTED: yes — staged shared-target payloads hash to the §3
  table/pin and the wave-19 pin rebuild was byte-identical over
  two clean cycles at the canonical path (§3); archive
  `--check-pin` double-build identical (`fbf0f048…`, 15677440 B)
  with payload extraction `cmp`-compared (§4); `--check-pin`
  match, rc 0 (§5). TESTED at most; no boot claim.
- BOOTED: **unvalidated** (no QEMU on this machine; no boot run attempted).
