# AI-PILLAR-ASSESSMENT — the native-AI pillar: current state, gaps, proposed workstream

Status: survey + proposal (read-only lane `ai/survey`, 2026-09-21). Doc-only;
normative for nothing until the architect rules on it. Evidence base: the merged
tree at `efe58fc` (phase-34/34.2 head).

The directive under assessment: VeridianOS's pillars are *secure microkernel +
native AI* — a personal assistant running on the machine, on open-source models
sized to the hardware. The Linux guest (Ring-3 VMM, the LDD of
`kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md`) is the adoption/driver
bridge, not the identity.

## 1. What exists today — the honest inventory

Three artefacts carry the name "AI". None of them is a model.

### 1.1 `llm_agent` — matmul microbenchmark + cap-transfer demo, not an engine

`llm_agent/src/main.rs` (714 lines) is a `spawn_agent` child (kind `Llm`,
agent_idx 1, `init/src/main.rs:2598–2620`). Boot sequence:

1. Heap: 16 MiB pre-provisioned by the loader at `AGENT_HEAP_BASE`
   `0x5000_0000_0000` (ADR-0005 grant, `LLM_HEAP_SIZE` in
   `shared/src/syscall_abi.rs:655`). No untyped authority — mapped memory,
   not caps.
2. SMP worker band: `LLM_WORKER_COUNT = 3` worker TCBs minted into child
   slots 256+ (`CHILD_CSPACE_LLM_WORKER_*`, `shared/src/slot_layout.rs:61–65`),
   configured on pre-provisioned stacks, pinned to APs via `set_affinity`
   mask `0b1110`. Job dispatch is a generation counter + per-worker start
   notifications + a shared done notification — row-sliced matmul shards.
3. Self-tests: `microtensor-kv-cache` smoke, `microtensor-core` smoke, then
   `run_microtensor_validation` — f32 and INT4 matmul, scalar vs AVX2, on
   synthetic 16×16 tensors plus 32/64/256 square benches (rdtsc cycles,
   checksum, backend name printed).
4. Weights demo: `Tensor::from_safetensors_ptr` reads ONE raw f32 tensor
   out of `dummy.safetensors` (16×16 of all-1.0, `tools/generate_dummy.py`)
   the loader staged page-by-page at `0x6000_0000_0000`.
5. Registry: `OP_REGISTER` as `llm_agent`, depositing its endpoint.
6. One-shot IPC: blocks on its endpoint; on `OP_PROCESS` + a Frame cap it
   maps the frame at `0x6100_0000_0000`, prints the contained string,
   then `yield_now()`s forever.

It has **no tokenizer, no multi-tensor model format, no transformer forward
pass, no sampler, no decode loop, no request service**. The endpoint serves
exactly one message once at boot. `microtensor.rs` (in-crate, 681 lines) is a
2-D f32 tensor lib: owned/mapped storage, scalar and AVX2/FMA 64-tiled GEMM
(runtime-gated on raw CPUID + XGETBV), INT4 weight-only matmul
(per-tensor/per-group scales), bias/ReLU/sigmoid/tanh — kernels, not a model.

### 1.2 `vision_agent` — the producer half of the frame-handoff demo

`vision_agent/src/main.rs` (109 lines): heap (2 MiB grant), `OP_LOOKUP` retry
loop for `llm_agent`, writes `Matriz de Visao Pronta` into its scratch frame,
`ipc_call` `OP_PROCESS` with the Frame cap (ALL rights — REVOKE+GRANT required
for the cross-CSpace transfer), idles. No image data, no vision pipeline; it is
the zero-copy IPC witness.

### 1.3 `ai_daemon` — a telemetry heuristic, not a model

`init/src/main.rs:3199–3330` — an in-init Ring-3 thread (not a domain): reads
the shared telemetry page (`0x7FFF_FF00_0000`, per-core context-switch
counters), and past a 30%-imbalance threshold calls `SYS_TCB_MIGRATE` +
`SYS_POLICY_INJECT` (budget/period/priority-cap `PolicyRules`) on a receiver
TID. Threshold rule, no inference. Carries a recorded defect: migrate-to-
offline-core panic under `-smp 1` (28.6(b) deferral; `REVIEW-INTERNAL-PHASE28`
F-10).

### 1.4 The two real libraries (the keepers)

- `crates/microtensor-core` — `#![no_std]`, zero-dep, feature-gated
  (`portable`/`int4`/`cache-tiling` default; `avx2`, `avx512-vnni` off):
  INT4 pack/unpack, per-row + grouped symmetric quant, scalar + tiled +
  AVX2 kernels, VNNI stub, dispatch policy, `run_microtensor_core_smoke`.
  `VERIDIANOS_INTEGRATION_CONTRACT.md` is a written contract: no alloc on
  the hot path, AVX2 only behind per-thread XSAVE/XRSTOR + XCR0 + a
  *kernel-provided feature proxy* (raw CPUID in Ring 3 is named a defect —
  it leaks features the loader chose to hide).
- `crates/microtensor-kv-cache` — `#![no_std]`, `#![deny(unsafe_code)]`:
  `KvShape`/`KvLayout` offset math, `KvMemoryPlan` byte planning
  (F32/F16/BF16/I8/U8), ring, paged blocks, multi-sequence KV with
  eviction policies, ring3 adapter + smoke. Real KV-cache substrate —
  currently exercised only by its smoke entry.

### 1.5 Kernel SIMD support — mostly already landed

`kernel/src/arch/x86_64/context.rs` sets `CR0.TS` on every user entry;
`interrupts.rs:136` `#NM` handler does per-core lazy-FPU handoff with
per-TCB `FpuState` (4 KiB, `sched/tcb.rs:119–142`), `xsave64`/`fxsave64`
selected at runtime, XCR0 = X87|SSE|AVX when the hardware offers it
(`init_fpu`, context.rs:325+). The contract's kernel-side AVX2 prerequisite
is largely satisfied; the missing piece is the **feature-proxy door** — the
agent still executes raw `CPUID`/`XGETBV` in Ring 3
(`llm_agent/src/microtensor.rs:542–560`).

## 2. The service fabric the assistant rides — what exists vs what's missing

| Need | Exists today | Missing |
|---|---|---|
| Service discovery | `registry` agent — 32 slots, OP_REGISTER (deposits endpoint) / OP_LOOKUP (returns cap), reply-failure-tolerant loop | — |
| Request wire | Rendezvous IPC, 8 u64 words + ≤3 caps; `SYS_CALL` reply-bound door + typed deadlines; D3 contract (`shared/src/d3_contract.rs`): HELLO session-bind, LOAD→CHUNK/`D3_OP_NEXT` pull-stream, STORE, DONE/ACK/ERR, CLOSE epoch semantics | An **ASSIST wire family** (prompt in / token stream out / abort / close) — D3 is the template, not the contract |
| Domain home | `DRIVER_DOMAINS` declarative spawn: `DriverDomainSpec` with `requests=&[]` + `service=Some{...}` (the `vfs_server` 28.1 shape) mints the `DOMAIN_SERVICE_*` band (96..102): registry EP, service door, provider TCB, client EP, req/rsp/irq notifs | A spec entry needs somewhere to declare *memory demand* — today's staging is ELF pages + 4 KiB frames only |
| Heap | ADR-0005 grants: 5×4 MiB dedicated untypeds (`AGENT_MEM_UNTYPED_SLOTS`); LLM 16 MiB / vision 2 MiB; `SYS_VSPACE_MAP_ANON` exists but dev-gated | **GiB-scale weight memory** — see gap G1 |
| Weight staging | initramfs tar member (`dummy.safetensors`) → loader copies 4 KiB at a time through a scratch window into child vspace at `0x6000…` | A staging path for GiB-class blobs — initramfs tar and per-page scratch copy do not scale; the honest path is a model file on `blk` read through `vfs` (D3 `D3_VFS_READ`) into pre-mapped frames — but 48 B/chunk pull is for small reads; bulk weight loading wants a read-only SharedFrame/IoMem-style window or a large-frame map door |
| Parallelism | 3-worker notification-fanned row-slicing, `set_affinity`, `SYS_POLICY_INJECT` budget/period/priority | A *policy*: inference must not starve the fabric — bounded budget, yield-class scheduling; core-count discovery beyond the 4-slot telemetry struct |
| Console client | in-init console server + shell (`help/echo/mem/ps/cap`, `execute_command`, init/src/main.rs:5115+) | An `ask`/`agent` client command that does OP_LOOKUP + the ASSIST wire; today the shell speaks no IPC |
| Device claim (accelerator future) | `SYS_DEVICE_CLAIM` → IoMem pages + Interrupt + `Authority(DEVICE_DMA)` + `DmaDomain` (e1000/pt precedent, INV-PT-1) | GPU *compute* is not a device function the LDD doctrine assigns natively — Phase-38 territory, HW/K class |

## 3. Gap list (ranked)

- **G1 — Memory model for GiB-scale weights.** A real 1–3 B-class Q4 model is
  ~0.7–2.5 GiB; current ceilings are 16 MiB heap, a 20 MiB agent-grant pool,
  4 KiB-frame staging, and a 256 MiB TCG QEMU profile. Required: a declared
  large-memory grant for a domain (untyped budget + possibly 2 MiB
  frame/NPT-leaf support — the same primitive Phase 38 wants for GPU BARs),
  and a bulk weight-delivery path (vfs-hosted model file + large mapping,
  or read-only shared weight window). This is the pillar's hardest
  pre-existing-fabric gap; nothing in the claim model blocks it but no door
  serves it yet.
- **G2 — No inference engine.** Tokenizer (BPE/SentencePiece-class), a real
  model container (GGUF or multi-tensor safetensors), transformer forward
  (embed/RoPE/attention/norm/softmax/logit sample), autoregressive decode,
  KV-cache wiring. `microtensor-core` + `microtensor-kv-cache` cover the
  GEMM and KV blocks — roughly the bottom 15% of an engine; everything from
  tensor-graph upward is absent. Rust-native `no_std` engines exist (e.g.
  `candle` has a no_std core path; `llama2.rs`-class minimal ports) — port
  assessment is a named step, not assumed.
- **G3 — No assistant service contract or client.** No ASSIST wire ops, no
  prompt/session/stream semantics, no shell command that reaches a service.
  Cheap to build (D3 is the proven template) but it is a *frozen-at-R0.12*
  surface — it must be designed once, correctly.
- **G4 — Feature proxy.** Contract requires kernel-mediated CPU-feature
  reporting for Ring 3 (raw CPUID/XGETBV in agents today).
- **G5 — Doctrine tension to rule on.** R-LDD-6: "Applications live in the
  LDD." A personal assistant is arguably a *pillar service* (peer of
  `registry`/`vfs`, not an app), but that is an architect ruling, not this
  lane's call. Options to decide: (a) assistant declared a first-class
  native service (pillar carve-out); (b) assistant hosted in the LDD
  (violates the pillar's intent); (c) both — native core + LDD bridge for
  capability comparison.

## 4. Architecture options for the engine

| Option | Shape | Verdict |
|---|---|---|
| **A — native Rust engine in a service domain** | `assistant_svc` (or evolved `llm_agent`) as a claims-free `DRIVER_DOMAINS` entry + `service=Some{name:"assistant"}`; engine = `microtensor-core` GEMM + `microtensor-kv-cache` + new crates (tokenizer, model-format, decode). CPU-only. | **Recommended pillar path.** Rides existing fabric verbatim; H-evidenced today, T-evidenced when memory lands; no new kernel mechanism required for a first milestone (small model, modest context). |
| **B — llama.cpp-class C++ port** | Hostile to `no_std` (libc/threads/mmap); INV-POSIX bans the substrate in native userland | Rejected for native; lives only inside the LDD (option C). |
| **C — LDD bridge (Ollama-style)** | Inference in the Linux guest (`llama.cpp`/Ollama), `vbridge`-style export over virtio-vsock, republished on the registry as `assistant` | Legitimate **reference/oracle + interim** path — INV-SYM-clean (a provider is a provider), but **K-parked** until the guest runs on the nested-KVM box, and it must never be the pillar's identity. Recommend it as a *conformance oracle* (ASSIST-CONF drives either backend identically). |

Recommended shape: **A as the pillar, C as an optional K-class comparison
leg** — mirroring how `virtio_blk_driver` (native fixture) vs the LDD `blk`
provider keep each other honest under one conformance suite.

## 5. Proposed workstream — Track G (AI pillar)

Parallel track, not a number on the R0.x spine; the spine's phase numbers
28–42 are claimed by `PLAN-ROADMAP-PHASES-28-42.md`. Track G steps number
`G1…` and cite evidence classes per R-LDD-9 (H host / T TCG / K nested-KVM /
HW bare metal; K legs parked, never absent).

| Step | Deliverable | Class | Depends on |
|---|---|---|---|
| G1 | **AI charter doc** (`kernel/docs/ARCH-DECISION-4-NATIVE-AI-PILLAR.md` candidate): rules on G5 (native service carve-out), honesty boundary, engine option ruling (A primary / C oracle), model-size policy ("sized to hardware" = declared RAM budget per profile, fail-closed like every other bound). | doc | architect |
| G2 | **Engine-core crates (H):** `assistant-tokenizer` (BPE over vocab blob), `assistant-model` (safetensors-multi-tensor or GGUF-v3 reader, zero-copy over mapped weights), `assistant-decode` (transformer forward + sampler on `microtensor-core` + `microtensor-kv-cache`). Host-pinned by a tiny reference model (llama2.c-scale `stories`-class, ~tens of MB) — token-for-token vs a reference dump. | H | — |
| G3 | **ASSIST wire contract + service skeleton (H→T):** `shared/src/assist_contract.rs` — HELLO/session-bind, `PROMPT` (bounded prompt words + pull for longer), `TOKEN`/`NEXT` stream, `DONE/ERR`, `ABORT`, `CLOSE` — the D3 epoch/lapse discipline cloned; `assistant_svc` domain spec (claims-free, `service=Some{"assistant"}`), domain registers, serves a *stub* model (echo/fixed-token engine behind the real wire) on TCG. | H+T | G1 |
| G4 | **Memory + staging (H+T):** declared weight memory for the domain — DDSPEC memory field or DDENV-published grant; model file on `blk` via `vfs` with a bulk path (large-frame or shared-window door — an ABI amendment on the order of A-32-1, architect's seat); profile RAM policy (TCG stays 256 MiB ⇒ smallest real model only; box profile declares GiBs). | H+T | G3 |
| G5 | **Real small model end-to-end on TCG:** sub-1B instruct-class quantized model (candidate set: Llama-3.2-1B-Instruct-Q4, Qwen2.5-0.5B/1.5B-Instruct, TinyLlama-1.1B — selection gated on the profile's RAM budget and measured tok/s; Zen-4 7500F note: AVX-512 exists on the box — the `avx512-vnni` stub becomes interesting later, never default). Acceptance = the shell `ask` command returns a streamed answer; tok/s + load time recorded, not gated. | T | G2+G4 |
| G6 | **SMP + policy:** worker-band inference on 2–4 cores with `SYS_POLICY_INJECT` budget caps (never starves the fabric); kernel feature proxy replaces Ring-3 CPUID (contract §9.3; an ABI amendment). | H+T | G5 |
| G7 (K-parked) | **LDD bridge oracle:** same ASSIST wire served by a guest-side llama.cpp behind `vbridge`/vsock; ASSIST-CONF conformance suite drives both providers identically (CRIT-DECAY (d) shape). Every leg needs a running guest → class K, pending box provisioning. | K | Phase-33/34 LDD legs + box |
| G8 (far) | **Accelerator path:** RX 7600 compute is GPU-class device work — under LDD doctrine it arrives via passthrough into the guest (Phase-38 hardware leg) or a future native compute driver; not a 28–42 deliverable. Recorded as parked, HW class. | HW | Phase 38+ |

Placement: G1–G3 can start **now** (doc + host work, no kernel dependency).
G4 lands after the Phase-34 attach work settles (it borrows the same
claim/grant machinery conceptually). G5 is realistically parallel to the
roadmap's Phase 35–37 window; G7 is K-gated behind the box; G8 is post-38.
The lane stays off `PLAN-PHASE*.md` — its plan doc is a Track-G plan when
chartered.

## 6. Honesty boundary (standing)

- Nothing in this repo runs a model end-to-end. `llm_agent` is a matmul
  microbenchmark and a cap-transfer demo; `vision_agent` its peer witness;
  `ai_daemon` a threshold heuristic. Any claim of "working AI" before a
  real token loop produces text on evidence (T minimum) is false.
- CPU-only inference is the honest near-term path. GPU compute on the
  RX 7600 requires passthrough/compute plumbing far beyond current scope.
- Evidence classes are never promoted: a T-evidenced assistant is not HW
  evidence; K legs stay K-pending until the nested-KVM box exists.
- Model choice is a later decision gated on the box's actual RAM/CPU and a
  declared per-profile memory budget — candidates are named as candidates.

## 7. Top-line answers

- **What the crates are:** `llm_agent` = SMP matmul benchmark + zero-copy
  IPC demo with two real `no_std` libraries underneath (INT4 GEMM core,
  KV-cache substrate). `vision_agent` = a 109-line frame-handoff witness.
  No inference engine, no model, no assistant protocol exists.
- **Recommended shape:** a claims-free service domain (`vfs_server`-
  template) named `assistant` on a new ASSIST wire contract, serving a
  Rust-native `no_std` engine built on the two existing crates — CPU-only,
  SMP-sharded, policy-bounded; LDD-hosted inference as an optional K-class
  conformance oracle, never the identity.
- **Placement:** new Track G, parallel to the 28–42 spine; G1–G3 start now
  (H/doc), G4–G5 land in the Phase 35–37 window, G7 K-parked, G8 post-38.
- **Top 3 gaps:** (G1) GiB-scale weight memory + bulk staging door;
  (G2) the engine itself — tokenizer, model format, transformer decode;
  (G3) the ASSIST service contract + a client that reaches it.

## 8. Architect disposition (ratified at merge `b357917`)

- **G5 ruled: (a) native-pillar-service carve-out.** R-LDD-6 ("applications
  live in the LDD") governs *user software and drivers*; the personal
  assistant is a named OS pillar, not an application — it runs as a
  claims-free service domain (`assistant`) in the kernel's own service
  fabric. An LDD-hosted engine may exist later ONLY as an ASSIST-CONF
  conformance oracle (K-parked), never as the identity. Recorded into
  ARCH-DECISION-4's charter when G1 lands.
- **Engine option: (A) Rust-native `no_std`** on `microtensor-core` +
  `microtensor-kv-cache` — CPU-only, SMP-sharded, policy-bounded.
  LDD-bridge option (C) held as the K-class oracle only.
- **Track G adopted** parallel to the 28–42 spine; G1 (charter) starts
  when a lane slot is free — it does not preempt kernel phases.
- Model-size policy ratified in principle: "sized to hardware" means a
  declared per-profile RAM budget, fail-closed like every other bound;
  concrete model choice stays open until the box's limits are known.

## G-ledger

| Step | Branch | Head | Evidence | Pins | Notes |
|------|--------|------|----------|------|-------|
| G2 engine crates | `ai/g2-engine` | _see commits_ | host H-class: `assist_engine/` — `assistant-tokenizer` (GGUF-embedded byte-level BPE, hand-rolled GPT-2/llama-bpe pretokenizers), `assistant-model` (GGUF v3 zero-copy reader, fail-closed, q4_0/q8_0/f16/f32), `assistant-decode` (prefill/decode loop, `ForwardModel` owns KV append, `ContextFull` fail-closed; `TinyTransformer` fabricated INT4 weights over `microtensor-core` dispatch + `RingKvCache`) | 40 green (18 tok + 14 model + 8 decode; +1 ignored real-vocab 128256-token pin via fetch-vocab.sh); `cargo check` clean host + `x86_64-unknown-none`; r01a-host 2141/0/19 unchanged | no_std + `#![forbid(unsafe_code)]`, zero runtime alloc (arena/borrowed); gap for G4: GGUF q4_0 block layout ≠ microtensor INT4 packed-rows → needs repack or a q4_0-native kernel; GGUF vocab chosen over tokenizer.json (single container, what candidate GGUFs ship) |
| G3 wire + skeleton domain | `ai/g3-wire` | _see commits_ | `shared/src/assist_contract.rs` (ASSIST v1: versioned HELLO + feature mask, ops 0x50..0x57 HELLO/PROMPT/PROMPT_CHUNK/PROMPT_COMMIT/NEXT/ABORT/RESET/CLOSE + reply alphabet, closed ERR taxonomy 1..10, D3-cloned tid+sid epoch + armed-pull lapse, bounds 4×LRU sessions / 1KiB stage / 2KiB out / 256 new); `assistant/` claims-free domain (spec 640/641 + service 642..647 + stage 704, `requests=&[]`); `conformance/assist/` ASSIST-CONF v1 leg-0 (25 legs over `AssistLink`, model provider, pinned `expected/model.txt`, mutation legs); `tools/run-g3-assist-tcg.sh` (registry.elf + assistant.elf initramfs) | TCG T-class: chains A+R+S in order — spawn → DDENV zero → provider → `ASSIST_MODEL` fabricated → T0..T12 → `ASSIST_EVIDENCE_PASS` → `ASSIST_REGISTERED name=assistant` → door live; stub decode served real generated bytes (`emitted=8 bytes=40`, `t058 t257 …`); `claim_delivered=0`; r01a-host 2160/0/20 (+new pins only); assist-conf 4/4 + table 25-PASS | stub is honest (R-AI-3): TinyTransformer SplitMix64-seeded INT4 on the real decode path, byte-id codec stands in for the in-domain tokenizer until G5; TCG legs are in-domain mailbox (endpoint IPC decays per P27) — cross-domain door client deferred (needs a second client ELF); preexisting -smp1 AI-DAEMON `UnknownLogicalId` panic observed post-evidence (same as r29-2 evidence) — spine flag, not a G3 defect |
| G4 weight memory + staging | `ai/g4-staging` | _see commits_ | `DriverDomainSpec.mem_grant: Option<DomainMemGrant{base,bytes}>` declared budget (R-AI-4) — `mem_grant_in_band` 6-guard validator (page-align, GRANT_WINDOW_BASE, POOL_BYTES 20MiB, radix-12 page cap, DDENV bound) refuses spawn pre-object; `provision_domain_grant` parks frame caps in a store CNode@498 so child PTEs survive; assistant `stage_weights()` pulls `model.gguf` through the existing vfs D3 door into the grant, `GgufFile::parse` zero-copy; `tools/run-g4-staging-tcg.sh` | TCG T-class chains A!RBV!G!CP: `WGT_GRANT base=0x600000000000 bytes=4MiB` → `WGT_OPEN fd=0` → `WGT_STAGED 2560` → `WGT_MODEL_OK meta=1 name=g4stub`, then provider+T0..T9+door live; r01a-host 2176/0/19; `cargo check` clean; milestone triple built | shape (b) paged staging — NO new ABI row (bulk-map door stays a flagged amendment); KNOWN DEFECT flagged: `provision_zeroed_region` post-map per-page revoke unmaps the child's page (grant path works around it via parked store caps); repaired P33-R4 claim-window drift that swallowed blk sync 67/68+evidence 69 (→71/72, →73) — same class 21ff5f8 flagged for pt; assistant band moved 643..652 (vfs's real stage span incl DDENV is 600..642); over-budget refusal H-pinned not T-run |
| G5 real model answering | `ai/g5-realmodel` | _see commits_ | REAL open-source GGUF `klosax/tinyllamas-stories-260k` (llama arch, v3, all-F32, 292,800 tensor-elements, vocab 512) committed as `assist_engine/fixtures/stories260k.gguf` (sha256 3c4a7c3a…f7bb9a9); NEW engine ops in `assist_engine/` (never kernel): `decode/gguf_model.rs` — `GgufModel` ForwardModel over the parsed tensor map (llama dims + rms_eps/rope_theta/rope_dim from metadata, RMSNorm, consecutive-pair RoPE, GQA kv_heads<n_heads, SwiGLU ffn, dequant-row matvec via `GgufArena{row,ff2}`) + `tokenizer/spm.rs` — `SpmTokenizer` score-merged BPE with byte-fallback + `▁`→space + CONTROL/BYTE type handling; assistant rewired end-to-end: fabricated stub REMOVED, `STAGED` blob → `load_real_model` (GGUF reparse → tokenizer fields required → KV rings + provider stack carved inside the SAME 4 MiB grant, bound-checked `WGT_FAIL reason=kv-over-grant`) → `generate` = encode(prompt)→Engine.generate→detokenize→`TOKEN` pull; `build_d1_disk.py --model-file`; `tools/run-g5-realmodel-tcg.sh` | TCG T-class ×2 runs: `WGT_STAGED bytes=1185344` → `WGT_MODEL_OK tensors=48 name=tinyllamas-stories-260k params=292800` → `ASSIST_MODEL … kv_bytes=2621440 stack_bytes=131072 grant_used=3940352` (< 4 MiB) → `generated emitted=48 ids=432,383,286,…` (byte-exact vs the host-pinned stream) → `T5 pull-done out=", there was a little girl named Lily. She loved to play outside in the park. One day, she went to the park with her mommy. They saw a big,"` → EVIDENCE_PASS → REGISTERED → door=97; host `decode/tests/gguf_stories.rs` pins encode ids [1,403,407,261,378] + the full 48-id stream + text; r01a-host 2207/0/19 (+6 G5 source pins); `cargo check` x86_64-unknown-none clean | R-AI-3 honesty kept byte-for-byte: TCG text == host-pinned numpy-verified stream (first 31 ids identical to numpy; step-32 near-tie argmax flip on libm-vs-np float drift documented in the test); the 135M class (SmolLM2-135M Q4_0 ~80 MB) cannot fit ANY declared grant bound (pool 20 MiB, grant 4 MiB) — the honest ceiling is a ~300 K-param real model; G6 gap list: bigger grant ruling needed for real-instruct class; RoPE/SwiGLU/RMSNorm land here for llama arch only (other archs need their own kernels); cross-domain door client still in-domain mailbox |
| G6 migrator corrective + quant rows | `ai/g6-quant-migrator` | _see commits_ | Item A — -smp1 AI-DAEMON migrator panic fixed: daemon's skew rule fired on ABSENT cores (cores 1..3 read 0 forever) → SYS_TCB_MIGRATE → send_ipi_to_logical hit the frozen-topology expect() (smp.rs `UnknownLogicalId` panic mid-staging, verbatim before/after in ai-g6.cmd.txt). Presence-not-capacity fix: `TelemetryData.online_cpus` publishes ONLINE_TLB_CPUS (seeded at page init, fetch_or per AP); `shared/src/sched_gate.rs` (NEW no_std pure fn `imbalance_target`) is the single decision shared by daemon pick + kernel gates; kernel refuses offline targets at SYS_TCB_MIGRATE dispatch, all enqueue_remote_ready funnels, self/remote migration requests, unblock-path IPI; send_preemption_ipi logs+drops unresolvable targets (user-reachable edge must not panic). Item B — `ggml.rs` Q4_1/Q5_0/Q5_1 block decoders (layouts verified vs upstream ggml-quants.c) wired into `dequant_row` arms; `tools/gguf_quantize.py` (v3→v3, reference quantizers, llama.cpp eligibility: 2-d && inner%32) produced REAL fixtures stories260k.q8_0.gguf + stories260k.mixed.gguf (cycle hits all 5 block types in one forward) | r01a-host 2260/0/19 (base 2252 on 75f1430, +8 g6_migrator pins: observed [10k,0,0,0] gated, starvation shapes can't fire, real skew still migrates, source pins); decode/tests/gguf_quant.rs +6 (per-type decode, rows within one abs(d) of F32 — signed-d bound, exact f32-bit probes, pinned argmax+logit bits, first-16-ids byte-match vs F32 golden); gguf_stories 4/4 green; cargo check x86_64-unknown-none + feature-matrix clean | TCG run-g5-realmodel-tcg.sh ×2 (pre+post-rebase): panic ABSENT (0 panic lines; before verbatim recorded) — every slice prints `migrator gated (online=1)` and the full G5 chain lands in order → EVIDENCE_PASS → door=97; strict-order V/A chain flags match the pre-fix log byte-for-byte in kind (vfs-registered/serving serial interleave; an `assistant.elf` DRIVER_DOMAINS-claim marker init never prints on the loader path) = preexisting script drift, not regression; FLAG: gguf_v1_to_v3.py Q5_1 block 22B should be 24B (inert, needs ruling); gated marker prints per-slice while skew is absent-core-only |
| G3 runner wedge fix (corrective) | `fix/g3-runner-wedge` | _see commits_ | `vfs-absent` cargo feature on `assistant`, asserted by `run-g3-assist-tcg.sh`'s assistant build: `VFS_LOOKUP_RETRIES` cfg-splits — vfs-present keeps `1<<22` verbatim (vfs's own blk-lookup+mount+register window, spawned after the assistant, is the real bound); vfs-absent drops to 64 (registry already serving at domain spawn — a NOT_FOUND answer IS the absence verdict) → pinned `WGT_SKIP reason=vfs-absent`, never an unbounded spin; the skip arm also publishes `STAGED` = in-image `fixtures/tiny-llama.gguf` (~102 KiB; `make_tiny_llama_gguf.py` — deterministic SplitMix64 weights, llama dim32/L1/vocab259 byte-fallback SPM; sha256 `35e87127…` in SHA256SUMS) so the provider's real `GgufModel`+SPM load path runs verbatim | TCG verbatim before/after in `fix-g3-wedge.cmd.txt`: `iter1_marker_chains` BROKEN (chainS −16 markers, ~511K-line OP_LOOKUP flood, exit 1) → `all_present_in_order`, exit 0 — `WGT_SKIP reason=vfs-absent` → `ASSIST_MODEL name=tinyllama-g3 … grant_used=303104` → T0..T12 → `ASSIST_EVIDENCE_PASS` → `ASSIST_REGISTERED` → `door=97`; blk-conf `blkconf_verdict=PASS`/`pinned_match` (chainA `[PCI] device bdf` order flap = recorded preexisting, r31-10); r01a-host 2272/0/19 (≥ base ~2246); cargo check clean on both feature arms + milestone triple | the wedge masked a second latent gap: with no vfs door the domain had NO model post-G5 (stub removed) — T2 HELLO answered FAULT; embedding restores the lane's declared stub premise (R-AI-3) on the real path rather than a parallel codec; `stories260k.gguf` (1.1 MiB) does NOT fit stage_span 704..832 (demand 361 > 128 slots → spawn denied) — the tiny fixture keeps demand ~97; DDENV v1 is contract-frozen claims data → profile truth declared at build time (same convention as init `blk-conf-profile`); vfs staging into g3 rejected — vfs parks at blk-lookup without the blk/disk stack |
| G7 instruct path + CDT grant bound | `ai/g7-instruct` | _see commits_ | codec dispatch `DomainTokenizer{Spm,Bpe}` by `tokenizer.ggml.model`; byte-level BPE (sorted-merge index, smollm pretok) + CONTROL longest-match splice `encode_bpe_spliced` — caller hands the fully-templated ChatML string, domain tokenizes verbatim (host-proven encode of the 63-byte instruct prompt → 16 ids exact splice); grant carve blob→BPE tables→scratch→KV→provider stack; staging pulls unarmed (~4.6ms/pull armed vs ~10-30k/s unarmed); SmolLM2-135M-Instruct Q4_0 fetched+sha256'd (`bcc3af28..4b03`, fixtures/real/, gitignored); `tools/run-g7-instruct-tcg.sh` (codec probe picks T4/T4i leg, G7_MODEL_FILE re-points); ride-along gguf_v1_to_v3.py Q5_1 (32,22)→(32,24) | TCG T-class ×3 runs (2 pre-rebase, 1 post-rebase onto 37d77ac) chains=ARBVGCP each: `WGT_GRANT bytes=5242880` → `WGT_STAGED 1185344` → `WGT_MODEL_OK name=tinyllamas-stories-260k params=292800` → `ASSIST_MODEL codec=spm grant_used=3948544` → `T5 pull-done out=", there was a little girl named Lily. She loved to play outside in the park. One day, she went to the park with her mommy. They saw a big,"` → EVIDENCE_PASS → door=97; r01a-host 2284/0/19 post-rebase (base moved 2260→2284 by Track U.2, never decreased); bound evidence kernel/logs/g7/bound-denial/ verbatim | **96 MiB ruling is CDT-bound, recorded verbatim**: `failed to allocate CDT root node` at grant page 1783 (~6.96 MiB) — every parked 4KiB grant frame = 1 of MAX_CDT_NODES=2048; spawn denied fail-closed. Declared grant = largest real pool-fit 5 MiB (1280 pages); console-srv framebuffer retype still denied post-provision (non-fatal collateral). No real instruct GGUF exists under ~7MiB → the answering model is stories260k (real, SPM leg), instruct leg host-validated + staged. RULING REQUESTED: raise MAX_CDT_NODES (revoke stack arrays), grant via SYS_VSPACE_MAP_ANON, or 2MiB frame objects — any one unblocks SmolLM2-135M |
| G8 hugepage grant frames + SmolLM2 | `ai/g8-hugepage` | _see commits_ | architect ruling lands verbatim — grant frames mint at hugepage granularity: `FRAME_2M_SIZE_BITS`/`FRAME_OBJECT_SIZE_BITS_2M`=21, `validate_retype_request` Frame arm {12,21}, `vmm::map_huge_page` (W^X panic, 2MiB-align refuse, PS-leaf write + batched shootdown + rollback), `unmap_page_no_flush` 1GiB/2MiB PS-leaf clear, `destroy_vspace` cap-owned huge-leaf skip, `SYS_FRAME_MAP`/`SYS_VSPACE_MAP_FRAME` mixed-granularity gates (vaddr%size_bits, phys align to frame size, `is_address_in_usable_ram` by size_bits; `SYS_FRAME_PROTECT` stays 4K); loader `grant_mint_huge` pool probe (cursor stores on success only) + `provision_zeroed_region`/`provision_domain_grant` while-loops mint 2MiB frames for aligned spans (SCRATCH_HUGE window, 512-page stride) and 4KiB residue, store indexing object-counted (`parked>>12`/`&4095`); journal `grant_pages=.. nodes=.. huge=.. small=.. stores=..`; `ASSISTANT_WEIGHT_BYTES` back to 96 MiB (spec stage_span demand 72 is ELF-bound, grant-size independent); evidence prompt ChatML 'What is a microkernel?' 72B max_new 32 | TCG: `grant_pages=24576 nodes=49 huge=48 small=0 stores=1` → `memory grant provisioned bytes=100663296` → `WGT_GRANT`/`WGT_OPEN` → SmolLM2-135M-Instruct-Q4_0 staged (`bcc3af28..4b03`) → `WGT_MODEL_OK …params=134515008` → `ASSIST_MODEL … ctx=36 codec=bpe … grant_used=100646912` → `T5 pull-done out="A microkernel is a type of operating system that is implemented as a separate, independent, and lightweight kernel kernel"` (emitted=22 ids, byte=121, self-stopped at ctx=36 — the honest bound: kv ring ≈184KiB/pos ×MAX_LIVE=4 leaves 36 positions under the 96 MiB carve; MAX_LIVE contract-frozen) → `ASSIST_EVIDENCE_PASS` → `ASSIST_REGISTERED` → `serving door=97` — **N=2 clean runs, answer byte-identical** (g8 iter1 + g8b iter1, chains=ARBVGCP each); timeouts recorded at kernel/logs/g8/timeout-bound/ are host-TCG throughput bounds (3600s mid-stage, 7200s mid-generation), pre-staging chains clean; r01a-host 2300/0/19 (never decreased); g5 non-regression all_present_in_order | **CDT bound LIFTED at 96 MiB — ruling verified in boot + real SmolLM2-135M answered in-domain on TCG**: the same grant that died at page 1783 (~6.96MiB, 24x 'failed to allocate CDT root node') now parks 48 huge frame caps + 1 store CNode = 49 nodes of the 2048 budget; MAX_CDT_NODES unchanged per the ruling (no wholesale raise — the granularity pays only where the region is large). FIELD FIX (preexisting G7 carve bug — provider #PF at 0x100000000 in memcmp): `tk_bytes` priced token refs at 8B but `&'static [u8]` is a 16B fat slice — `idx_carve`/`rules_carve` landed inside `toks_carve`, `build_sorted_index` clobbered the upper half (`idx[1]<<32` = fabricated ptr). Carves re-offset (`vocab*16`/`vocab*20`, `tk_bytes` re-derived); host pin `g8_hugepage::bpe_carve_layout_uses_fat_slice_offsets` + repro `tiny_vocab.rs::real_smollm2_vocab_loads` ([ignore] under fixtures/real/). FIELD FIX 2 (context-tight evidence flow): the answer itself spends ctx=36 → post-answer wire legs answer context-full; evidence flow RESETs the session after T7 (same pattern T10 uses) — T8 chunk-commit + T9 abort-lapse then pass |
| G-rev internal review (corrective gate) | `ai/g-rev` | _see commits_ | report `REVIEW-INTERNAL-TRACK-G-2026-09-22.md` — adversarial+fidelity pass over merged G1..G8 vs R-AI-1..5 and the ASSIST v1 contract; milestone chain reproduced verbatim from raw logs (WGT_GRANT→STAGED→MODEL_OK→ASSIST_MODEL→T5 pull-done→EVIDENCE_PASS→REGISTERED→door=97 in both clean runs, answer byte-identical, nodes=49/huge=48/stores=1 re-derived, ctx=36 re-derived from printed carve constants); scoped suite 2510/0/19 +19 doctests | `REVIEW-INTERNAL-TRACK-G-2026-09-22.md` | **REVISE** — 4 major / 8 minor / 9 notes. Majors: PROMPT_CHUNK `off+40` wraps the bound check → panic → domain halt (one wire message bricks the service); `strs_carve` merge workspace bound never derived vs slack → provider-stack overwrite on crafted gguf; `provision_domain_grant` fail-arms leave the in-flight cap in slot 490 → all later provisions bricked; `spawn_unwind` never reclaims the parked grant (≤96 MiB + store CNodes, spend-once pool anyway). Corrective scope named in-report; minors report-not-fix |
| G-corr REVISE closeout | `ai/g-corr` | _see commits_ | M-G-1..4 closed: chunk bound typed pre-wrap (`off > PROMPT_MAX-40`), COMMIT staged-fidelity (`total > staged` → MALFORMED), carve bound `kv_off + max(kv_total, merges_n*16)`, shared `revoke_grant` on all 6 provision fail arms, `spawn_unwind` reclaims parked grant (caps+stores; ParentRef::Untyped stays spend-once — architect's named bound). Minors fixed in-lane: gmem extent sweep, len_tokens saturate doc, BUSY-lapse contract letter, radix-on-mint-floor, DONE-tail rule, layer-tensor shapes, kv forbid, ctx=36 comment. TCG: run-g3 verbatim re-run chains=ARSP all in order incl. new T13 malformed-wire legs (COMMIT-over-staged→MALFORMED, off=u64::MAX-8 & off=985→OVERSIZE, off=984→ACK — typed refusal, service registers+serves, not halt); SmolLM2 legs scoped re-verify (kv_total>merges*16 → identical carve verdict; shapes match matvec n,k by construction) | r01a-host 2527/0/19 (+12 g_corr pins; g4_staging+r30_2 pins restated to new shapes); both cargo-check gates clean; sidecar kernel/logs/solo-integration/ai-g-corr.cmd.txt | All 4 majors + 8 minors + 9 notes dispositioned verbatim in the sidecar (m-G-6 record — needs a D3 size word; m-G-7 record — pool policy; n-G-4 eviction leg carried to next lane; Q5_1 verified already landed). Review's architect calls preserved: spend-once untyped ranges, no wholesale MAX_CDT_NODES raise |
| G10 CDT ceiling — bound recorded | `ai/g10-cdt` | _see commits_ | measured under full U4/U5/U6 fabric via instrumented `create_root` (kernel/logs/solo-integration/u5-g10-measure + u5-g10-final TCG legs): arena sustained ~484/2048, peak 554 (27%, transient demand-paging thread), ~10-13 nodes per spawned program, `grant_pages=24576 nodes=49` for the whole 96 MiB 2 MiB grant; draft-era "dies inside SYS_RETYPE" was the monolithic fabric + the 5 MiB 4 KiB grant (~1,281 nodes — cut to 49 by the hugepage ruling); cost table verbatim in kernel/logs/solo-integration/ai-g10.cmd.txt — arena 20 B/node +16 in `.data` (40,976 B), `revoke()` worklists 8 B/node on the 128 KiB thread stack (4096=32 KiB is the largest same-class raise, 8192=64 KiB half-stack unsafe, 16384=impossible) | g10_cdt ×7 (bound literal, size_of==40976, worklist ≤ STACK/4 ⇒ N≤4096, SPAWN_POOL_LIMIT==1129 ≤ tmpfs 1130, ≥3×-peak headroom, grant pool-bound), `cap::init`+log via MAX_CDT_NODES, g8 pin constant-relative, permanent `[CDT] node arena exhausted` line, stale CDT-bound comments corrected (spawn_pool/u5_spawn/runner) | **BOUND-RECORDED — raise's value test fails**: no consumer is arena-bound; spawn is band-territory-bound (2 contiguous bands fenced at 1065..1129 by tmpfs 1130), grants are untyped-store-bound (24,576-page cap); a raise buys zero reachable capability → would be inflation; r01a-host 2565/0/19, both cargo-check gates clean; TCG non-regression `bands used=2/2` + `pool-exhausted`×2 at the unchanged bound; next spawn bound is band geometry, not this constant |
| G9 multi-turn conversation + persisted history | `ai/g9-multiturn` | _see commits_ | ASSIST contract-internal v2 (SPAWN-style bump: `ASSIST_VERSION=2`, MIN=1, MAX=2 — v1 alphabet untouched, no ABI row): `ASSIST_OP_SAVE=0x5e` post-reply-band request op, `ASSIST_FLAG_RESUME=1<<0` on HELLO w[3] under `ASSIST_FLAGS_KNOWN` closed-alphabet check (v1 HELLO + flags → MALFORMED), `ASSIST_MAX_TRANSCRIPT_BYTES=8192` wire-declared. Session carries bounded turn history `HIST_MAX=8184` as ChatML-shaped u/a pairs; `render_splice` emits `u\na\n` (SPM prose codec) — engine rebuilt per turn so prior turns are the sole ctx source, never silently truncated mid-token; whole-turn `HIST_EVICT reason=ctx` when splice exceeds ctx. Transcript = 8B `ASCR` hdr (fmt=1, `pair_len` u16le — tmpfs pulls pad the last word so pulled length is never trusted) + packed `[u16le ulen][u16le alen][u][a]`; SAVE op + close auto-save + RESUME go through tmpfs CREATE/WRITE/READ/CLOSE on the ordinary D3_VFS v2 write path (no kernel door); malformed/oversize → typed `XSCR_RESUME_REFUSED cause=`/`XSCR_SAVE_REFUSED cause=`, no session mints. `user/ask`: resume-first HELLO → refused prints `resume-refused`+exit, else t1/t2 turns → SAVE → CLOSE → `emitted=` aggregate. `shell/ask`: persistent session — HELLO+RESUME (`ask resumed sid=`) or refused→fresh-mint fallback, per-command turn + SAVE, sid survives across `ask` commands. TCG `run-g9-tcg.sh` chains=ARBVGCPXTSG9O all in order: T14 bounds hist=8184 splice=4096 xscr=8192; T15 two-turn (`turn2 out=" Max. Whiskers was the parents…"`); T16 `HIST_EVICT reason=ctx sid=4 turns=3->2 bytes=462` whole-turn; T17 `XSCR_SAVE sid=4 turns=2 bytes=452`; T18 `XSCR_RESUME turns=2 bytes=444` → resume-turn continues; T19 planted garbage → `XSCR_RESUME_REFUSED cause=malformed` then fresh restore; scripted legs — run#1 `XSCR_RESUME turns=1` → t2 continues " Lily. She was very happy and excited to see her colorful…" → SAVE 280B; run#2 resumes turns=3; `cat tmp:assist_history` shows the file; `write GARBAGE9` → run#3 refused (no sid minted); shell `ask` mints on the refused resume and its SAVE repairs the file — the ordinary write path IS the repair path; run#4 `XSCR_RESUME turns=2` resumes the repaired transcript | r01a-host 2555/0/19 (+11 g9_multiturn pins; u10 manifest pin repaired to the 17-member union incl. fsbind/fsprobe/pmprobe — pre-existing breakage); assist-conf pass=33 fail=0 skip=0 (new v2 legs: resume-absent-fresh, save-roundtrip-resume, close-autosave-resume, save-on-v1-epoch refusal, loose-hello-flags, hostile transcript, op-band); both cargo-check gates clean; sidecar kernel/logs/solo-integration/ai-g9.cmd.txt; raw+deinterleaved logs kernel/logs/solo-integration/ai-g9-run/logs/ | Bounds named: KV ctx=512 ids (stories260k ctx_cap — evict reason=ctx, whole-turn granularity); HIST_MAX=8184, SPLICE_MAX=4096, TRANSCRIPT_MAX=8192 ≤ tmpfs 64KiB arena / 8192B file cap (overflow → FILE_TOO_LARGE → XSCR_SAVE_REFUSED); TURN_HDR=4, XSCR_HDR=8; `TMPFS_LOOKUP_RETRIES=1<<10` lazy bind (spawn-order: assistant precedes tmpfs — miss never cached); D3 sessions are tid-bound so the T19 plant binds its own HELLO session — the hostile writer is a different wire principal anyway. `XSCR_RESUME none`/`[SHELL] ask resumed sid=` detail-missing by design: this schedule always resumes into an existing file, and the shell leg exercises the refused→fallback-mint path |
| G-rev-2 internal review (post-review deltas: G9 + G10) | `ai/g-rev-2` | _see commits_ | report `REVIEW-INTERNAL-TRACK-G-2-2026-09-22.md` — adversarial+fidelity pass over merged G9 (`0864c38b`/`296ec213`) + G10 (`4e21bcf`): wire v2 negotiation (v1 degrade = max-of-intersection; `ASSIST_FLAGS_KNOWN` closed at w[3], no smuggle offset — w[2] features AND to 0, w[4..8] reserved-zero), transcript trust boundary (walk bound-checks every step — `turn_record_len` rem/ulen/alen subtraction-safe; `pair_len` declared bound vs word-padded pull; malformed → typed `XSCR_RESUME_REFUSED`, no mint, no fd), eviction (whole-turn only, no partial-eviction lie), save/repair epoch, death-blind (LRU evict persists hist before slot frees; no zombie sid — RESUME loads the file, evicted sid → BAD_SID); G10 arithmetic re-derived exactly (CdtEntry 20 B, `size_of`==40,976 pinned at runtime, worklists 8·N on 128 KiB stack ⇒ N≤4096 structurally, exhaustion prints `used=N/N` then still returns None → typed Err); band-fence pin verified UPDATED to the live fence (`3888 ≤ INIT_ROOT_SLOTS 4096` — U11 `ce6c70a4`), retired `1129 ≤ 1130` kept only as labeled history | r01a-host 2574/0/19 (≥2565 floor); both cargo-check gates clean; sidecar `kernel/logs/solo-integration/ai-g-rev-2.cmd.txt`; every ledgered marker/byte-count/anchor reproduced verbatim from `ai-g9.scan.log` + `u5-g10-measure` + draft log (554 peak, 484 floor, `nodes=49`, ~24-27%, `bytes=5242880`+RETYPE-death draft-era claim) — 0 failed-to-reproduce | **REVISE** — 1 major / 2 minor / 8 notes. M-G2-1: `assist_history` is an unscoped global file — any session's SAVE/close/evict autosave last-writer-wins it; RESUME mints whoever-wrote-last's transcript (cross-session bleed — run#4 resumed the shell's 2-turn transcript while run#2's 5-turn save was clobbered mid-window, ai-g9.log:9606/9737/9843); undeclared in the contract. m-G2-1: conformance oracle divergence on empty SAVE (model `ACK|0`+no-write vs domain writes 8 B hdr + `ACK|8` — leg `save-empty-ack` passes only on the model). m-G2-2: inject-schedule `wait_marker`/`scan_order_pair` are existence/first-occurrence — run#2's legs straddled the hostile window (exit@scan:9682 after cat/write/run#3/both asks); the `[ASK] exit@8562 -> cmd=cat@8730` pair verifies run#1's stale exit; nth-chain itself is occurrence-exact so every claim still reproduces — narrative overclaim, not fabricated evidence. Corrective-owning rows named in-report (G9-followup for transcript scope; conformance lane; runner lane). Review lane — zero functional edits |
| G-corr-2 REVISE closeout — per-session transcript namespace | `ai/g-corr-2` | _see commits_ | M-G2-1 (major) closed by construction: the transcript name now carries the owning session id — `assist_history_<sid>` via `xscr_name` (`assist_history_` prefix + reversed-decimal sid into the 32B ServiceName, `TRANSCRIPT_MAX` bound unchanged). Per-principal lineage `LAST_SID[(tid,sid);16]` is written ONLY in `persist_transcript`'s Ok arm keyed by the kernel-authenticated `owner` tid — RESUME composes the sole file name it can ever open from `last_sid(tid)`; HELLO carries no name/sid field so a foreign `assist_history_<other>` is unaddressable on the wire (per-sid naming built — tmpfs names carry the sid honestly; the shared+epoch fallback rejected). `load_transcript`: `lsid==0` → `XSCR_RESUME none` (no name even composed); own-file malformed/oversize/io → `XSCR_RESUME_REFUSED cause=… file=assist_history_<lsid>`; T19 plant retargeted to `xscr_name(last_sid(MBX_TID))` — the exact name the next mbx RESUME opens. m-G2-1: oracle reconciled to the wire answer — domain `ACK|8` (8B ASCR hdr) stands; model now owner-keyed `saved: BTreeMap<u64, Vec<Turn>>`, SAVE→`ACK|written`, `save-empty-ack` expects n==8, roundtrip/autosave legs same-tid; NEW `resume-owner-isolation` leg (0xA130 saves; 0xA131 RESUME→`none` ≠ A's turns; A re-HELLOs and replays its own verbatim). m-G2-2: runner nth-gates — `wait_nth_marker` (count≥nth), `xscr_file_nth` (nth `XSCR_SAVE`'s `file=` token), `scan_order_pair`/`ORDER_PAIRS` in `na|a|nb|b` form; scripted file names resolved from the LAST TWO save markers — the cat/write legs name the file that run actually wrote. TCG `run-g9-tcg.sh` iter1 chains all_present_in_order (ARBVGCPXTSG9 + O-blocked): T17 `XSCR_SAVE sid=4 … file=assist_history_4` → T18 `XSCR_RESUME turns=2 bytes=444 file=assist_history_4` (own-lineage resume) → T19 `XSCR_RESUME_REFUSED cause=malformed file=assist_history_5` (hostile plant at the exact name RESUME composes) → scripted A `XSCR_RESUME none`→`XSCR_SAVE sid=7 … file=assist_history_7`, B `XSCR_RESUME none`→`sid=8`, `cat tmp:assist_history_7 approx-bytes=240` → `write tmp:assist_history_8` GARBAGE9 → `cat tmp:assist_history_7 approx-bytes=240` (A intact across B's corruption — last-writer-wins dead), C/D `XSCR_RESUME none`→`assist_history_9`/`assist_history_11`, shell `ask` own-name `assist_history_10`×2 — every cross-principal RESUME landed `none` while the foreign file provably existed = attempt+refusal by construction. Counts: resume_ok=1, resume_none=5, refused=1, xscr_save=8, autosave=7 | r01a-host 2611/0/19 (+5 g_corr2 pins: namespace mechanism, refusal-by-construction, contract text, owner-keyed oracle+hdr honesty, nth runner gates; g9_multiturn pins restated to namespaced names); assist-conf 6/6 pass=34 fail=0 (34 legs incl resume-owner-isolation); both cargo-check gates clean; non-reg `run-userland-tcg.sh` iter1_marker_chains=all_present_in_order (u-corr2-nonreg.log — `run ask` + shell ask legs clean under the namespace); sidecar kernel/logs/solo-integration/ai-g-corr-2.cmd.txt; raw+scan logs kernel/logs/solo-integration/ai-g-corr-2-run/logs/ + u-corr2-nonreg-run/logs/ | n-dispositions verbatim: n-G2-1 FIXED (HELLO w[1] mid-u16s reserved → MALFORMED, domain+model both); n-G2-2 FIXED (`[ASK] emitted=refused` on n1|n2=u64::MAX — no more wrapped sum); n-G2-3 RECORD (dead oversize belt kept as defense-in-depth — hdr bound makes it unreachable); n-G2-4 FIXED (evict marker moved post-install — prints only on a real eviction); n-G2-5 RECORD (row roster verbatim by design); n-G2-6 FIXED (WRITE reply `ACK|written` verified — short write → FAULT, never silent-Ok); n-G2-7 RECORD (retired-fence pin labeled history — intentional); n-G2-8 RECORD (≤2 commits observed). Honest bound: tmpfs has no per-name ACL — `cat`/`write` can address any file; the isolation claim is on the ASSIST wire (RESUME cannot name a foreign file) and the scripted legs prove exactly that. |
