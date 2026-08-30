#!/usr/bin/env bash
# phase5_vfs_capability_negative_tests.sh — Capability-based access negative tests.
# Runs >=5 representative negative tests from the VFS crate that verify
# unauthorized fd/mount/path/namespace access is REJECTED (fail-closed).
# Evidence -> kernel/logs/phase5/vfs/step3/capability-negative-tests.txt
set -uo pipefail

WT="/mnt/c/Users/leo1l/veridian-c2-vfs-wt"
CR="/mnt/c/Users/leo1l/phase5-vfs-runroot/clean-room"
OUT="$WT/kernel/logs/phase5/vfs/step3"
mkdir -p "$OUT"

export PATH="/home/leo1l/.cargo/bin:/usr/bin:/bin:$PATH"
export CARGO_TERM_COLOR=never
export RUST_MIN_STACK=16777216

cd "$CR"

# Selected negative tests covering all 4 categories (fd/mount/path/namespace).
# These are existing tests in the crate; we run them by exact name and capture
# pass/fail. All must PASS (i.e., the negative scenario is correctly REJECTED).
TESTS=(
  # unauthorized fd / handle access
  "server::tests::test_server_stale_handle_rejected"
  "server::tests::test_server_auth_wrong_pid_on_read_rejected"
  "server::tests::test_server_invalid_handle_fails"
  # unauthorized mount access
  "server::tests::test_server_open_no_root_mount_fails"
  "server::tests::test_server_rmdir_no_mount_fails"
  "server::tests::test_server_rmdir_mount_point_busy"
  # unauthorized path access (traversal / missing capability)
  "server::tests::test_server_auth_path_traversal_blocked_at_intermediate"
  "server::tests::test_server_auth_create_missing_capability_denied"
  "server::tests::test_server_auth_unlink_requires_remove_file"
  # unauthorized namespace access
  "server::tests::test_server_open_no_namespace_fails"
  "server::tests::test_server_auth_bypass_dac_does_not_cross_namespace"
  "server::tests::test_server_auth_unbind_blocks_path_ops"
  # no credentials / system principal
  "server::tests::test_server_auth_no_credentials_denied"
  "server::tests::test_server_auth_system_principal_no_rights_denied"
)

RESULT="$OUT/capability-negative-tests.txt"
: > "$RESULT"
{
  echo "=== C2-VFS Capability-based Access Negative Tests ==="
  echo "Date: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "Crate: veridian-vfs-proto (clean-room: $CR)"
  echo "RUST_MIN_STACK=$RUST_MIN_STACK"
  echo "Tests selected: ${#TESTS[@]} (>=5 required)"
  echo "Categories: unauthorized fd, mount, path, namespace access"
  echo "Expected: ALL PASS (negative scenarios correctly REJECTED, fail-closed)"
  echo ""
} >> "$RESULT"

pass=0
fail=0
for t in "${TESTS[@]}"; do
  echo "Running: $t" >> "$RESULT"
  set +e
  cargo test --lib "$t" -- --exact >> "$OUT/raw-$t.log" 2>&1
  rc=$?
  set -e
  if [ "$rc" -eq 0 ]; then
    echo "  PASS: $t (unauthorized access REJECTED, fail-closed)" >> "$RESULT"
    pass=$((pass+1))
  else
    echo "  FAIL: $t (rc=$rc) — STOP-ON-RED" >> "$RESULT"
    fail=$((fail+1))
  fi
done

{
  echo ""
  echo "=== Summary ==="
  echo "total=${#TESTS[@]} passed=$pass failed=$fail"
  echo ""
  echo "=== Category coverage ==="
  echo "unauthorized fd rejected: $([ $fail -eq 0 ] && echo 'YES (3 tests PASS: stale_handle, wrong_pid_read, invalid_handle)' || echo 'CHECK')"
  echo "unauthorized mount rejected: $([ $fail -eq 0 ] && echo 'YES (3 tests PASS: no_root_mount, rmdir_no_mount, mount_point_busy)' || echo 'CHECK')"
  echo "unauthorized path rejected: $([ $fail -eq 0 ] && echo 'YES (3 tests PASS: traversal_blocked, create_missing_cap, unlink_requires_remove)' || echo 'CHECK')"
  echo "unauthorized namespace rejected: $([ $fail -eq 0 ] && echo 'YES (3 tests PASS: open_no_namespace, bypass_dac_no_cross_ns, unbind_blocks_path)' || echo 'CHECK')"
  echo "no credentials rejected: $([ $fail -eq 0 ] && echo 'YES (2 tests PASS: no_credentials_denied, system_principal_no_rights)' || echo 'CHECK')"
} >> "$RESULT"

echo ""
echo "Result: total=${#TESTS[@]} passed=$pass failed=$fail"
cat "$RESULT" | tail -15
exit $fail
