# A-LLM-1 Corrective — AUDIT-LLM-1 findings (second pass)

Lane: `a-llm-corr` · branch `corr/llm-1` · one commit `corr llm-1: ×8` ·
cut from `hoplite/parion-f1e092d0` tip `639e2265` (the audit-llm-1 merge
itself — the ledger being corrected is `docs/audit/AUDIT-LLM-1.md`, the
twenty-sixth cycle's second pass over the AI-engine stack). Verdict:
**findings-closed — all eight F-LLM-1-9..16 CLOSED** on the architect's
sanctioned shapes; no named deviation taken (F-LLM-1-14's f64 promotion
and F-LLM-1-15's claim-epoch + bounded drain are both inside the
sanctioned option menu).

Convention: one commit; semantic fixes only on the source surfaces;
`tools/check-abi-freeze.sh` **PASS** is reported honestly — the freeze
manifest covers the wire constants, not `assist_toolcall.rs`'s grammar
internals (the ABI surface is byte-identical; the file itself changed
+185 inside the convention's own grammar — the wire alphabet, op set,
and tag shapes are untouched). Host pins land in
`kernel/tests/r01a-host/src/r_llm_corr1.rs` (`pub mod r_llm_corr1;` at
lib.rs END, the real `shared/src/assist_toolcall.rs` `#[path]`-mounted
so the F-LLM-1-11 probes run the production function); successor
whitelists re-aimed at equal-or-greater strength. TCG-only evidence;
nothing here claims hardware. A TCG leg for the `;`-tail refusal was
not run — the pin drives the real `run_line_ok` directly, which is the
stronger evidence class for this stack (the refusal decision IS the
function, not the shell plumbing around it).

## Dispositions

| finding | verdict | pre anchor (audit tree `b97e1b56`) | post anchor (this branch) | what landed |
| --- | --- | --- | --- | --- |
| F-LLM-1-11 (m) | **CLOSED** | `shared/src/assist_toolcall.rs` `run_verb_ok` first-token-only gate; `userland_rt/src/toolcall.rs` Run arm consulted it alone | `run_line_ok` :851-963; exec order pinned `run_verb_ok` → `run_line_ok` → `TOOL_RUN_MAX` → `propose` | `run_line_ok` replays `dispatch_line`'s chain grammar on the whole `<line>` — `;`/`&&`/`||` end segments (`0x02`), `|` ends stages (`0x01`), quotes carry bytes, `#` comments only at segment-start/space-led — and EVERY segment/stage head must be ∈ TOOL_RUN_VERBS ∪ TOOL_VERBS (assign-only heads, control keywords, empty stages all refuse). The grammar is bounded verbatim (`TOOL_RUN_CHAIN_MAX=8` segments, `TOOL_RUN_STAGES_MAX=8` stages/segment). Refusal is typed `refused run: verb not allowed` at parse — BEFORE any `propose`; the confirm display still shows the raw line (the honest consent surface). The run payload is a command list, never a script — documented bound. Host pin drives the production function: `rm tmp:x; run /bin/x` refuses; the audit's kill-tail reproducer is closed. |
| F-LLM-1-9 (m) | **CLOSED** | `gguf_model::forward` scratch gate covered 5 of 9 consumed buffers; `x` gated `≥` but consumed `==`; `dequant_row` dst unbounded | gate :592-601; dst bound :188-192 | The gate names all nine consumed fields (`logits/x/xn/q/k_all/v_all/attn/scores/ff`) each against its consumed length, checked before the first use — an under-capacity `Scratch` is the typed `BufferTooSmall` refusal, never a mid-layer panic; `dequant_row` binds `dst.len() >= k` before `copy_from_slice`. |
| F-LLM-1-10 (m) | **CLOSED** | `stub.rs` gate bounded `scores < cfg.context` where gguf bounds `kv.capacity_tokens()`; whole-slice `rmsnorm`/`ff` spans + unchecked `token * cfg.dim` | gate :334-345; bounded spans :366/:409/:429/:431/:444; checked embed :354-361 | The stub gate is verbatim the gguf gate — `scratch.scores.len() < kv.capacity_tokens()` on the same variable — plus bounded `rmsnorm(&scratch.x[..cfg.dim], …)` slices, `softmax(&mut scratch.scores[..len])`, `scratch.ff[..cfg.hidden].iter_mut()`, and a `checked_mul` + arena-probed embed row. The parity pin asserts the identical bound variable in both files. |
| F-LLM-1-12 (m) | **CLOSED** | `stream_fetch` SEEK ACK leg never compared echoed `new_off` vs `off` beside the write arm's own `(r >> 32) != n` | `assistant/src/main.rs` :3062-3067 | `if (r >> 32) != off { print("[ASSIST] seek echo drift\n"); return Err(D3_VFS_ERR_IO); }` — the echoed cursor must equal the requested one exactly; a disagreeing provider's reply is the typed `seek echo drift` refusal, never a silent clamp. The honest-vfs EOF-clamp leg stays covered by `got < want`. |
| F-LLM-1-13 (n) | **CLOSED** | `bind` accepted no-dequant gtypes through `byte_size(k)`; the refusal fired lazily at `dequant_row`'s `_` arm mid-forward | `has_row_dequant` in `ggml.rs` :96; bind gates :446 + :503 | `GgmlType::has_row_dequant()` enumerates the seven row-dequant gtypes (F32/F16/Q4_0/Q4_1/Q5_0/Q5_1/Q8_0); `bind` gates EVERY resolved weight gtype through it at load — typed `BadModel("ggml type without row dequant")` before any forward runs (the load-time fail-close the doc claimed). `dequant_row`'s `dst.len() < k` bound (F-LLM-1-9's shared arm) precedes the write. |
| F-LLM-1-14 (n) | **CLOSED** | `let ang = pos as f32 * freq` at both impls — the unbounded `pos_head` aliases adjacent tokens above 2^24 | `ROPE_F64_POS_EXACT_MAX: u64 = 1 << 53` :46; rope f64 :303-307 (gguf) + :284-285 (stub) | Exact `u64 → f64` promotion (the sanctioned alternative): exponent, position product, and trig run in f64; only the written head values narrow to f32. `pos` stays exact to 2^53 — a named const with a pin, no magic literal. |
| F-LLM-1-15 (n) | **CLOSED** | retire `store(0)`×5 right after `wait_for_workers`; an in-flight claimant holding pre-retire pointers could write into dead caller buffers | claim preamble :399-406; `retire_job_ptrs()` :653-669; call sites :499, :544 | Sanctioned claim-epoch + in-flight counter + bounded drain: claims snapshot `JOB_CLAIM_EPOCH`, count into `JOB_CLAIM_IN_FLIGHT`, re-check the epoch and back out before touching pointers; `retire_job_ptrs` nulls the five slots, bumps the epoch (closing the claim window), then drains the counter to zero inside `RETIRE_DRAIN_SPINS = 100_000` — the retired pointers are provably unreferenced when the caller's buffers die, and a drain timeout prints loudly rather than lying. |
| F-LLM-1-16 (n) | **CLOSED** | `ShellConfirmGate::propose` wrote the model's raw `line` to the console verbatim — control bytes rendered inside the consent display | `con_write_escaped` :7254-7277; propose call :7282 | Bytes outside printable ASCII (`0x20..=0x7e`) render as `\xNN` through a `TOOL_RUN_LINE_MAX * 4` staging buffer — the consent display is byte-exact what the user approves; a forged line can no longer hide content behind ESC/CSI/NUL. The raw `con_write(self.con, line)` leg is gone from `propose`. |

## Scope touched

`shared/src/assist_toolcall.rs` (+185 — `run_line_ok` + the
`run_stage_verb`/`run_assign_shape`/`run_name_shape`/`run_verb_union`
helpers + `TOOL_REFUSED_RUN_VERB`/`TOOL_RUN_CHAIN_MAX`/
`TOOL_RUN_STAGES_MAX` consts — grammar internals, not the wire);
`userland_rt/src/toolcall.rs` (+10 — the `run_line_ok` consult arm);
`assist_engine/decode/src/gguf_model.rs` (+34); `assist_engine/decode/
src/stub.rs` (+17); `assist_engine/model/src/ggml.rs` (+18);
`assistant/src/main.rs` (+10); `llm_agent/src/main.rs` (+51);
`shell/src/main.rs` (+29). No `kernel/src`, `user/`, `init/`,
`bootloader/` surface touched — merged kernel/src recount stays
246/147,624/570/135.

## Pins

`kernel/tests/r01a-host/src/r_llm_corr1.rs` — 16 tests at lib.rs END:
lane artifacts (report fields, sidecar gates, `| a-llm-corr |` row at
`## U-ledger` END, `pub mod r_llm_corr1;` as the last decl);
F-LLM-1-11's production-function probe table (whitelisted chains pass;
`run`/`kill`/`if`/`echo`/empty-stage/unlisted heads refuse; chain and
stage bounds hold) + the grammar-site/exec-order needles (the split
call site pinned); F-LLM-1-9's nine-field gate + dst bound in both
engines; F-LLM-1-10's identical-bound-variable pin + `cfg.context`
absence + bounded spans; F-LLM-1-12's `(r >> 32) != off` compare +
ordering; F-LLM-1-13's `has_row_dequant` census + typed bind arm + dst
bound; F-LLM-1-14's const + both-impl f64 + no surviving `pos as f32`
cast at the code site; F-LLM-1-15's claim-epoch/in-flight/drain
mechanism + ordering + both call sites; F-LLM-1-16's `\xNN` escape +
propose-through-escape + the raw write's absence + a host-model
escape reproducer; the successor-whitelist census; the
`Re-aimed (a-llm-corr)` marker strength check; merged recount cell.

## Re-aims (equal-or-greater)

14 `SUCCESSORS` unions +1 admit `pub mod r_llm_corr1;` (r_u22 →7,
r_u23 →2, r_g17 →6, r_iommu_r1_corr →25, r_lo_rev1 →18,
r_pci_rev1 →16, r_pci_rev1_corr →13, r_plat_rev1 →12,
r_plat_wire2 →4, r_plat_wire_r1_corr →8, r_plat_wire_rev1 →9,
r_urt_r1_corr →19, r_urt_rev1 →21, r_plat_wire2_rev →3);
r_plat_wire2_rev's `f1_successors_corruption_repaired` case table
renumbered + membership assert; r_u22 + r_u24 last_mod disjunctions +
`| a-` last-row admissions (r_g17 already whitelisted); r_urt_audit1's
census re-aimed (+10 toolcall / +185 assist_toolcall / +29 shell);
r_llm_corr's retire-store count re-aimed to the helper + call sites;
r_llm_audit1's F-LLM-1-3 retire needle re-aimed identically.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the count.
- `tools/check-abi-freeze.sh` — **PASS** (frozen wire surface
  byte-identical; `assist_toolcall.rs` is convention-internal — the
  alphabet/op/tag set is untouched).
- `cargo check -p veridian-kernel` — clean (warnings only, pre-existing).
- `cargo check -p assistant-decode -p assistant-model -p
  assistant-tokenizer -p veridian-shared -p userland_rt -p shell -p
  assistant` — clean.
- `cargo check -p llm_agent --target x86_64-unknown-none` — clean (4
  pre-existing dead-fn warnings in microtensor.rs).

TCG: not run this lane — the pin-anchored + production-function
evidence is the stronger class here (the refusal decision IS
`run_line_ok`, driven directly by the probe table; the consent display
is `con_write_escaped`, pinned + host-modeled).
