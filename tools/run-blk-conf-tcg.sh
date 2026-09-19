#!/usr/bin/env bash
# Planning-lane stopgap until Phase-27 closes; the staging block can then
# be folded into the runner proper (28.2 ledger note).
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
run_root=""

args=("$@")
for ((index = 0; index < ${#args[@]}; index++)); do
    case "${args[index]}" in
        --run-root)
            index=$((index + 1))
            run_root="${args[index]}"
            ;;
    esac
done

[[ -n "$run_root" ]] || {
    printf '[ERROR] --run-root is required\n' >&2
    exit 2
}

mkdir -p "$run_root"
runner_copy="$run_root/run-r26-milestone-tcg.blkconf.sh"
cp "$repo_root/tools/run-r26-milestone-tcg.sh" "$runner_copy"

anchor='    tar_entries+=(tcg_driver.elf)'
anchor_count="$(grep -Fc "$anchor" "$runner_copy")"
[[ "$anchor_count" -eq 1 ]] || {
    printf '[ERROR] expected exactly one tcg staging anchor, found %s\n' "$anchor_count" >&2
    exit 2
}

repo_root_q="$(printf '%q' "$repo_root")"
sed -i "s|^project_root=.*|project_root=$repo_root_q|" "$runner_copy"

python3 - "$runner_copy" <<'PY'
from pathlib import Path
import sys

path = Path(sys.argv[1])
text = path.read_text()
anchor = "    tar_entries+=(tcg_driver.elf)\n"
block = """    with_rustflags "$AGENT_RUSTFLAGS" \\
        cargo build --manifest-path "$project_root/conformance/blk-tcg-client/Cargo.toml" --target x86_64-unknown-none --release
    cp "$cargo_target/x86_64-unknown-none/release/blk-conf-tcg-client" "$stage/vfs_server.elf"
    tar_entries+=(vfs_server.elf)
"""
if text.count(anchor) != 1:
    raise SystemExit("staging anchor changed during wrapper generation")
path.write_text(text.replace(anchor, anchor + block, 1))
PY

set +e
"$runner_copy" "${args[@]}"
runner_status=$?
set -e

log_path="$run_root/logs/r26-milestone-tcg.log"
table_path="$run_root/blk-conf-table.txt"
if [[ -f "$log_path" ]]; then
    sed -n 's/.*\[BLK-CONF\] //p' "$log_path" > "$table_path"
else
    : > "$table_path"
fi

if grep -Fxq 'verdict=PASS' "$table_path"; then
    exit 0
fi
exit 1
