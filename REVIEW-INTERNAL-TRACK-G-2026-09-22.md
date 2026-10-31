# REVIEW-INTERNAL-TRACK-G — 2026-09-22 (Track G-rev)

Internal adversarial + fidelity gate over the merged AI pillar G1..G8 on
`hoplite/parion-f1e092d0` (head `f125da9`): **G1** charter
`kernel/docs/ARCH-DECISION-4-NATIVE-AI-PILLAR.md` (R-AI-1..5), **G2** the
`assist_engine/{tokenizer,model,decode}` crates, **G3** the ASSIST v1
contract + `assistant` domain, **G4** vfs→`mem_grant` staging, **G5** the
stories260k byte-exact leg, **G6** the `-smp1` migrator fix + quantized
forward, **G7** the instruct path + 96 MiB CDT-bound record, **G8** the
2 MiB grant frames + the SmolLM2-135M answer on TCG. Method: the merged
code was read adversarially against the R-AI rulings and the ASSIST wire
contract, and every ledgered milestone was re-derived from the raw logs
(`kernel/logs/g5*`, `g7`, `g8`, `g8b`, `track-u7`). Review lane — report,
never fix; no functional code was touched.

**Verdict: REVISE** — 4 major / 8 minor / 9 notes.

The pillar's spine is honest and the evidence chain reproduces verbatim:
`WGT_GRANT` → `WGT_STAGED` → `WGT_MODEL_OK` → `ASSIST_MODEL` →
`T5 pull-done` → `ASSIST_EVIDENCE_PASS` → `ASSIST_REGISTERED` →
`serving door=97` appears in order in both clean G8-generation logs, the
answer bytes are byte-identical across N=2 runs, the journal's
`nodes=49 huge=48 small=0 stores=1` re-derives exactly, and the engine
crates genuinely are `no_std` + `forbid(unsafe_code)` + zero-alloc.
The ASSIST session table is *not* death-blind — the U-rev-2 pattern is
structurally absent. What failed review is the adversarial surface and
the teardown paths: one wire-level bounds check that wraps into a panic,
one carve whose bound was derived for the wrong operand, and two grant
teardown paths that leak — one of which permanently bricks all later
grant provisioning. None of it is reachable on the committed evidence
runs; all of it is reachable on the wire or on a single failure edge.

## Findings

### M-G-1 (major) — `PROMPT_CHUNK` offset arithmetic wraps the bound check → panic → permanent service halt

`assistant/src/main.rs:694-703`:

```rust
ASSIST_OP_PROMPT_CHUNK => {
    let off = w[2] as usize;
    if off + ASSIST_CHUNK_BYTES > PROMPT_MAX {
        return err_reply(op, ASSIST_ERR_OVERSIZE);
    }
    for i in 0..5 {
        s.prompt[off + i * 8..off + i * 8 + 8]
            .copy_from_slice(&w[3 + i].to_le_bytes());
    }
    assist_reply(ASSIST_OP_ACK, 0)
}
```

`off` is the full client-controlled `w[2]`. The contract bound is
`byte_off + 40 ≤ 1024` (`shared/src/assist_contract.rs:141-142`), but the
check is `off + 40 > PROMPT_MAX` — for any `off > usize::MAX - 40` the
addition wraps (release) or panics outright (debug); in release the
wrapped sum passes the test and `s.prompt[off ..]` slice-indexes a 1 KiB
stage with an astronomical index → out-of-bounds panic. The domain's
panic handler is `main.rs:82-84`:

```rust
#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    userland_rt::halt()
}
```

One malformed 8-word message from *any* door client permanently kills the
assistant — no restart machinery exists, the service is dead for the
boot. R-AI-4's typed-refusal rule and the contract's "all refusals are
exactly one word" are both violated: this is an untyped death reachable
on the live wire. Same severity family as the U-rev-2 majors.

### M-G-2 (major) — `strs_carve` merge workspace bound is never derived against the carve slack → provider-stack overwrite on a crafted model

`assistant/src/main.rs:1506-1515`:

```rust
let merges_arr = tk.merges.unwrap();
// merge_strs is transient — the KV head region is unwritten
// until the first session's forward, so it doubles as the
// resolution workspace.
let strs_carve: &mut [&'static [u8]] = grant_slice(kv_off, merges_n);
if merges_arr.collect_str_into(strs_carve).is_err() {
    print("[ASSIST] ASSIST_MODEL_ABSENT reason=tk-merges\n");
    return;
}
```

The workspace is `merges_n` fat slices (16 B each) written starting at
`kv_off`. The only grant bound checked is line 1486,
`kv_off + kv_total > grant - PROVIDER_STACK_BYTES` — which bounds the KV
carve, *not* `merges_n * 16`. For a parseable model whose merge table
satisfies `merges_n * 16 > kv_total + slack`,
`collect_str_into` writes past the KV head, through the slack, and into
the live provider stack (or past the grant end → fault). Reachable in
practice only where KV is small relative to merges (e.g. a ~50 MiB blob
with a ~30 MiB merges blob and a tiny-`ctx` geometry passes the KV check
while `merges_n*16` overflows `grant - STACK` by megabytes). The
evidence model never trips it (SmolLM2: `48900*16 = 782 400` <
`kv_total 6 635 520`), but the hole is adversarial-file reachable —
fail-open where R-AI-4 rules fail-closed. The fat-slice fix's own pin
(`bpe_carve_layout_uses_fat_slice_offsets`, g8_hugepage.rs:402-419)
asserts the *persistent* carves; this transient carve is unpinned and
unbounded.

### M-G-3 (major) — `provision_domain_grant` failure exits never revoke the in-flight frame cap in `AGENT_MEM_GRANT_SLOT` → permanent provisioning brick

`init/src/loader.rs:601-634` — every mid-loop fail arm
(`frame_map` scratch fail, `frame_unmap` fail, `vspace_map_frame` fail,
`cnode_move` park fail) calls `revoke_grant_stores(store_idx + 1)` and
returns — but the just-minted frame cap sitting in `AGENT_MEM_GRANT_SLOT`
(490) is never revoked:

```rust
if cnode_move(AGENT_MEM_GRANT_SLOT, store_slot, in_store) == u64::MAX {
    print("[loader] failed to park grant frame cap\n");
    revoke_grant_stores(store_idx + 1);
    return false;
}
```

The cap stays live in slot 490. The next provision's first
`retype_frame_4k_from_into(src, AGENT_MEM_GRANT_SLOT)` hits the kernel's
occupied-destination refusal ("destination slot already occupied",
`kernel/src/cap/space.rs` ~1967) → `placed` stays false →
`revoke_grant_stores` → `return false`. A single transient mid-loop
failure permanently bricks *all* later grant provisioning (assistant and
any agent heap) for the boot, on top of the CDT node + cap leak.

### M-G-4 (major) — `spawn_unwind` never tears down a provisioned grant → up to 96 MiB leaked on post-provision abort; grant memory is spend-once regardless

`init/src/loader.rs:2336-2360` — the unwind revokes anchors, sync,
service slots, aux, stage slots, TCB, CNode — it never iterates
`GRANT_STORE_CNODE_SLOTS` (`[498, 892, 893, 894, 895, 896]`) and never
revokes `AGENT_MEM_GRANT_SLOT`. Any failure after the provision call
(loader.rs:2742 — DDENV map ~2838, service mint ~2987-3075, tcb start
~3082) leaves the whole parked grant — up to 48 huge frames + store
CNodes — live forever, unjournaled, and can additionally leave slot 490
occupied (then M-G-3 bricks provisioning too).

Deeper, worth stating: even a correct unwind cannot return the memory.
`free_frame_object` (space.rs:8545+) under `ParentRef::Untyped` destroys
the object but records "Carved from an untyped: the parent owns the
range" — the untyped watermark is monotone (`aligned_watermark` aligns
up and never retreats, space.rs:1979), so a revoked grant frame's range
is spent for the boot. `unmap_frame_translations` (space.rs:8638+) does
unmap-then-free correctly and fail-closed (a live/unproven translation
RETains the frame) — but nothing downstream ever re-issues the range.
Consequence: a respawned assistant cannot re-provision its grant — the
pool already spent those spans. For a never-respawned boot service this
is tolerable bookkeeping; for the agent-heap class it breaks the
lifecycle. Architect's call whether to declare spend-once or add a
child-freeing path.

### m-G-1 (minor) — gmem arm of `unmap_frame_translations` unmaps only a 2 MiB frame's first 4 KiB

`kernel/src/cap/space.rs` gmem arm (~8680s): `iv.covers_hpa(phys)` +
`gmem.unmap_4k(gpa)` — a single 4 KiB EPT clear per recorded mapping. For
a 2 MiB frame mapped huge into guest memory, the remaining 511 4 KiB
translations survive a revoke. Bounded today by the monotone watermark
(the memory can never re-issue to a second guest), and no TCG guest maps
grant frames — latent, no current hazard, but the arm is semantically
wrong for huge frames.

### m-G-2 (minor) — KV ring `len_tokens` saturates at wrap → RoPE `pos` freezes (latent)

`crates/microtensor-kv-cache/src/ring.rs:89-93,120-123` — on a full ring
`len_tokens` stops incrementing while `head_token` wraps; forward takes
`pos = kv.len_tokens()` (`gguf_model.rs:458`) → under wrap every new
token gets the same saturated position → silent quality corruption for
any wrap-allowed caller. In-domain unreachable (`fail_on_context_full:
true` stops at `ContextFull` before push). A generic-crate API wart:
`push_token` succeeds at full, but `len_tokens` lies about ring age.

### m-G-3 (minor) — contract's pull-lapse letter is broader than the implementation (deliberately, but the spec text drifts)

Contract (assist_contract.rs:98-104): "any `ERR` reply to a
session-carrying op" lapses the pull. Implementation: a foreign-tid op
returns `ERR BUSY` *before* `lapse_pull` runs — the owner's armed pull
survives a foreign probe. The implementation is correct (lapsing on
foreign-tid ERR would let any tid DoS a session's pull), but the
contract's stated rule doesn't distinguish an owner ERR from a BUSY.

### m-G-4 (minor) — `provision_zeroed_region` store radix is sized on pre-mint page count, not object count

`init/src/loader.rs` zeroed-region path — `store_radix` grows while
`1 << store_radix < pages` (pages = size/4096). A >16 MiB region refuses
(`radix > 12`) even though huge minting would park it in ~tens of
objects — the grant path re-derived per-object bounds (G8) but this
sibling wasn't updated. Over-conservative — fails safe — but a 17-33 MiB
heap region would die where the math says it fits; `LLM_HEAP_SIZE` sits
exactly at the 16 MiB edge.

### m-G-5 (minor) — DONE/ERR reply-word aliasing on pulled data words

`shell/src/main.rs` pull loop tests `w == ac::ASSIST_OP_DONE` and
`w & 0xffff_ffff == ASSIST_OP_ERR` on raw `u64::from_le_bytes` data —
a staged output word whose low u32 is `0x5c` is read as `ERR` (and a
word equal to `DONE` ends the pull early). Acknowledged in code as
"protocol-ambiguous by contract" — reachable only when staged bytes
happen to carry the op low-word (a NUL-heavy output). Contract-level
wart, not an impl bug; worth a contract note or an explicit DONE-tail
rule next version.

### m-G-6 (minor) — `WGT_STAGED` counts pulled words, not file bytes — ≤7 B pad over-count and a boundary false-refuse edge

`assistant/src/main.rs` stage loop accumulates `off` in pulled 8-byte
words; a model file whose size % 8 ∈ 1..7 over-stages by up to 7 B — a
boundary-fitting model whose true size ≤ grant can false-refuse. The
`want=8` probe at `room == 0` is boundary-exact otherwise; the rest is a
fidelity wart on the printed/stored count.

### m-G-7 (minor) — 4K+2M retype interleave strands skipped spans per untyped (pool fragmentation class)

`space.rs:1979` `aligned_watermark = (watermark + object_size - 1) &
!(object_size - 1)` — a huge mint aligns up, and the watermark is
monotone → any span skipped for alignment on a mixed-granularity untyped
is permanently stranded. The grant journal (`huge=48 small=0`)
re-derives exactly — but it records parked objects, not stranded spans;
under interleave the effective pool shrinks faster than `grant_pages`
implies. (The 96 MiB all-huge evidence path strands nothing; the class
shows up only when a pool slot serves both granularities.)

### m-G-8 (minor) — layer tensor dims are never cross-checked against the model config

`gguf_model.rs` validates `embd` (352-354) and `output.weight`/tied
(362-364) shapes only; the nine per-layer tensors (`attn_norm`, `wq`,
`wk`, `wv`, `wo`, `ffn_norm`, `gate`, `up`, `down`) are `need()`'d
presence-only. `matvec`/`dequant_row` bound against each tensor's own
byte extent, so under-declared dims fail typed at first forward
(`row out of bounds`) — fail-visible — but over-declared or
config-inconsistent dims within extent produce silent wrong math.
Malformed-model validation gap; bounds never break.

## Nits (report-not-fix)

- **n-G-1** — `crates/microtensor-kv-cache` uses `#![deny(unsafe_code)]`
  where R-AI-2's convention is `#![forbid(unsafe_code)]` (deny can be
  locally `#[allow]`'d; forbid cannot).
- **n-G-2** — `NEXT_SID` (u32) / `CLOCK` (u64) wrap: sid aliasing after
  2^32 HELLOs, theoretical.
- **n-G-3** — `render_out` 128 B piece bound silently truncates verbose
  markers.
- **n-G-4** — the LRU eviction leg is never exercised in committed TCG
  evidence (T12 mints a fresh sid; no run fills all 4 slots). Evict path
  is host-reviewed only; the code comment defers it to a multi-client
  leg — coverage gap, not dishonesty.
- **n-G-5** — `char::is_alphabetic` is a documented superset of `\p{L}`
  in the pretok (declared divergence).
- **n-G-6** — GGUF reader skips tensor-overlap sanity and
  `tensor_count == 0` leaves `data_start` loose; bounds are still
  enforced everywhere reads happen — malformed-file fidelity edges only.
- **n-G-7** — `AGENT_MEM_NEXT_SRC` cursor updates asymmetrically (pins
  on 4K-exhaust probe, advances on huge success) — cosmetic bookkeeping
  skew in source selection.
- **n-G-8** — stale comment: T4i leg text says `ctx≈38`; the log prints
  `ctx=36` (the ctx value itself re-derives correctly — comment drift).
- **n-G-9** — RESET ACKs with the stale engine when `new_engine`
  returns None (reachable only when the model was never armed → dead
  edge; contract says RESET drops KV).

## Axis-by-axis verdicts

1. **R-AI-* compliance** — R-AI-1 compliant: `requests=&[]`,
   `claim_span` EMPTY, `service=Some` (door band 643-650, serving door
   97 in the service band), claims-free. The `grant_untyped:true`
   bootstrap untyped (4 MiB at child slot 1) is the standard
   minimal-root shape shared by vfs/console — a note, not a violation.
   R-AI-2 compliant with one nit (deny-vs-forbid on the shared kv crate);
   all three engine crates `#![no_std]` + `#![forbid(unsafe_code)]`,
   `alloc::vec::Vec` confined to `#[cfg(test)]`, no `allow(unsafe_code)`,
   `std` impls `cfg(feature="std")`-gated. R-AI-3 compliant: weights
   arrive only through the declared grant via vfs staging;
   `G7_MODEL_FILE` is a build-time re-point that dies unreadable and is
   staged fail-closed. R-AI-4 **violated-by-bug** → M-G-2 (and M-G-1's
   untyped panic on a service domain is the same fail-open class on the
   wire). R-AI-5 compliant: zero llama.cpp/vsock/LDD in production code —
   doc-comment parity references only; `vbridge`/vsock legs appear only
   in vmm_smoke/pt harness files outside the serving path.
2. **Contract soundness** — HELLO window sound (`vmin>vmax → MALFORMED`
   then negotiate → disjoint `UNSUPPORTED_VERSION`; `(2,9)`→None,
   `(0,9)`→1 per max-of-intersection). Session table is **not**
   death-blind: `alloc_slot` (main.rs:318-339) evicts the LRU session at
   capacity with an evict marker; `find_owner` enforces one session per
   tid; `NEXT_SID` monotone; owner-tid binds to the kernel-authenticated
   `out[0]` sender (unforgeable) — the U-rev-2 brick pattern is
   structurally absent. Pull/reset/close are D3-faithful (lapse on
   non-NEXT, ERR-to-session, ABORT/RESET/CLOSE, DONE-at-end; NEXT
   unarmed → BAD_STATE). ERR alphabet closed at 10. Stage bounds are
   boundary-exact — except the wrap hole (M-G-1) and the BUSY-lapse
   letter divergence (m-G-3).
3. **Engine correctness** — SPM loop bound (≤n−1 merges) + BPE
   leftmost-tie merge order + byte-level bijection verified; smollm and
   llama-bpe pretok reproduce their regex semantics including the
   `\s+(?!\S)` backtracking edge. GGUF v3 reader is bounds-checked
   end-to-end (truncated/corrupt → typed Err; GGUF has no checksum field
   — integrity is fetch-time sha256 pinning `bcc3af28..4b03`, declared
   honestly). Decode invariants sound (`emitted ≥ max_new` bound, EOS,
   typed ContextFull). All five quant block layouts verified against
   `ggml-quants.c`. G8 carve fat-slice fix is **structurally pinned**
   (`bpe_carve_layout_uses_fat_slice_offsets` asserts the 16/4/16-byte
   offsets and refuses the stale 8-byte forms). Residuals: m-G-2 (latent
   wrap), m-G-8 (unchecked layer dims), n-G-6.
4. **Grant machinery** — minting verified: probes advance the shared
   cursor on success only, `aligned_watermark` semantics match the
   kernel (failed retype consumes nothing → huge probe retry-safe);
   journal arithmetic re-derives exactly (`grant_pages=24576
   nodes=49 huge=48 small=0 stores=1` = 48 parked + 1 radix-12 store);
   `map_huge_page` W^X/2MiB-align/PDE-absent/shootdown-rollback verified;
   provision-store bound re-derives (`parked >> 12` indexes 6 stores;
   `bytes/4096 ≤ GRANT_MAX_PAGES` caps the index at 5). Failures:
   M-G-3, M-G-4 (teardown), m-G-1 (gmem tail), m-G-4 (radix on pages),
   m-G-7 (interleave stranding).
5. **Evidence honesty** — milestone chain reproduced verbatim from raw
   logs (below). N=2 byte-identical claim verified: `T5 pull-done`
   output identical across `g8` iter1 and `g8b` iter1. Failed/timeout
   iterations are kept and named honestly
   (`timeout-bound/iter2-pagefault.log`, `iter3-ctxfull-park.log`,
   `iter4-gen-timeout.log`; the g8 cmd.txt records
   `iter2_chainG7=broken` with `marker_missing` fields — no overclaim).
   Mailbox-transport legs declared honestly; real-IPC door evidence
   exists separately in the U7 log (`[ASK] sid=3`, `emitted=96`).
   Host legs never double-claimed as TCG. `ctx=36` re-derived from the
   printed carve constants.
6. **Cross-track interactions** — no U-corr2 collision: ASSIST wire ops
   0x50-0x5d are disjoint from D3's ≤0x43 band; the assistant's vfs
   session is a *client* of D3's reaping (CLOSES fd then the session at
   stage end — U.4 teardown verified), and its own session table is
   independent. `bench` = a bounded 4096-iteration spawn demo, unrelated
   to the engine. Migrator `-smp1` gate evidenced live on the wire
   (`skew only vs absent cores, migrator gated (online=1)`).
7. **Hygiene** — `tools/gguf_v1_to_v3.py:47` carries `7: (32, 24)` — the
   Q5_1 ride-along landed. `-smp1` gate covered. No unbounded spin in
   production paths (door loop by design; pulls bounded by stream end;
   `VFS_LOOKUP_RETRIES` cfg-bounded 1<<22/64; unarmed-pull bound is the
   runner's QEMU timeout, declared). Carve arithmetic non-wrapping
   except the M-G-2 hole. ZERO checksums in GGUF is a format property,
   not a skipped check — the sha256 pin is the integrity story.

## Evidence reproduction (the greps, verbatim)

```
# G8 iter1 — kernel/logs/g8/logs/g7-instruct-tcg.r1.log
515   [loader] grant_pages=24576 nodes=49 huge=48 small=0 stores=1
525   [ASSIST] WGT_GRANT base=0000600000000000 bytes=100663296
90471 [ASSIST] WGT_STAGED bytes=91893088
90472 [ASSIST] WGT_MODEL_OK bytes=91893088 tensors=272 meta=37 name=Smollm2 135M 8k Lc100K Mix1 Ep2 params=134515008 f32_tensors=61 other_tensors=211
90475 [ASSIST] ASSIST_MODEL … vocab=49152 dim=576 layers=30 heads=9 kv_heads=3 head_dim=64 hidden=1536 ctx=36 codec=bpe specials=17 tk_bytes=1765440 kv_bytes=6635520 stack_bytes=131072 grant_used=100646912
90483 [ASSIST] T4i instruct-prompt bytes=72
90486 [ASSIST] T5 pull-done out="A microkernel is a type of operating system that is implemented as a separate, independent, and lightweight kernel kernel"
90503 [ASSIST] ASSIST_EVIDENCE_PASS
90506 [ASSIST] ASSIST_REGISTERED name=assistant
90507 [ASSIST] door loop live
90508 [ASSIST] serving door=97

# G8b iter1 — kernel/logs/g8b/logs/g7-instruct-tcg.log (byte-identical answer)
195407 [ASSIST] ASSIST_MODEL … ctx=36 codec=bpe … grant_used=100646912
196843 [ASSIST] T5 pull-done out="A microkernel is a type of operating system that is implemented as a separate, independent, and lightweight kernel kernel"
197660 [ASSIST] ASSIST_EVIDENCE_PASS / 197663 ASSIST_REGISTERED / 197665 serving door=97

# G7 (SPM leg, 5 MiB grant) — kernel/logs/g7/run3-postrebase/logs/g7-instruct-tcg.log
477   [ASSIST] WGT_GRANT … bytes=5242880
3377  [ASSIST] WGT_MODEL_OK … name=tinyllamas-stories-260k params=292800 …
3380  [ASSIST] ASSIST_MODEL … ctx=512 codec=spm specials=0 tk_bytes=0 kv_bytes=2621440 … grant_used=3948544
3395  [ASSIST] T5 pull-done out=", there was a little girl named Lily. …"
3417  ASSIST_EVIDENCE_PASS / 3422 serving door=97

# G5 run1 (4 MiB grant) — kernel/logs/g5/run1/logs/g5-realmodel-tcg.r1.log
470   WGT_GRANT bytes=4194304 / 299450 STAGED bytes=1185344 / 299481 PASS / 299486 door=97

# Carve arithmetic re-derived (self-consistent):
#   tk_bytes  = 49152*16 + 49152*4 + 48900*16 = 1,765,440  ✓
#   kv_words  = 30*3*64*36 = 207,360 → kv = 4*2*207360*4 = 6,635,520  ✓
#   slack     = 100,663,296 − 131,072 − 93,659,136 − 213,504 = 6,659,584
#   ctx_cap   = 6,659,584 / 184,324 = 36  ✓ (ctx=36 printed)
#   nodes     = 48 + (48+4095)/4096 = 49  ✓
```

## Refusal-path audit

| Probe | Expected | Observed | Class |
|---|---|---|---|
| HELLO vmin>vmax (3,2) | ERR MALFORMED | `main.rs:607` typed | ok |
| HELLO disjoint (2,9) | ERR UNSUPPORTED_VERSION | `main.rs:610-611` | ok |
| HELLO re-send same tid | SESSION same sid (idempotent) | verified | ok |
| non-HELLO hi32≠0 | ERR MALFORMED before sid resolve | verified | ok |
| PROMPT byte_len 0 / >40 | ERR OVERSIZE (contract-consistent) | `main.rs:680` | ok |
| PROMPT_CHUNK off+40 wrap | **typed refusal** | **panic → halt** | **M-G-1** |
| COMMIT total 0 / >1024, max_new 0 / >256 | ERR OVERSIZE | `main.rs:708+` | ok |
| NEXT unarmed | ERR BAD_STATE | T6 log line | ok |
| unknown op | ERR MALFORMED | T7 log line | ok |
| foreign-tid session op | ERR BUSY (no lapse) | verified | m-G-3 spec drift |
| CLOSE dead sid | ACK (idempotent) | T10/T11 | ok |
| model too large for grant | WGT_REFUSED / WGT_FAIL typed (never panic) | `stage_demand_fits` preflight + loop bound | ok |
| crafted merges (merges_n·16 > slack) | typed refusal | **OOB write past grant** | **M-G-2** |
| provisioning mid-loop fail | full unwind | **cap left in slot 490 → brick** | **M-G-3** |
| post-provision abort | grant teardown | **≤96 MiB leaked** | **M-G-4** |
| truncated/corrupt GGUF | typed Err | reader bounds-checked | ok |
| layer dims ≠ cfg | typed refusal | silent wrong math / typed row-oob | m-G-8 |

## Suite honesty

Scoped run, this tree:
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`
→ **2510 passed / 0 failed / 19 ignored** + 19 doctests — the ≥2510 gate
holds (U-rev-2 verified 2502/0/19; the pillar's pins grew the count).
No `g_rev` structural pins added — convention is report-only for review
lanes (the U-rev-2 commit carried report + ledger row + sidecar only).

## Diff hygiene

Review lane — zero functional edits, nothing to audit in this diff.
On the merged lanes: the G8 carve fix carries a real structural pin
(g8_hugepage.rs:402-419 asserts the fat-slice offsets and refuses the
stale 8-byte forms); the contract pins on the ASSIST alphabet/bounds are
restated honestly; nothing was loosened to pass.

## Exit recommendation

**REVISE.** Corrective scope, precisely:

1. **M-G-1** — PROMPT_CHUNK (and audit every `w[..] as usize` index
   site): the bound becomes `off > PROMPT_MAX - ASSIST_CHUNK_BYTES` or a
   `checked_add`; same shape anywhere a wire word indexes a stage.
2. **M-G-2** — bound the transient carve: extend the pre-KV check to
   `kv_off + max(kv_total, merges_n * 16) > grant - PROVIDER_STACK_BYTES`
   (or an explicit `merges_n * 16 ≤ kv_total` derivation before
   `grant_slice`), pinned by a host test.
3. **M-G-3** — revoke `AGENT_MEM_GRANT_SLOT` on every post-mint fail arm
   in `provision_domain_grant` (incl. the `cnode_move` fail arm).
4. **M-G-4** — teach `spawn_unwind` the grant (revoke the parked store
   CNodes + slot 490 once provisioned); separately, the architect calls
   whether `ParentRef::Untyped` ranges stay spend-once for the boot or
   earn a child-freeing path — a respawned grant domain cannot
   re-provision today.
5. Minors named for the same lane: gmem 2 MiB tail unmap (m-G-1);
   `len_tokens` wrap semantics or a documented no-wrap guarantee
   (m-G-2); contract text vs BUSY lapse (m-G-3); zeroed-region radix on
   object count (m-G-4); DONE/ERR data-word rule (m-G-5); staged-byte
   count fidelity (m-G-6); interleave stranding record (m-G-7); layer
   dims vs cfg (m-G-8). Nits fold in passing; the TCG eviction leg
   (n-G-4) deserves a 5-session evidence run in whichever lane lands
   next.
