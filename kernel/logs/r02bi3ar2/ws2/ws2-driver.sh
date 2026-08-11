#!/usr/bin/env bash
# WS2 bounded triage matrix driver (sealed baseline 552c5e7, i3ar2-wt worktree).
# Evidence collection only: no code changes, no timeout tuning.
# Runs using the untracked font are labeled "unsealed-asset context".
set -u

WT=/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-i3ar2-wt
ROOT=$WT/kernel/logs/r02bi3ar2/ws2
RUNNER=$WT/tools/run-r02bi3af-kvm.sh
FEATURES=r02b-i3af-hpet-tsc-calibration
export CARGO_TARGET_DIR=$WT/target-ws2
ESP=$ROOT/smp2-run1/esp
FONT_SHA=cef4087334a3af69cd8c435d87a08cc565356af1e9bc0318d72739eb3f393e50

mkdir -p "$ROOT"

causality_record() {
  cat > "$ROOT/BUILD-CAUSALITY.txt" <<EOF
WS2 build causality - sealed baseline 552c5e7 (worktree veridian-os-i3ar2-wt)
Date: 2026-08-11
Profile: cargo build -p veridian-kernel --target x86_64-unknown-none --features $FEATURES
CARGO_TARGET_DIR: $WT/target-ws2

1. font QUARANTINED (mv kernel/src/font8x16.raw /tmp):  EXIT 101
   error: couldn't read \`kernel/src/font8x16.raw\`: No such file or directory (os error 2)
   -> the ignored asset is a HARD BUILD DEPENDENCY (include_bytes! in kernel/src/framebuffer.rs:35)
2. font RESTORED (sha256 $FONT_SHA, unsealed-asset context): EXIT 0
   -> build succeeds only while the untracked/ignored font is present locally
Logs: build-no-font.log, build-with-font.log (this directory)
Conclusion: font blocker is a SUPPLY-CHAIN/BUILD blocker, not a boot-causality factor.
EOF
  echo "causality record written"
}

full_run() { # full_run <smp> <n>  (builds ESP on first use)
  local smp=$1 n=$2
  local root="$ROOT/smp${smp}-run${n}"
  if [ "$smp" = 2 ] && [ "$n" = 1 ]; then
    bash "$RUNNER" --run-root "$root" --features "$FEATURES" --smp "$smp" --timeout 90
  else
    die "full_run only for smp2-run1"
  fi
}

cell_run() { # cell_run <smp> <n>  (per-cell ESP copy for parallel safety)
  local smp=$1 n=$2
  local root="$ROOT/smp${smp}-run${n}"
  mkdir -p "$root/logs" "$root/esp"
  cp -r "$ESP/." "$root/esp/"
  bash "$RUNNER" --skip-build --esp "$root/esp" --log "$root/logs/r02bi3af-smp${smp}.log" \
      --features "$FEATURES" --smp "$smp" --timeout 90
}

batch() { # batch <smp> <first> <last>
  local smp=$1 first=$2 last=$3 n
  for n in $(seq "$first" "$last"); do
    echo "[ws2] smp$smp run$n start $(date -Iseconds)"
    cell_run "$smp" "$n"
    echo "[ws2] smp$smp run$n done $(date -Iseconds)"
  done
}

env_sweep() { # env_sweep <variant> <extra-args...>
  local variant=$1; shift
  local root="$ROOT/env-${variant}"
  mkdir -p "$root/logs"
  local ovmf_vars="$root/ovmf-vars.fd"
  cp /usr/share/OVMF/OVMF_VARS_4M.fd "$ovmf_vars" 2>/dev/null || cp /usr/share/OVMF/OVMF_VARS.fd "$ovmf_vars"
  local cmd=(qemu-system-x86_64 -m 256M -smp 2 -serial stdio -no-reboot -no-shutdown
    -drive "format=raw,file=fat:rw:$ESP"
    -drive "if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd"
    -drive "if=pflash,format=raw,file=$ovmf_vars" -display none)
  # default control args; overridden per variant
  local base=( -accel kvm -cpu host,migratable=off -machine q35 )
  case "$variant" in
    control)  base=( -accel kvm -cpu host,migratable=off -machine q35 ) ;;
    tcg)      base=( -accel tcg -cpu max,migratable=off -machine q35 ) ;;
    pc)       base=( -accel kvm -cpu host,migratable=off -machine pc ) ;;
    qemu64)   base=( -accel kvm -cpu qemu64 -machine q35 ) ;;
    hostplain) base=( -accel kvm -cpu host -machine q35 ) ;;
    shortto)  base=( -accel kvm -cpu host,migratable=off -machine q35 ) ;;
  esac
  local to=90
  [ "$variant" = shortto ] && to=30
  {
    echo "variant=$variant"
    echo "command=qemu-system-x86_64 ${base[*]} ${cmd[*]:2}"
    echo "timeout_s=$to"
  } > "$root/logs/variant.cmd.txt"
  timeout --foreground "${to}s" "${cmd[@]}" "${base[@]}" > "$root/logs/r02bi3af-smp2.log" 2>&1
  echo "variant=$variant exit=$?"
  sha256sum "$root/logs/r02bi3af-smp2.log"
}

die() { echo "[ws2-driver] ERROR: $*" >&2; exit 1; }

case "${1:-}" in
  causality) causality_record ;;
  full-run)  full_run "${2:-2}" "${3:-1}" ;;
  batch)      batch "$2" "$3" "$4" ;;
  cell)      cell_run "$2" "$3" ;;
  sweep)     env_sweep "$2" ;;
  *) echo "usage: $0 {causality|full-run|cell SMP N|sweep VARIANT}"; exit 1 ;;
esac
