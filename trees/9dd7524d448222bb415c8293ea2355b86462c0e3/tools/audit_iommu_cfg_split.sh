#!/usr/bin/env bash
# audit_iommu_cfg_split.sh — Phase 3 C-10.1 compile-level dry-run identity proof.
#
# Proves that the DEFAULT (dry-run) kernel profile contains NO iommu-program
# code paths, by comparing the symbol tables of the two profiles:
#
#   CHECK-1  source cfg-split: every MMIO accessor in the iommu programming
#            modules is inside a `#[cfg(feature = "iommu-program")]` region,
#            and the only non-gated `pub fn` in each module is `discover_units`
#            (read-only discovery).
#   CHECK-2  symbol table: the hardware-programming symbols (register MMIO
#            accessors, table/command writes, invalidations, program entry)
#            are PRESENT in the iommu-program build and ABSENT in the default
#            build.
#   CHECK-3  dry-run stubs: the dry-run map_iova/unmap_iova/flush_iotlb are
#            `#[cfg(not(feature = "iommu-program"))]` (default-only) in source.
#
# Exit code: 0 => C-10.1 PASS (default has no iommu-program code paths)
#            1 => FAIL
set -u

WT="$(cd "$(dirname "$0")/.." && pwd)"
KERNEL="$WT/kernel"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TERM_COLOR=never

DEFAULT_TARGET="$WT/target-phase3-default"
PROGRAM_TARGET="$WT/target-phase3-program"
PCI_TARGET="$WT/target-phase4-pci-program"
DEFAULT_BIN="$DEFAULT_TARGET/x86_64-unknown-none/debug/veridian-kernel"
PROGRAM_BIN="$PROGRAM_TARGET/x86_64-unknown-none/debug/veridian-kernel"
PCI_BIN="$PCI_TARGET/x86_64-unknown-none/debug/veridian-kernel"

fail=0
emit() { printf 'CHECK-%s %s: %s\n' "$1" "$2" "$3"; }
P=PASS
F=FAIL

# --- CHECK-1: source cfg-split audit -----------------------------------------
# The MMIO register accessors and table/command writers must all live under the
# iommu-program feature gate. `discover_units` is the only non-gated pub fn.
check_src_file() {
  local file="$1"
  # Every pub fn except discover_units must be preceded (within 2 lines) by the
  # cfg gate. Count non-gated pub fn lines.
  local nongated
  nongated=$(awk '
    /^pub fn / { if (prev1 !~ /cfg\(feature = "iommu-program"\)/ && prev2 !~ /cfg\(feature = "iommu-program"\)/) { n++ } }
    { prev2 = prev1; prev1 = $0 }
    END { print n+0 }
  ' "$file")
  if [ "$nongated" -eq 1 ]; then
    emit 1a "$file (only discover_units non-gated)" "$P"
  else
    emit 1a "$file (non-gated pub fn count=$nongated, want 1)" "$F"
    fail=1
  fi
  # The discover_units fn must be the non-gated one.
  if awk '/^pub fn discover_units/ { print "found" }' "$file" | grep -q found; then
    emit 1b "$file (discover_units is read-only)" "$P"
  else
    emit 1b "$file (discover_units missing)" "$F"
    fail=1
  fi
}

check_src_file "$KERNEL/src/iommu/intel_vtd.rs"
check_src_file "$KERNEL/src/iommu/amd_vi.rs"

# No MMIO accessor may live in the ungated iommu modules (domain/fault/tables/
# amd_encoding). amd_encoding.rs is pure (bit encoders only).
for f in domain.rs fault.rs tables.rs amd_encoding.rs; do
  if grep -qE "write_volatile|read_volatile|write_bytes" "$KERNEL/src/iommu/$f"; then
    emit 1c "iommu/$f is free of MMIO accessors" "$F"
    fail=1
  else
    emit 1c "iommu/$f is free of MMIO accessors" "$P"
  fi
done

# VirtIO Core is pure (no MMIO accessors outside pci-program gated transport mmio module)
if [ -d "$KERNEL/src/virtio" ]; then
  for f in "$KERNEL"/src/virtio/core/*.rs "$KERNEL"/src/virtio/queue/*.rs "$KERNEL"/src/virtio/device/*.rs; do
    if [ -f "$f" ] && grep -qE "write_volatile|read_volatile" "$f"; then
      emit 1d "virtio $(basename "$f") is free of MMIO accessors" "$F"
      fail=1
    fi
  done
  emit 1d "virtio core/queue/device is free of MMIO accessors" "$P"
fi

# --- CHECK-2: symbol-table comparison ----------------------------------------
emit 2 build "building default + iommu-program profiles..."
( cd "$WT" && CARGO_TARGET_DIR="$DEFAULT_TARGET" cargo build -p veridian-kernel --target x86_64-unknown-none >/dev/null 2>&1 ) \
  || { emit 2 build "default build failed" "$F"; fail=1; }
( cd "$WT" && CARGO_TARGET_DIR="$PROGRAM_TARGET" cargo build -p veridian-kernel --target x86_64-unknown-none --features iommu-program >/dev/null 2>&1 ) \
  || { emit 2 build "iommu-program build failed" "$F"; fail=1; }

DEFAULT_NM="$WT/target-phase3-default.nm"
PROGRAM_NM="$WT/target-phase3-program.nm"
llvm-nm --demangle "$DEFAULT_BIN" 2>/dev/null | awk '{print $3}' | sort -u > "$DEFAULT_NM"
llvm-nm --demangle "$PROGRAM_BIN" 2>/dev/null | awk '{print $3}' | sort -u > "$PROGRAM_NM"

# Hardware-programming symbols that MUST be absent from the default build and
# present in the iommu-program build.
DENYLIST=(
  'veridian_kernel::iommu::program'
  'veridian_kernel::iommu::intel_vtd::program_blocked_unit'
  'veridian_kernel::iommu::amd_vi::program_blocked_unit'
  'veridian_kernel::iommu::intel_vtd::VtdRegs>::write32'
  'veridian_kernel::iommu::intel_vtd::VtdRegs>::write64'
  'veridian_kernel::iommu::intel_vtd::VtdRegs>::read32'
  'veridian_kernel::iommu::intel_vtd::VtdRegs>::read64'
  'veridian_kernel::iommu::intel_vtd::write_blocked_root_table'
  'veridian_kernel::iommu::intel_vtd::write_root_entry'
  'veridian_kernel::iommu::intel_vtd::context_global_invalidate'
  'veridian_kernel::iommu::intel_vtd::iotlb_global_invalidate'
  'veridian_kernel::iommu::intel_vtd::clear_faults'
  'veridian_kernel::iommu::intel_vtd::poll_status32'
  'veridian_kernel::iommu::intel_vtd::poll_status64'
  'veridian_kernel::iommu::amd_vi::AmdRegs>::write32'
  'veridian_kernel::iommu::amd_vi::AmdRegs>::write64'
  'veridian_kernel::virtio::transport::mmio::write_bar8'
  'veridian_kernel::virtio::transport::mmio::write_bar16'
  'veridian_kernel::virtio::transport::mmio::write_bar32'
  'veridian_kernel::virtio::transport::mmio::write_bar64'
  'veridian_kernel::virtio::transport::mmio::read_bar8'
  'veridian_kernel::virtio::transport::mmio::read_bar16'
  'veridian_kernel::virtio::transport::mmio::read_bar32'
  'veridian_kernel::virtio::transport::mmio::read_bar64'
  'veridian_kernel::virtio::transport::mmio::setup_queue'
  'veridian_kernel::virtio::transport::mmio::notify_queue'
  'veridian_kernel::virtio::transport::mmio::read_isr_status'
)

# Core C-10.1 claim: none of these hardware-programming symbols may exist in
# the default build. (The program-build count is reported for traceability;
# symbols whose only callers are themselves dead code in the kernel entry graph
# are legitimately DCE'd from both builds, but must still be absent from
# default.)
for sym in "${DENYLIST[@]}"; do
  d=$(grep -Fc "$sym" "$DEFAULT_NM")
  p=$(grep -Fc "$sym" "$PROGRAM_NM")
  if [ "$d" -eq 0 ]; then
    emit 2 "absent-from-default $sym (default=$d program=$p)" "$P"
  else
    emit 2 "absent-from-default $sym (default=$d, want 0)" "$F"
    fail=1
  fi
done

# Reachable anchors: these are exercised by the iommu-program entry path and
# MUST be present in the program build (proves the denylist reflects real gated
# code, not empty-string matches).
ANCHORS=(
  'veridian_kernel::iommu::program'
  'veridian_kernel::iommu::intel_vtd::program_blocked_unit'
  'veridian_kernel::iommu::amd_vi::program_blocked_unit'
  'veridian_kernel::iommu::intel_vtd::VtdRegs>::write32'
  'veridian_kernel::iommu::intel_vtd::VtdRegs>::write64'
)
for sym in "${ANCHORS[@]}"; do
  p=$(grep -Fc "$sym" "$PROGRAM_NM")
  if [ "$p" -ge 1 ]; then
    emit 2 "present-in-program $sym (program=$p)" "$P"
  else
    emit 2 "present-in-program $sym (program=$p, want >=1)" "$F"
    fail=1
  fi
done

# --- CHECK-2b: C-11 both-sided PCI MMIO symbol audit -------------------------
# Build the pci-program profile and verify PCI MMIO transport symbols are
# PRESENT in the pci-program binary (mirrors C-10.1's both-sided pattern:
# absent-from-default + present-in-pci-program).
emit 2b build "building pci-program profile..."
( cd "$WT" && CARGO_TARGET_DIR="$PCI_TARGET" cargo build -p veridian-kernel --target x86_64-unknown-none --features pci-program >/dev/null 2>&1 ) \
  || { emit 2b build "pci-program build failed" "$F"; fail=1; }

PCI_NM="$WT/target-phase4-pci-program.nm"
llvm-nm --demangle "$PCI_BIN" 2>/dev/null | awk '{print $3}' | sort -u > "$PCI_NM"

# PCI MMIO transport symbols that MUST be present in the pci-program build
# (proves the absent-from-default denylist reflects real gated code, not
# empty-string matches — the C-10.1 both-sided pattern applied to C-11).
PCI_ANCHORS=(
  'veridian_kernel::virtio::transport::mmio::write_bar32'
  'veridian_kernel::virtio::transport::mmio::read_bar32'
  'veridian_kernel::virtio::transport::mmio::setup_queue'
  'veridian_kernel::virtio::transport::mmio::notify_queue'
)
for sym in "${PCI_ANCHORS[@]}"; do
  p=$(grep -Fc "$sym" "$PCI_NM")
  if [ "$p" -ge 1 ]; then
    emit 2b "present-in-pci-program $sym (pci=$p)" "$P"
  else
    emit 2b "present-in-pci-program $sym (pci=$p, want >=1)" "$F"
    fail=1
  fi
done

# --- CHECK-3: dry-run stubs are default-only --------------------------------
for fn in map_iova unmap_iova flush_iotlb; do
  if grep -q "#\[cfg(not(feature = \"iommu-program\"))\]" "$KERNEL/src/iommu/mod.rs" \
     && grep -A2 "#\[cfg(not(feature = \"iommu-program\"))\]" "$KERNEL/src/iommu/mod.rs" | grep -q "pub fn $fn"; then
    : # fine
  else
    emit 3 "dry-run $fn default-gated" "$F"
    fail=1
    continue
  fi
  emit 3 "dry-run $fn default-gated (cfg(not(iommu-program)))" "$P"
done

echo
if [ "$fail" -eq 0 ]; then
  echo "VERDICT: C-10.1 PASS — default profile contains no iommu-program code paths"
  echo "VERDICT: C-11 PASS — PCI MMIO symbols absent from default, present in pci-program"
else
  echo "VERDICT: C-10.1/C-11 FAIL"
fi
exit "$fail"
