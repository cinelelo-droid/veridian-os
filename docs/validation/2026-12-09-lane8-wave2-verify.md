# Lane 8 wave-2 verification — Lane 3 proc + Lane 5 VB1 union on `eb61a1206`

**Base:** `eb61a12064595cd7c0d75ab4710241409f58a77a` (solo-integration tip,
wave-2 merged). **Branch:** `orch2/lane8-verify2`. **Scope:** independent
re-verification of the two production merges only — `d63e66a37` (Lane 3)
and `1dbbb0dff` (Lane 5) — plus sysarg refusal pins for the incoming
Lane 7 merge. Lane 8 made no Lane 3/5 code changes (read-mostly mandate).
No QEMU run (absent); nothing here claims BOOTED.

## Verdicts

| # | Item | Verdict |
|---|---|---|
| 1 | Registry replace-on-reregister, twin logic (`registry/src/table.rs` + `init/src/registry_srv.rs`) | **APPROVE** |
| 2 | Lifetime re-wait, same-waiter idempotent (`kernel/src/sched/lifetime.rs`) | **APPROVE** |
| 3 | Lifetime sweep of met (`Notified`) deaths (`sweep_abandoned_waiter`) | **REQUEST-CHANGES** (model correct; unwired) |
| 4 | Spawn admission gate (`kernel/src/sched/spawn.rs`) | **REQUEST-CHANGES** (model correct; unenforced) |
| 5 | VB1 values vs alpha origin (`shared/src/vbridge_contract.rs`) | **APPROVE** |
| 6 | VB1 alias removal (`shared/src/ldd_app_contract.rs`) | **APPROVE** with non-blocking nit |

Overall: **REQUEST-CHANGES** — both models are sound and host-pinned, but
items 3 and 4 are not enforced on any production path yet.

## Item evidence

### 1. Registry twin — APPROVE

Both implementations replace in place on re-register, and both check
replacement BEFORE capacity, so a restart rebind succeeds even on a full
table while a new name on a full table is refused:

- `registry/src/table.rs`: `register` scans for the key and overwrites
  the endpoint; `count >= N` refuses only new keys. Wired in
  `registry/src/main.rs` (`ServiceTable::<32>`, `REGISTRY_FULL` status 3
  preserved for the new-name-full case).
- `init/src/registry_srv.rs` REGISTER arm: same scan over the four name
  words; existing index overwrites `cptrs_ptr[existing]`, new names
  append only under `REGISTRY_SERVICE_CAPACITY`. Pre-existing silent-drop
  on full+new is unchanged (lookup then reports not-found).

Semantics tightening noted and approved: the old registry lookup compared
`ServiceName::to_str()` (bytes up to first NUL; invalid UTF-8 → `""`, so
two distinct invalid names alias-matched). The new code compares full
`into_words()` equality, matching the init twin. Names built via
`from_str` (zero-padded) behave identically; crafted wire names differing
after a NUL are now correctly distinguished. Last-writer-wins is the
documented linearization (single-threaded server loop).

### 2. Lifetime re-wait — APPROVE

`register_waiter` now returns `Parked` for the same waiter on an
`AwaitingExit` record and `Delivered(waiter)` for the same waiter on a
`Notified` record; a different waiter still gets `AlreadyRegistered` in
both states. First-terminal-wins, reap-once (`claim_status` full-identity
equality), and the generation barrier are untouched. Production-wired:
`scheduler.rs::exit_wait_register` forwards directly to `register_waiter`,
so a racing-wake retry re-parks instead of erroring.

### 3. Sweep of met deaths — REQUEST-CHANGES (wiring)

Model verdict: correct. Sweeping `Notified` records naming a deleted
waiter is sound — `claim_status` demands generation-equal identity, so no
live (or recycled-slot) thread can ever claim such a record; without the
sweep each kill-after-notify leaked one slot toward fail-closed
`TableFull`. The caller contract (MUST name a deleted thread; a freed met
death is unrecoverable) is documented on the function.

Blocking gap: `sweep_abandoned_waiter` has **zero production callers**
(`grep kernel/src/` finds only its definition). The delete path
(`delete_thread_identified_inner`) never invokes it, so the slot leak the
fix targets persists in production. Required follow-up (Lane 3): call the
sweep with the deleted thread's identity on the delete path, after the
kill stamp. Not fixed here per the lane mandate.

### 4. Spawn admission — REQUEST-CHANGES (enforcement)

Model verdict: correct. `validate_request` enforces deterministic
precedence (entry shape → entry mapped → args → caps → capacity),
validates fully before `SpawnTable::spawn` claims a slot (rejections
leave the ledger bit-identical, host-pinned), caps consulted windows at
`MAX_EXEC_WINDOWS` (extras ignored — fail-closed direction), and
`ExecWindow::covers` is overflow-safe.

Blocking gap: **no production caller exists** in `kernel/src/` —
`validate_request` / `SpawnTable` are exercised only by
`spawn_validation_tests` (the `spawn::*` hits in `component/consumer.rs`
are the unrelated `spawn_component`). The module is compiled into the
kernel (`sched/mod.rs`) as an `#[allow(dead_code)]` model, like the
lifetime door note, but no spawn path enforces it. Required follow-up
(Lane 3): wire `validate_request` into the process-creation door before
any slot claim, or downgrade the merge claim from enforcement to model.

### 5. VB1 values vs alpha — APPROVE

Every ported constant in `shared/src/vbridge_contract.rs` matches
`origin/alpha/l5-linux-bridge:shared/src/vbridge_contract.rs` verbatim:
window `[1,1]`, classes `0/1`, families `BLK=1/NET=2`, frame bounds
(`HDR=16`, `PAYLOAD=64KiB`, `NAME=32`, `DETAIL=256`, `INFLIGHT=64`), and
the contiguous §6 codes `1..=11`. Alpha constants not ported (opcodes,
magic, vsock ports, codec/session surface) are the documented ADR-0016
deferred set — absence is scoped, not drift. New authored surface
(`vb_decide.rs` typed negotiation/routing, `vb_frame_bounds.rs`
validators) is explicitly marked AUTHORED in-module and consumes the
contract constants rather than magic numbers; its refusal precedence
(unknown class > unknown family > membership; inverted > below/above) is
host-pinned.

### 6. Alias removal — APPROVE (nit)

The duplicate `VB_ERR_UNSUPPORTED_VERSION` / `VB_ERR_UNKNOWN_OP`
constants in `ldd_app_contract.rs` are deleted; all four uses (two
production, two test) now reference `crate::vbridge_contract::*`, and
`class_servable_at` matches on the `VB_FUNC_CLASS_*` constants. Numeric
contract unchanged (2 and 4). Nit, non-blocking: `export_permitted`'s
else-if still tests magic `func_class == 1 || func_class == 2` instead of
the `VB_FUNC_CLASS_BLK/NET` constants — values correct today, drift-prone
if the families ever move. Lane 5 follow-up candidate.

## Gates run (exact commands, from `/tmp`, shared target dir)

```text
CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target \
RUST_MIN_STACK=67108864 cargo test \
  --manifest-path kernel/tests/r01a-host/Cargo.toml \
  -- service_registry spawn_validation exit_notify
# test result: ok. 43 passed; 0 failed; 1183 filtered out

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target \
RUST_MIN_STACK=67108864 cargo test \
  --manifest-path kernel/tests/r01a-host/Cargo.toml \
  -- bridge vb_decide vb_frame vbridge ldd_app
# test result: ok. 40 passed; 0 failed; 1186 filtered out

CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target \
RUST_MIN_STACK=67108864 cargo test \
  --manifest-path kernel/tests/r01a-host/Cargo.toml
# test result: ok. 1212 passed; 0 failed; 19 ignored
# (integrated baseline 1207 passed / 19 ignored + 5 new lane8 pins)
```

Counts cross-check against the integrated baseline (1207 + 19), so the
shared target dir showed no foreign-test contamination. No QEMU, no disk
images; ~4.8G free disk untouched beyond the shared target dir.

## Task 2 — sysarg refusal pins (commit `7e843e042`)

New `kernel/tests/r01a-host/src/lane8_sysarg_refusals.rs`, 5 tests, all
`lane8_sysarg_*`-prefixed — no collision with the incoming
`sysarg_matrix_tests` names from `86b85108b` (verified by listing both
name sets). They pin the pre-merge substrate the Lane 7 matrix copies, on
seams mounted today (`user_range::validate_user_bounds`, `Capability`):

- zero-length passes for any pointer (incl. `u64::MAX`, kernel half);
- distinct `RangeOverflow`/`NotUserRange`, exact-end passes, +1 refused;
- `USER_CANONICAL_TOP` pinned to the 48-bit literal (the merge adds a
  third copy with equality const-asserts);
- missing-right refusal is pure (no mutation);
- a Null cap with all rights passes the rights leg alone, so the merge's
  explicit Null → `InvalidSlot` leg is load-bearing.

Deliberately not pinned: `UserCopyError::BufferOverrun` and per-variant
`resolve_send_caps` strings (new with the merge; `usercopy.rs` is not
host-mounted; Lane 7 pins them via its matrix). Expected merge friction:
both branches append modules in `lib.rs` — trivial orchestrator resolve;
`86b85108b` also touches `syscall/mod.rs`/`helpers.rs`/`usercopy.rs`,
none of which this lane touched.

## Blockers and limits

- Items 3/4 follow-ups belong to Lane 3; this lane was read-mostly by
  mandate and changed no Lane 3/5 code.
- QEMU absent in this environment: no boot claim is made or implied.
- Evidence is host-test + source inspection only; SMP/concurrency
  behavior of the wired re-wait path is inferred from the lock-held
  table operations, not observed under load.
