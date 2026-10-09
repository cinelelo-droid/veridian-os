#!/usr/bin/env bash
# release.sh — Phase 42.3 release engineering: the P42-R5 release set +
# the P42-R2 "signed artefacts" honesty floor, in one script.
#
# WHAT IT BUILDS (P42-R5 verbatim): the TCG-bootable set
# docs/QUICKSTART.md documents —
#   bootloader (x86_64-unknown-uefi) + kernel + init
#   (x86_64-unknown-none, the run-userland-tcg.sh feature pins) +
#   every manifest/userland.toml member (the tar member list is
#   `tools/manifest.py members` output, NEVER a script-local list) +
#   the D1 VRD1FS disk image (tools/build_d1_disk.py; model.gguf
#   stages iff the optional `assistant` member is in the profile) +
#   the ESP layout the runner builds
# — plus the recipe artefacts: tools/linux-guest outputs
#   (bzImage + initramfs.cpio — reproducible artefacts whose runtime
#   consumption is K-gated; the recipe is kept test-infrastructure
#   post-39.4) and vmm_smoke.elf (the roadmap's "vmm" leg — the
#   Ring-3 VMM persona is the only reproducible vmm artefact today;
#   the production LDD vmm domain is a parked K deliverable).
#
# WHAT IT EMITS: <out>/MANIFEST.sha256 — sha256sum-format over EVERY
# shipped artefact, under an input-pins header (P42-R2): the
# rust-toolchain.toml pin verbatim, Cargo.lock's sha256, the OVMF blob
# sha256 the build consumed, the QEMU version string, the source
# commit. Host-supplied inputs (OVMF firmware, the QEMU binary, the
# host toolchain) are pinned by hash/version, NEVER shipped.
#
# --verify (DQ-42-3(a)): rebuilds from the pinned inputs into
# <out>.verify and diffs the manifest — verify IS the reproducibility
# proof. "Reproducible" here = byte-identical across two builds on the
# same pinned toolchain. The linux-guest leg is a CLEAN rebuild
# (buildroot output/ wiped) — the expensive honest check.
#
# Honest bound (P42-R2): no key infrastructure exists; cryptographic
# signing is a named bound recorded in docs/ring0/RELEASE-1.0.md —
# the manifest is the artefact a future key signs.
set -euo pipefail

invocation_dir="$PWD"
project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$project_root"

# tools/linux-guest/build.sh documents the same escape: the session's
# BASH_ENV breaks comment-only recipe lines under `make`'s bash -c.
unset BASH_ENV || true

out_dir="target/release-1.0"
manifest_path="${USERLAND_MANIFEST-$project_root/manifest/userland.toml}"
verify=0
with_assistant=1
jobs="$(nproc)"

usage() {
    cat <<'USAGE'
Usage:
  tools/release.sh [options]

Options:
  --manifest PATH    Composition manifest; overrides USERLAND_MANIFEST.
                     Relative paths use the caller directory; the default
                     is this repository's manifest/userland.toml.
  --verify           Rebuild the release set from the pinned inputs
                     into <out>.verify/ and diff MANIFEST.sha256 —
                     byte-identical artefacts = the reproducibility
                     proof. Requires a completed build in <out>.
  --out DIR          Release output root (default: target/release-1.0).
                     With --verify, DIR names the EXISTING release to
                     verify; the rebuild lands in DIR.verify/.
  --no-assistant     Manifest-flagged profile: drop the optional
                     `assistant` member + model.gguf (the runner's
                     --no-assistant shape — a profile, not a release).
  --jobs N           Parallelism for the linux-guest Buildroot leg
                     (default: nproc).
  -h | --help        this text

Outputs (under <out>):
  esp/EFI/BOOT/BOOTX64.EFI      bootloader (x86_64-unknown-uefi)
  esp/EFI/veridian/kernel.bin   kernel (objcopy -O binary)
  esp/EFI/veridian/init.elf     init (blk-conf-profile)
  esp/EFI/veridian/initramfs.tar  every non-init manifest member
                                (ustar; mtime/owner normalized for
                                byte-reproducibility — member bytes are
                                the runner's staging bytes verbatim)
  userland/<elf>                every non-init member ELF, individually
  disks/d1.img                  the D1 VRD1FS disk (+ model.gguf when
                                the assistant member is staged)
  vmm_smoke.elf                 the Ring-3 VMM persona ("vmm" leg)
  linux-guest/bzImage           tools/linux-guest recipe output
  linux-guest/initramfs.cpio    tools/linux-guest recipe output
  metadata/userland.toml       exact composition snapshot consumed
  MANIFEST.sha256               sha256 over every artefact + input pins
USAGE
}

log() { printf '%s\n' "$*"; }
die() { printf '[ERROR] %s\n' "$*" >&2; exit 1; }

while [[ $# -gt 0 ]]; do
    case "$1" in
        --manifest) manifest_path="${2:?missing PATH}"; shift 2 ;;
        --verify) verify=1; shift ;;
        --out) out_dir="${2:?missing DIR}"; shift 2 ;;
        --no-assistant) with_assistant=0; shift ;;
        --jobs) jobs="${2:?missing N}"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

# Validate and capture the selected roster before dependencies or output work.
# In particular, a reader failure must precede --verify's rebuild cleanup.
source "$project_root/tools/manifest-roster.sh"
manifest_roster_read "$project_root" "$invocation_dir" "$manifest_path" || exit 1
log "[RELEASE] $manifest_path declares ${#manifest_rows[@]} members"
[[ "$jobs" =~ ^[1-9][0-9]*$ ]] || die "--jobs must be a positive integer"

# Freeze the bytes used by every later build/staging decision. The second
# reader consumes this copy, so edits to the caller's file during a build
# cannot change either the roster or its recorded input hash.
input_dir="" build_dir=""
cleanup() {
    [[ -z "$build_dir" ]] || rm -rf -- "$build_dir"
    [[ -z "$input_dir" ]] || rm -rf -- "$input_dir"
}
trap cleanup EXIT
input_dir="$(mktemp -d "${TMPDIR:-/tmp}/veridian-release-inputs.XXXXXX")"
cp -- "$manifest_path" "$input_dir/userland.toml"
manifest_roster_read "$project_root" "$input_dir" "$input_dir/userland.toml" || exit 1
release_tool="$project_root/tools/release_artifacts.py"
profile="assistant"; [[ "$with_assistant" -eq 0 ]] && profile="no-assistant"
python3 "$release_tool" profile "$input_dir/userland.toml" --profile "$profile"
model_sha="none"
if [[ "$with_assistant" -eq 1 ]]; then
    [[ -s assist_engine/fixtures/stories260k.gguf ]] || die "assistant profile requires stories260k.gguf"
    cp assist_engine/fixtures/stories260k.gguf "$input_dir/model.gguf"
    model_sha="$(sha256sum "$input_dir/model.gguf" | awk '{print $1}')"
fi
composition_sha="$(sha256sum "$input_dir/userland.toml" | awk '{print $1}')"

out_dir="$(python3 -c 'import os,sys; print(os.path.abspath(sys.argv[1]))' "$out_dir")"
final_dir="$out_dir"
if [[ "$verify" -eq 1 ]]; then
    # A recorded checksum is not proof of the reference's current bytes.
    python3 "$release_tool" check "$out_dir"
    final_dir="$out_dir.verify"
fi
python3 "$release_tool" destination "$final_dir" --source-root "$project_root"

export PATH="$PATH:$HOME/.cargo/bin"
for c in cargo rustc python3 tar sha256sum flock llvm-objcopy; do
    command -v "$c" >/dev/null || {
        # llvm-objcopy may live in the rust sysroot only — resolved below.
        [[ "$c" == "llvm-objcopy" ]] && continue
        die "$c not found"
    }
done
command -v qemu-system-x86_64 >/dev/null \
    || die "qemu-system-x86_64 not found (a pinned INPUT, not a build dep)"

# The runner's pinned build profile — the release IS the QUICKSTART set.
kernel_features="r02b-i1-logical-topology,pci-program,iommu-program-confirm"
init_features="blk-conf-profile"
AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"
INIT_RUSTFLAGS="-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker"

# Serialize the shared linux-guest cache as well as output publication.
mkdir -p target
exec 9>target/.release.lock
flock -n 9 || die "another release build owns target/.release.lock"
mkdir -p -- "$(dirname "$final_dir")"
build_dir="$(mktemp -d "$final_dir.stage.XXXXXX")"
# Private cargo target dir: the build is genuinely fresh per invocation —
# verify never rides the lane's incremental cache.
export CARGO_TARGET_DIR="$build_dir/cargo-target"
mkdir -p "$build_dir"/{esp/EFI/BOOT,esp/EFI/veridian,userland,disks,linux-guest,metadata}
cp "$input_dir/userland.toml" "$build_dir/metadata/userland.toml"

with_rustflags() {
    local flags="$1"; shift
    local had=0 old=""
    if [[ -v RUSTFLAGS ]]; then had=1; old="$RUSTFLAGS"; fi
    export RUSTFLAGS="$flags"
    set +e
    "$@"; local status=$?
    set -e
    if [[ "$had" -eq 1 ]]; then export RUSTFLAGS="$old"; else unset RUSTFLAGS; fi
    return "$status"
}

sha() { sha256sum "$1" | awk '{print $1}'; }

# ── inputs (pinned, never shipped — P42-R2/R5) ───────────────────────
ovmf_code="" ovmf_vars="" ovmf_fd=""
for c in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd; do
    [[ -f "$c" ]] && ovmf_code="$c" && break
done
for c in /usr/share/OVMF/OVMF_VARS_4M.fd /usr/share/OVMF_VARS.fd; do
    [[ -f "$c" ]] && ovmf_vars="$c" && break
done
if [[ -z "$ovmf_code" || -z "$ovmf_vars" ]]; then
    ovmf_code="" ovmf_vars=""
    for c in /usr/share/ovmf/OVMF.fd /usr/share/qemu/OVMF.fd target/ovmf/OVMF.fd; do
        [[ -f "$c" ]] && ovmf_fd="$c" && break
    done
fi
[[ -n "$ovmf_code" || -n "$ovmf_fd" ]] || die "OVMF firmware not found (pinned input)"

source_commit="$(git rev-parse HEAD)"
source_dirty=no
[[ -n "$(git status --porcelain)" ]] && source_dirty=yes
toolchain_sha="$(sha rust-toolchain.toml)"
toolchain_channel="$(sed -n 's/^channel *= *"\(.*\)"/\1/p' rust-toolchain.toml)"
cargo_lock_sha="$(sha Cargo.lock)"
rustc_version="$(rustc --version)"
qemu_version="$(qemu-system-x86_64 --version | head -n 1)"

log "[RELEASE] out=$build_dir mode=$([[ $verify -eq 1 ]] && echo verify || echo build) commit=$source_commit dirty=$source_dirty"

# ── 1. the TCG-bootable set (the runner's build_disk verbatim) ───────
cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release
cargo build -p veridian-kernel --target x86_64-unknown-none --release \
    --features "$kernel_features"
with_rustflags "$INIT_RUSTFLAGS" \
    cargo build -p init --target x86_64-unknown-none --release \
    --features "$init_features"

stage="$build_dir/build-stage"
mkdir -p "$stage"
tar_entries=()
for row in "${manifest_rows[@]}"; do
    IFS='|' read -r m_name m_kind m_elf m_package m_run m_features m_optional <<< "$row"
    [[ "$m_kind" == "init" ]] && continue
    if [[ "$m_optional" == "yes" && "$m_name" == "assistant" && "$with_assistant" -eq 0 ]]; then
        log "[RELEASE] optional member skipped by profile: $m_name"
        continue
    fi
    feat_args=()
    [[ -n "$m_features" ]] && feat_args+=(--features "$m_features")
    # wave-a-c3: r01c2-runtime moved to the bootcheck crate — forward it
    # when it arrived as an init feature (init keeps the flag as a no-op).
    [[ "$m_package" == "bootcheck" && ",$init_features," == *",r01c2-runtime,"* ]] \
        && feat_args+=(--features r01c2-runtime)
    with_rustflags "$AGENT_RUSTFLAGS" \
        cargo build -p "$m_package" --target x86_64-unknown-none --release "${feat_args[@]}"
    cp "$CARGO_TARGET_DIR/x86_64-unknown-none/release/$m_package" "$stage/$m_elf"
    cp "$stage/$m_elf" "$build_dir/userland/$m_elf"
    tar_entries+=("$m_elf")
    log "[RELEASE] member $m_elf <- $m_package (kind=$m_kind)"
done

# Deterministic initramfs: the member bytes are the runner's verbatim
# and the member order stays the manifest's declaration order (the
# runner's tar order); only the volatile metadata is normalized (zero
# mtime/owner) so the shipped tar is byte-reproducible.
(cd "$stage" && tar --format=ustar --owner=0 --group=0 \
    --numeric-owner --mtime=@0 --no-unquote -cf initramfs.tar -- "${tar_entries[@]}")

none_dir="$CARGO_TARGET_DIR/x86_64-unknown-none/release"
uefi_dir="$CARGO_TARGET_DIR/x86_64-unknown-uefi/release"
objcopy="$(command -v llvm-objcopy || true)"
if [[ -z "$objcopy" ]]; then
    sysroot="$(rustc --print sysroot)"
    objcopy="$(find "$sysroot/lib/rustlib" -type f -name 'llvm-objcopy*' | head -n 1)"
fi
[[ -n "$objcopy" ]] || die "llvm-objcopy not found (rustup component llvm-tools-preview)"

"$objcopy" -O binary "$none_dir/veridian-kernel" "$build_dir/esp/EFI/veridian/kernel.bin"
cp "$uefi_dir/veridian-bootloader.efi" "$build_dir/esp/EFI/BOOT/BOOTX64.EFI"
# PE timestamp/GUID normalization: rust-lld stamps the COFF
# TimeDateStamp and the CodeView debug record (its own TimeDateStamp
# plus the RSDS PDB GUID) with the wall clock — the bytes would drift
# across builds. The shipped copy is normalized to zeros; the
# cargo-target artefact is left verbatim. The normalization is part of
# this release recipe, not a rebuild — recorded here and in
# docs/ring0/RELEASE-1.0.md.
python3 "$release_tool" normalize-pe "$build_dir/esp/EFI/BOOT/BOOTX64.EFI"
cp "$none_dir/init" "$build_dir/esp/EFI/veridian/init.elf"
cp "$stage/initramfs.tar" "$build_dir/esp/EFI/veridian/initramfs.tar"
log "[RELEASE] esp staged: BOOTX64.EFI kernel.bin init.elf initramfs.tar (${#tar_entries[@]} members; PE stamps normalized)"

# ── 2. the D1 VRD1FS disk (model.gguf iff the assistant stages) ──────
if [[ "$with_assistant" -eq 1 ]]; then
    python3 tools/build_d1_disk.py \
        --model-file "$input_dir/model.gguf" \
        "$build_dir/disks/d1.img" >/dev/null
else
    python3 tools/build_d1_disk.py "$build_dir/disks/d1.img" >/dev/null
fi
log "[RELEASE] d1.img staged (assistant=$with_assistant)"

# ── 3. vmm_smoke.elf — the roadmap's "vmm" leg's only reproducible
# artefact (P42-R5) ───────────────────────────────────────────────────
with_rustflags "$AGENT_RUSTFLAGS" \
    cargo build -p vmm_smoke --target x86_64-unknown-none --release
cp "$CARGO_TARGET_DIR/x86_64-unknown-none/release/vmm_smoke" \
    "$build_dir/vmm_smoke.elf"
log "[RELEASE] vmm_smoke.elf staged"

# ── 4. the linux-guest recipe artefacts ──────────────────────────────
# --verify performs a CLEAN rebuild: buildroot's output/ is wiped so the
# pair is re-derived from the pinned inputs, not reused.
if [[ "$verify" -eq 1 ]]; then
    shopt -s nullglob
    for d in target/linux-guest/buildroot-*/output; do
        rm -rf "$d"
    done
    shopt -u nullglob
fi
tools/linux-guest/build.sh --jobs "$jobs"
cp target/linux-guest/bzImage "$build_dir/linux-guest/bzImage"
cp target/linux-guest/initramfs.cpio "$build_dir/linux-guest/initramfs.cpio"
lg_kernel=""
shopt -s nullglob
for d in target/linux-guest/buildroot-*/; do
    lg_kernel="$(
        make -s -C "$d" printvars VARS=LINUX_VERSION 2>/dev/null \
            | sed -n 's/^LINUX_VERSION=//p' || true
    )"
    break
done
shopt -u nullglob
lg_kernel="${lg_kernel:-unresolved}"
buildroot_sha="$(sed -n 's/^BUILDROOT_SHA256="\([^"]*\)".*/\1/p' tools/linux-guest/build.sh)"
buildroot_ver="$(sed -n 's/^BUILDROOT_VERSION="\([^"]*\)".*/\1/p' tools/linux-guest/build.sh)"

# ── 5. MANIFEST.sha256 — every shipped artefact + the input pins ─────
manifest="$build_dir/MANIFEST.sha256"
{
    echo "# VeridianOS MANIFEST.sha256 — tools/release.sh (Phase 42.3; P42-R2 honesty floor, P42-R5 release set)"
    echo "# source_commit=$source_commit"
    echo "# source_tree_dirty=$source_dirty"
    echo "# release_format=veridian-release-1"
    echo "# composition_sha256=$composition_sha"
    echo "# model_sha256=$model_sha"
    echo "# toolchain_channel=$toolchain_channel (rust-toolchain.toml pin verbatim)"
    echo "# rust_toolchain_toml_sha256=$toolchain_sha"
    echo "# rustc_version=$rustc_version"
    echo "# cargo_lock_sha256=$cargo_lock_sha"
    echo "# kernel_features=$kernel_features"
    echo "# init_features=$init_features"
    echo "# profile=$profile"
    echo "# qemu_version=$qemu_version"
    if [[ -n "$ovmf_code" ]]; then
        echo "# ovmf_code=$ovmf_code sha256=$(sha "$ovmf_code")"
        echo "# ovmf_vars=$ovmf_vars sha256=$(sha "$ovmf_vars")"
    else
        echo "# ovmf_fd=$ovmf_fd sha256=$(sha "$ovmf_fd")"
    fi
    echo "# buildroot=$buildroot_ver tarball_sha256=$buildroot_sha reproducible=BR2_REPRODUCIBLE"
    echo "# linux_guest_kernel=${lg_kernel:-unresolved}"
    echo "# host=$(uname -srm)"
    echo "# inputs=host-supplied (OVMF firmware, QEMU binary, rust toolchain) pinned by hash/version — never shipped"
} | python3 "$release_tool" write "$build_dir"

n_artefacts="$(grep -cv '^#' "$manifest")"
log "[RELEASE] MANIFEST.sha256: $n_artefacts artefacts + input-pins header"
(cd "$build_dir" && sha256sum -c --quiet MANIFEST.sha256) \
    || die "self-check: manifest does not verify against its own tree"
log "[RELEASE] self-check: sha256sum -c clean"
python3 "$release_tool" publish "$build_dir" "$final_dir"
build_dir=""  # EXIT cleanup owns only this invocation's temporary paths.
log "[RELEASE] published=$final_dir"

# ── 6. --verify: rebuild-from-inputs + manifest diff ─────────────────
# The reproducibility contract is strict on artefacts and on every
# non-source input pin (toolchain, Cargo.lock, OVMF, QEMU, Buildroot,
# feature set). source_commit / source_tree_dirty are reported, not
# failed: a re-run at a moved HEAD is still a meaningful verify — the
# artefact bytes either reproduce or they don't (the re-run 42-rev
# performs lands exactly here).
if [[ "$verify" -eq 1 ]]; then
    echo "[VERIFY] reference=$out_dir rebuilt=$final_dir"
    if python3 "$release_tool" compare "$out_dir" "$final_dir"; then
        echo "[VERIFY] PASS — byte-identical artefacts and non-source input pins"
    else
        echo "[VERIFY] FAIL — completed rebuild retained at $final_dir"
        exit 1
    fi
fi
