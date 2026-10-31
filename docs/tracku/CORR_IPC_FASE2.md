# CORR-IPC-FASE2 — corrective lane for review PR #124

- **Lane:** `corr-ipc-fase2` · **Branch:** `corr/ipc-fase2`
- **Base:** `rev/ipc-fase2` @ `d03be60f1c5b` — the rev head already
  carried the `wave1/integration` merge, so
  `git merge origin/wave1/integration` was a no-op.
- **Verdict closed:** REVISE — 0c/1M/1m/0n (`docs/reviews/REVIEW_IPC_FASE2.md`)

## Findings

- **F-IPC2-REV-1 (major)** — `SYS_ERR_IPC_WOULD_BLOCK = u64::MAX-21`
  collided with the fused `SYS_ERR_IRQ_*` band:
  `SYS_ERR_IRQ_VECTOR` owns `MAX-21` post-corr-exp-irq.
  **Fix:** renumbered to `u64::MAX - 25` — the first free word
  below the `MAX-21..=24` band — in `shared/src/syscall_abi.rs` +
  `kernel/src/syscall/abi.rs`, the contract error table
  (`R0_E1_RING3_ABI_CONTRACT.md`), ADR `docs/adr/IPC-FASE2.md`,
  `docs/tracku/IPC_FASE2.md`, the lane sidecar and every
  pin/needle. `LAPSE_BAND_FLOOR` follows the renumber
  (`SYS_ERR_IRQ_BOUND` → `SYS_ERR_IPC_WOULD_BLOCK`): the lapse
  class stays closed, `is_lapse_word(WOULD_BLOCK)` classifies
  again, and below-floor test words moved `MAX-22` → `MAX-26`
  (`MAX-26` is now the first free word below the band).
  `kernel/src/syscall/mod.rs` carries zero wire drift — the
  `SYS_NBSEND`/`SYS_NBRECV` dispatch arms return the const by
  name. Freeze doc §2 census re-derived + §13 record row
  `corr-ipc-fase2`; manifest re-baked via the gated `--amend`
  path.
- **F-IPC2-REV-2 (minor)** — stale row-88-parked claims on an
  armed row. **Fix:** `PARKED_ROWS = [88]` machinery removed from
  `abi_gates` (plain `enumerate` density check restored — the
  ipc-fase1 row-85 convention), the lane pin's `!contains("=88;")`
  assert re-aimed to the armed census, and every ADR/tracku/
  sidecar/freeze/lib.rs-comment claim re-aimed: row 88 is armed
  by `SYS_IRQ_CONTROL` (A-EXP-IRQ-1) at the merged tip, with rows
  89/90 armed alongside it.

## Zero-edit constraint

`kernel/tests/r01a-host/src/r_rev_ipc_fase2.rs` is byte-identical
to the review head. Its `defect_*` pins assert the fixed shape and
flip green through the re-aimed production/doc cells; the live
collision-evidence pin (`rev_ipc2_rev1_collision_is_live_on_fused_tip`,
asserting `WOULD_BLOCK == IRQ_VECTOR`) goes red **by design** — it
asserts the old broken shape. Sibling census literals (the rev
file's own `537` TRACK-U assert) drift integrator-owned
expected-red — classified, not chased.

## Re-aimed cells (union-contradicted pins)

- `r_ipc_fase2.rs` — `MAX-25` asserts, `SYS_IRQ_CONTROL:u64=88`
  census assert, END decl disjunction.
- `r_shared_corr.rs` — floor RHS `SYS_ERR_IPC_WOULD_BLOCK`.
- `r_corr_exp_irq.rs` — floor assert + doc text (the floor "was"
  `SYS_ERR_IRQ_BOUND` at that tip).
- `r_d3_corr.rs`, `r_shared_audit1.rs`, `r_shared_rev1.rs` —
  below-floor test words `MAX-22` → `MAX-26`, armed census
  `n <= 25`, mint scan `n >= 26`.
- `abi_gates.rs` — `PARKED_ROWS` removed.

## Gates

```
cd / && RUST_MIN_STACK=16777216 cargo test \
  --manifest-path /home/ubuntu/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib
bash tools/check-abi-freeze.sh
cargo check -p veridian-kernel --target x86_64-unknown-none
python3 tools/freeze_manifest.py --amend -o conformance/abi-freeze-1.0.manifest.txt
```

Verbatim tails: `kernel/logs/solo-integration/corr-ipc-fase2.cmd.txt`.
PR base: `wave1/integration`.
