# AUDIT-REPORT-LLM-1 — the eighth external audit (the llm_agent inference core)

**Engagement:** lane `audit-llm-1` — the external adversarial audit
cycle over the "AI pillar" surface: the `llm_agent` domain + the
inference stack the commissioned scope names (GGUF/weights parsing,
tokenizer, forward pass, KV cache ctx bound, sampler), the
quantization math (the G6 quant migrator + dequant blocks), the
session/prompt splice path, the no_std/arena discipline, and claims
honesty — commissioned by the architect under the prior cycles'
conventions (`AUDIT-REPORT-D3-SESSION-1.md` et al., replicated
verbatim: anchors re-derived, findings filed with file:line +
reproduction shape, zero fabricated severities, CONFORMANT never
claimed without evidence). `llm_agent` was never audited as a
surface — the "AI pillar" claim rides on it.

**Naming note (scope remap, evidence-first):** `llm_agent/` is NOT
the inference engine — it is the microtensor validation + SMP bench
domain (its own `microtensor.rs`, no GGUF/tokenizer/sampler/KV/
prompt path). The commissioned surfaces 1–3 live in
`assist_engine/` (`model` = GGUF reader + ggml block decode,
`tokenizer` = BPE/SPM/pretok/bytes, `decode` = engine + sampler +
`GgufModel`/`TinyTransformer` forward impls),
`crates/microtensor-kv-cache/` (ring/paged/multi/layout/planner),
and the prompt path in `shared/src/assist_toolcall.rs` +
`userland_rt/src/toolcall.rs` + `assistant/src/main.rs`. Both layers
are audited — the domain layer and the engine layer it feeds.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`,
branch `audit/llm-1` at `477f4447`. All file:line cites re-derived
by content search — the pin file
(`kernel/tests/r01a-host/src/r_llm_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** a crafted weights/transcript surface — safetensors
header bytes on the staged WEIGHTS vaddr, GGUF declared dims/types
(strides, offsets, per-layer shapes), tokenizer vocab counts + BPE
merge tables, hostile quant blocks (f16 scale bits, packed nibbles,
zero points), malformed transcript records (u16 lengths, foreign
`assist_mem_*` names), oversized prompt/memory injects, and the
crate's own advertised modes (sliding-window KV wrap). Plus the
SMP job protocol's cross-thread races and the IPC surface a
misbehaving peer can exercise.

**Method:** source-level re-derivation of every anchor at
`477f4447`; mechanical reproduction on the host where a reproducer
exists (the pin file carries arithmetic models of the filed arms —
the `8+n` header wrap, the i8 zero-point subtraction range, the
wrap-mode `len_tokens()` saturation); the arena carve arithmetic
re-derived against `assistant/src/main.rs:load_real_model` and the
published G10 bound analysis. Amendment-class items are marked for
the architect, not filed.

---

## A. Surfaces table (anchors re-derived at `477f4447`)

| # | Commissioned surface | Real anchors | Disposition |
|---|---|---|---|
| 1 | `llm_agent/src/` — model runner | `llm_agent/src/main.rs` — `_start` :63-89 (heap → SMP workers → smokes → `run_microtensor_validation` :80 → `register_with_naming_server` :82 → `wait_for_vision_agent` :83 → idle loop); `run_microtensor_validation` :91-208 (unconditional `from_safetensors_ptr(WEIGHTS_VADDR)` :95-97); SMP job protocol :60-61, :291-321 worker loop, `publish_job_common` :435-445 (clears `JOB_DONE_BITS` before generation bump), `wait_for_worker_idle` :497-508 + `wait_for_workers` :510-542 (both proceed past timeout); `llm_agent/src/microtensor.rs` — `from_safetensors_ptr` :228-245, `signed_nibble` :171-183, `scale_for` :186-193, `from_int4_parts` :144-168, `matmul_int4_scalar_into` :425-447, AVX2 kernels :569-670 | **findings-filed** (F-LLM-1-1 header-wrap, F-LLM-1-3 SMP done-bits, F-LLM-1-4 i8 zp wrap, F-LLM-1-5 absent-weights fault, F-LLM-1-7 nibble inversion) — the domain runs no inference: it registers a name then idles; its whole parse surface is `from_safetensors_ptr` |
| 2 | quantization math | G6 migrator `tools/gguf_quantize.py` — reference quantizers :85-159 (`lo=elem i / hi=elem i+16` pack, LE-u32 qh for Q5_*); Rust decode `assist_engine/model/src/ggml.rs` — 5 block types :117-303 (Q4_0 18B/Q4_1 20B/Q5_0 22B/Q5_1 24B/Q8_0 34B), `byte_size` :81-89 fails closed on n%32≠0, per-block `parse` buf-len + `dequantize` out-len bounds, `f16_to_f32` :93-115 (NaN/inf propagate); `assist_engine/decode/src/gguf_model.rs` `dequant_row` :131-236 (per-arm `checked_mul` strides + `off + blocks*BS > data.len()` fail-closed); `llm_agent` INT4 `signed_nibble`/`matmul_int4_scalar_into`; `crates/microtensor-core/src/quant/int4.rs` (even→LOW nibble, all bounded) | **findings-filed** (F-LLM-1-4 zp-wrap on llm_agent's dequant, F-LLM-1-6(f) NaN/inf scale propagation, F-LLM-1-7 cross-lib nibble inversion) — the ggml block strides are all checked-mul'd and extent-bounded; the G6 packer and ggml.rs decode agree bit-for-bit on nibble/bit layout |
| 3 | session/prompt path | `shared/src/assist_toolcall.rs` — closed verb alphabet, `TOOL_TAG_MAX=96` window, `mem_name_ok` `assist_mem_<slug>` grammar, `tool_turn_within_prompt` const-assert, `compose_prompt` (history then memory whole-record drops; `preamble`/`turn` untrimmed); `userland_rt/src/toolcall.rs` — `assist_turn` chunked ≤40B PROMPT path, `mem_collect`/`inject_compose` :855-1135 (bounded LS census + `MEM_INJECT_FILE_MAX` + `+? more` honesty), `tool_loop` TOOL_BUDGET; `assistant/src/main.rs` — Session hist store, `turn_record_len` u16 bound-walk, `evict_oldest_turn` whole-turn, `load_transcript` strict parse + `hist_witness` provenance tag :1299, `generate_v2` :1315 rebuilds engine per turn from the rendered splice (KV = splice exactly) | **CONFORMANT on the desync question** (findings-filed on honesty nits — F-LLM-1-6(g)) — KV/transcript desync is impossible by construction: the engine is rebuilt per turn over the rendered splice; transcript records are bound-walked on RESUME and re-validated at every render; every injected length is bounded before concat |
| 4 | KV cache + ctx bound | `crates/microtensor-kv-cache/src/ring.rs` — `push_token` :71-102 always wraps (len saturates at cap, head mod cap), `len_tokens` :49-56 contract comment; `layout.rs` :117 checked_mul `required_len` + 4-index `offset`; `paged.rs`/`multi.rs`/`planner.rs`/`storage.rs`/`ring3_adapter.rs`; `assist_engine/decode/src/engine.rs` — `context_full` gate `fail_on_context_full && kv.is_full()` (the ring has no fail-on-full of its own); `gguf_model.rs:479`/`stub.rs:334` `pos = kv.len_tokens()`; `assistant/src/main.rs` `kv_bufs(i)` carve + `new_engine` `fail_on_context_full: true` :581 | **findings-filed** (F-LLM-1-2 wrap-mode RoPE freeze, F-LLM-1-8 paged return wart) — the ctx=36 carve bound `kv_off + kv_total.max(merges_n*16) > grant − PROVIDER_STACK` is fail-closed; the ring wraps honestly; the defect is the model's pos derivation, not the ring |
| 5 | GGUF/tokenizer/forward + claims honesty | `assist_engine/model/src/reader.rs` — magic/v3, MAX_ALIGNMENT=1<<20 pow2, checked align, offsets %alignment==0, `end = file_offset + byte_len ≤ data.len()` (tensor-offset overlap accepted); `value.rs` all reads bounded; `vocab.rs` sorted-index validation; `bpe.rs` merge loop strictly shrinks; `spm.rs` idem; `gguf_model.rs` `load()` arch=llama + MAX_LAYERS=32 + head divisibility + per-layer shape checks; `sampler.rs` Greedy-only | **findings-filed** (F-LLM-1-6 claims-honesty cluster) — every untrusted index is bound-checked on this layer; the honesty nits are the header-skip-only "safetensors parse", the advertised-but-absent sampler modes, and the registered-but-unserved `llm_agent` name |

## B. Surface dispositions

### B.1 — `llm_agent` domain + microtensor: **findings-filed** (F-LLM-1-1, -3, -4, -5, -7)

The domain is a bench: `_start` inits the heap, starts ≤4 SMP
workers, runs kv/microtensor smokes, runs `run_microtensor_validation`
(f32 + int4 + SMP benches), registers `llm_agent`, drains ONE vision
frame, then yields forever. Its only untrusted-input surface is
`from_safetensors_ptr` over the loader-staged weights — and that
surface is where the major lives (F-LLM-1-1). The SMP job protocol
is the domain's other real mechanism — correct under normal
scheduling, with a stale-generation hole under worker stalls
(F-LLM-1-3). `scale_for`'s PerGroup layout is bounded by the
`from_int4_parts` asserts; the int4 dequant has an i8 zero-point
wrap (F-LLM-1-4); the nibble convention inverts the rest of the
tree (F-LLM-1-7). `matmul_*` kernels are bounded, `can_use_avx2_*`
gates alignment + cpuid + divisibility correctly, and every assert
is fail-closed (panic, not silent).

### B.2 — GGUF reader + ggml dequant + tokenizer: **findings-filed** (F-LLM-1-6(e),(f))

`GgufFile::parse` is the exemplar shape — every declared count is
bound-checked before use (magic, v3-only, alignment pow2 ≤1MiB,
tensor `end ≤ data.len()`), and `GgmlType::from_code` fails closed
on unknown codes (K-quants rejected, not guessed). Two residual
notes: overlapping tensor offsets are not rejected (two tensors may
alias — bounded reads either way), and `f16_to_f32` propagates
inf/NaN scales into dequant output (bounded — a NaN weight file
yields NaN activations, no UB, no fault). The tokenizer layer
(BPE/SPM/pretok/bytes/vocab) is clean: merge loops strictly shrink,
vocab indices are validated, decode is out-bounded.

### B.3 — decode engine + forward: **findings-filed** (F-LLM-1-2, F-LLM-1-8)

`Engine::generate` is fail-closed on every named bound
(EmptyPrompt, TokenOutOfVocab pre-prefill AND post-sample,
ContextFull gated on `fail_on_context_full`, OutputFull). The wrap
mode is advertised in `StopReason::ContextFull`'s docs — and both
real `ForwardModel` impls derive `pos` from `kv.len_tokens()`,
which the ring's own docstring forbids for wrap-allowed callers
(F-LLM-1-2). `ScratchPlan` totals are checked-add; `forward()`'s
scratch bound-checks cover logits/x/q/k_all/scores (the rest is
sized identically from the same cfg — undersize impossible when
plan and model agree). `dequant_row` block strides are all
checked-mul'd + extent-bounded. `paged.rs`'s `push_full_token`
return value is a wart under wrap (F-LLM-1-8).

### B.4 — prompt/session/arena path: **findings-filed** (F-LLM-1-6(d),(g)) — the integrity answer is clean

Every injected length is bounded before concat — the compose drops
whole history turns then whole memory lines under the prompt bound
and counts the drops; the tool-result record is `t\n<call>\n<result>`
built inside a const-asserted max; the memory inject lines carry the
`+? more` marker when the file outgrows the cap. The transcript is
bound-walked at RESUME (`turn_record_len` u16 arithmetic), gated by
the provenance witness (`hist_witness` vs `xscr_tag` — forged bytes
refuse typed), and re-validated on every render. The KV window
cannot desync from the transcript: `generate_v2` rebuilds the engine
each turn over the rendered splice — KV contents equal the splice
bytes exactly; eviction is whole-turn (the mid-token evict arm
cannot exist). The ctx=36 carve bound is fail-closed and consistent
with the published G10 analysis (`per_tok = MAX_LIVE·2·layers·
kv_heads·head_dim·4 + 4`, `ctx_cap = min(slack/per_tok, ctx)`).
Residual notes: `compose_prompt` can silently buf-truncate an
oversized `preamble+turn` with no `+? more` marker (in-tree callers
bound inputs), and two `ScratchPlan::for_config().unwrap()` arms are
dead-in-practice panics (F-LLM-1-6(d),(g)).

### B.5 — claims honesty: **findings-filed** (F-LLM-1-5, -6, -7)

The headline: `llm_agent` — the name that claims the inference lane —
never serves inference: it registers then idles on a yield loop; a
client resolving the name gets a door nobody answers. Its
"safetensors parse" is an 8-byte skip with no header validation
(the same function whose unchecked `8+n` is F-LLM-1-1). The sampler
surface documents temperature/top-p "in G5" — only `Greedy` exists.
Absent `dummy.safetensors` in the initramfs, the domain faults on
boot before registering (F-LLM-1-5). The INT4 nibble order inverts
the convention the rest of the tree uses (F-LLM-1-7).

## Findings

#### F-LLM-1-1 — `Tensor::from_safetensors_ptr` computes `data_ptr = base + 8 + n` on the file's own u64 header length with no bound on `n` and no staged-extent check: `8 + n` wraps usize in release, the only gate is `data_ptr % 4 == 0`, so a crafted header length lands the tensor INSIDE the header bytes (silent wrong weights) or past the staged pages (unmapped-read fault) — the F-39-2-B class on the weights surface (major — untrusted file bytes steer pointer arithmetic into a silently mis-mapped tensor; the staged extent is not even in scope for the API)

- **surface:** `llm_agent/src/microtensor.rs` — `from_safetensors_ptr`
  :228-245: `let n = read_unaligned(base_ptr as *const u64)` (:229),
  `data_ptr = base_ptr.add(8 + n)` (:230), the sole gate
  `data_ptr % align_of::<f32>() == 0` (:231-235), then
  `from_raw_parts(data_ptr as *const f32, num_elements)` (:238-239).
  Called unconditionally at `llm_agent/src/main.rs:95-97` with
  `WEIGHTS_VADDR = 0x6000_0000_0000` — the loader's safetensors
  staging (`init/src/loader.rs:1150-1194`, file
  `init/src/main.rs:2597` `archive.find_file("dummy.safetensors")`).
  `n` is file-controlled (the first u64 of the staged blob).
- **stream:** the initramfs `dummy.safetensors` blob — staged by the
  loader into the child's vspace page-by-page, then parsed with a
  read that takes the header length at face value.
- **reach:** in-tree on every boot — the parse is unconditional in
  `run_microtensor_validation` before registration. The wrap arm
  needs only file bytes (no allocator, no race); the overread arm
  needs `8 + n + num_elements·4` beyond the staged extent. The API
  carries no extent — the staged length is dropped at the
  loader/main boundary, so a bound could not be added at the call
  site without plumbing.
- **bound analysis:** there is none — `8 + n` is a plain usize add
  (release-wrap / debug-panic), the alignment assert passes on the
  wrapped arm (`8 + n ≡ 4 (mod 2^64)` → `base+4`, `4 % 4 == 0`),
  and `num_elements` reads are unbounded against the staged extent
  (`shape` is the caller's declared `[16,16]`, not file-derived —
  the file's own dtype/shape table is never consulted: F-LLM-1-6(a)).
- **severity + trigger sketch:** major. Silent-wrong arm: a staged
  blob whose first u64 is `0xFFFF_FFFF_FFFF_FFFC` ⇒ `8 + n ≡ 4` ⇒
  `data_ptr = base + 4` ⇒ the tensor's 256 "weights" are header
  bytes (the u64 + JSON text) reinterpreted as f32 — the validation
  matmul runs on attacker-chosen bytes with no fault, no marker.
  Crash arm: `n` large but non-wrapping (e.g. `0x0000_0001_0000_0000`)
  ⇒ `data_ptr` far past the staged pages ⇒ unmapped-read fault mid-
  tensor ⇒ domain wedge before registration. Host-model repro in
  the pin file (`wrapping_add(8, u64::MAX as usize - 3) == 4` pins
  the wrap shape).
- **owner suggestion:** bound `n` against a staged extent passed by
  the caller (`checked_add(8, n)`, `8 + n + num_elements·4 ≤
  staged_len`), and parse the JSON header rather than skipping it —
  the real dtype/shape table is the validation the name already
  claims.

#### F-LLM-1-2 — both real `ForwardModel` impls derive the RoPE position from `kv.len_tokens()`, which the ring's own docstring forbids for wrap-allowed callers: under the advertised sliding-window mode (`fail_on_context_full: false`), `len_tokens` saturates at `capacity_tokens`, `pos` freezes at cap, and every post-capacity token is encoded with the same RoPE angle — the model attends with wrong positions silently, forever (major — contract violation inside the crate's own advertised + tested mode; unreachable in the shipped domain only because assistant pins `fail_on_context_full: true`)

- **surface:** `assist_engine/decode/src/gguf_model.rs:479`
  `let pos = kv.len_tokens();` (RoPE angle + K write position) and
  `assist_engine/decode/src/stub.rs:334` (same line, same class —
  corroborating impl). The contract it violates:
  `crates/microtensor-kv-cache/src/ring.rs:49-53` — "Occupancy
  count — saturating … It is NEVER an absolute sequence index:
  readers needing the eviction position use `head_token`-relative
  math, and wrap-allowed callers must not derive `pos` from this."
  The wrap itself: `ring.rs:94-99` — `len_tokens` stops at
  `capacity_tokens` while `head_token` advances mod cap. The mode's
  advertisement: `assist_engine/decode/src/engine.rs:28-30` —
  "`StopReason::ContextFull` … else the ring wraps and this reason
  never appears — the caller opted into sliding window"; exercised
  by `assist_engine/decode/tests/generate.rs:189`
  (`fail_on_context_full: false`, `kv_len` pinned at capacity).
- **stream:** the `EngineConfig` API surface — any caller that sets
  `fail_on_context_full: false` and generates past the ring's
  capacity.
- **reach:** live in the crate API and tested (with `ScriptedModel`,
  which ignores `pos` — the test exercises the ring, not the RoPE
  arm). In the shipped tree it is unreachable: `assistant` builds
  every engine with `fail_on_context_full: true`
  (`assistant/src/main.rs:581`, R-AI-4), so `ContextFull` stops the
  decode before the ring wraps. The blast radius is the crate's own
  advertised mode — exactly the m-G-2 class the ring comment was
  written to fence.
- **bound analysis:** `pos` should come from `head_token`-relative
  math (the ring's own rule). Instead: token `cap+1` onward has
  `pos = cap` frozen — the RoPE rotation angle is identical for
  every subsequent token, so attention scores are computed on
  wrong-position encodings; K/V are appended at the wrapped slot
  correctly, but the *query/key geometry* is systematically wrong —
  output is silent garbage with no error, no marker, no bound hit.
- **severity + trigger sketch:** major. Trigger:
  `EngineConfig{eos: None, fail_on_context_full: false}` + a
  `GgufModel`/`TinyTransformer` + `generate(prompt, max_new)` where
  `prompt.len() + max_new > cfg.context` — from token `context+1`
  every forward runs `pos = context` ⇒ frozen RoPE. Mechanical
  host model in the pin file (a saturating counter + the forbidden
  derivation reproduce the freeze shape). The shipped domain is
  clean only by its own config pin — the defect is the model's,
  not the engine's.
- **owner suggestion:** derive `pos` from the ring's
  `head_token`-relative position (or pass it in from the engine,
  which knows the absolute step), matching the ring's documented
  contract; add a wrap-mode test on `TinyTransformer` that pins
  RoPE angles past capacity — the current test cannot see the bug
  because `ScriptedModel` never reads `pos`.

#### F-LLM-1-3 — the SMP job protocol's done mask is not generation-stamped and the waits proceed past their timeouts: a worker stalled past `wait_for_workers`' 2.2M-spin budget returns the master with missing C rows, then ORs its stale bit into the NEXT job's `JOB_DONE_BITS` (cleared at publish, before the generation bump) — premature-done → silently missing result rows; the same straggler still holds `JOB_C_PTR` and writes into the previous job's (possibly freed) result buffer (minor — latent SMP race; needs a multi-millisecond worker stall; the timed-out arm is silent, not a marker)

- **surface:** `llm_agent/src/main.rs` — `JOB_DONE_BITS`/`JOB_GENERATION`
  atomics :60-61; `publish_job_common` :435-445 (`JOB_DONE_BITS.store(0)`
  :442 then generation bump :443-444); worker loop :302-321 (`seen_
  generation` claim → `process_worker_job` → `JOB_DONE_BITS.fetch_or`
  :314); `wait_for_worker_idle` :497-508 (100k-spin timeout → print
  and PROCEED); `wait_for_workers` :510-542 (2.2M-spin timeout →
  print and PROCEED :536-540); `JOB_C_PTR`/`JOB_A_PTR`/`JOB_Q_*`
  published :381-420 as raw pointers to the master's stack-frame
  `AlignedF32Buf`/tensor buffers; worker write leg
  `core::slice::from_raw_parts_mut(c_ptr.add(row_start·n), rows·n)`
  :342/:355.
- **stream:** the intra-domain worker mailbox — master publishes
  job descriptors over atomics, workers claim by generation.
- **reach:** latent — needs a worker stalled (descheduled,
  preempted, faulting elsewhere) across a job boundary longer than
  the spin budget; under normal boot the protocol works. In the
  current call graph the stale-pointer write lands in a still-live
  stack tensor (silent data corruption of an already-validated
  result); once a caller frees the result the same write is
  use-after-free on the heap.
- **bound analysis:** `JOB_DONE_BITS` carries no job id — the only
  ordering token is `JOB_GENERATION` on the claim side; the done
  side is a bare mask. `wait_for_worker_idle`'s timeout also
  proceeds, so a straggler alive-but-late doesn't block publish —
  it corrupts the next job's done mask instead (its own bit is set
  before it runs a row of the new job: all other workers' bits +
  the stale one ⇒ full mask early ⇒ the straggler's new rows never
  counted). Timeout prints exist but the RESULT is consumed as if
  complete — no marker propagates to the comparison arms.
- **severity + trigger sketch:** minor. Trigger: worker w sleeps >
  spin budget during job G ⇒ master times out, returns, publishes
  G+1 (clears done bits) ⇒ w wakes, ORs bit w ⇒ G+1's mask shows w
  done before w ran G+1's rows; if w is the last outstanding bit
  the master reads C with w's row range untouched — silent wrong
  result row-block; w's job-G writes to `JOB_C_PTR` continue into
  the (stale) buffer.
- **owner suggestion:** stamp `JOB_DONE_BITS` with the generation
  (per-worker `(gen, done)` pairs, or a `u64` epoch in the mask's
  high bits), and treat a wait timeout as job-failed (clear the
  result / refuse publish until idle), not proceed-and-log.

#### F-LLM-1-4 — `signed_nibble(idx) − zero_point` is computed in `i8`: the subtraction range is `[−135, 135]`, so any `zero_point` below `−8` or a negative nibble under a large positive `zp` wraps and silently flips the dequantized value — scalar and AVX2 kernels share the shape (minor — needs a `zero_point` outside the int4-zero band; all in-tree callers pass `0`, and the wrap lands a wrong value, not a fault)

- **surface:** `llm_agent/src/microtensor.rs` — scalar
  `matmul_int4_scalar_into` :441 `let q = (b.signed_nibble(idx) -
  b.zero_point) as f32;` (i8 − i8 → i8 wrap in release / debug
  panic); AVX2 path :634-643 `(b.signed_nibble(base + N) - zp) as i32`
  — same i8 subtraction before the widen. `signed_nibble` :171-183
  returns `[−8, 7]`; `zero_point` is `i8` `[−128, 127]`.
- **stream:** the `QuantizedTensor` zero point — caller-provided in
  `from_int4_parts`, propagated over the SMP mailbox as
  `JOB_ZERO_POINT` (`main.rs:448`, `build_quantized_job` :471).
- **reach:** any `zero_point ∉ [−8, 15]` makes some nibble value
  overflow i8 — e.g. `zp = −128` + nibble `7` → `135 → −121`;
  `zp = 127` + nibble `−8` → `−135 → 121`. All in-tree callers use
  `zp = 0` (the validation legs), so the arm is latent on the API.
- **bound analysis:** `from_int4_parts` asserts shape/bytes/scales
  bounds but never bounds `zero_point` — the dequant math is the
  only user of the field, and it performs an overflowable i8
  subtraction where every other dequantizer in the tree widens
  first (`ggml.rs` computes in `i32`/`f32`).
- **severity + trigger sketch:** minor. Host-model in the pin file:
  `(7i8).wrapping_sub(-128) == -121` and `(-8i8).wrapping_sub(127)
  == 121` pin the wrap arms; trigger = `from_int4_parts(shape,
  bytes, scales, −128)` on any packed byte — silent wrong weight.
- **owner suggestion:** widen before subtracting —
  `i32::from(nibble) - i32::from(zp)` — or clamp `zp` to the
  `[-8, 7]` dequant band at `from_int4_parts`.

#### F-LLM-1-5 — `run_microtensor_validation` reads `WEIGHTS_VADDR` unconditionally, but the loader maps that region only when `dummy.safetensors` is present in the initramfs: an absent (or dropped) weights payload leaves the vaddr unmapped and the domain faults on boot before ever registering — a fail-open-by-absence boot path (note — latent; the file is packaged today, but the staging contract is optional and the reader has no way to ask)

- **surface:** `llm_agent/src/main.rs:95-97` — `WEIGHTS_VADDR`
  → `from_safetensors_ptr` with no presence probe;
  `init/src/main.rs:2597` `archive.find_file("dummy.safetensors")`
  returns `Option` → `init/src/loader.rs:1150-1194`
  `if let Some(safetensors) { … }` — the `None` arm maps nothing.
- **stream:** initramfs packaging → loader staging → domain boot.
- **reach:** whenever the weights blob is absent/misnamed in the
  initramfs — a packaging gap, not an adversary arm; the domain's
  first unguarded read at `0x6000_0000_0000` faults before
  `register_with_naming_server` runs, so the system loses the
  `llm_agent` service silently at boot (the loader's comment at
  `init/src/loader.rs:131` treats an absent elf as benign — the
  agent's own weights arm is not).
- **bound analysis:** the staged extent never reaches the domain —
  `from_safetensors_ptr` takes a bare pointer. The absence case and
  F-LLM-1-1's extent case are the same missing parameter.
- **severity + trigger sketch:** note. Trigger: build an initramfs
  without `dummy.safetensors` → boot → `llm_agent` faults on its
  first weight read.
- **owner suggestion:** stage a length word the domain can probe
  (or a presence flag in ddenv), and refuse the validation leg —
  don't read a contractually-optional mapping.

#### F-LLM-1-6 — claims-honesty cluster: surfaces that name capabilities they don't execute — (a) `from_safetensors_ptr` is called "parse a safetensors file" but performs no parse beyond skipping the u64 header length: no JSON header walk, no dtype check, no tensor-table/shape validation — the mapped tensor trusts the caller's `shape` alone; (b) `sampler.rs` documents "temperature/top-p land behind the same trait in G5" — the only `Sampler` impl in the tree is `Greedy`; (c) `llm_agent` registers a service name then never serves — `_start` ends on a bare `yield` loop with no IPC receive arm, so the registered door is unanswerable; (d) `ScratchPlan::for_config(cfg).unwrap()` panic arms in `assistant` are dead-in-practice (cfg was validated at model load — unreachable but panic-shaped); (e) the GGUF reader accepts overlapping tensor offsets — two declared tensors may alias the same data region (reads stay bounded either way); (f) `f16_to_f32` propagates inf/NaN scale bits into dequant output — a hostile weights file yields NaN/inf activations (bounded — wrong values, no UB, no fault); (g) `compose_prompt` buf-truncates `preamble + turn` with no `+? more` marker when they alone exceed `out` — the one concat leg without the honesty convention (note cluster — each arm is documented or dead-in-practice; none is a hole)

- **surface:** (a) `llm_agent/src/microtensor.rs:227-245`;
  (b) `assist_engine/decode/src/sampler.rs:1-2` doc vs single impl
  :12-25; (c) `llm_agent/src/main.rs:82-88` (register → vision →
  `loop { yield }`); (d) `assistant/src/main.rs:1367` + :1429;
  (e) `assist_engine/model/src/reader.rs` (per-tensor
  `end ≤ data.len()` exists; inter-tensor overlap unvalidated);
  (f) `assist_engine/model/src/ggml.rs:93-115`;
  (g) `shared/src/assist_toolcall.rs` `compose_prompt` —
  `preamble`/`turn` push_slice-bounded vs counted history/memory
  drops.
- **stream:** doc-vs-mechanism arms — each claim is inspectable at
  the cited anchor; none crosses a privilege or integrity boundary.
- **reach:** in-tree latent / documented; (g) needs a caller passing
  `preamble+turn ≥ out.len()` — in-tree callers bound inputs.
- **bound analysis:** each arm is self-bounded: (a)/(e)/(f) bounded
  reads; (b)/(c) absence-of-feature, not a gate; (d) panic-not-UB;
  (g) truncation-shaped, not overflow.
- **severity + trigger sketch:** note cluster — each arm's trigger
  is sketched in the disposition; no mechanical repro needed.
- **owner suggestion:** rename the loader arm to "safetensors
  payload window" until it parses; drop or gate the "G5" sampler
  doc; either serve or don't register (c); range-check offsets
  pairwise in `GgufFile::parse` (e); add the `+? more` marker leg
  to `compose_prompt` (g).

#### F-LLM-1-7 — `QuantizedTensor::signed_nibble` packs even index → HIGH nibble, inverting both `microtensor-core`'s int4 convention (even → LOW, `crates/microtensor-core/src/quant/int4.rs:34-42`) and the GGML pack (`lo = elem i / hi = elem i+16`, `ggml.rs`/`gguf_quantize.py`): any byte stream produced by the tree's own quantizers reads back swapped-pairs through llm_agent's tensor (note — internally consistent today: llm_agent fabricates its own `0x11` bytes and no in-tree int4 producer feeds it — a latent interchange hazard, not a live bug)

- **surface:** `llm_agent/src/microtensor.rs:171-183`
  (`idx % 2 == 0 → (byte >> 4)`) vs
  `crates/microtensor-core/src/quant/int4.rs:34-42`
  (`i % 2 == 0 → byte & 0x0f`) vs `assist_engine/model/src/ggml.rs:122-124`
  doc + `tools/gguf_quantize.py:94`.
- **stream:** int4 packed-byte interpretation — three conventions
  coexist (GGML interleaved i/i+16, core lo-even, llm_agent hi-even).
- **reach:** latent — no in-tree caller feeds standard-packed bytes
  to `QuantizedTensor` (the validation fabricates `0x11` symmetric
  bytes where both orders agree: `0x11` decodes `1,1` either way —
  which is also why the smoke can't see the inversion).
- **bound analysis:** bounded decode either way — wrong values,
  never OOB.
- **severity + trigger sketch:** note. Trigger: feed bytes packed
  by `microtensor-core`'s `set_i4` (or any GGML-shaped int4) into
  `from_int4_parts` → pairs swap (`0x12` decodes `2,1` vs `1,2`).
- **owner suggestion:** unify on the core/GGML order (even → low)
  or name the llm_agent order explicitly — and make the smoke use
  an asymmetric byte (`0x12`) so the convention is exercised.

#### F-LLM-1-8 — KV-cache API warts: `BlockKvCache::push_full_token` returns `Ok(len_tokens − 1)` which under wrap is not the insertion slot (ring.rs's `push_token` returns the physical slot correctly — the paged twin lies about which block/token it wrote); and `planner.rs`'s `total_kib`/`total_mib_ceil` add `+1023`/`+(1MiB−1)` before division, which wraps at `usize::MAX` (display-only) (note — latent API wart + cosmetic wrap; no in-tree caller reads the paged return under wrap today)

- **surface:** `crates/microtensor-kv-cache/src/paged.rs`
  `push_full_token` return arm vs `ring.rs:88-101` `Ok(slot)`;
  `crates/microtensor-kv-cache/src/planner.rs` `total_bytes + 1023`.
- **stream:** the paged-cache API surface + planner display helpers.
- **reach:** latent — the wart only misreports under wrap mode on a
  caller that trusts the returned index; the planner wrap needs a
  `total_bytes` at the usize edge (no realistic config).
- **bound analysis:** the underlying writes are bounded
  (block_table + offset checks); only the return value and the
  display math lie at the edges.
- **severity + trigger sketch:** note. Trigger: fill a paged cache
  past capacity and read the returned slot — it names the logical
  tail, not the wrapped physical slot.
- **owner suggestion:** return the physical slot (or `()` ) from
  `push_full_token` under wrap; use `saturating_add` in the planner
  display helpers.

## C. Coverage matrix (surface × bound class — the inference surface)

| surface | untrusted-input arithmetic | bound gaps | silent truncation | dead declarations | fail-open paths |
|---|---|---|---|---|---|
| `from_safetensors_ptr` | **`8+n` wraps; n unbounded; no extent — F-LLM-1-1** | num_elements unbounded vs stage | header-bytes-as-weights silently | "safetensors parse" skips the header — F-LLM-1-6(a) | absent blob → unmapped read — F-LLM-1-5 |
| GGUF reader/ggml | checked_mul + end≤len everywhere; offset-overlap accepted — F-LLM-1-6(e) | all tensor reads bounded | n/a | unknown type codes fail closed | n/a |
| dequant blocks (ggml/llm_agent/core) | block strides checked; zp subtract wraps i8 — F-LLM-1-4 | out.len ≥32 checked all blocks | NaN/inf scale propagates — F-LLM-1-6(f) | nibble order inverted vs tree — F-LLM-1-7 | truncated block → Truncated err |
| tokenizer (bpe/spm/pretok/vocab) | merge loops strictly shrink; sorted-index validated | encode/decode bounded | unknown → bytes (honest) | none found | malformed vocab → err |
| decode engine + forward | scratch totals checked_add | pos=len_tokens under wrap — F-LLM-1-2 | wrap-mode output garbage silently | Greedy-only vs "G5" doc — F-LLM-1-6(b) | all named bounds typed |
| KV ring/paged/multi/planner | required_len checked_mul; offsets validated | paged return under wrap — F-LLM-1-8 | ring wraps by design (advertised) | `corrupt_state_for_testing` cfg(test)-gated | all bounds typed errors |
| prompt/memory/transcript | u16 lengths bound-walked; provenance witness | compose_prompt preamble+turn untrimmed — F-LLM-1-6(g) | `+? more` on memory inject; hist/mem drops counted | `mem_name_ok` grammar total | RESUME refuses malformed/forged |
| SMP job protocol | row_range on own dims | done-bits not generation-stamped — F-LLM-1-3 | timed-out rows consumed silently | n/a | proceed-on-timeout |
| arena carve (ctx=36) | slack→per_tok→ctx_cap verified vs G10 | bound `kv_off + max(kv_total, merges) > grant − stack` fails closed | n/a | MAX_LIVE contract-frozen | absent weights arm — F-LLM-1-5 |
| llm_agent IPC surface | one vision frame, 32B bounded + utf8 | n/a | n/a | registered name never serves — F-LLM-1-6(c) | panic → idle |

## D. Reproduction notes

- **F-LLM-1-1 (host arithmetic):** the pin file models the exact
  expression — `(8usize).wrapping_add(0xFFFF_FFFF_FFFF_FFFCu64 as
  usize) == 4` ⇒ `data_ptr = base + 4` ⇒ `4 % 4 == 0` ⇒ the
  alignment gate passes on the wrap arm; the overread arm is
  `8 + n + num_elements·4 > staged_len` (the extent never reaches
  the callee). Both arms are byte-shape, not timing.
- **F-LLM-1-2 (host model + source):** the pin carries a saturating
  counter mirroring `ring.rs:94-99` (`len` clamps at `cap` while
  `head` wraps) and shows `pos = len` freezes at `cap` after
  `cap` pushes — the exact derivation `gguf_model.rs:479` performs;
  the contract text at `ring.rs:49-53` is pinned verbatim.
- **F-LLM-1-3 (source trace):** the race window is structural —
  `JOB_DONE_BITS` carries no generation; the timeout arms are
  prints, not refusals. No TCG leg can force a >2.2M-spin stall;
  named gap §G.
- **F-LLM-1-4 (host arithmetic):** `7i8 - (-128i8)` and
  `-8i8 - 127i8` wrap to `-121`/`121` in the pin's model — the same
  i8 subtraction `microtensor.rs:441`/`:634-643` performs before
  widening.
- **F-LLM-1-5..-8 (source pins):** anchors asserted at content
  search; no state reproduction needed for note class.
- No hardware required: every filed arm is a byte shape or an
  arithmetic expression — all provable at source + host arithmetic.

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-LLM-1-1 | **major** | `from_safetensors_ptr` `8+n` wraps + no extent bound — crafted header len lands the tensor inside header bytes (silent) or past the staged pages (fault) |
| F-LLM-1-2 | **major** | `pos = kv.len_tokens()` under wrap → frozen RoPE after capacity — silent wrong output in the advertised sliding-window mode (both real ForwardModel impls; shipped domain safe only via `fail_on_context_full: true`) |
| F-LLM-1-3 | minor | SMP `JOB_DONE_BITS` not generation-stamped + wait timeouts proceed → stale-bit premature-done (missing C rows) + stale `JOB_C_PTR` write |
| F-LLM-1-4 | minor | `signed_nibble − zero_point` in i8 wraps (`[−135,135]`) — silent wrong dequant for `zp ∉ [−8,15]` |
| F-LLM-1-5 | note | unconditional `WEIGHTS_VADDR` read vs optional staging — absent `dummy.safetensors` → domain fault before registration |
| F-LLM-1-6 | note | claims-honesty cluster: header-skip-only safetensors "parse", Greedy-only vs "G5" sampler doc, registered-but-unserved llm_agent, dead `ScratchPlan` unwrap arms, unvalidated GGUF offset overlap, NaN/inf scale propagation, unmarked `compose_prompt` truncation |
| F-LLM-1-7 | note | `signed_nibble` even→HIGH inverts core (even→LOW) + GGML conventions — latent swap on any standard-packed int4 bytes |
| F-LLM-1-8 | note | paged `push_full_token` wrap-mode return wart + planner `+1023` display wrap |

## F. Context register (documented, sanctioned, bounded — not findings)

- **ctx=36 carve (named carry, verified):** `per_tok = MAX_LIVE·2·
  layers·kv_heads·head_dim·4 + 4`; `ctx_cap = min(slack/per_tok,
  model_ctx)`; bound `kv_off + kv_total.max(merges_n·16) > grant −
  PROVIDER_STACK` fails closed — consistent with the published G10
  bound analysis; `MAX_LIVE` is contract-frozen (G8 row).
- **`fail_on_context_full: true` in the shipped domain (R-AI-4):**
  the sliding-window mode F-LLM-1-2 needs is a crate-API feature,
  not the domain's posture — the domain's ring never wraps.
- **`turn_record_len`/provenance witness (m-G3-5):** RESUME's
  strict parse + `hist_witness` tag is ratified machinery —
  verified at anchor, not re-filed.
- **`+? more` convention (m-G4-1/A-S1-2 carried):** the can't-know
  arms (LS census, lapsed pulls) honestly mark what they didn't
  carry — F-LLM-1-6(g) files the one compose leg missing the
  convention, not the convention itself.
- **`corrupt_state_for_testing` is `cfg(test)`-gated** — the
  multi-seq fuzz hook cannot ship.
- **`MAX_LIVE` contract-frozen** (AI-PILLAR-ASSESSMENT.md G8 row) —
  the session bound is a declared constant, not a tunable.
- **`run_microtensor_validation` is a bench, not a service** — the
  finding (F-LLM-1-6(c)) is the name-vs-behavior gap, not the
  existence of a validation leg.
- **single-shot vision frame** — `wait_for_vision_agent` maps a
  shared page, reads ≤32B, utf8-checks — bounded and by design.

## G. Gaps (named honestly)

- **No TCG leg exercises F-LLM-1-1's arms** — the wrap/overread are
  proven by host arithmetic + the loader's optional-staging shape;
  a scripted boot with a crafted `dummy.safetensors` does not exist
  in-tree (the initramfs is built offline). Host-pinned; on-metal
  fire named.
- **F-LLM-1-3's stall window is not forceable in-tree** — the race
  is structural (ungenerationed mask + proceed-on-timeout); no TCG
  leg can hold a worker past the spin budget deterministically.
- **F-LLM-1-2's wrong-output arm is asserted, not numerically
  demonstrated** — the saturation + forbidden derivation are
  host-modeled; a golden-logits divergence run on
  `TinyTransformer` under wrap mode is the mechanical demo the
  corrective lane should add (the current wrap test's
  `ScriptedModel` cannot see `pos`).
- **`stub.rs` (TinyTransformer) was audited as the same-class
  instance of F-LLM-1-2** — its `pos` derivation at :334 is
  identical; the rest of the stub mirrors gguf_model's bound shape
  and was walked, not separately re-filed.
- **`user/ask`'s scripted legs** were walked for bound shape only
  — the tool-loop/emit arms are pinned at the compose/toolcall
  layer, not re-exercised.

## H. Recommendations (corrective lane shapes)

- **F-LLM-1-1 → bound + parse the weights header:** plumb the
  staged extent to `from_safetensors_ptr` (len-in/out or a
  `&[u8]`-shaped API), `checked_add(8, n)`, and bound
  `8 + n + num_elements·4 ≤ staged_len`; parse the JSON header for
  dtype/shape and refuse `!= f32` or shape-mismatch — the claims
  gap (F-LLM-1-6(a)) and the arithmetic gap are the same fix.
- **F-LLM-1-2 → derive `pos` correctly under wrap:** the engine
  knows the absolute step — pass `pos` into `forward` (or read the
  ring's head-relative index) instead of `len_tokens()`; add a
  `TinyTransformer` wrap-mode test that pins RoPE angles past
  capacity so the mode is exercised where `pos` is observable.
- **F-LLM-1-3 → generation-stamp the done mask** (or drop a
  straggler-detection bit per job) and make a wait timeout a
  job-failed verdict — never consume a timed-out result.
- **F-LLM-1-4 → widen before subtract** (`i32::from` on both
  operands) or clamp `zero_point` at `from_int4_parts`.
- **F-LLM-1-5 → a presence probe** for the staged weights (ddenv
  flag or length word) and refuse the validation leg when absent.
- **F-LLM-1-7 → unify the int4 nibble order** on the core/GGML
  convention and exercise it with an asymmetric byte in the smoke.
- **Process:** the tree now has three int4 pack orders (GGML
  interleaved, core lo-even, llm_agent hi-even) and two "pos"
  conventions — worth a single quant/pos contract module (or a
  named convention doc) so the next quant surface doesn't re-derive
  a third order.
- **F-LLM-1-8 → return `()` or the physical slot** from paged
  `push_full_token`; `saturating_add` in the planner display
  helpers.
- **F-LLM-1-6(g) → add the marker leg** to `compose_prompt` for
  the `preamble+turn` overflow arm.

## I. Verdict

**`findings-filed` — `0c/2M/2m/4n`.** The inference stack's bound
discipline is real where the audits have hardened it — the GGUF
reader, dequant strides, tokenizer loops, transcript walk, prompt
compose, and the ctx=36 arena carve are all fail-closed, and the
KV/transcript desync class is impossible by construction
(engine-per-turn over the rendered splice). The two majors are
input-arithmetic and contract-shape: the weights parser's
`8 + n` wraps on file bytes with no extent in scope (silent
mis-map or unmapped fault), and the advertised KV sliding-window
mode is broken by both real forward impls deriving `pos` from the
saturating occupancy count the ring itself forbids. The minors are
the SMP done-mask's missing generation stamp under stall and an i8
zero-point overflow in the domain's int4 dequant. Notes carry the
honesty gaps (header-skip parse, absent sampler modes, the
registered-but-unserved `llm_agent` name), the inverted nibble
convention, and the paged-cache return wart. Amendment-class items
(marked verbatim): the documented sampler roadmap ("G5"), the
`fail_on_context_full` mode's existence as an API feature, and the
llm_agent bench-vs-service posture — the architect disposes.

**HOLD discharge:** `audit: cycle delivered — findings-filed
(0c/2M/2m/4n)`. No fabricated severities; CONFORMANT only where
evidence stands at anchor; parallel-lane files read-only; in-flight
work never cited as landed. TCG-only evidence, never hardware —
every filed arm is a byte shape or host-checkable arithmetic;
the majors' on-metal fires (crafted staged blob, wrap-mode logits)
are named gaps, same convention as prior cycles.
