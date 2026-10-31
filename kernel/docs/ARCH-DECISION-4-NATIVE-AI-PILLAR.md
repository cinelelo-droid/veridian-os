# ARCH-DECISION-4 — The Native AI Pillar charter

Status: RATIFIED in part (architect — the AI-PILLAR-ASSESSMENT §8
dispositions, ratified at merge `b357917` / `c8451ce`, are recorded here
as binding rulings R-AI-1..R-AI-5). The DQ table (§7) stays open —
PROPOSED; the architect rules at the G-phase plans. Refines
ARCH-DECISION-3 (records the R-LDD-6 pillar carve-out it anticipated);
supersedes nothing. Normative for Track G from G1 onward.

## 1. Thesis

VeridianOS's pillars are *secure microkernel + native AI*: a personal
assistant running on the machine, on open-source models sized to the
hardware. The assessment (`AI-PILLAR-ASSESSMENT.md`, `efe58fc` tree)
inventoried what exists — a matmul microbenchmark, a frame-handoff
witness, a telemetry heuristic, and two real `no_std` libraries — and
the architect ruled on its dispositions. This charter fixes the pillar's
identity:

> The personal assistant is a named OS pillar — a claims-free service
> domain (`assistant`) in the kernel's own service fabric — running a
> Rust-native `no_std` inference engine on `microtensor-core` +
> `microtensor-kv-cache`: CPU-only, SMP-sharded, policy-bounded, sized
> to a declared memory budget. It consumes the standard fabric verbatim
> and claims nothing it has not evidenced.

The Linux guest (the LDD of ARCH-DECISION-3) is the adoption/driver
bridge, not the identity — an LDD-hosted engine exists only as a
conformance oracle, K-parked (§6).

## 2. Rulings

### R-AI-1 — The assistant is a native pillar service (RATIFIED)
The personal assistant runs as a **claims-free service domain** named
`assistant` in the kernel's own service fabric — the `vfs_server`
28.1 shape (`DRIVER_DOMAINS` entry, `requests=&[]`,
`service=Some{...}`, `DOMAIN_SERVICE_*` band 96..102). This is the
R-LDD-6 carve-out, ratified: R-LDD-6 governs *user software and
drivers*; the assistant is a named OS pillar, not an application. It is
NOT an LDD app, not a Linux-hosted program republished over vsock, and
not a new kind of kernel object — a service domain, peer of `registry`
and `vfs`.

### R-AI-2 — Engine option A: Rust-native `no_std` (RATIFIED)
The engine is Rust-native `no_std`, built on `microtensor-core` (GEMM:
INT4 pack/quant, scalar + tiled + AVX2 kernels, VNNI stub, dispatch
policy) and `microtensor-kv-cache` (KV layout/planner/ring/paged/
multi-sequence). CPU-only, SMP-sharded, policy-bounded. New engine
crates (tokenizer, model format, decode) join as `no_std` crates under
the same integration contract — no alloc on the hot path, SIMD only
behind the kernel feature proxy (§5, G6). Option B (llama.cpp-class C++
port) is rejected for native — INV-POSIX bans its substrate. Option C
(LDD-hosted inference) is held as the ASSIST-CONF conformance oracle
only — K-parked, never the pillar's identity (the CRIT-DECAY (d) shape:
the oracle keeps the native leg honest; it never substitutes for it).

### R-AI-3 — The honesty boundary (RATIFIED)
Verbatim spirit of the assessment §6, now binding on every Track-G step
and every status line:
- Nothing in this repo runs a model end-to-end today. `llm_agent` is a
  matmul microbenchmark + cap-transfer demo; `vision_agent` its peer
  witness; `ai_daemon` a threshold heuristic. **Any claim of "working
  AI" before a real token loop produces text on evidence (T minimum)
  is false.**
- Evidence classes are never promoted: a T-evidenced assistant is not
  HW evidence; K legs stay K-pending until the nested-KVM box exists.
- CPU-only inference is the honest near-term path. GPU compute on the
  RX 7600 requires passthrough/compute plumbing far beyond current
  scope — Phase-38+ territory (G8, HW).
- Candidate models are named as candidates until the box's limits are
  known (R-AI-4).

### R-AI-4 — "Sized to hardware" is a declared budget (RATIFIED)
The pillar's model-size policy: **a declared per-profile memory budget,
fail-closed like every other bound** in the system. The profile (TCG
256 MiB today; a box profile declaring GiBs later) bounds which model a
milestone may load; exceeding it fails closed, not degrades. Concrete
model choice stays open until the box's limits are known — candidates
are named in §4 (G5) as candidates. No GPU-compute claims ride on the
RX 7600 path: it is far-future plumbing, not a pillar promise.

### R-AI-5 — The assistant rides the standard fabric (RATIFIED)
No privileged kernel path for AI. The assistant consumes: the
`DriverDomainSpec` spawn (no new spawn kind), the `DOMAIN_SERVICE_*`
service band, the registry (OP_REGISTER/OP_LOOKUP), and a D3-family
wire contract (the ASSIST family — §7 DQ-AI-1). Inference scheduling is
bounded by the same `SYS_POLICY_INJECT` budget/period/priority
machinery every domain obeys — it must never starve the fabric. Memory
arrives by declared grant (G4), not by a side door.

## 3. What the kernel gains and does not gain

Gains (mechanism, each an ABI amendment filed by its G-step — the
`SYS_*` allocation is the amendment's, not this charter's):
- A declared large-memory grant for a domain — untyped budget plus
  2 MiB frame/NPT-leaf support where needed; the same primitive
  Phase 38 wants for GPU BARs (G4).
- A bulk weight-delivery path — model file on `blk` read through `vfs`,
  then a large-frame map or read-only shared-window door; the 48 B/chunk
  D3 pull is for small reads (G4, DQ-AI-2).
- The kernel feature-proxy door — Ring-3 agents learn CPU features
  through the kernel, not raw CPUID/XGETBV (the
  `VERIDIANOS_INTEGRATION_CONTRACT` defect; G6).

Does not gain, ever: a tokenizer, a model format, a transformer, a
sampler, an inference scheduler, or an AI-specific syscall in Ring 0;
a privileged scheduling class for AI; GPU-compute plumbing ahead of the
roadmap's Phase-38 window. The kernel stays what it is; the pillar is a
tenant of the fabric it already runs.

## 4. Track-G milestone candidates

Track G runs parallel to the 28–42 spine; steps number `G1…` and cite
evidence classes per R-LDD-9 (H host / T TCG / K nested-KVM / HW bare
metal; K legs parked, never absent). Candidates — ratified as plan when
each G-step's plan lands:

| Step | Deliverable | Class | Depends on |
|---|---|---|---|
| G1 | This charter. | doc | architect |
| G2 | Engine-core crates: `assistant-tokenizer` (BPE over vocab blob), `assistant-model` (safetensors-multi-tensor or GGUF-v3 reader, zero-copy over mapped weights), `assistant-decode` (transformer forward + sampler on `microtensor-core` + `microtensor-kv-cache`). Host-pinned token-for-token against a tiny reference model (llama2.c-scale `stories`-class, ~tens of MB). | H | — |
| G3 | ASSIST wire contract + service skeleton: `shared/src/assist_contract.rs` (HELLO/session-bind, PROMPT — bounded prompt words + pull for longer, TOKEN/NEXT stream, DONE/ERR, ABORT, CLOSE — the D3 epoch/lapse discipline cloned); `assistant_svc` claims-free spec registers `assistant` and serves a stub engine (echo/fixed-token) behind the real wire on TCG. | H+T | G1 |
| G4 | Memory + staging: declared weight memory for the domain (DDSPEC memory field or DDENV-published grant); model file on `blk` via `vfs` + bulk path (large-frame or shared-window door — an ABI amendment on the order of A-32-1, architect's seat); profile RAM policy (TCG stays 256 MiB ⇒ smallest real model only; box profile declares GiBs). | H+T | G3 |
| G5 | Real small model end-to-end on TCG: sub-1B instruct-class quantized candidate (Llama-3.2-1B-Instruct-Q4, Qwen2.5-0.5B/1.5B-Instruct, TinyLlama-1.1B — gated on profile RAM + measured tok/s; Zen-4 7500F note: AVX-512 exists on the box — the `avx512-vnni` stub becomes interesting later, never default). Acceptance: the shell `ask` command returns a streamed answer; tok/s + load time recorded, not gated. | T | G2+G4 |
| G6 | SMP + policy: worker-band inference on 2–4 cores under `SYS_POLICY_INJECT` caps (never starves the fabric); kernel feature proxy replaces Ring-3 CPUID (contract §9.3; ABI amendment). | H+T | G5 |
| G7 | **K-parked** — LDD bridge oracle: the same ASSIST wire served by guest-side llama.cpp behind `vbridge`/vsock; ASSIST-CONF drives both providers identically (CRIT-DECAY (d) shape). Every leg needs a running guest → class K, pending box provisioning. | K | Phase-33/34 LDD legs + box |
| G8 | **Far** — accelerator path (RX 7600 compute): passthrough into the guest (Phase-38 hardware leg) or a future native compute driver; not a 28–42 deliverable. | HW | Phase 38+ |

Placement: G1–G3 need no kernel change and can start now; G4 borrows
the claim/grant machinery conceptually and lands after the Phase-34
attach work settles; G5 is parallel to the roadmap's 35–37 window; G7
is K-gated behind the box; G8 is post-38. Track G stays off
`PLAN-PHASE*.md` — its plan doc is a Track-G plan when chartered.

## 5. The gap table (the honest distance)

| Need | Today (assessment §1–§2) | Required |
|---|---|---|
| Weight memory | 16 MiB `llm_agent` heap, 20 MiB ADR-0005 grant pool, 4 KiB frames, 256 MiB TCG profile | ~0.7–2.5 GiB mapped for a 1–3B Q4 model — declared domain memory grant + 2 MiB leaves (G4) |
| Weight staging | initramfs tar member → loader copies 4 KiB at a time through a scratch window | model file on `blk` via `vfs` + bulk map door (G4, DQ-AI-2) |
| Engine | GEMM kernels + KV planner only — no tokenizer, model container, transformer, sampler, decode loop | `assistant-tokenizer` / `assistant-model` / `assistant-decode` (G2) — everything from tensor-graph upward is absent |
| Wire + client | D3 service wire exists; the shell speaks no IPC | ASSIST family + `ask` client (G3, DQ-AI-1) |
| Feature report | raw CPUID/XGETBV in Ring 3 — named defect in the integration contract | kernel feature-proxy door (G6; kernel-side SIMD prerequisite already landed — lazy-FPU `#NM` + `xsave64`/`fxsave64`, XCR0 X87\|SSE\|AVX) |
| Scheduling | 3-worker notif-fanned band + `SYS_POLICY_INJECT` exist | declared inference budget caps; core-count discovery beyond the 4-slot telemetry struct (G6) |
| Accelerator | `SYS_DEVICE_CLAIM` precedent (e1000/pt) | GPU compute is Phase-38+ territory (G8, HW) — no near-term claim |

## 6. Evidence convention — the K-parked leg

Track G inherits the rNN-k convention verbatim: every hardware-gated leg
is recorded **run-ready** in `kernel/logs/gNN-k/NOTES.md` (the
r30-k..r33-k shape) — exact invocations, carriers, prerequisites —
labelled **K-pending** (or its owning class pending), never absent and
never blocking phase close. Serial logs + `.cmd.txt` sidecars land under
the same directory; `*.log` files are force-added (gitignored). A K leg
becomes evidence only when the nested-KVM box exists and runs it; until
then it self-labels pending. The G7 oracle leg is the convention's first
customer.

## 7. Open questions for ratification (PROPOSED)

No DQ dispositions yet — the architect rules at the G-phase plans.
Planning-lane defaults below are PROPOSED, not binding.

| DQ | Question | Planning-lane default |
|---|---|---|
| DQ-AI-1 | Wire contract shape: a standalone ASSIST family, or a D3 subset/extension? | Standalone `assist_contract.rs` cloning D3's epoch/lapse discipline — D3 is the template, not the contract (frozen-at-R0.12 surface, designed once) |
| DQ-AI-2 | Weight staging: model file on `blk` via `vfs`, baked initramfs, or grant-pool staging? | `vfs`-hosted model file + bulk door (large-frame map or read-only shared window — ABI amendment); initramfs only for the G3 stub/dev tier |
| DQ-AI-3 | Tokenizer placement: inside the `assistant` domain, in the client, or a shared crate? | In the domain — the wire stays text-in / token-stream-out; clients stay thin and vocab/model stay the service's business |
| DQ-AI-4 | Multi-turn state: who owns conversation state and the per-session KV? | The domain, keyed by session id from HELLO — bounded, evictable, closed on CLOSE/epoch-lapse; the client holds only the handle |
| DQ-AI-5 | Oracle interaction: how does the K-parked LDD leg serve the same contract? | ASSIST-CONF drives any registry-published `assistant` provider identically (CRIT-DECAY (d) shape); the guest side is a `vbridge`/vsock export, INV-SYM-clean |

## Architect dispositions (ratified at merge)

- **DQ-AI-1 → (a) standalone `assist_contract.rs`** cloning the D3 epoch/pull discipline. The assistant wire is its own contract — D3 stays the driver/block family; ASSIST versioning is independent.
- **DQ-AI-2 → vfs-hosted weights + bulk map door.** Weights are data the domain maps through the storage fabric — never baked into the image; the bulk-staging door is a kernel item named in the gap table (GiB extents vs the 4 KiB staging norm — bounded, claimed, revocation-clean).
- **DQ-AI-3 → tokenizer in-domain.** Part of the engine crates; no kernel awareness of tokens — the wire is bytes-in/text-out at the contract level.
- **DQ-AI-4 → domain-owned sessions + KV state.** Per-session KV lives in the domain's own budgets; eviction/lapse policy is the domain's — the kernel sees only bounded frames, never session internals.
- **DQ-AI-5 → ASSIST-CONF drives both providers.** The oracle contract runs the native engine and the LDD bridge behind the same conformance legs (CRIT-DECAY (d) — the suite is the contract), K-parked until the bridge exists.
- G1 closed. Next Track-G work item: **G2 engine crates** (tokenizer + model format + decode loop on the microtensor stack) — schedulable when a lane slot frees; it must not starve kernel phases.
