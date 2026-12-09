#!/usr/bin/env bash
# Fixture tests for ESP archive migrations to tools/build-esp.sh:
# run-phase4-virtio.sh (Lane 6 Wave-5), run-qemu-linux-kvm.sh
# (Lane 6 boot6, second site), run-iommu-kvm.sh (Lane 6 boot7,
# third site), run-r02b-ilc-kvm.sh (Lane 6 boot8, fourth site),
# run-r02bi3a-kvm.sh (Lane 6 boot9, fifth site),
# run-r02bi3af-kvm.sh (Lane 6 boot10, sixth site), and
# run-r02bi3ar2-kvm.sh (Lane 6 boot11, seventh and last site).
#
# Pins: the bare-tar call is gone from each migrated runner and replaced
# by exactly one build-esp.sh call preserving the stage dir and the
# member list (tar_entries where the runner already had one, the inline
# member names where it did not); no bare-tar site remains in any
# tools/run-*.sh (the section-3 check asserts zero, closing the
# ESP-doc section-6 migration list);
# for each member set the runners build (phase4: base,
# +virtio_blk_driver.elf; run-qemu: multiprocess on/off; iommu: base; ilc: base;
# i3a: base; i3af: base; i3ar2: base)
# the payload member SHA-256s extracted from the old bare-tar archive and from the
# new build-esp.sh archive are identical, the member sets match, and
# the ustar magic is present at offset 257. No QEMU is invoked.
#
# run-qemu-linux-kvm.sh had two grep hits for the bare tar, but they
# were branches of one initramfs.tar construction (multiprocess on/off
# member sets in build_disk()), not differently-shaped tar uses, so
# the unified tar_entries call above migrates both.
#
# Post-migration audit (Lane 6 boot12): every other tar/cpio/image
# construction in tools/ was inventoried (section 6). Only one bare
# initramfs.tar site remains outside the migrated runners:
# tools/create-disk.ps1 (Windows/PowerShell shape: cwd=target/,
# $initramfsEntries member sets, Windows tar). It is NOT migrated to
# build-esp.sh -- that script requires GNU tar (--sort/--numeric-owner/
# --mode), bash and sha256sum, which the Windows PowerShell path does
# not guarantee -- so it is pinned here instead. The D1 disk image
# (build-image.sh + build_d1_disk.py, pure-Python 8 MiB raw image,
# double-build verified) is a different artifact, also pinned. No
# tools/ script constructs a cpio archive (run-qemu-linux-kvm.sh only
# validates a newc cpio payload read-only). The bare-tar replica in
# run_case below is the intentional before/after oracle, not a
# production construction.
#
# Backend derivation (section 7): run-phase4-virtio.sh writes a
# backend= sidecar label derived inline (mirroring detect_boot_backend
# in tools/boot_backend.sh): WSL2 when the kernel release carries the
# WSL2 token or microsoft-standard, else LINUX, suffixed with the
# validated --accel value uppercased; an empty release yields UNKNOWN
# (fail-closed, never a guessed LINUX/WSL2 label). Verified from the
# runner body: the only inputs are BOOT_BACKEND_KERNEL_RELEASE (else
# uname -r) and --accel. WSL_DISTRO_NAME and WSL_INTEROP are not read,
# so they are pinned as decoys: setting them must not flip the label,
# and clearing them must not veto a WSL2 release. Section 7 extracts
# the derivation block verbatim from the runner and evaluates it per
# env combo, so a logic mutation in the runner fails here, and no
# QEMU run is needed.
#
# Mutation-depth extension (wave 36): sections 5b-5g pin the build-esp
# refusal and census branches not covered before (dummy.safetensors
# absent but listed, slash member, directory member, explicit member
# order, the omitted-members find branch, duplicate-member dedup);
# section 7d adds the empty-override-versus-uname, mid-string
# microsoft-standard, exact-token, whitespace-only and capitalised-token
# backend combos; section 8 pins the run-phase4-virtio.sh staging
# derivation (base and virtio tar_entries, dummy source priority).
# Total checks: 76 (was 62).
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
RUNNER="$ROOT/tools/run-phase4-virtio.sh"
RUNNER2="$ROOT/tools/run-qemu-linux-kvm.sh"
RUNNER3="$ROOT/tools/run-iommu-kvm.sh"
RUNNER4="$ROOT/tools/run-r02b-ilc-kvm.sh"
RUNNER5="$ROOT/tools/run-r02bi3a-kvm.sh"
RUNNER6="$ROOT/tools/run-r02bi3af-kvm.sh"
RUNNER7="$ROOT/tools/run-r02bi3ar2-kvm.sh"
BUILD_ESP="$ROOT/tools/build-esp.sh"
TMP=$(mktemp -d /tmp/run-phase4-esp-tests.XXXXXX)
trap 'rm -rf "$TMP"' EXIT
pass=0
fail=0

ok() { echo "OK  $1"; pass=$((pass + 1)); }
bad() { echo "FAIL $1" >&2; fail=$((fail + 1)); }

# 1. All scripts parse.
if bash -n "$RUNNER" && bash -n "$RUNNER2" && bash -n "$RUNNER3" && bash -n "$RUNNER4" && bash -n "$RUNNER5" && bash -n "$RUNNER6" && bash -n "$RUNNER7" && bash -n "$BUILD_ESP"; then
    ok "bash -n clean (run-phase4-virtio.sh, run-qemu-linux-kvm.sh, run-iommu-kvm.sh, run-r02b-ilc-kvm.sh, run-r02bi3a-kvm.sh, run-r02bi3af-kvm.sh, run-r02bi3ar2-kvm.sh, build-esp.sh)"
else
    bad "bash -n failed"
fi

# 2. Bare tar gone from the runner; exactly one preserving build-esp call.
call='tools/build-esp.sh "$stage/initramfs.tar" "$stage" "${tar_entries[@]}"'
n_call=$(grep -cF "$call" "$RUNNER" || true)
if ! grep -qF 'tar --format=ustar -cf initramfs.tar' "$RUNNER" && [[ "$n_call" -eq 1 ]]; then
    ok "run-phase4-virtio.sh: bare tar replaced by one build-esp.sh call (stage + tar_entries preserved)"
else
    bad "run-phase4-virtio.sh ESP call site (build-esp count=$n_call)"
fi

# 2b. run-qemu-linux-kvm.sh: both bare-tar branches replaced by one
# build-esp.sh call; stage (target) and both member sets preserved.
call2='tools/build-esp.sh target/initramfs.tar target "${tar_entries[@]}"'
n_call2=$(grep -cF "$call2" "$RUNNER2" || true)
if ! grep -qF 'tar --format=ustar -cf initramfs.tar' "$RUNNER2" && [[ "$n_call2" -eq 1 ]] \
    && grep -qF 'tar_entries=(registry.elf llm_agent.elf vision_agent.elf dummy.safetensors)' "$RUNNER2" \
    && grep -qF 'tar_entries=(llm_agent.elf dummy.safetensors)' "$RUNNER2"; then
    ok "run-qemu-linux-kvm.sh: bare tar replaced by one build-esp.sh call (stage + both member sets preserved)"
else
    bad "run-qemu-linux-kvm.sh ESP call site (build-esp count=$n_call2)"
fi

# 2c. run-iommu-kvm.sh: bare tar replaced by one build-esp.sh call;
# stage ($stage) and the inline member list preserved exactly.
call3='tools/build-esp.sh "$stage/initramfs.tar" "$stage" registry.elf llm_agent.elf vision_agent.elf dummy.safetensors'
n_call3=$(grep -cF "$call3" "$RUNNER3" || true)
if ! grep -qF 'tar --format=ustar -cf initramfs.tar' "$RUNNER3" && [[ "$n_call3" -eq 1 ]]; then
    ok "run-iommu-kvm.sh: bare tar replaced by one build-esp.sh call (stage + inline member list preserved)"
else
    bad "run-iommu-kvm.sh ESP call site (build-esp count=$n_call3)"
fi

# 2d. run-r02b-ilc-kvm.sh: bare tar replaced by one build-esp.sh call;
# stage ($stage) and the inline member list preserved exactly.
call4='tools/build-esp.sh "$stage/initramfs.tar" "$stage" registry.elf llm_agent.elf vision_agent.elf dummy.safetensors'
n_call4=$(grep -cF "$call4" "$RUNNER4" || true)
if ! grep -qF 'tar --format=ustar -cf initramfs.tar' "$RUNNER4" && [[ "$n_call4" -eq 1 ]]; then
    ok "run-r02b-ilc-kvm.sh: bare tar replaced by one build-esp.sh call (stage + inline member list preserved)"
else
    bad "run-r02b-ilc-kvm.sh ESP call site (build-esp count=$n_call4)"
fi

# 2e. run-r02bi3a-kvm.sh: bare tar replaced by one build-esp.sh call;
# stage ($stage) and the inline member list preserved exactly.
call5='tools/build-esp.sh "$stage/initramfs.tar" "$stage" registry.elf llm_agent.elf vision_agent.elf dummy.safetensors'
n_call5=$(grep -cF "$call5" "$RUNNER5" || true)
if ! grep -qF 'tar --format=ustar -cf initramfs.tar' "$RUNNER5" && [[ "$n_call5" -eq 1 ]]; then
    ok "run-r02bi3a-kvm.sh: bare tar replaced by one build-esp.sh call (stage + inline member list preserved)"
else
    bad "run-r02bi3a-kvm.sh ESP call site (build-esp count=$n_call5)"
fi

# 2f. run-r02bi3af-kvm.sh: bare tar replaced by one build-esp.sh call;
# stage ($stage) and the inline member list preserved exactly.
call6='tools/build-esp.sh "$stage/initramfs.tar" "$stage" registry.elf llm_agent.elf vision_agent.elf dummy.safetensors'
n_call6=$(grep -cF "$call6" "$RUNNER6" || true)
if ! grep -qF 'tar --format=ustar -cf initramfs.tar' "$RUNNER6" && [[ "$n_call6" -eq 1 ]]; then
    ok "run-r02bi3af-kvm.sh: bare tar replaced by one build-esp.sh call (stage + inline member list preserved)"
else
    bad "run-r02bi3af-kvm.sh ESP call site (build-esp count=$n_call6)"
fi

# 2g. run-r02bi3ar2-kvm.sh: bare tar replaced by one build-esp.sh call;
# stage ($stage) and the inline member list preserved exactly.
call7='tools/build-esp.sh "$stage/initramfs.tar" "$stage" registry.elf llm_agent.elf vision_agent.elf dummy.safetensors'
n_call7=$(grep -cF "$call7" "$RUNNER7" || true)
if ! grep -qF 'tar --format=ustar -cf initramfs.tar' "$RUNNER7" && [[ "$n_call7" -eq 1 ]]; then
    ok "run-r02bi3ar2-kvm.sh: bare tar replaced by one build-esp.sh call (stage + inline member list preserved)"
else
    bad "run-r02bi3ar2-kvm.sh ESP call site (build-esp count=$n_call7)"
fi

# 3. No bare-tar site remains in any tools/run-*.sh: the ESP-doc
# section-6 migration list is closed (was 1 remaining site before boot11).
n_bare=0
for f in "$ROOT"/tools/run-*.sh; do
    n_bare=$((n_bare + $(grep -cF 'tar --format=ustar -cf initramfs.tar' "$f" || true)))
done
if [[ "$n_bare" -eq 0 ]]; then
    ok "zero bare-tar sites remain in tools/run-*.sh (migration list closed)"
else
    bad "remaining bare-tar sites in tools/run-*.sh (bare=$n_bare want 0)"
fi

# 4. Functional digest identity, for each member set the runner builds.
run_case() {
    local label="$1"; shift
    local -a members=("$@")
    local dir="$TMP/$label"
    mkdir -p "$dir/stage" "$dir/before" "$dir/after"
    local m
    for m in "${members[@]}"; do
        head -c $((1000 + ${#m} * 137)) /dev/urandom >"$dir/stage/$m"
    done

    # Before: exact pre-migration invocation, replicated.
    (cd "$dir/stage" && tar --format=ustar -cf "$dir/before.tar" "${members[@]}")
    (cd "$dir/before" && tar -xf "$dir/before.tar")

    # After: the call the runner now makes (absolute paths; build-esp.sh
    # cds to the project root, member names stay plain file names).
    local out
    out=$(bash "$BUILD_ESP" "$dir/stage/initramfs.tar" "$dir/stage" "${members[@]}" 2>&1)
    local rc=$?
    if [[ $rc -ne 0 ]] || ! grep -q '^reproducible=twice-byte-identical$' <<<"$out"; then
        bad "$label: build-esp.sh run (rc=$rc)"; echo "$out" >&2; return
    fi
    (cd "$dir/after" && tar -xf "$dir/stage/initramfs.tar")

    (cd "$dir/before" && sha256sum "${members[@]}" | LC_ALL=C sort -k2) >"$dir/before.sha"
    (cd "$dir/after" && sha256sum "${members[@]}" | LC_ALL=C sort -k2) >"$dir/after.sha"
    if cmp -s "$dir/before.sha" "$dir/after.sha"; then
        ok "$label: payload member sha256 identical before/after"
    else
        bad "$label: payload member sha256 drift"; diff "$dir/before.sha" "$dir/after.sha" >&2 || true
    fi

    if [[ "$(tar -tf "$dir/before.tar" | LC_ALL=C sort)" == "$(tar -tf "$dir/stage/initramfs.tar" | LC_ALL=C sort)" ]]; then
        ok "$label: archive member sets identical"
    else
        bad "$label: archive member set drift"
    fi

    local magic_before magic_after
    magic_before=$(dd if="$dir/before.tar" bs=1 skip=257 count=5 status=none)
    magic_after=$(dd if="$dir/stage/initramfs.tar" bs=1 skip=257 count=5 status=none)
    if [[ "$magic_before" == "ustar" && "$magic_after" == "ustar" ]]; then
        ok "$label: ustar magic at offset 257 (before and after)"
    else
        bad "$label: ustar magic (before=$magic_before after=$magic_after)"
    fi
}

trap_entries_base=(registry.elf llm_agent.elf vision_agent.elf dummy.safetensors)
run_case base "${trap_entries_base[@]}"
run_case virtio "${trap_entries_base[@]}" virtio_blk_driver.elf
# run-qemu-linux-kvm.sh member sets: multiprocess on (base set) and
# multiprocess off (llm_agent.elf + dummy.safetensors only).
run_case qemu-multi "${trap_entries_base[@]}"
run_case qemu-single llm_agent.elf dummy.safetensors
# run-iommu-kvm.sh member set: the base set, inline in the call.
run_case iommu "${trap_entries_base[@]}"
# run-r02b-ilc-kvm.sh member set: the base set, inline in the call.
run_case ilc "${trap_entries_base[@]}"
# run-r02bi3a-kvm.sh member set: the base set, inline in the call.
run_case i3a "${trap_entries_base[@]}"
# run-r02bi3af-kvm.sh member set: the base set, inline in the call.
run_case i3af "${trap_entries_base[@]}"
# run-r02bi3ar2-kvm.sh member set: the base set, inline in the call.
run_case i3ar2 "${trap_entries_base[@]}"

# 5. Missing member fails closed (inherited from build-esp.sh validation).
mkdir -p "$TMP/missing/stage"
printf 'x' >"$TMP/missing/stage/registry.elf"
if bash "$BUILD_ESP" "$TMP/missing/out.tar" "$TMP/missing/stage" registry.elf no-such-member.elf >/dev/null 2>&1; then
    bad "missing member accepted"
else
    ok "missing member fails closed"
fi

# 5b. Listed dummy.safetensors absent from the stage fails closed
# before any archive is created. Mutation: deleting the payload-exists
# validation in build-esp.sh lets tar start, so the output file appears
# before the run fails.
mkdir -p "$TMP/missing-dummy/stage"
for m in registry.elf llm_agent.elf vision_agent.elf; do
    printf 'x' >"$TMP/missing-dummy/stage/$m"
done
if bash "$BUILD_ESP" "$TMP/missing-dummy/out.tar" "$TMP/missing-dummy/stage" registry.elf llm_agent.elf vision_agent.elf dummy.safetensors >/dev/null 2>&1; then
    bad "absent dummy.safetensors member accepted"
elif [[ -e "$TMP/missing-dummy/out.tar" ]]; then
    bad "absent dummy.safetensors member failed only after creating output"
else
    ok "absent dummy.safetensors member fails closed before output creation"
fi

# 5c. Slash member refused even when the nested file exists. Mutation:
# deleting the plain-name check in build-esp.sh lets tar archive the
# nested path and create the output.
mkdir -p "$TMP/slash/stage/sub"
printf 'x' >"$TMP/slash/stage/registry.elf"
printf 'y' >"$TMP/slash/stage/sub/file.elf"
if bash "$BUILD_ESP" "$TMP/slash/out.tar" "$TMP/slash/stage" registry.elf sub/file.elf >/dev/null 2>&1; then
    bad "slash member accepted"
elif [[ -e "$TMP/slash/out.tar" ]]; then
    bad "slash member failed only after creating output"
else
    ok "slash member fails closed before output creation"
fi

# 5d. Directory as member refused. Mutation: loosening the regular-file
# check to an existence check archives the directory entry.
mkdir -p "$TMP/dirmember/stage/somedir"
printf 'x' >"$TMP/dirmember/stage/registry.elf"
if bash "$BUILD_ESP" "$TMP/dirmember/out.tar" "$TMP/dirmember/stage" registry.elf somedir >/dev/null 2>&1; then
    bad "directory member accepted"
elif [[ -e "$TMP/dirmember/out.tar" ]]; then
    bad "directory member failed only after creating output"
else
    ok "directory member fails closed before output creation"
fi

# 5e. Member-order census: explicit members given in non-sorted order
# still produce the exact sorted archive order. Mutation: deleting the
# sort inside tar_normalised makes the reversed second build digest
# differ, so the run fails.
mkdir -p "$TMP/order/stage"
for m in "${trap_entries_base[@]}"; do
    head -c 1200 /dev/urandom >"$TMP/order/stage/$m"
done
bash "$BUILD_ESP" "$TMP/order/out.tar" "$TMP/order/stage" vision_agent.elf registry.elf dummy.safetensors llm_agent.elf >/dev/null 2>&1
rc_order=$?
want_order=$(printf '%s\n' dummy.safetensors llm_agent.elf registry.elf vision_agent.elf)
got_order=$(tar -tf "$TMP/order/out.tar" 2>/dev/null || true)
if [[ $rc_order -eq 0 ]] && [[ "$got_order" == "$want_order" ]]; then
    ok "non-sorted explicit members produce exact sorted archive order"
else
    bad "member order census drift (rc=$rc_order)"; printf '%s\n' "$got_order" >&2
fi

# 5f. Omitted-members census: no member arguments archives every regular
# file directly in the stage dir, sorted. Mutation: deleting the find
# branch fails the run with no payload files.
mkdir -p "$TMP/omitted/stage"
for m in "${trap_entries_base[@]}"; do
    head -c 1200 /dev/urandom >"$TMP/omitted/stage/$m"
done
bash "$BUILD_ESP" "$TMP/omitted/out.tar" "$TMP/omitted/stage" >/dev/null 2>&1
rc_omitted=$?
got_omitted=$(tar -tf "$TMP/omitted/out.tar" 2>/dev/null || true)
if [[ $rc_omitted -eq 0 ]] && [[ "$got_omitted" == "$want_order" ]]; then
    ok "omitted member list archives all stage files in sorted order"
else
    bad "omitted-members census drift (rc=$rc_omitted)"; printf '%s\n' "$got_omitted" >&2
fi

# 5g. Duplicate-member census: a repeated explicit member appears once.
# Mutation: deleting the unique pass from both member sorts leaves
# duplicate entries in the archive census.
mkdir -p "$TMP/dup/stage"
for m in "${trap_entries_base[@]}"; do
    head -c 1200 /dev/urandom >"$TMP/dup/stage/$m"
done
bash "$BUILD_ESP" "$TMP/dup/out.tar" "$TMP/dup/stage" registry.elf registry.elf llm_agent.elf vision_agent.elf dummy.safetensors >/dev/null 2>&1
rc_dup=$?
got_dup=$(tar -tf "$TMP/dup/out.tar" 2>/dev/null || true)
if [[ $rc_dup -eq 0 ]] && [[ "$got_dup" == "$want_order" ]]; then
    ok "duplicate explicit member appears once in archive census"
else
    bad "duplicate-member census drift (rc=$rc_dup)"; printf '%s\n' "$got_dup" >&2
fi

# 6. Post-migration audit pins (Lane 6 boot12): non-runner constructions.
# 6a. create-disk.ps1 bare tar pinned (Windows shape, not migrated; see
# header). Exactly one site, both member sets, cwd=target/ preserved.
PS1="$ROOT/tools/create-disk.ps1"
if [[ "$(grep -cF 'tar --format=ustar -cf initramfs.tar $initramfsEntries' "$PS1" || true)" -eq 1 ]] \
    && grep -qF '$initramfsEntries = @("llm_agent.elf", "dummy.safetensors")' "$PS1" \
    && grep -qF '$initramfsEntries = @("registry.elf", "llm_agent.elf", "vision_agent.elf", "dummy.safetensors")' "$PS1" \
    && grep -qF 'Set-Location target' "$PS1"; then
    ok "create-disk.ps1: pinned single bare-tar site (Windows shape; build-esp.sh migration would need GNU tar/bash on Windows)"
else
    bad "create-disk.ps1 bare-tar pin drift"
fi

# 6b. create-disk.ps1 FAT ESP image is a zero-filled placeholder relying
# on QEMU fat-directory mode (no mkfs/mtools construction to migrate).
if grep -qF 'size_mb = 64' "$PS1" \
    && grep -qF '(size_mb * 1024 * 1024)' "$PS1" \
    && grep -qF 'fat:rw:directory' "$PS1"; then
    ok "create-disk.ps1: FAT placeholder pinned (64 MiB zero image + QEMU fat-directory mode)"
else
    bad "create-disk.ps1 FAT placeholder pin drift"
fi

# 6c. Whole-tools sweep: exactly one bare initramfs.tar tar site remains
# anywhere in tools/ (*.sh/*.ps1/*.py, this fixture excluded because it
# necessarily contains the literal in its own checks above), and it is
# the pinned create-disk.ps1 site from 6a.
n_bare_all=0
for f in "$ROOT"/tools/*.sh "$ROOT"/tools/*.ps1 "$ROOT"/tools/*.py; do
    [[ "$(basename "$f")" == "test_run_phase4_esp.sh" ]] && continue
    n_bare_all=$((n_bare_all + $(grep -cF 'tar --format=ustar -cf initramfs.tar' "$f" || true)))
done
if [[ "$n_bare_all" -eq 1 ]]; then
    ok "tools sweep: exactly one bare initramfs.tar site remains (pinned create-disk.ps1)"
else
    bad "tools sweep bare-tar count=$n_bare_all want 1"
fi

# 6d. No cpio archive construction anywhere in tools/ (the Linux payload
# cpio is validated read-only in run-qemu-linux-kvm.sh: newc magic).
n_cpio_build=0
for f in "$ROOT"/tools/*.sh "$ROOT"/tools/*.ps1 "$ROOT"/tools/*.py; do
    [[ "$(basename "$f")" == "test_run_phase4_esp.sh" ]] && continue
    n_cpio_build=$((n_cpio_build + $(grep -cE 'cpio[[:space:]]+-|\|[[:space:]]*cpio([[:space:]]|$)' "$f" || true)))
done
if [[ "$n_cpio_build" -eq 0 ]] \
    && grep -qF '070701' "$ROOT/tools/run-qemu-linux-kvm.sh"; then
    ok "tools sweep: zero cpio constructions (newc payload validation remains read-only)"
else
    bad "tools sweep cpio constructions=$n_cpio_build want 0"
fi

# 6e. D1 disk image is a different artifact, already reproducible:
# build-image.sh double-builds via build_d1_disk.py (8 MiB, VRD1FS).
if [[ "$(grep -c 'python3 tools/build_d1_disk.py' "$ROOT/tools/build-image.sh" || true)" -eq 2 ]] \
    && grep -qF 'IMAGE_SIZE = 8 * 1024 * 1024' "$ROOT/tools/build_d1_disk.py" \
    && grep -qF 'VRD1FS' "$ROOT/tools/build_d1_disk.py"; then
    ok "build-image.sh/build_d1_disk.py: D1 image pinned as different artifact (twice-built, 8 MiB VRD1FS)"
else
    bad "D1 image pin drift"
fi

# 7. Backend derivation mutation coverage (Lane 6 wave30).
# 7a. Static shape: the derivation block, the accel validation feeding
# its suffix, and the sidecar echo are pinned verbatim.
if grep -qF '*WSL2*|*microsoft-standard*' "$RUNNER" \
    && grep -qF 'backend_label="${env_label}-${accel^^}"' "$RUNNER" \
    && grep -qF 'backend_label="UNKNOWN"' "$RUNNER" \
    && grep -qF 'echo "backend=$backend_label"' "$RUNNER" \
    && grep -qF 'case "$accel" in kvm|tcg)' "$RUNNER"; then
    ok "run-phase4-virtio.sh: backend derivation shape pinned (WSL2/microsoft-standard glob, accel suffix, UNKNOWN branch, sidecar echo)"
else
    bad "run-phase4-virtio.sh backend derivation shape drift"
fi

# 7b. No hardcoded backend label: the historical fixed WSL2-KVM guess
# must not return in any literal form.
if ! grep -qE 'backend_label="(WSL2|LINUX)' "$RUNNER" \
    && ! grep -qF 'backend=WSL2' "$RUNNER" \
    && ! grep -qF 'backend=LINUX' "$RUNNER"; then
    ok "run-phase4-virtio.sh: no hardcoded backend label literal"
else
    bad "run-phase4-virtio.sh hardcoded backend label literal found"
fi

# 7c. Decoy env vars are unread: verified from the runner body, the
# derivation reads only BOOT_BACKEND_KERNEL_RELEASE (else uname -r)
# and --accel; WSL_DISTRO_NAME and WSL_INTEROP appear nowhere.
if [[ "$(grep -c 'WSL_DISTRO_NAME' "$RUNNER" || true)" -eq 0 ]] \
    && [[ "$(grep -c 'WSL_INTEROP' "$RUNNER" || true)" -eq 0 ]] \
    && grep -qF 'BOOT_BACKEND_KERNEL_RELEASE-$(uname -r' "$RUNNER"; then
    ok "run-phase4-virtio.sh: WSL_DISTRO_NAME/WSL_INTEROP unread (kernel release + uname only)"
else
    bad "run-phase4-virtio.sh backend input drift (decoy env read or release override gone)"
fi

# 7d. Behavioral mutation cases: extract the derivation block verbatim
# (kernel_release assignment through its closing fi) and evaluate it
# under each env combo. The guard keeps extraction honest: a refactor
# that moves or reshapes the block fails loudly instead of passing on
# a stale copy.
BACKEND_SNIPPET="$TMP/backend_snippet.sh"
sed -n '/^kernel_release=/,/^fi$/p' "$RUNNER" >"$BACKEND_SNIPPET"
if grep -qF 'kernel_release=' "$BACKEND_SNIPPET" \
    && grep -qF 'microsoft-standard' "$BACKEND_SNIPPET" \
    && grep -qF 'accel^^' "$BACKEND_SNIPPET" \
    && grep -qF 'UNKNOWN' "$BACKEND_SNIPPET"; then
    ok "backend derivation block extractable verbatim from runner"
else
    bad "backend derivation block extraction failed (block moved or reshaped)"
fi

derive_backend() {
    # $1 release mode (set|empty|unset), $2 release value,
    # $3 accel (kvm|tcg), $4 stub uname -r value, $5 decoys (set|unset)
    local mode="$1" release="$2" accel_v="$3" stub_rel="$4" decoys="$5"
    (
        accel="$accel_v"
        STUB_REL="$stub_rel"
        uname() { printf '%s\n' "$STUB_REL"; }
        case "$mode" in
            set) BOOT_BACKEND_KERNEL_RELEASE="$release" ;;
            empty) BOOT_BACKEND_KERNEL_RELEASE="" ;;
            unset) unset BOOT_BACKEND_KERNEL_RELEASE ;;
        esac
        case "$decoys" in
            set) WSL_DISTRO_NAME="Ubuntu"; WSL_INTEROP="/run/WSL/1_interop" ;;
            unset) unset WSL_DISTRO_NAME WSL_INTEROP ;;
        esac
        eval "$(cat "$BACKEND_SNIPPET")"
        printf '%s' "$backend_label"
    )
}

check_backend() {
    # $1 label, $2 expected backend, rest passed to derive_backend
    local label="$1" want="$2"; shift 2
    local got
    got=$(derive_backend "$@")
    if [[ "$got" == "$want" ]]; then
        ok "$label (backend=$got)"
    else
        bad "$label (got=$got want=$want)"
    fi
}

check_backend "backend: canonical microsoft-standard-WSL2 + kvm" "WSL2-KVM" set "6.18.33.2-microsoft-standard-WSL2" kvm "" unset
check_backend "backend: microsoft-standard without WSL2 token + kvm" "WSL2-KVM" set "6.8.0-microsoft-standard" kvm "" unset
check_backend "backend: WSL2 token without microsoft-standard + tcg" "WSL2-TCG" set "6.8.0-customWSL2build" tcg "" unset
check_backend "backend: generic kernel + kvm" "LINUX-KVM" set "6.8.0-31-generic" kvm "" unset
check_backend "backend: generic kernel + tcg" "LINUX-TCG" set "6.8.0-31-generic" tcg "" unset
check_backend "backend: WSL2 kernel + tcg (accel suffix follows --accel)" "WSL2-TCG" set "5.15.167.1-microsoft-standard-WSL2" tcg "" unset
check_backend "backend: set-but-empty release + kvm fails closed" "UNKNOWN" empty "" kvm "" unset
check_backend "backend: set-but-empty release + tcg fails closed" "UNKNOWN" empty "" tcg "" unset
check_backend "backend: unset override reads uname -r (generic) + kvm" "LINUX-KVM" unset "" kvm "6.8.0-31-generic" unset
check_backend "backend: unset override reads uname -r (WSL2) + tcg" "WSL2-TCG" unset "" tcg "6.18.33.2-microsoft-standard-WSL2" unset
check_backend "backend: unset override, empty uname + kvm fails closed" "UNKNOWN" unset "" kvm "" unset
check_backend "backend: decoy WSL env set + generic kernel stays LINUX" "LINUX-KVM" set "6.8.0-31-generic" kvm "" set
check_backend "backend: decoy WSL env set + WSL2 kernel stays WSL2" "WSL2-KVM" set "6.18.33.2-microsoft-standard-WSL2" kvm "" set
check_backend "backend: lowercase wsl2 only + kvm stays LINUX (case-sensitive glob)" "LINUX-KVM" set "6.8.0-wsl2" kvm "" unset
check_backend "backend: near-miss WSL (no 2) + kvm stays LINUX" "LINUX-KVM" set "6.8.0-WSL" kvm "" unset
check_backend "backend: WSL2 release with trailing space + kvm" "WSL2-KVM" set "6.8.0-microsoft-standard-WSL2 " kvm "" unset
# Wave-36 mutation-depth combos for the 7d block above. Mutations:
# empty override falling back to uname (colon-dash instead of dash),
# uname winning over a set override, dropping the trailing star of the
# microsoft-standard glob alternative, requiring surrounding characters
# around microsoft-standard, treating whitespace-only as empty, and
# case-insensitive token matching each flip exactly one case below.
check_backend "backend: set-but-empty override + WSL2 uname stays UNKNOWN (no fallback)" "UNKNOWN" empty "" kvm "6.18.33.2-microsoft-standard-WSL2" unset
check_backend "backend: generic override wins over WSL2 uname + kvm" "LINUX-KVM" set "6.8.0-31-generic" kvm "6.18.33.2-microsoft-standard-WSL2" unset
check_backend "backend: microsoft-standard mid-string without WSL2 token + tcg" "WSL2-TCG" set "6.8.0-microsoft-standard-extra" tcg "" unset
check_backend "backend: release exactly microsoft-standard + kvm" "WSL2-KVM" set "microsoft-standard" kvm "" unset
check_backend "backend: whitespace-only release + kvm stays LINUX (non-empty, no token)" "LINUX-KVM" set " " kvm "" unset
check_backend "backend: capitalised Microsoft-Standard only + kvm stays LINUX (case-sensitive)" "LINUX-KVM" set "6.8.0-Microsoft-Standard" kvm "" unset

# 8. Runner staging derivation pins (wave 36): the member list the
# phase4 runner stages, and where dummy.safetensors is copied from.
# 8a. Base tar_entries and the virtio append under its guard. Mutation:
# dropping dummy.safetensors from the base list, or deleting the
# virtio_blk_driver.elf append, fails these literals.
if grep -qF 'tar_entries=(registry.elf llm_agent.elf vision_agent.elf dummy.safetensors)' "$RUNNER" \
    && grep -qF 'tar_entries+=(virtio_blk_driver.elf)' "$RUNNER" \
    && grep -qF 'if [[ "$with_virtio_driver" -eq 1 ]]' "$RUNNER"; then
    ok "run-phase4-virtio.sh: staging tar_entries pinned (base set + guarded virtio append)"
else
    bad "run-phase4-virtio.sh staging tar_entries drift"
fi

# 8b. Dummy source priority: target/dummy.safetensors first, cargo
# target fallback second, both before the build-esp.sh call. Mutation:
# swapping the priority or deleting the fallback inverts or removes
# these ordered lines. When neither source exists the stage lacks the
# listed member and 5b is the downstream fail-closed refusal.
n_dummy_target=$(grep -nF 'if [[ -f target/dummy.safetensors ]]' "$RUNNER" | head -n 1 | cut -d: -f1)
n_dummy_cargo=$(grep -nF 'elif [[ -f "$cargo_target/dummy.safetensors" ]]' "$RUNNER" | head -n 1 | cut -d: -f1)
n_esp_call=$(grep -nF 'tools/build-esp.sh "$stage/initramfs.tar" "$stage" "${tar_entries[@]}"' "$RUNNER" | head -n 1 | cut -d: -f1)
if [[ -n "$n_dummy_target" && -n "$n_dummy_cargo" && -n "$n_esp_call" ]] \
    && [[ "$n_dummy_target" -lt "$n_dummy_cargo" && "$n_dummy_cargo" -lt "$n_esp_call" ]] \
    && grep -qF 'cp target/dummy.safetensors "$stage/dummy.safetensors"' "$RUNNER" \
    && grep -qF 'cp "$cargo_target/dummy.safetensors" "$stage/dummy.safetensors"' "$RUNNER"; then
    ok "run-phase4-virtio.sh: dummy staging priority pinned (target first, cargo fallback, before build-esp call)"
else
    bad "run-phase4-virtio.sh dummy staging priority drift (target=$n_dummy_target cargo=$n_dummy_cargo call=$n_esp_call)"
fi

echo "RESULT pass=$pass fail=$fail"
[[ "$fail" -eq 0 ]]
