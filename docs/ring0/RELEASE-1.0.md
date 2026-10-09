# VeridianOS RELEASE-1.0 — the release set, the input pins, and the honesty ruling (Phase 42.3)

**Status:** authored at Phase 42.3, integration branch
`hoplite/parion-f1e092d0`. The record the 42.3 row produces: what the
release ships, what it is pinned against, and exactly what "signed"
and "reproducible" mean here.

**Authority:** `PLAN-PHASE42.md` row 42.3 + rulings P42-R2 (the
"signed artefacts" honesty ruling) and P42-R5 (the release-set
definition), ratified at `0131c32`. The tool is `tools/release.sh`;
its lane evidence is the sidecar
`kernel/logs/solo-integration/r42-3-release.cmd.txt`.

## 1. The shipped artefact set (P42-R5, verbatim scope)

The TCG-bootable set `docs/QUICKSTART.md` documents, plus the two
recipe artefacts:

| artefact | built by | notes |
|---|---|---|
| `esp/EFI/BOOT/BOOTX64.EFI` | `cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release`, then the recipe's PE normalization: the COFF `TimeDateStamp`, the debug-directory entry's stamp, and the CodeView RSDS PDB GUID are zeroed on the shipped copy (rust-lld stamps them with the wall clock; the cargo-target artefact is left verbatim) | the UEFI bootloader |
| `esp/EFI/veridian/kernel.bin` | `cargo build -p veridian-kernel --target x86_64-unknown-none --release --features r02b-i1-logical-topology,pci-program,iommu-program-confirm`, then `llvm-objcopy -O binary` | the runner's pinned feature triple verbatim |
| `esp/EFI/veridian/init.elf` | `cargo build -p init --target x86_64-unknown-none --release --features blk-conf-profile` (+ init linker flags) | the pm-owner |
| `esp/EFI/veridian/initramfs.tar` | deterministic `ustar` over every non-init `manifest/userland.toml` member — the member list is `tools/manifest.py members` output verbatim, **never a script-local list**; member order = manifest declaration order (the runner's order), mtime/owner normalized so the tar is byte-reproducible | member bytes are the runner's staging bytes verbatim |
| `userland/<elf>` | one `cargo build -p <package> --target x86_64-unknown-none --release` per non-init member (member `features` applied), staged under the declared `elf` name | every member hashed individually — the manifest carries one line per member |
| `disks/d1.img` | `tools/build_d1_disk.py` — `--model-file assist_engine/fixtures/stories260k.gguf` iff the optional `assistant` member is in the profile | VRD1FS, deterministic construction |
| `vmm_smoke.elf` | `cargo build -p vmm_smoke --target x86_64-unknown-none --release` | the roadmap's "`vmm`" leg — the Ring-3 VMM persona is the only reproducible `vmm` artefact today; the production LDD `vmm` domain is a parked K deliverable |
| `linux-guest/bzImage` + `linux-guest/initramfs.cpio` | `tools/linux-guest/build.sh` — Buildroot `2026.08` (tarball sha256-pinned), `BR2_REPRODUCIBLE=y`, and the recipe's `.git` sentinel: Buildroot's `setlocalversion` would otherwise `git describe` up into the enclosing repo and bake `-g<commit>-dirty` into gcc's `--with-pkgversion` (vmlinux banner, `IKCFG` config.gz, busybox); the sentinel pins `BR2_VERSION_FULL` to the tarball's own `2026.08` — the source state stays pinned as `source_commit` | reproducible artefacts whose **runtime consumption is K-gated**; the recipe is kept test-infrastructure post-39.4 |
| `metadata/userland.toml` | exact byte snapshot of the selected composition consumed by the build | w25-release-pipeline packaging metadata; hashed alongside the payloads |

`tools/release.sh --no-assistant` drops the `assistant` member and
`model.gguf` — a manifest-flagged profile of the same release, not a
different release.

## 2. The input pins (host inputs — pinned, never shipped)

`MANIFEST.sha256` opens with a `#`-comment header pinning every input
the build consumed:

- `source_commit` / `source_tree_dirty` — the source tree state.
- `release_format=veridian-release-1` — the offline package contract.
- `composition_sha256` — the exact shipped composition snapshot.
- `model_sha256` — the model bytes copied before the build and staged in
  D1, or `none` for the no-assistant profile.
- `toolchain_channel` — `nightly-2026-09-02`, the
  `rust-toolchain.toml` pin verbatim, plus the file's own sha256.
- `rustc_version` — the compiler version string.
- `cargo_lock_sha256` — `Cargo.lock` by hash.
- `kernel_features` / `init_features` / `profile` — the build
  configuration the artefacts were built under.
- `qemu_version` — the QEMU version string the runner consumes.
- `ovmf_code` / `ovmf_vars` (or `ovmf_fd`) — path + sha256 of the OVMF
  blobs the runner's probe resolves.
- `buildroot` — version + tarball sha256 (the recipe's own pin) +
  `reproducible=BR2_REPRODUCIBLE`.
- `linux_guest_kernel` — the Buildroot-resolved kernel version.
- `host` — `uname -srm` of the build host.

OVMF, QEMU, and the host toolchain are **host-supplied inputs**: the
release cannot produce them, so they are pinned by hash/version in the
manifest header and never shipped (P42-R5 — "an artefact the release
cannot produce is an input, not an output").

## 3. The honesty ruling (P42-R2, verbatim)

> **The "signed artefacts" honesty ruling.** Without a key
> infrastructure, "signed" in the roadmap's sense is not attainable as
> a cryptographic signature — the honest floor ships and it is named:
> a **`MANIFEST.sha256` over every shipped artefact + reproducible-hash
> pinning** (the toolchain `rust-toolchain.toml`, `Cargo.lock`, the
> OVMF blob's sha256, the QEMU version string, the source tree's
> commit — all recorded as inputs in the manifest header).
> Verification = `tools/release.sh --verify` rebuild-from-inputs +
> manifest diff. Cryptographic signing (a real key, an identity, a
> trust path) is a **named bound** recorded in the boundary statement —
> the manifest is the artefact a future key signs; 1.0 does not claim
> a signature it cannot produce.

## 4. What "reproducible" means here

A manifest **byte-identical across two builds on the same pinned
toolchain** is what "reproducible" means at this project's scale
(P42-R2's named bound). `tools/release.sh --verify` performs that
proof: it rebuilds the entire set from the pinned inputs into
`<out>.verify/` — including a *clean* Buildroot rebuild of the
linux-guest pair (`buildroot-*/output` wiped — not an incremental
reuse) — regenerates the manifest, and diffs:

- **artefact lines** must be byte-identical — the reproducibility
  claim itself;
- **non-source input pins** must be identical (toolchain, Cargo.lock,
  OVMF, QEMU, Buildroot, feature set);
- `source_commit` / `source_tree_dirty` are **reported, not failed** —
  a verify re-run at a moved HEAD is still meaningful: the artefact
  bytes either reproduce or they don't. (This is the semantics 42-rev
  re-runs at merge HEAD.)

A failed comparison exits non-zero and names the changed artifact paths
and input-pin keys. Both trees' actual bytes and packaging are checked first.
A complete rebuild is retained at `<out>.verify/` even when comparison
reports drift. An incomplete rebuild preserves the prior completed rebuild.

Two artefact bytes would not be byte-reproducible without recipe
intervention, and both are named: `BOOTX64.EFI`'s PE timestamp fields
+ RSDS GUID (zeroed on the shipped copy — the PE CheckSum is already
zero in rust-lld output) and the Buildroot pkgversion walk-up (the
`.git` sentinel — see the artefact table). Everything else the release
ships is deterministic at the pinned inputs as emitted.

## 5. Named bounds

- **Cryptographic signing is a named bound.** No key infrastructure
  exists; `MANIFEST.sha256` is the artefact a future key signs. 1.0
  claims a sha256 manifest + rebuild verification, never a signature.
- **Same-toolchain scope.** Byte-identity is claimed across two builds
  on the same pinned toolchain and host; cross-host/cross-toolchain
  reproducibility is not claimed.
- **The linux-guest artefacts' *runtime* is K-gated** — the pair is a
  reproducible build artefact; booting the guest under the LDD is the
  parked 38-K-2 leg, never claimed here.
- **The `vmm` leg's production domain is parked K** — `vmm_smoke.elf`
  is the reproducible persona artefact (P42-R5); the LDD `vmm` domain
  is not a 1.0 artefact.
- **The `--no-assistant` profile** is a manifest-flagged profile of
  this release, not a second release.

## 6. Offline validation and publication (w25-release-pipeline)

`python3 tools/release_artifacts.py check <out> --json` validates a package
without Cargo, QEMU, host firmware, or network access. The standard-library
verifier rejects missing, unrecorded and symlinked shipped files; checks
every hash; derives the exact payload set from `metadata/userland.toml`;
checks tar declaration order, regular-file type, zero owner/mtime and
member bytes against `userland/`; checks normalized PE timestamp/GUID
fields; and checks D1 directory extents, fixed files, model hash and padding.
Private `cargo-target/` and `build-stage/` directories are excluded from
the shipped set. Hashes use GNU sha256sum-compatible filename escaping,
including spaces and backslashes. Flat ustar names up to 100 UTF-8 bytes
are supported; nested member paths and a noncanonical init recipe are
refused before compilation. The pinned compiler recipes above are unchanged.

`compare <reference> <rebuilt> --json` validates both packages and compares
their hash maps and all non-source input pins. Only the exact keys
`source_commit` and `source_tree_dirty` may differ; their change is reported.
Integrity checking provides no signature, provenance authentication, ELF
execution validation, or guest-boot evidence.

The release script freezes composition and model inputs before building.
An assistant build requires the model; `--no-assistant` requires the
composition to mark the assistant optional. Each invocation builds in a
fresh sibling temporary directory. A repository `flock` protects the shared
Linux-guest cache. Publication validates the new package and existing
destination, renames the previous directory to a backup, then renames the
completed staging directory into place. If the second rename fails, the
previous directory is restored. This is a rollback protocol, not a single
atomic exchange or power-loss guarantee; readers can observe a brief rename
gap. Temporary directories created by this invocation are cleaned on exit.

Only empty, absent, or valid `veridian-release-1` destinations are replaced.
An unknown nonempty directory or legacy bundle is preserved and refused;
create a new output for a legacy release. These changes extend packaging
metadata and host tooling; kernel ABI and the guest payload recipes remain
unchanged. Evidence for this extension is recorded in
`kernel/logs/solo-integration/w25-release-pipeline.cmd.txt`.
