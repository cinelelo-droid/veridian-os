# AUDIT-LLM-1 — the twenty-sixth external audit (the AI engine stack, second pass)

**Engagement:** lane `audit-llm-1` — external adversarial audit of
the AI engine stack the eighth cycle scoped but re-audited at the
commissioned pillar surface: `assist_engine/` (decode ~1,622 LoC:
engine, error, gguf_model, lib, model, sampler, scratch, stub,
weights; model ~785 LoC: error, ggml, lib, reader, value;
tokenizer ~1,224 LoC: bpe, bytes, error, lib, pretok, spm, vocab —
crate total 4,235 LoC), `assistant/src/main.rs` (3,495 LoC — the
ask/provider domain), `llm_agent/` (1,597 LoC —
`llm_agent/src/main.rs` 836 + `llm_agent/src/microtensor.rs` 733 +
smokes), plus the shared tool-call grammar
(`shared/src/assist_toolcall.rs`), the exec layer
(`userland_rt/src/toolcall.rs`), the confirm gate + dispatch chain
(`shell/src/main.rs`), and the KV cache dependency
(`crates/microtensor-kv-cache/`). The pillar the architect named
first-class: a kernel-secure AI assistant. Every G-lane built it;
the eighth cycle audited the bench layer; this cycle attacks the
engine + tool-authority stack — a bug here is a
silent-wrong-answer machine with tool authority, the
highest-blast-radius surface in the tree.

Per-cluster LoC (wc -l, verified): decode 1,702 + model 1,148 +
tokenizer 1,385 = assist_engine 4,235; llm_agent 1,597;
kv-cache 1,992; assistant 3,495; grammar 959 + exec 2,352.

**Prior-cycle carry:** the eighth cycle's report
(`docs/audits/AUDIT-REPORT-LLM-1.md`, tree `477f4447`) filed
F-LLM-1-1..8 — all FIXED by the `a-llm-corr` corrective (`6f7387ad`
wave). This report's finding ids continue the same ledger at
F-LLM-1-9 — the prior ids name landed fixes; the pin file re-pins
their post-fix anchors at equal-or-greater strength.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`,
work branch `audit/llm-1` at `b97e1b56`. All file:line cites
re-derived by content search — the pin file
(`kernel/tests/r01a-host/src/r_llm_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** (1) a crafted `.gguf` weights file — every header
field, declared shape, per-layer tensor descriptor, vocab table,
BPE merge table is file-controlled; (2) a crafted vocab/BPE stream
that makes the model emit or mint `[[tool:run ...]]` bytes; (3) a
disagreeing or drifting weights provider — STAT'd length vs served
bytes, SEEK echoes, short pulls, lapsed windows; (4) hostile model
output — the emission alphabet is untrusted input into the
conformance grammar and the `run`/`confirm:` mutation wrappers; (5)
crate-API misuse — caller-provisioned `Scratch`/ring/arena shapes
the forward pass trusts; (6) the SMP bench's own cross-thread job
protocol.

**Method:** source-level re-derivation of every anchor at
`b97e1b56`; mechanical reproduction on the host where a reproducer
exists (the pin file carries arithmetic models — the `scores` bound
divergence, the chain-verb check, the wrap classes); adversarial
read of every commissioned file end-to-end; pin-vacuity sweep over
the `r_g*`/`r_u*`/`r_urt*`/`r_llm_corr` pins asserting claims on
this surface. Zero fabricated severities; CONFORMANT claimed only
where the mechanism was verified.

**Verdict: `findings-filed` — 0c/0M/4m/4n** (F-LLM-1-9..16) + 6
context-register items (F). The stack's structural honesty holds
end-to-end — every untrusted length is checked, every pull class is
named, the mutation boundary is a real gate — but the typed-refusal
contract has uncovered arms: two panic-site gaps in the forward
impls' scratch contract, one verb-family check that stops at the
first token, and one unverified SEEK echo on the weights stream.

---

## A. Surfaces table (anchors re-derived at `b97e1b56`)

| # | Commissioned surface | Real anchors | Disposition |
|---|---|---|---|
| 1 | `assist_engine/decode/` — forward + arena + streams | `gguf_model.rs` — scratch gate :560-567, `x.copy_from_slice` :578, `dequant_row` :169-246 (dst bound unchecked, :243 no-dequant arm), bind `gt.byte_size(k)` :427/:480 (no-dequant gtypes bind OK), `pos as f32` RoPE :289, `meta_u32_any` first-element :125-148; `stub.rs` — gate :325-329 (scores bound = `cfg.context`), whole-slice `rmsnorm` :349/:412/:427 + `ff.iter_mut()` :414, `token*cfg.dim` :344, `scores[t]` :390/`softmax(..len)` :392, `pos as f32` :282; `engine.rs` vocab pre+post + context gates; `sampler.rs` Greedy-only; `scratch.rs` `ScratchPlan::for_config` checked + `Scratch` pub fields :57-67; `weights.rs` `Pulled::read_at` fully bounded | **findings-filed** (F-LLM-1-9 scratch-contract panic arms, F-LLM-1-10 stub parity divergence, F-LLM-1-13 lazy gtype refusal, F-LLM-1-14 RoPE f32 ceiling) — the engine's own gates are clean (vocab pre/post, context-full semantics); the exposure is the scratch contract the gate doesn't finish covering + the stub checking a different variable |
| 2 | `assist_engine/model/` — GGUF reader | `reader.rs` — `parse_scoped` :84-432 two-pass, `prev_end` monotonic disjointness (`TensorDataOverlap`), checked arithmetic, `offset % alignment`; `ggml.rs` — 5 block types, `byte_size` fails closed on `n%32`; `value.rs` all reads bounded | **CONFORMANT** — every declared count is bound-checked before indexing; the F-LLM-1-6(e) overlap refusal holds |
| 3 | `assist_engine/tokenizer/` — vocab/merge/decode | `spm.rs` piece-table bounded, scores/types `len==vocab` check at caller; `bpe.rs` merge loop strictly shrinks + rank index bounds; `pretok.rs`/`bytes.rs`/`vocab.rs` decode byte-faithful and out-bounded | **CONFORMANT** — axis-4 answer: a crafted vocab CAN mint verbatim `[[tool:run ...]]` bytes as a single token's decode, but the emission is untrusted-input by design — the grammar + confirm gate is the boundary, not the byte provenance (coverage, C.4) |
| 4 | `assistant/src/main.rs` — ask/provider domain | `stage_weights` (512B armed pulls via `pull_bounded`, sentinel classes named); `stream_fetch` :3049-3068 (SEEK :3051 — `new_off` echo never compared; `got < want => Err` :3062); `load_real_model` :3089+ (carve math fail-closed `kv_off + kv_total.max(merges_n*16) > grant − PROVIDER_STACK_BYTES`; `ctx_cap = slack.min(model_ctx)`; SPM len==vocab gate; BPE carves bounded); `mbx_turn` bound=olen; `provider_server` cap-deposit revoke | **findings-filed** (F-LLM-1-12 SEEK echo never verified — the wire contract carries the clamped cursor and the check is absent beside the got<want recheck) — every other pull leg classifies all four sentinel classes honestly |
| 5 | `shared/src/assist_toolcall.rs` + `userland_rt/src/toolcall.rs` — grammar + exec | `assist_toolcall.rs` — `TOOL_VERBS [15]` :221, `TOOL_RUN_VERBS [9]`, `run_verb` first-token :766-771, `run_verb_ok` membership :776-778, bounds TOOL_TAG_MAX=96/LINE_MAX=86/RUN_MAX=2, `find_tag` first-`[[tool:`-wins, `compose_prompt` bound-honest + `+? more` stamp; `toolcall.rs` — `tool_loop` Run ordering (verb → bound → propose → Approve-only `[[tool:confirm:]]` reparse → `exec_line`), `exec_write` mem-name+census+CREATE chain :1222+; `shell/src/main.rs` — `ShellConfirmGate::propose` writes raw line :6364-6377, `dispatch_line` chain split `;`/`&&`/`\|\|` :4766+, `dispatch` full verb table incl. `run <name>` ELF spawn + `kill` + `edit`/`ask`/`tool` nesting | **findings-filed** (F-LLM-1-11 `run_verb_ok` first-token bound — the mutate-family refusal is evaded by `;`-chained tail segments reaching the whole dispatch alphabet; F-LLM-1-16 raw-line consent display — control bytes render in the proposal) — the ask-domain answer is airtight: `NoConfirm` at both `user/ask` tool_loop sites means no `[[tool:run]]` ever executes there; the shell's `y`-gate is the only mutation leg and it does see the whole line |
| 6 | `llm_agent/` — bench domain + wire | `main.rs` — `JOB_DONE_GEN` per-worker generation stamps + Release/Acquire pairing, pointer retire `store(0)` :467-471/:516-518 + in-flight claimant nuance, `staged_weights_len` descriptor probe, `wait_for_vision_agent` bounded, register-then-yield-idle; `microtensor.rs` — `from_safetensors_window` all-checked (F-LLM-1-1 fix holds), AVX2 alignment/divisibility gates, i32 nibble widening (F-LLM-1-4 fix holds) | **findings-filed** (F-LLM-1-15 the retire protocol revokes late CLAIMANTS but does not fence an in-flight claimant vs caller-side buffer death — pathological straggler → write-to-freed window) — all eighth-cycle fixes verified still landed |
| 7 | `crates/microtensor-kv-cache/` — ring/paged/multi/planner | `crates/microtensor-kv-cache/src/ring.rs` pos_head monotonic + completion gate + checked_mul; `layout.rs` `required_len` refuses all-zero dims; `crates/microtensor-kv-cache/src/paged.rs` physical-slot return (F-LLM-1-8 fix holds); `crates/microtensor-kv-cache/src/multi.rs` — shape/active/table bounds, `SharedBlockWrite` CoW, `fork_sequence_prefix` validate-then-mutate + ref-count overflow refuse; `crates/microtensor-kv-cache/src/planner.rs` saturating ceilings | **CONFORMANT** — wrap semantics are order-invariant-safe for attention (axis-3: no leaked-`[[tool:` fragment path — the ring never re-exposes stale bytes into the emission stream; coverage, C.4) |

## B. Surface dispositions

### B.1 — `decode/` forward + scratch contract: **findings-filed** (F-LLM-1-9, F-LLM-1-10, F-LLM-1-13, F-LLM-1-14)

`GgufModel::forward` and `TinyTransformer::forward` share the same
skeleton: a five-field scratch gate (`logits ≥ vocab`, `x ≥ dim`,
`q ≥ n_heads·head_dim`, `k_all ≥ kv_heads·head_dim`, `scores ≥
bound`) → `BufferTooSmall` typed refusal. Four of the nine
scratch buffers are not gated — `xn`, `v_all`, `attn`, `ff` — and
`x` is gated `≥` then consumed at `==` (`copy_from_slice` panics on
length mismatch either way). `Scratch`'s fields are `pub`, so any
caller can provision the undersized/over-sized buffer the gate
doesn't cover; the mid-forward slices then panic (ring-3 domain
death mid-answer — an untyped failure where the contract promises
a typed refusal). `dequant_row` is the same class one level down:
`pub fn` with `dst` never bounded against `k` (covered today only
because the model's own arena is sized `≥ max_k`). The stub
diverges additionally: its scores bound is `cfg.context` not
`kv.capacity_tokens()` — under-checks when the ring outlives the
declared context, over-checks when the ring is tighter
(spurious-refuse arm) — and its `rmsnorm`/`ff.iter_mut()` run over
whole slices, not the dim/hidden-bounded spans gguf uses: oversized
scratch panics there and silently diverges elsewhere. Bind-time
honesty: the loader doc claims fail-close on "a ggml type without a
dequant path", but `bind()`'s `gt.byte_size(k)` succeeds for the
non-quant types (I8/I16/I32/I64/F64/F16) — the refusal actually
fires lazily at first `dequant_row`. The RoPE angle `pos as f32`
carries a 2^24 mantissa ceiling — unreachable at the shipped carve
(`ctx_cap ≤ model_ctx`, ≤ ~500K tokens) but the mechanism's claim
is unbounded.

### B.2 — `model/` + `tokenizer/`: **CONFORMANT**

`parse_scoped`'s two-pass reader with `prev_end` monotonic
disjointness, `byte_size`'s closed-type failure, per-block `parse`
buf bounds, `value.rs`'s bounded reads, the strictly-shrinking BPE
merge loop, SPM's bounded piece table — every file-controlled count
is checked before indexing and every refusal is typed. No new
findings on this surface; the eighth cycle's F-LLM-1-6(e) overlap
refusal still holds.

### B.3 — tool grammar + exec layer: **findings-filed** (F-LLM-1-11, F-LLM-1-16)

The grammar layer is mechanically clean — `find_tag`'s
first-`[[tool:`-wins rule, the ≤94B inner bound, `run`/`confirm:`
prefix stripping before the single-token rule, `parse_u64`
checked. The defect sits in the EXEC layer's family check:
`run_verb(line)` returns the text up to the first space, and
`run_verb_ok` tests membership against the 9-verb mutate family —
but the confirmed line then rides `dispatch_line`, which splits on
`;`/`&&`/`||`/`|` into ≤8 segments and dispatches each against the
FULL shell alphabet (`kill`, `run <elf>` spawn, `set`/`unset`,
`edit` REPL, nested `ask`/`tool`). `[[tool:run touch tmp:x; kill 1]]`
verb-checks `touch` ∈ family, the consent prompt displays the whole
line, `y` runs `kill 1` — the documented "verbs outside the mutate
family refuse `tool-unsupported`" bound is false for tail segments.
Consent mitigates (the human reads the whole proposal), but the
typed refusal class the grammar pins is evaded, and
`TOOL_RUN_MAX=2` budgets *proposals* while one proposal carries an
unbounded chain. `propose` also writes the raw line to the console —
`\r`/`\n` bytes inside the proposal render (masking is partial —
the whole line IS printed; a `\r`+overwrite can obscure a tail
segment). The same-layer read arms (`ls`/`cat`/`write` exec) are
exemplary — armed pulls, sentinel classes, typed refusals.

### B.4 — `assistant` weights stream + arena carve: **findings-filed** (F-LLM-1-12)

`stream_fetch` is the `Pulled` source's `FnMut(off, dst)`: it issues
`D3_VFS_SEEK` and classifies `ERR`/`ACK` — but never compares the
echoed `new_off` (`r >> 32`) against `off`, even though the wire
contract's reply is defined as `ACK | new_off<<32` where `new_off`
is the server's CLAMPED position and the function's own docstring
says "SEEK's `ACK | new_off<<32` reply pins the cursor". On this
vfs_server the clamp fires only at `off > size` — which the `got <
want` pull check then catches as a zero-serve — so the honest
counterexample needs a disagreeing provider (or a drifted file
where the clamp lands mid-data while still serving `want` bytes):
the pull fills `dst` with bytes from the wrong offset, `got ==
want` holds, and wrong weights arrive silently. The recheck exists
for the length leg and not for the position leg — asymmetric reply
verification on the same reply. Elsewhere in the same file the
write arm DOES verify `(r >> 32) == n` (assistant:1131) — the
convention exists. The carve math itself is fail-closed (per_tok
on raw meta can wrap for hostile dims, but a loadable file's dims
survive `bind()`'s own validation before the carve consumes them —
dead-on-arrival, see F).

### B.5 — `llm_agent` bench domain + KV dependency: **findings-filed** (F-LLM-1-15)

The eighth cycle's fixes all hold — checked safetensors window,
pos_head counter, JOB_DONE_GEN generation stamps, i32 nibble
widening, paged physical-slot return, planner saturation. One new
nail: `run_smp_*` retires the published pointer set after
consume/refuse (F-LLM-1-3's fix), which fences LATE claimants — but
a worker that claimed generation G and stalls mid-matmul holds
copies of the pointers; nothing fences buffer lifetime against it —
when `run_microtensor_validation` returns, the bench tensors drop
and the straggler's `c_ptr` writes into freed heap. The
wait_for_worker_idle gate fences the NEXT publish, not the free.
Requires a worker stalled past the master's timeout AND past the
buffers' drop — pathological, domain-internal, no authority — n.
The multi-sequence cache's fork/clear/ref-count discipline is clean.

## Findings

#### F-LLM-1-9 — `forward()`'s scratch gate verifies 5 of 9 buffers; `Scratch` pub fields let a caller provision the unchecked ones undersized, and `x` is checked `≥` but consumed `==` — mid-forward slice panics where `BufferTooSmall` is the promised refusal (minor — API-surface panic sites on the scratch contract; same class at both ForwardModel impls)

- **surface:** `assist_engine/decode/src/gguf_model.rs` — gate
  :560-567 (`logits`/`x`/`q`/`k_all`/`scores` only);
  `scratch.x.copy_from_slice(&self.arena.row[..cfg.dim])` :578
  (panics unless `x.len() == cfg.dim` exactly — the gate admits
  `x.len() > cfg.dim`); `matvec(.., scratch.xn, scratch.q)` :586-588
  + `scratch.v_all`/`attn`/`ff` never length-gated (consumed at
  `..nkv`/`..nq`/`..hidden` slices mid-layer);
  `scratch.xn[..cfg.dim]` :585 writes panic when `xn < dim`.
  `stub.rs` — same five-field gate :325-329;
  `x.copy_from_slice` :344 (plus the file-derived slice
  `f32w[token*cfg.dim..+cfg.dim]` — `token*cfg.dim` is a plain mul;
  bounded in practice by `f32w` extent, the mul itself unchecked).
  `scratch.rs` — `pub x/xn/q/k_all/v_all/scores/attn/ff/logits`
  :57-67 (caller-constructible). `dequant_row` :169-246 — `pub fn`,
  `dst` never bounded against `k` (`dst[b*32..b*32+32]` :199+ panic
  arm; today only the model's `arena.row ≥ max_k` covers it).
- **stream:** the crate's public `ForwardModel` contract — any
  caller that constructs `Scratch` outside `ScratchPlan` (or
  hands-back a resized one — `Scratch` fields are reassignable).
- **reach:** today all in-tree callers use `ScratchPlan::for_config`
  (assistant's two match arms — the F-LLM-1-6(d) fix), which sizes
  every field ≥ the gate — the panic arms are API-latent, same
  posture as F-LLM-1-2 was: the invariant the gate documents covers
  five fields; the four it omits are reachable the moment a second
  caller exists. The `x == dim` arm additionally fails closed-on-
  the-wrong-side (a *larger* buffer panics — the gate's `≥` says it
  should accept).
- **bound analysis:** the gate should enumerate every consumed
  field at its consumed length (or size `Scratch` privately so the
  plan is the only constructor). Instead: `xn`, `v_all`, `attn`,
  `ff` ride unchecked into `rmsnorm`/`matvec` slice writes; `x`
  gets `≥` where `copy_from_slice` demands `==`. The refusal
  `BufferTooSmall` exists precisely for this class — it just
  doesn't cover the class's whole field set.
- **severity + trigger sketch:** minor. Trigger:
  `Scratch { xn: &mut [0.0; 1], ..plan }` on `dim ≥ 2` →
  `rmsnorm(.., &mut scratch.xn[..cfg.dim])` slice panic at :585
  (gguf) / :349 (stub); or `x` sized `dim+1` → `copy_from_slice`
  length-mismatch panic at :578 — a panic the gate admitted. Pin
  file carries the field-census + the `≥`-vs-`==` asymmetry.
- **owner suggestion:** extend the gate to all nine fields at their
  consumed lengths (`xn ≥ dim`, `v_all/attn ≥ their consumed
  spans`, `ff ≥ hidden`), and take `x`'s row by `x[..dim]` copy
  (bounded writes, not exact-length copies) — or make `Scratch`'s
  fields private with `ScratchPlan` the sole constructor so the
  gate's promise and the buffer's shape can't diverge.
- Audit lane does not fix.

#### F-LLM-1-10 — the stub's scores bound checks `cfg.context` where gguf checks `kv.capacity_tokens()` — an over-capacity ring passes the gate then OOB-panics `scores[t]`/`softmax[..len]`; its `rmsnorm`/`ff` whole-slice spans diverge from gguf's `dim`/`hidden`-bounded spans — the parity impl checks a different variable than it consumes (minor — same class as F-LLM-1-2: the parity surface validating a different bound is exactly where divergence hides)

- **surface:** `assist_engine/decode/src/stub.rs` — gate :329
  `scratch.scores.len() < cfg.context` vs `gguf_model.rs:564`
  `scratch.scores.len() < kv.capacity_tokens()`; the consumed bound
  is `len = kv.len_tokens()` :377 — `scores[t]` :390 and
  `softmax(&mut scores[..len])` :392 index to `len` (≤ capacity,
  not ≤ cfg.context). Whole-slice calls `rmsnorm(scratch.x, ..,
  scratch.xn)` :349, :412, :427 and `scratch.ff.iter_mut()` :414 vs
  gguf's `&scratch.x[..cfg.dim]` / `&mut scratch.xn[..cfg.dim]` /
  `..cfg.hidden` arms (:585/:651/:674 + ff matvec bound). gguf's
  gate is the right bound; the stub validates the model's declared
  context instead of the ring it actually fills.
- **stream:** the stub `ForwardModel` — the reference impl whose
  job is to mirror gguf semantics for tests/offline checks.
- **reach:** latent — `RingKvCache::new(shape)` takes the caller's
  `capacity_tokens`; the assistant's carve sets `ctx_cap =
  min(model_ctx, slack)` so capacity ≤ cfg.context in the shipped
  domain (spurious-refuse direction only — honest). A caller with
  `capacity > cfg.context` and `fail_on_context_full: false`
  (advertised sliding-window) pushes `len` past `cfg.context`:
  `scores[t]` at `t = cfg.context` → OOB panic. The whole-slice
  arms fire on any `x.len() > dim` (panic via `out[i]`/`gamma[i]`)
  — and even at exact sizes the stub's arithmetic ordering differs
  from gguf's where slices are unbounded (`ff.iter_mut` relu over
  a longer-than-hidden span is a no-op difference only because
  `w2`'s matvec reads `..hidden` — a parity wart, not a wrong
  answer there).
- **bound analysis:** the bound is the ring's own capacity — the
  stub checks the model's declared `cfg.context` instead. The
  direction split: `capacity > cfg.context` ⇒ under-gate ⇒ panic;
  `capacity < cfg.context` ⇒ over-gate ⇒ spurious `BufferTooSmall`
  (honest but divergent — gguf proceeds). The fix is the same
  variable gguf checks.
- **severity + trigger sketch:** minor. Trigger:
  `RingKvCache::new(shape{capacity_tokens: cfg.context + 8, ..})` +
  `TinyTransformer` + `generate` past `cfg.context` tokens ⇒
  `scratch.scores[cfg.context]` at stub.rs:390 panics where gguf
  either refuses (scores < capacity) or proceeds bounded. Pin file
  carries the `cfg.context` vs `capacity_tokens()` needle pair.
- **owner suggestion:** `scratch.scores.len() <
  kv.capacity_tokens()` verbatim, and bound the three `rmsnorm`
  calls + the `ff` relu to `..cfg.dim`/`..cfg.hidden` like gguf —
  the parity impl must consume what it gates.
- Audit lane does not fix.

#### F-LLM-1-11 — `run_verb_ok` checks only the line's first token: `[[tool:run touch tmp:x; kill 1]]` passes the mutate-family gate on `touch`, and the `;`-chained tail reaches `dispatch_line`'s full verb alphabet (`kill`, `run <elf>` spawn, `set`/`unset`, `edit` REPL, nested `ask`/`tool`) — the documented "verbs outside the mutate family refuse `tool-unsupported`" bound holds only for segment-0 (minor — consent still displays the whole line, so the typed refusal class is evaded, not the human's knowledge)

- **surface:** `shared/src/assist_toolcall.rs` — `run_verb` :766-771
  (text to first space), `run_verb_ok` :776-778
  (`TOOL_RUN_VERBS.contains(&verb)` — membership of the HEAD
  token only). `userland_rt/src/toolcall.rs` — the `Run` arm's
  ordering (`verb → bound → runs += 1 → propose → Approve →
  reparse → exec_line`). `shell/src/main.rs` — `dispatch_line`
  :4766+ splits `;`/`&&`/`||`/`|` into ≤`CHAIN_MAX`=8 segments and
  calls `dispatch` per segment — `dispatch` :7165+ carries the full
  table (`kill` :436-class, `run <name>` ELF spawn via
  `user-<name>.elf`, `set`/`export`/`unset`, `edit`/`ed` REPL,
  `ask`, `tool`/`toolrep`, `quit`/`exit` → return false → refused
  dispatch). `ShellConfirmGate::propose` :6364-6377 writes the
  whole line for consent.
- **stream:** the `[[tool:run <line>]]` emission — model output on
  the ordinary wire, gated by `y`.
- **reach:** live — any model emission `run <family-verb> <args>;
  <any-shell-verb> <args>` passes the family check. The consent
  gate sees the whole line, so a careful human still says `n` —
  the finding is that the REFUSAL CLASS is evaded (the nine-verb
  bound is documented as exec's answer for non-family verbs —
  F-LLM-1-2-style contract vs mechanism), and `TOOL_RUN_MAX=2`
  counts proposals while a single `;`-chain runs eight commands.
- **bound analysis:** the family check's premise is one verb per
  line; `dispatch_line` executes a chain. Either bound the line to
  `!contains(';'|'&'|'|')` at the `run` arm (the grammar's own
  layer — refusal class `tool-unsupported` preserves shape), or
  teach `run_verb_ok` to membership-check every segment — matching
  `dispatch_line`'s actual dispatch surface. The `\n` byte is not a
  separator (it stays inside one segment — a fake second line is
  display noise, not a new command), and `|` is a real separator
  (`pipe` arms) — the tail segment sees the same alphabet either
  way.
- **severity + trigger sketch:** minor. Trigger: emission
  `[[tool:run touch tmp:ok; kill 1]]` → verb=`touch` ∈ family →
  proposal shown, `y` → `kill 1` runs as segment 2 — `kill` is NOT
  in `TOOL_RUN_VERBS`, the refusal the doc promises for it never
  fires. Pin file carries the split + first-token + membership
  needles.
- **owner suggestion:** refuse `run` lines containing
  `;`/`&&`/`||`/`|` at the verb check (`tool-unsupported` or a
  named `chained` class) — the one-verb-per-run bound the alphabet
  documents — or extend the family membership check over
  `dispatch_line`'s own segmentation.
- Audit lane does not fix.

#### F-LLM-1-12 — `stream_fetch` never verifies the SEEK reply's echoed `new_off` against the requested offset: the wire's `ACK | new_off<<32` reply is defined as the server's CLAMPED cursor, the function's own docstring claims it "pins the cursor", and the same file's write arm verifies `(r>>32) == n` — the position leg is unverified beside the verified length leg (minor — honest-vfs reach is covered by `got < want` at the EOF-clamp; the uncovered arm is a disagreeing provider clamping mid-data while still serving `want`)

- **surface:** `assistant/src/main.rs` — `stream_fetch` :3049-3068:
  `D3_VFS_SEEK` issued :3051, `ERR`/`ACK` classified :3052-3057, the
  echoed `new_off = r >> 32` never read; the pull loop's
  `Ok(got) if got < want => Err` :3062 verifies only the length
  leg. The convention: `assistant/src/main.rs:1131` `(r >> 32) !=
  n as u64` verifies the same field on a write arm; the shell's
  SEEK wrapper returns `Ok(r >> 32)` to its callers
  (`shell/src/main.rs:1005`). The wire: `vfs_server/src/main.rs`
  :783-814 — SEEK clamps to `0..=stat.size` and replies the CLAMPED
  offset. The docstring claim :3030 — "SEEK's `ACK | new_off<<32`
  reply pins the cursor" — only true when the echo is compared.
- **stream:** `weights-stream` — the `Pulled` source fetch leg;
  `off` is `GgufTensor` `file_offset + r·row_bytes` bounded by
  `end ≤ STREAM_LEN` (the STAT'd length).
- **reach:** an honest vfs clamps only at `off > size` ⇒ `new_off =
  size` ⇒ reads serve 0 ⇒ `got < want` ⇒ typed `Err` (covered). The
  uncovered counterexample needs the reply's `new_off < off` while
  `size − new_off ≥ want`: a disagreeing/drifted provider (the
  named header-vs-body disagreement class) serves `want` bytes
  starting at the clamped position — `got == want`, every pull
  classified — wrong weight bytes dequantized into a model that
  loads and answers, silently. Also `off ≥ 2^63` (`out[7] as i64`
  at vfs :798 goes negative → clamps to 0 → whole window served
  from offset 0): needs `STREAM_LEN ≥ 2^63` — a provider lying
  about the file's size — same disagreement class.
- **bound analysis:** the reply carries exactly the field that pins
  the position — comparing `new_off == off` after ACK is the whole
  bound (one compare, same shape as the `got < want` recheck and
  the write arm's `(r>>32) != n`). The armed-window discipline's
  premise is "every reply field is classified"; this one is read
  for ACK and trusted blindly for position.
- **severity + trigger sketch:** minor. Trigger: served file
  replaced mid-fetch by a shorter copy (provider-side rotation/
  aliasing — the vendored-drift case) where `off` overshoots the
  new `size` ⇒ `new_off = size` and `size` happens to still serve
  `want` bytes of tail ⇒ `dst` fills from the wrong region, the
  model binds, answers are wrong with no marker. Pin file carries
  the ACK-vs-echo asymmetry + the doc claim.
- **owner suggestion:** `r & 0xffff_ffff == D3_OP_ACK && (r >> 32)
  == off` — refuse `Err(D3_VFS_ERR_IO)` on any other echo, matching
  the write arm's verification and the shell's `Ok(r >> 32)`
  contract.
- Audit lane does not fix.

#### F-LLM-1-13 — `bind()` accepts ggml types with no dequant path: `gt.byte_size(k)` succeeds for I8/I16/I32/I64/F64/F16, so the documented load-time fail-close ("the loader fail-closes on … a ggml type without a dequant path") actually fires lazily at `dequant_row`'s `_ => BadModel` arm on first forward — the model reports loaded, then refuses the first answer (nit — honest refusal still; the timing is what the doc got wrong)

- **surface:** `assist_engine/decode/src/gguf_model.rs` — doc
  :15-17 (the fail-close claim); `bind()` :421-483 —
  `gt.byte_size(k)` :427/:480 returns `Ok` for every non-quant
  type in `ggml.rs`'s table (byte_size covers I8/I16/I32/I64/F16
  direct types) → the tensor binds into `layers[]`; the real
  refusal is `dequant_row`'s terminal arm :243 `_ =>
  BadModel("ggml type without row dequant")` — reached only when a
  forward pass touches the tensor.
- **stream:** a crafted `.gguf` mixing a supported dtype (F32 for
  the embeddings that `token_embd` reads) with an I8 layer tensor —
  loads clean, `ASSIST_MODEL` publishes, the first `generate`
  fails `BadModel`.
- **reach:** loadable-file reach — the gguf's per-tensor gtype is
  file-controlled; `bind` validates shapes/offsets but not the
  dequant-path claim the doc makes. The failure is still typed and
  honest — it just happens one phase later than documented, so a
  "model loaded" observation no longer implies "model answers".
- **bound analysis:** `GgmlType::byte_size` is a SIZE table, not a
  dequant-path table — the doc conflates them. The bound that
  exists (byte_size fail-closed on n%32≠0 for quants) doesn't imply
  a decode leg exists. Adding `dequant-supported` to `bind()`'s
  per-tensor check restores the documented phase.
- **severity + trigger sketch:** nit. Trigger: gguf with
  `attn_q` gtype=I8 + valid F32 elsewhere ⇒ `load` Ok ⇒ first
  `forward` `Err(BadModel)`. Pin file carries the doc claim +
  byte_size-vs-dequant-arms pair.
- **owner suggestion:** a `GgmlType::has_row_dequant()` predicate
  consulted in `bind()`'s per-tensor loop (keeps the size math
  where it is) — or amend the doc to "fail-closes at first use".
- Audit lane does not fix.

#### F-LLM-1-14 — RoPE angles are computed `pos as f32 * freq`: `pos_head` is an unbounded monotonic counter, and the f32 mantissa's 24-bit precision aliases distinct positions to identical angles past `pos ≈ 2^24` — a latent positional ceiling the mechanism's claim doesn't name (nit — unreachable at the shipped carve, where `ctx_cap ≤ min(model_ctx, grant_slack)` keeps `pos` in the low millions; same claim-vs-envelope class as the lazy gtype refusal)

- **surface:** `assist_engine/decode/src/gguf_model.rs:289`
  `let ang = pos as f32 * freq;` (`pos` from `kv.pos_head()` — an
  unbounded counter by design, F-LLM-1-2's fix); same line at
  `stub.rs:282`. `pos_head` is `usize` — `pos as f32` on 64-bit
  truncates no differently than the mantissa bound already does,
  but the documented invariant is "angles stay distinct
  post-cap" — they stop being distinct at f32 resolution long
  before any usize concern.
- **stream:** long-running sessions — the domain's `pos_head`
  accumulates across the session's whole KV lifetime.
- **reach:** needs `pos > 2^24` ≈ 16.7M tokens — the shipped carve
  caps `ctx_cap ≤ min(model_ctx, ~grant_slack/per_tok)` ≈ ≤1M —
  unreachable today; a caller ring-buffering past capacity (the
  advertised sliding-window mode) accumulates `pos_head` without
  bound, so the ceiling sits exactly on the axis-3 wrap path.
- **bound analysis:** RoPE's positional phase should be
  `pos mod period` — `pos as f32` accumulates the absolute phase
  directly; at `pos ≥ 2^24` adjacent ints alias to the same f32
  (precision step ≥ 1.0 at 2^24·freq). No check, no doc bound. The
  honest bound is `pos % (2π/θ_period)` computed in usize first —
  free precision forever.
- **severity + trigger sketch:** nit. Trigger (API-latent): any
  decode with `pos_head ≥ 2^24` ⇒ cosf/sinf arguments quantized to
  ≥1-radian steps ⇒ attention geometry degrades silently. Pin file
  carries the needle + the 2^24 alias model.
- **owner suggestion:** reduce `pos` modulo the rope period before
  the f32 cast (`pos % rope_theta_period` or the pair-recurrence
  form), or document the ≤2^24 positional ceiling on
  `forward()`/`pos_head`.
- Audit lane does not fix.

#### F-LLM-1-15 — `run_smp_*` retires the published job pointers after consume/refuse but nothing fences an IN-FLIGHT claimant against the result tensors' drop: a worker that claimed generation G and stalls past the master's timeout writes into `c_ptr` after `run_microtensor_validation`'s bench tensors are dropped — a write-to-freed window the retire protocol's null-check doesn't cover (nit — pathological reach: needs an AP stalled longer than the remaining validation; domain-internal, no authority, bench-grade)

- **surface:** `llm_agent/src/main.rs` — pointer retire
  :467-471/:516-518 (`JOB_C_PTR.store(0)` et al. after
  `wait_for_workers`); worker claim `process_worker_job` :379-420 —
  `a_ptr/b_ptr/c_ptr` loaded `Relaxed` ONCE at :392-394/:412-415
  into locals, null-checked :399/:415 — the check fences late
  CLAIMANTS; an in-flight one holds the (then-live) addresses past
  retirement. The buffers: `make_bench_tensor` locals of
  `run_microtensor_validation` :172-177 — `Tensor<'static>` over
  `AlignedF32Buf` heap — dropped at fn end.
- **stream:** the SMP job protocol — master publishes
  pointers→bumps generation→waits→retires; workers claim the
  generation, copy pointers, run their stripe.
- **reach:** the master's `wait_for_workers` timeout returns `ok ==
  false` → pointers retired → `run_smp_*` returns `None` → the
  bench continues/drops its tensors. A worker still inside its
  stripe writes `c_ptr` rows — into heap the domain frees when the
  tensors drop. `wait_for_worker_idle` before the NEXT publish
  gates the next JOB, never the free. No wrong-result arm (the
  master's `None` discards the tensor) — the exposure is purely a
  dangling write into a recycled heap page.
- **bound analysis:** F-LLM-1-3's fix revokes the publish window
  (null-check on claim) — the protocol's remaining assumption is
  "a claimed job completes before its buffers die". The
  generation+null-check pair covers (a) never-claiming stale gen,
  (b) claim-with-null; it can't cover claim-then-outlive-buffer.
  A bounded fix is a post-timeout drain (`wait_for_worker_idle`
  before returning from the refused leg) or arena-lifetime buffers
  (leak the bench tensors `'static` — they are).
- **severity + trigger sketch:** nit. Trigger: SMP smoke with an AP
  stalled inside `process_worker_job` longer than the master's
  2M-spin + 10K-yield timeout and longer than the remaining
  validation ⇒ its final `c_ptr` stores hit freed heap. Host pin
  narrates the window (not host-reproducible — the race is on-metal
  AP timing).
- **owner suggestion:** on the refused leg, wait
  `wait_for_worker_idle(active)` before the pointers retire and
  before the caller's buffers can drop — the claim-window revoke
  becomes a full lifetime fence; or mark the bench buffers
  `'static` by construction (the smokes already are).
- Audit lane does not fix.

#### F-LLM-1-16 — the consent surface writes the proposed `run` line verbatim to the console: `\r`/`\n`/escape bytes inside the model's line render in the proposal — partial masking of a dangerous tail (a `\r`+overwrite can redraw the segment after the cursor) and fake prompt lines — display-layer spoofing inside the gate that authenticates the mutation (nit — the whole line IS printed, so masking is obfuscation not omission; the chain-escape finding is the authority-relevant half)

- **surface:** `shell/src/main.rs` — `ShellConfirmGate::propose`
  :6364-6377: `con_write(self.con, line)` verbatim at :6366 —
  `line` is the raw model-controlled bytes of the run tag (≤86B).
  The gate's output sits between `assist-run: ` and
  `confirm? [y/n] ` — `\r` returns the cursor to column 0 (the
  following bytes overwrite the head), `\n` mints arbitrary
  display lines inside the proposal.
- **stream:** model emission → proposal text → human's `y`.
- **reach:** bounded by TOOL_RUN_LINE_MAX=86 — enough for
  `touch tmp:x; kill 1` + padding. The display always contains the
  whole line (no omission); the attack is making a reader MISS the
  tail — `\r` overwrite only covers the head, not a mid-line
  segment, so `; kill 1` remains printed (masking needs the
  overwrite to be LONGER than the masked span — possible with
  `\r` + a longer redraw string, e.g. `rm -rf /\r` + 70 spaces +
  a benign-looking tail — the real command then reads past the
  displayed tail's end). Compounds with F-LLM-1-11 (the dangerous
  tail exists only because the chain lands it in dispatch).
- **bound analysis:** `con_write` is a raw byte sink; the consent
  surface should sanitize (print `\xNN` escapes for bytes outside
  printable ASCII) or at minimum refuse proposals whose line
  carries control bytes — the grammar's own `[[tool:]]` alphabet is
  printable-shaped, so a control byte in the line is already
  out-of-profile.
- **severity + trigger sketch:** nit. Trigger: emission `[[tool:run
  rm -rf /\r` + `<spaces>` + `touch ok]]` ⇒ the proposal's
  rendered head masks the leading verb. Pin file carries the
  verbatim-write needle.
- **owner suggestion:** escape non-printable bytes in `propose`'s
  `con_write` of `line` (the gate's own `assist-run:` display
  layer) — the confirmed bytes then match the displayed bytes.
- Audit lane does not fix.

## C. Coverage matrix (surface × bound class)

| Surface | untrusted-parse | shape-product overflow | KV/wrap | tokenizer-mint | pull legs | sampling | verb alphabet | arena re-check | wire legs | index arithmetic |
|---|---|---|---|---|---|---|---|---|---|
| gguf_model forward | ✓ gated 5/9 (F-9) | ✓ shapes pinned | ✓ pos_head | — | — | — | — | ✗ F-9/10 | — | ✓ bounded |
| dequant_row/bind | ✓ stride bounds | ✓ checked_mul | — | — | ✓ Pulled bounded | — | — | ✗ dst (F-9) | — | ✓ |
| stub forward | ✓ gated 5/9 | ✓ | ✓ pos_head | — | — | — | — | ✗ F-10 | — | ✓ bounded |
| engine/sampler/scratch | — | ✓ checked_add | ✓ context_full | — | — | ✓ Greedy bounds | — | ✓ plan | — | ✓ |
| reader/value/ggml | ✓ disjoint | ✓ checked | — | — | — | — | — | — | — | ✓ |
| tokenizer ×5 | ✓ bounded | — | — | ◐ mints bytes, gate is the boundary | — | — | — | — | — | ✓ |
| weights.rs Pulled | ✓ hdr stage ≤16MiB | — | — | — | ◐ F-12 echo | — | — | — | ✓ | ✓ |
| assist_toolcall grammar | ✓ tag window | — | — | ◐ (above) | — | — | ✗ F-11 | — | — | ✓ |
| toolcall exec/tool_loop | — | — | — | — | ✓ armed pulls | — | ✗ F-11/16 | — | ✓ | ✓ |
| assistant main | ✓ carve closed | ◐ per_tok wrap → dead-on-arrival | ✓ ctx_cap | — | ◐ F-12 | — | — | ✓ scratch plan | ✓ | ✓ |
| shell gate/dispatch | — | — | — | — | — | — | ✗ F-11/16 | — | — | ✓ |
| llm_agent | ✓ window fix holds | ✓ checked | — | — | ✓ vision bounded | — | — | ◐ F-15 retire | ✓ | ✓ |
| kv-cache ×5 | — | ✓ checked_mul | ✓ wrap-safe | — | — | — | — | — | — | ✓ |

(◐ = partial coverage — the named finding's arm; ✓ = bound verified;
— = class not present on this surface.)

**Axis answers (the ten hunt axes, explicitly):**

1. **untrusted-file parsing** — gguf/reader/tokenizer bounds are
   clean; the load-time claim vs lazy refusal is F-13; the scratch
   contract's partial gate is F-9/10.
2. **shape-product overflow** — `per_tok`'s raw-meta product can
   wrap (`assistant:load_real_model`) but dies at `bind()` before
   the carve consumes it (dead-on-arrival — F register, not a
   finding); all live products checked_mul'd.
3. **KV ring wrap → `[[tool:` leak** — no path: wrap only evicts
   K/V; attention is order-invariant over the ring; nothing copies
   ring bytes into the emission stream. `pos_head` keeps RoPE
   distinct. The residual positional ceiling is F-14.
4. **tokenizer minting `[[tool:run]]` verbatim** — yes, a crafted
   vocab maps one token to the whole tag, and the decode emits it
   byte-verbatim — but the tag then enters `parse_emission` like
   any other bytes: the grammar + consent gate is the authority
   boundary, never the byte provenance. A token minting
   `[[tool:run rm -rf /]]` proposes `rm` — refuses
   `tool-unsupported` at the head-verb check; the dangerous shape
   is `run <family-verb> <args>; <non-family>` = F-11.
5. **Pulled legs** — the fetch path's short-read/sentinel classes
   are fully named (F-URT-REV-1-3's fix holds); the missing SEEK
   echo verification is F-12; `off ≥ 2^63` folds into the same
   disagreeing-provider arm.
6. **sampling** — Greedy-only; engine bounds vocab pre+post; no
   temperature/top-p machinery to misbound.
7. **NoConfirm refuse-lists vs the alphabet** — `user/ask` runs
   `NoConfirm` at both tool_loop sites: every `run`/`confirm:` is
   `refused confirm-required` — NO mutation leg exists under ask.
   Under the shell the only leg is `y`-gated `dispatch_line` — and
   the first-token-only family check is F-11.
8. **scratch arena re-check after ctx growth** — `ScratchPlan` is
   per-model fixed; the gates are per-forward — the uncovered arms
   are F-9/10 (field coverage, not growth).
9. **llm_agent wire legs** — `wait_for_vision_agent` bounded; the
   pointer-retire lifetime gap is F-15.
10. **microtensor arithmetic** — all checked (F-LLM-1-1 fix
    holds); AVX2 gates divisibility+alignment+cpuid.

## D. Reproduction notes

- F-LLM-1-9/10 — host-model reproducers in the pin file: the gate's
  field census (5 gated / 9 consumed), the `≥`-vs-`==` copy arm,
  and the `cfg.context`-vs-`capacity_tokens` divergence are
  source-shape pins; the arithmetic is one-line (index `t =
  cfg.context` into a `cfg.context`-sized `scores`).
- F-LLM-1-11 — hand-checkable: emit `[[tool:run touch tmp:x; kill
  1]]` under `tool`/`ask`, answer `y` — `kill 1` executes though
  `kill ∉ TOOL_RUN_VERBS`. The pin file asserts the split + the
  first-token + the membership needles.
- F-LLM-1-12 — the pin file asserts the ACK-classification arms
  and the ABSENCE of any `(r >> 32)` read inside `stream_fetch`'s
  body (the echo is never compared), plus the write arm's
  contrasting `(r >> 32) != n` check in the same file.
- F-LLM-1-13 — craft a gguf with one `attn_q` gtype=I8 row; `load`
  succeeds, first `forward` returns `BadModel`.
- F-LLM-1-14 — host pin model: `(1usize << 24) as f32 ==
  ((1usize << 24) + 1) as f32` — adjacent positions alias.
- F-LLM-1-15 — on-metal-only window; pin file narrates the
  claim-vs-retire-vs-drop ordering (the claimant loads once,
  the free isn't fenced).
- F-LLM-1-16 — pin file asserts `con_write(self.con, line)` is the
  verbatim write — no escape layer inside `propose`.

## E. Findings summary

| id | sev | surface | shape |
|----|-----|---------|-------|
| F-LLM-1-9 | m | decode forward scratch contract | panic sites past the typed gate |
| F-LLM-1-10 | m | stub parity | wrong bound variable + whole-slice spans |
| F-LLM-1-11 | m | tool `run` family check | first-token-only; `;`-chain reaches full alphabet |
| F-LLM-1-12 | m | weights stream | SEEK `new_off` echo never verified |
| F-LLM-1-13 | n | gguf bind | no-dequant gtypes bind, refuse lazily (doc-vs-timing) |
| F-LLM-1-14 | n | RoPE | `pos as f32` 2^24 precision ceiling |
| F-LLM-1-15 | n | llm_agent SMP | retire revokes claimants, not in-flight vs buffer drop |
| F-LLM-1-16 | n | consent display | raw control bytes in the proposal line |

**0 critical / 0 major / 4 minor / 4 nit.**

## F. Context register (documented, sanctioned, bounded — not findings)

- **F.1 — `per_tok` product on raw meta can wrap**:
  `load_real_model`'s `per_tok = MAX_LIVE·2·n_layers·kv_heads·
  head_dim·4 + 4` multiplies file-controlled meta dims — for a
  hostile `n_layers·kv_heads·head_dim` the product wraps usize in
  release. Dead-on-arrival: `GgufModel::load`'s `bind()` validates
  the same dims (MAX_LAYERS=32, per-layer shape checks) before the
  carve result is consumed — a wrapping file can't pass bind, so
  the wrapped `per_tok` never drives a carve for a loadable file.
  Recorded as arithmetic hygiene, not a finding.
- **F.2 — `meta_u32_any` reads only a metadata array's FIRST
  element** (:125-148): `llama.attention.head_count_kv` is legally
  per-layer-array in the spec — a heterogeneous file's later layers
  then fail `shp` checks at bind (fail-closed). Narrow parse,
  honest refusal.
- **F.3 — `mbx_turn`'s `buf[n..n+8]` assumes `olen ≤ OUT_MAX`**: the
  evidence leg's self-declared bound — a self-inflicted panic only
  inside the domain's own reply shape (the reply length is the
  domain's own write).
- **F.4 — `wait_for_vision_agent`'s deposited extra caps aren't
  revoked on non-OP_PROCESS frames**: bounded one-time receive at
  boot; ≤3 caps sit in the domain's own CSpace — a leak-shaped
  wart, bounded, on a bench-grade handshake.
- **F.5 — `run write` in the run family ≠ `[[tool:write|]]`**: the
  family verb dispatches the SHELL's `write` (u14 gates, any
  provider path), not the assist-mem-scoped `write|` arm — by
  design (TOOL_RUN_VERBS are the user's own verbs); recorded so
  the two surfaces aren't conflated.
- **F.6 — `staged_weights_len`/`init_heap` trust the loader
  descriptor + ADR-0005 provisioning**: the domain trusts its own
  contract pages by design (pre-provisioned, unconditionally
  mapped) — a loader-side lie is outside this domain's threat
  model.

## G. Gaps (named honestly)

- **G.1 — no host-reproduced runtime evidence for the panic arms**:
  F-9/10 are source-shape findings; a reproducer needs a non-plan
  `Scratch` caller which doesn't exist in-tree (that's the point —
  the gate is the only defense). The pin file's arithmetic models
  carry the arm shapes.
- **G.2 — the chain-escape's consent mitigations are human-dependent**:
  F-11's severity rests on a reading human; the refusal-class
  evasion itself is mechanical and verified.
- **G.3 — F-15 is unverifiable on the host**: AP-stall timing is
  an on-metal question; the structural gap (claim→buffer-death
  unfenced) is pinned, the reproducer is not.
- **G.4 — pin-vacuity sweep result**: the `r_g16`/`r_g17`/
  `r_urt_r1_corr`/`r_urt_rev1`/`r_llm_corr` pins asserting
  assist_engine/toolcall claims all still pin mechanisms that
  exist (dequant_row sourced reads, the run/confirm grammar arms,
  the got<want classification, the a-llm-corr fix anchors) — no
  vacuous pin found. The sweep's residual: no pin asserted
  `new_off` verification (F-12 sits beside r_urt_r1_corr's
  got<want pin without contradicting it).

## H. Recommendations (corrective lane shapes)

- H.1 — extend the `forward()` gate to all nine scratch fields at
  their consumed lengths; take `x`'s row as a bounded `x[..dim]`
  copy; consider private `Scratch` fields with `ScratchPlan` the
  sole constructor. (F-9, F-10)
- H.2 — stub: `scores` bound `kv.capacity_tokens()`; dim/hidden-
  bounded rmsnorm/ff spans verbatim with gguf. (F-10)
- H.3 — refuse `run` lines containing chain separators at the verb
  check, or extend family membership over `dispatch_line`'s
  segmentation; escape non-printables in `propose`. (F-11, F-16)
- H.4 — `stream_fetch`: `ACK && (r >> 32) == off` — one compare,
  same shape as the write arm and the `got < want` recheck.
  (F-12)
- H.5 — `GgmlType::has_row_dequant()` consulted at `bind()`, or
  amend the doc's phase claim. (F-13)
- H.6 — `pos % period` before the f32 cast (or a documented 2^24
  ceiling). (F-14)
- H.7 — refused SMP leg waits `wait_for_worker_idle` before retire
  / before the caller's tensors can drop. (F-15)

## I. Verdict

**`findings-filed`** — 0c/0M/4m/4n (F-LLM-1-9..16) + 6 context
items + 4 named gaps. The stack's structural honesty holds — every
parse bound, pull classification, and consent leg exists and is
named — and the eighth cycle's eight fixes are verified intact.
The new findings live at the boundary the G-lanes never tested:
the scratch contract's uncovered fields, the parity impl's wrong
variable, the family check's first-token shortcut, and one
unverified reply echo. None gives an attacker a new authority path
without the consent gate; the cluster is a typed-refusal contract
with uncovered arms — exactly the silent-wrong-answer machine the
commission named.

**Command summary:** `cd /tmp && RUST_MIN_STACK=16777216 cargo
test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`;
`tools/check-abi-freeze.sh`; `cargo check -p veridian-kernel`;
host check of the audited crates — all verbatim in
`kernel/logs/solo-integration/audit-llm-1.cmd.txt`. TCG-only
evidence; no hardware claims. Read-only audit — no source fixes in
this lane.
