#!/usr/bin/env bash
set -euo pipefail
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
verify="$root/tools/verify-r02b-i3ar2-log.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
good="$tmp/good.log"
cat > "$good" <<'EOF'
[R02BI3A] INIT deadline honored clock=invariant-tsc duration_us=1 logical_id=1
[R02BI3A] SIPI deadline honored clock=invariant-tsc duration_us=1 logical_id=1
[R02BI3AR2] AP Online commit logical=1 epoch=1
[R02BI3A] AP progress deadlines honored clock=invariant-tsc logical_id=1 stage=Online
[R02BI3A] INIT deadline honored clock=invariant-tsc duration_us=1 logical_id=2
[R02BI3A] SIPI deadline honored clock=invariant-tsc duration_us=1 logical_id=2
[R02BI3AR2] AP Online commit logical=2 epoch=2
[R02BI3A] AP progress deadlines honored clock=invariant-tsc logical_id=2 stage=Online
[R02BI3AR2] final online mask mask=0x7 expected_aps=2
EOF
"$verify" --log "$good" --mode Success --expected-aps 2 --expected-mask 0x7
sed -i 's/$/\r/' "$good"
"$verify" --log "$good" --mode Success --expected-aps 2 --expected-mask 0x7
for mutation in duplicate-mask wrong-count overlap missing-commit; do
  cp "$good" "$tmp/$mutation.log"
  case "$mutation" in
    duplicate-mask) printf '%s\n' '[R02BI3AR2] final online mask mask=0x7 expected_aps=2' >> "$tmp/$mutation.log";;
    wrong-count) sed -i 's/expected_aps=2/expected_aps=1/' "$tmp/$mutation.log";;
    overlap) sed -i '3i [R02BI3A] INIT deadline honored clock=invariant-tsc duration_us=1 logical_id=2' "$tmp/$mutation.log";;
    missing-commit) sed -i '/AP Online commit logical=2/d' "$tmp/$mutation.log";;
  esac
  if "$verify" --log "$tmp/$mutation.log" --mode Success --expected-aps 2 --expected-mask 0x7; then
    echo "negative case unexpectedly passed: $mutation" >&2; exit 1
  fi
done
terminal="$tmp/terminal.log"
cat > "$terminal" <<'EOF'
[R02BI3A] INIT deadline honored clock=invariant-tsc duration_us=1 logical_id=1
[R02BI3A] SIPI deadline honored clock=invariant-tsc duration_us=1 logical_id=1
[R02BI3A] bootstrap timeout classified clock=invariant-tsc logical_id=1 stage=OnlineAuthorized
[R02BI3AR2] BSP terminal arbitration won logical=1 epoch=1 previous=SchedulerReady
[R02BI3AR2] late AP transition rejected logical=1 epoch=1 observed=Quarantined
EOF
"$verify" --log "$terminal" --mode PostInitTerminal --expect-late
sed '/late AP transition rejected/d' "$terminal" > "$tmp/terminal-missing-late.log"
if "$verify" --log "$tmp/terminal-missing-late.log" --mode PostInitTerminal --expect-late; then
  echo 'terminal negative case unexpectedly passed' >&2; exit 1
fi
printf 'PASS: synthetic R2 verifier negatives\n'
