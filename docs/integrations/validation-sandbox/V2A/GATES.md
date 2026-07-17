# V2A Gates

All targeted gates from neutral directory.

| # | Command | Exit | Result |
|---|---|---|---|
| T1 | `cargo fmt --manifest-path ... -p veridian-state-machine -- --check` | 0 | PASS |
| T2 | `cargo check --manifest-path ... -p veridian-state-machine` | 0 | PASS |
| T3 | `cargo test --manifest-path ... -p veridian-state-machine` | 0 | PASS (1 test) |
| T4 | `cargo clippy --manifest-path ... -p veridian-state-machine --all-targets -- -D warnings` | 0 | PASS |
| T5 | `cargo tree --manifest-path ... -p veridian-state-machine` | 0 | PASS |

## Test Results

```
running 1 test
test tests::test_runner ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Canonical test count = 1 (`test_runner`, 3 assertion-expression sites).

## Post-Gate Integrity

- `diff -ruN` canonical vs imported: exit 0
- All 5 blob IDs match upstream
- BOM preserved
- Edition `2021`
- `veridian-validation-core` unchanged (diff exit 0 vs `e2cf830`)
