# CORR-W2-CHOREO-POOL-HEADROOM — scope the custody door (Track U, corr/w2-choreo-pool-headroom)

Closes every finding in `docs/reviews/REVIEW-W2-CHOREO-POOL-HEADROOM.md`
(rev/w2-choreo-pool-headroom, REVISE 0c/1M/1m/5n) on top of the impl
head `ce76f2a0` (feat/w2-choreo-pool-headroom, PR #41). Scope:
`init/src/loader.rs` (the only production-code file), plus doc/
census/literal honesty edits in `bootcheck/src/choreo.rs`,
`docs/ring0/R0_14_BOUNDARY_1.0.md`, `docs/tracku/W2_CHOREO_POOL_HEADROOM.md`,
and `kernel/tests/r01a-host/src/r_slot_498.rs`. No ABI drift —
`shared/src/slot_layout.rs` and the frozen manifest are untouched.

## F-W2-CHOREO-POOL-HEADROOM-1 (major) — the unscoped SystemManager oracle

The finding: `choreo_rpc_thread` executed
`device_claim(out.words[1..5])` and `cnode_revoke(out.words[1])`
verbatim under init's SystemManager root — zero argument validation,
no per-op scoping. Any holder of the bootcheck-side WRITE mint could
`OP_REVOKE(1)` to cascade every spawn-derived cap, revoke a domain's
`cnode_slot`, or kill the door itself at 53; and `OP_CLAIM` could
claim arbitrary records into ANY registered cspace root — strictly
more authority than a claims-bearing domain holds.

The fix keeps the door a SystemManager proxy but scopes both verbs
server-side to the declared choreo territory, per the review's own
corrective text:

- **`choreo_rpc_revoke_permitted(slot)`** — refuses the protected set
  first: `CPTR_BOOTSTRAP_UNTYPED` (cptr 1), `CHOREO_RPC_SLOT` (52),
  `CHOREO_RPC_TCB` (53), `CHOREO_DOORBELL_SLOT` (499). Then admits
  only slots inside a DRIVER_DOMAINS spec's anchor band
  `anchor_base .. anchor_base + 2*requests.len()` — the spawn-time
  anchors at `+request_index` and the re-claim slots at
  `+requests.len()+ordinal` — excluding each spec's `cnode_slot` /
  `tcb_slot` so no band can ever cover the machinery. Every other
  init-root slot refuses.
- **`choreo_rpc_claim_permitted(packed, cnode, base, access, anchor)`**
  — admits only declared request tuples: a spec whose `cnode_slot`
  equals `target_cnode_cptr` (claims land only in the declaring
  domain's own cspace root), an `anchor_slot` inside that spec's
  band, and a declared request whose `device_claim_target(namespace,
  record_id)` re-packs to the claimed target with the request's own
  `base_slot` and `access`. This covers the entire legitimate flow —
  every bootcheck call site is
  `device_claim(packed(req), spec.cnode_slot, req.base_slot,
  req.access, anchor_base + requests.len())` — and nothing else.
- Refused verbs reply `u64::MAX`, the door's ordinary failure
  encoding, so honest callers keep their Ok/Err mapping and hostile
  ones get a refusal, never an oracle.

Pins: `f1_revoke_scoped_to_anchor_bands` +
`f1_claim_scoped_to_declared_tuples` in
`kernel/tests/r01a-host/src/r_corr_w2_choreo_pool_headroom.rs` — the
rev lane's expected-red needles (`CHOREO_RPC_OP_REVOKE =>
cnode_revoke(out.words[1])`, the bare `device_claim(out.words[1..5])`
arm) are gone; the gate functions and their band/tuple tests are
present verbatim.

## F-W2-CHOREO-POOL-HEADROOM-2 (minor) — length never consulted

The finding: the dispatch read `out.words[1..5]` / `out.words[1]`
without checking `RecvOutput.length` — a short message executed verbs
over stale buffer words.

The fix gates each arm: `CHOREO_RPC_OP_CLAIM if out.length >= 6` (op
tag + five args) and `CHOREO_RPC_OP_REVOKE if out.length >= 2` (op
tag + slot). Short messages and unknown ops both fall through to the
`_ => u64::MAX` refusal — no verb executes on missing operands.

Pin: `f2_short_message_refusal_gated`.

## F-W2-CHOREO-POOL-HEADROOM-3 (note) — partial provisioning leaks a live endpoint

The finding: `deliver_bootcheck_choreo`'s chain
`retype_endpoint → mint → retype_tcb → tcb_create → configure →
start` bailed with FATAL mid-way, leaving a live WRITE endpoint in
bootcheck's root with no server behind it — a future stray CALL
would wedge its thread.

The fix unwinds in reverse construction order inside the bail arm:

```rust
let _ = tcb_delete(CHOREO_RPC_TCB);
let _ = cnode_revoke(CHOREO_RPC_TCB);
let _ = cnode_revoke(CHOREO_RPC_SLOT);
```

Each leg is a kernel no-op on an absent cap (`tcb_delete` on an
unbound TCB, `cnode_revoke` on an empty slot — the same shape
`agent_unwind` already uses), so the same three calls cover every
bail depth; the endpoint revoke also cascades the bootcheck-root
mint when it landed. Chosen over reordering the mint last because
the endpoint must exist before the TCB can be bound to it — the
construction order is fixed, so teardown is the honest answer.

Pin: `f3_partial_provisioning_unwinds` — all three legs land before
the FATAL print in flattened source order.

## F-W2-CHOREO-POOL-HEADROOM-4 (note) — stale spec-mirror doc

The `ChoreoSpec`/`anchor_base` comment in `bootcheck/src/choreo.rs`
still described the deleted move-leg ("the first anchor this root
now holds", "the sweep moves `anchor_base..+requests.len()`
across"). Re-worded: `anchor_base` names the spec's band in INIT's
root — anchors never land in bootcheck's root; the RPC door revokes
at `anchor_base + index` and re-claims at `anchor_base +
requests.len()` on init's root. The loader-side `deliver` doc was
re-worded to match. Pin: `f4_spec_mirror_doc_reworded`.

## F-W2-CHOREO-POOL-HEADROOM-5 (note) — stale sub-500 census

`r_slot_498.rs`'s init-root occupancy table now records
`(52, 54, "choreo RPC endpoint + door TCB")` between the registry
endpoint and the 200.. band — a future slot allocator can no longer
collide with the door. Pin: `f5_census_records_door_slots`.

## F-W2-CHOREO-POOL-HEADROOM-6 (note) — duplicated door literals

`CHOREO_RPC_SLOT`/`CHOREO_RPC_TCB`/`BOOTCHECK_CHOREO_RPC_SLOT`/
`CHOREO_RPC_OP_*` exist as per-root local consts in both
`init/src/loader.rs` and `bootcheck/src/choreo.rs`. Moving them to
`slot_layout` would be a frozen-manifest amendment for a per-root
literal — the review's "at minimum" option is the honest one: both
definition blocks now cross-reference their twin by path, so a
renumber can't split the pair silently. The manifest is verified
clean (`no_abi_drift_claim_verified` in the rev pin still holds).
Pin: `f6_literals_cross_referenced`.

## F-W2-CHOREO-POOL-HEADROOM-7 (note) — "§2.4 preserved" framing

The door is a new init↔bootcheck wire protocol delegating
SystemManager-gated authority to a Minimal-profile caller. With the
F-1 scoping landed, the delegation is now bounded — so the framing
is made precise at all three sites the finding names:

- `choreo_rpc_thread`'s doc comment calls it "a SystemManager
  *proxy*" whose verbs are validated against the declared
  DRIVER_DOMAINS set before dispatch.
- `W2_CHOREO_POOL_HEADROOM.md`'s custody-door paragraph is renamed
  "**a SystemManager proxy with scoped verbs**" and names the gate
  shapes.
- `docs/ring0/R0_14_BOUNDARY_1.0.md` §7 gains a findings bullet
  recording the door, its delegation semantics, and the bounded
  scope — the §3/§4 cell tables are untouched (the r42_4 pin
  contract preserved).

Pin: `f7_proxy_framing_recorded`.

## Evidence — the scoped door serves the same legitimate flow

`tools/run-r38-2-tcg.sh --run-root kernel/logs/tcg-dma-unmap-w2-corr
--init-features ptvblk --intremap 1 --smp 1 --repeat 3 --timeout 300`
on this head: all three iterations carry the ordered chain
`choreo thread started` → `choreo up` → `anchor revoked` → `vblk
anchor revoked` → `re-claim gen=` → `vblk re-claim gen=` →
`pt gen2 caps live` → `choreography complete`, with
`custody door provisioning failed` and `doorbell retype failed`
absent — the scoped dispatch serves the identical legitimate flow
the impl evidenced. Pin: `evidence_chain_still_lands_scoped`.

## Files

| Path | Why |
|---|---|
| `init/src/loader.rs` | F-1/F-2 scoped dispatch + gates, F-3 unwind, F-4/F-6/F-7 doc+literal comments |
| `bootcheck/src/choreo.rs` | F-4 spec-mirror re-word, F-6 literal cross-ref, F-7 shim doc |
| `docs/ring0/R0_14_BOUNDARY_1.0.md` | F-7 §7 findings bullet |
| `docs/tracku/W2_CHOREO_POOL_HEADROOM.md` | F-7 custody-door framing |
| `kernel/tests/r01a-host/src/r_slot_498.rs` | F-5 census re-aim |
| `kernel/tests/r01a-host/src/r_w2_choreo_pool_headroom.rs` | impl-pin needles re-aimed to the scoped arms |
| `kernel/tests/r01a-host/src/r_corr_w2_choreo_pool_headroom.rs` | this lane's pins (9 tests) |
| `kernel/tests/r01a-host/src/lib.rs` | MODS/ROWS sorted admits + END decl + loader.rs LoC cell |
| `kernel/tests/r01a-host/src/r_{wave_a_c6,audit_merge8..14,mm_audit1}.rs` | LoC/total census re-aims |
| `kernel/tests/r01a-host/src/r_*.rs` (22 files) | TRACK-U census 452→453 re-aims (incl. two cross-file needles) |
| `TRACK-U-NATIVE-USERLAND.md` | this row, at END |
| `kernel/logs/tcg-dma-unmap-w2-corr/` | corr TCG evidence cell |
| `kernel/logs/solo-integration/corr-w2-choreo-pool-headroom.cmd.txt` | gate sidecar |

Gates: host suite green · `bash tools/check-abi-freeze.sh` rc=0 ·
`cargo check -p veridian-kernel --target x86_64-unknown-none` ·
TCG boot smoke ×3 green (verbatim tails in the sidecar).
