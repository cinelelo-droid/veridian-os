# R0.14 DIRECTION 1.X — the post-1.0 direction note

**Status:** PUBLISHED — Phase 42.5 (lane `p42/5-direction`)

**Authority.** `PLAN-PHASE42.md` row **42.5** verbatim — the roadmap's
verbatim list + the Track-G continuation + the Track-U residual set +
the "deliberately does not do" list carried forward as 1.x's
refusals-until-amended — plus rulings **P42-R1** (evidence-only: every
row names its prerequisite and its candidate venue), **P42-R3** (a
gated leg is a logistics state, never a defect), **P42-R7** (lane
discipline) + **DQ-42-4** (SharedFrame is the named first 1.x
amendment candidate — the amendment files at the §8 gate when a phase
consumes it; never drafted inside a doc lane) + **DQ-42-5(a)** (the
in-flight state is recorded verbatim at branch state, never
pre-staged).

**Base.** `hoplite/parion-f1e092d0` — branch cut @ `bb45b734`
("merge p42/4-boundary: R0_14_BOUNDARY_1.0 — 6 supported / 15 gated /
6 refused"; the boundary doc landed `9a366987`, pushed `d05f766e`).
In flight at branch state — recorded verbatim, never pre-staged:
**42.3** (`tools/release.sh`, `RELEASE-1.0*`, `MANIFEST.sha256` absent
at HEAD) and **G-corr-3** (`assistant/`, `userland_rt/`,
`conformance/assist/`, `shell/`, `user/ask` are its sets — never
touched here).

## 1. What this document is — and the honesty bar

The post-1.0 direction note: what a 1.x phase *may* take up, and the
prerequisite under which each item becomes schedulable. **A direction
row names prerequisites and candidate venues, never promises.** The
operative phrasings are verbatim: *"the first 1.x amendment
candidate"*, *"the candidate files at the §8 gate when a phase
consumes it"*, *"venue when consumed"*, *"refusals-until-amended"*.
Nothing in this document is a commitment — no dates, no ordering
beyond the roadmap's own naming, no claim the evidence does not
carry. An item whose prerequisite is a gate stays direction until the
gate opens — P42-R3's discipline rides forward into 1.x: a parked leg
is a logistics state, never a defect, and it never silently upgrades.

The evidence grammar is the boundary doc's (`R0_14_BOUNDARY_1.0.md`
§2): every cell carries `path :: needle` cites that resolve at lane
HEAD — the `r42_5` pins grep each pair. The three lists this note
reads forward from are the boundary doc's own: §3 supported (the 1.0
surface), §4 gated (the parked legs), §5 refused (the standing
refusals).

## 2. The roadmap's verbatim list

The roadmap's own Phase-42.5 wording (the plan pins the file): *"the
post-1.0 direction note: SharedFrame (GPA-scoped model access) as the
first 1.x amendment candidate; multi-vCPU guests; audio; second LDD
instance."* Each item landed with its prerequisite + candidate venue:

| id | item (roadmap verbatim) | prerequisite — the gate that must open | candidate venue | evidence cites |
|----|--------------------------|----------------------------------------|-----------------|----------------|
| **D-1** | **SharedFrame (GPA-scoped model access)** — the **first 1.x amendment candidate** | The deferral's own named requirements: the dedicated phase *"must first define legitimate public creation, authority, mapping and unmap lifecycle, ownership, VMM-side rollback, and the relationship between capability revocation and already-installed mappings"*; ADR-0002 records the provisional capability-only transfer rule that a consumer must reconcile. The frozen-reserved set rides forward unchanged: cap type `12` + reserved rows **67–69/72/78–79** stay frozen-reserved **in** 1.0 — **A-30-1 `SYS_VCPU_SREGS` @72** + **A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` @67** named-not-consumed; **the DQ-31-3 trigger unmet today** (recorded verbatim: *"park A-30-1 row 72 (`SYS_VCPU_SREGS`) until the first K-capable phase; trigger = first K-capable phase opens"* — no K-capable phase has opened). | The §8 amendment gate — the candidate files an `A-NN-N` proposal under `docs/ring0/decisions/` when a phase consumes it (DQ-42-4); new row/cap type only through that gate, additive-only until ABI 2.0. | `docs/ring0/RING0_ROADMAP.md` :: `deferred to a future dedicated shared-memory ABI`. `docs/ring0/decisions/ADR-0002-SHAREDFRAME-LIFECYCLE.md` :: `capability-transfer rule only`. `docs/ring0/ABI-FREEZE-1.0.md` :: `keep-reserved verbatim` · `A-30-1` · `A-37-1` · `Amendment gate`. `shared/src/syscall_abi.rs` :: `CAP_TYPE_SHARED_FRAME: u64 = 12`. `conformance/abi-freeze-1.0.manifest.txt` :: `SYS_DMA_RESERVED_67: u64 = 67` · `SYS_VCPU_SREGS` absent — the reserved row is manifest-visible by disposition, not allocation. `PLAN-PHASE31.md` :: `DQ-31-3` · `first K-capable phase`. |
| **D-2** | **Multi-vCPU guests** — the `-smp`-bound + vCPU-family surfaces | The K legs: the **I.3B HOLD** opens only on fresh multi-AP KVM runtime evidence (**I.3B-AMD** + **KI-7** authored for it); cross-CPU `vmclear` (**KI-4**), multi-AP teardown, the live-Vm-count §9.6 shutdown, the §9.4 forced-exit doorbell — all authored, all K-gated. The `-smp` bound is **structural, never evidence**: the TCG fixture is pinned `-smp 1` because `inv_tsc` is spoofed on xsave-incompat hosts → `MissingInvariantTsc` → BspOnly — TCG cannot produce multi-AP runs, so the gate is silicon by construction. | The K-capable phase set that owns the multi-AP legs (boundary §4 G-7 / §3.3's named condition). | `docs/ring0/R0_14_BOUNDARY_1.0.md` :: `G-7` · `MissingInvariantTsc` · `vmclear`. `tools/run-userland-tcg.sh` :: `TCG fixture is pinned to -smp 1`. `kernel/src/arch/x86_64/smp.rs` :: `MissingInvariantTsc`. `kernel/logs/r41-k/NOTES.md` :: `KI-4` · `I.3B-AMD` · `KI-7`. |
| **D-3** | **Audio** | A running LDD/guest — every LDD leg is **K-gated** today (the launch, driver bring-up, and runtime legs); the `vbridge` host daemon's source is **absent** (`VBRIDGE_ELF` unbound — *"vbridge absent — no guest crate in tree; recorded, not staged"*). The native path is the standing refusal: audio is enumerated in boundary §5 R-1/R-5 — *"USB/GPU/audio arrive via the LDD or not at all"*. | The LDD set's own gates — a guest audio stack exported over the frozen VB1 wire (or its amendment), never a native driver. | `docs/ring0/R0_14_BOUNDARY_1.0.md` :: `R-5` · `VBRIDGE_ELF` · `G-6`. `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` :: `audio, input stack, or compositor`. `tools/linux-guest/build.sh` :: `VBRIDGE_ELF` · `vbridge absent — no guest crate in tree`. |
| **D-4** | **Second LDD instance** | The ruling's own condition — **R-LDD-8**: *"a single LDD hosts all passed-through devices until Phase 35 proves device re-provision across LDD death"*; **DQ-RM-2**: *"Single LDD until Phase 35 proves teardown; per-class split is a 1.x topic."* The prerequisite therefore is the *first* instance's lifecycle evidence — the K legs again (launch → run → teardown/re-provision proven) — plus the split's named design question: multi-LDD needs per-VMM vsock CID allocation (the model reads its CID from the spawn spec, default 2 — DQ-31-6 carried verbatim). | A 1.x phase, after the first instance's lifecycle evidence lands on the K legs. | `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` :: `R-LDD-8` · `One LDD until proven otherwise` · `1.x topic`. `docs/ring0/R0_14_BOUNDARY_1.0.md` :: `G-6`. `PLAN-PHASE31.md` :: `DQ-31-6` · `CID from the spawn spec`. |

**Every verbatim-list item is present above with its prerequisite cell
and candidate venue — the direction row never promises.**

## 3. The carried-into-1.x venue table — the audit's rows, landed

The gate audit's consolidated carry table names exactly six
`carried-into-1.x` rows — *"3 milestones (R0.3, R0.4, R0.7) + 3
sub-rows (R0.1B.4, R0.2B, R0.2B-I.3B)"* — the 1.x venue set. Each
lands here with its carry cell verbatim; the name-diff vs
`R0_14_GATE_AUDIT.md` §5 is empty. One amendment-class row rides the
table by **42.6's re-disposition** — recorded verbatim, outside the
audit six (the audit's own cell stays "open" at its snapshot HEAD):

| audit row | the audit's carry cell (verbatim) | the 1.x venue (this doc) |
|-----------|-----------------------------------|---------------------------|
| **R0.1B.4** | *"named: future dedicated shared-memory ABI/lifecycle phase; cap type 12 frozen-reserved; venue = the 42.5-named first 1.x amendment candidate (DQ-42-4)"* | **D-1** — the §8 amendment gate when a phase consumes it. |
| **R0.2B** | *"named: realization = the I-path set + the I.3B multi-AP gate (owner: the K legs, DQ-RM-6)"* | **D-2**'s gate family — the K legs. |
| **R0.2B-I.3B** | *"named: re-attempts authored I.3B-AMD + KI-7 (`r41-k` — 'the HOLD remains HOLD until the evidence lands, never promoted by the re-attempt's existence'); TCG `-smp` bound `MissingInvariantTsc` verbatim"* | **D-2** — the multi-vCPU/multi-AP gate set. |
| **R0.3** | *"The whole SVM runtime-evidence leg set — reason verbatim: the gate (nested-SVM KVM box absent; DQ-29-1's TCG bound `qemu64,+svm,+npt`, never nrip-save). Owner: the user (DQ-RM-6 logistics); park: `r41-k` AMD column."* | The K-AMD box — user-owned (DQ-RM-6). |
| **R0.4** | *"The Intel execution-evidence set — reason: the gate (nested-VMX KVM or rented bare-metal Intel absent). Owner: the user (DQ-RM-6); park: `r41-k` Intel column + matrix KVM-Intel column."* | The K-Intel box — user-owned. |
| **R0.7** | *"Real-silicon legs — reason: the gate (real VT-d hardware absent; `37-HW-3` parked run-ready; authored legs `KI-3` + `HWI-2` at `r41-k`). Owner: the user (DQ-RM-6)."* | Real VT-d hardware legs — user-owned. |
| **m-38-2** | *"open — honestly open at 'a 42.x row' (the audit §5's cell verbatim); re-dispositioned at 42.6 — carried-into-1.x: the DDENV corroborate-vs-mint precondition divergence is amendment-class on a frozen wire (mint side cap/space.rs ~:2909; corroborate side shared/src/ddenv.rs:351–355 + inventory.rs:267–271)"* | **The DDENV amendment lane** — the §8 amendment gate when a phase consumes it (added at 42.6's sweep). |

## 4. The Track-G continuation — the AI pillar at branch state

The pillar's REVISE owners and bound records, verbatim at `bb45b734`
— each row names state + prerequisite, never a plan:

| id | item | state at branch state (verbatim) | the 1.x direction | evidence cites |
|----|------|----------------------------------|-------------------|----------------|
| **G-1** | **REVISE-owner chain** — the corrective lanes named by the reviews | G-rev REVISE (4M/8m/9n) → **G-corr landed** (M-G-1..M-G-4 closed: `PROMPT_CHUNK` typed pre-wrap bound; `strs_carve` transient-carve bound; `provision_domain_grant` `revoke_grant` on all six provision-fail arms; `spawn_unwind` grant reclaim; `ParentRef::Untyped` stays spend-once — the architect's named bound) + 8 minors + 9 notes dispositioned. G-rev-2 REVISE (1M/2m/8n) → **G-corr-2 landed** (M-G2-1 closed by construction — `assist_history_<sid>` per-session namespace + owner-keyed `LAST_SID` lineage; honest bound *"tmpfs has no per-name ACL"*). | Landed rows — no 1.x venue needed; the record rides forward as the continuation's base. | `AI-PILLAR-ASSESSMENT.md` :: `BOUND-RECORDED` · `G-corr-3`. `REVIEW-INTERNAL-TRACK-G-2-2026-09-22.md` :: `M-G2-1`. `REVIEW-INTERNAL-TRACK-G-2026-09-22.md` :: `REVISE` · `M-G-1`. |
| **G-2** | **G-rev-3's corrective owner — `G-corr-3` — in flight** | G-rev-3 REVISE (0c/1M/5m/4n): **M-G3-1** — death-blind `assist_history_<sid>` files (no `D3_VFS_DELETE`; `TMPFS_MAX_FILES=8` → ≥8 persisted epochs starve all tmpfs CREATE/WRITE) + m-G3-1..m-G3-5 — incl. **m-G3-5 the ASCR-forgery consequence** (a well-formed forged `ASCR` at `assist_history_<victim sid>` is accepted on RESUME via tmpfs's no-per-name-ACL; the wire side refused-by-construction `s.owner != tid → BUSY`). Carries → G-corr-3 verbatim: transcript reclaim, DONE-tail drain, tag bound, truncation markers, sink boundary, ASCR provenance or declared shared-trust. **At branch state: no `ai/g-corr-3` branch exists — the lane is named, never pre-staged** (DQ-42-5(a)). | The corrective lane itself — its shape is recorded here at whatever shape it lands, never claimed done. | `REVIEW-INTERNAL-TRACKG3-2026-09-22.md` :: `M-G3-1` · `m-G3-5` · `G-corr-3`. `assistant/src/main.rs` :: `assist_history_`. |
| **G-3** | **The SmolLM2 staging bound** | ~110-min TCG staging pull leg + `timeout_s=3600` mid-stage / `7200` mid-generation — **host-TCG-throughput bounds, not a product defect** (records verbatim; the two clean runs byte-identical; `ctx=36` the honest bound — kv ring ≈184KiB/pos × `MAX_LIVE=4` under the 96MiB carve; `MAX_LIVE` contract-frozen; EVIDENCE_PASS-RESET posture stands). | Direction: real-hardware timing re-measure lives on the silicon legs, never on TCG. | `kernel/logs/solo-integration/ai-g8-hugepage.cmd.txt` :: `~110 min staging pull leg`. `kernel/logs/g8/timeout-bound/iter1.cmd.txt` :: `timeout_s=3600`. `shared/src/assist_contract.rs` :: `ASSIST_MAX_SESSIONS: u32 = 4`. |
| **G-4** | **`MAX_CDT_NODES=2048` kept** | G8's hugepage path lifted the 96MiB grant to **49 nodes** (48 huge frame caps + 1 store) **without raising it**; G10's measured arena ~484 sustained / 554 peak under full fabric; the raise's value test fails — *"no consumer is arena-bound"* (spawn is band-territory-bound; grants are untyped-store-bound). Kept = bound record, not a commitment to keep forever. | A raise enters only via a measured consumer need — the value test the bound record names. | `kernel/src/cap/cdt.rs` :: `MAX_CDT_NODES: usize = 6144` — **Re-aim (w4-bzimage-consumer): the named case arrived** — the KI-2 payload window is the first measured arena-bound consumer (2,723 4 KiB frame mints), so the arena took the priced raise 2048 → 4096, then the u16-worklist redesign (4 B/node) priced the second raise 4096 → 6144 when the whole-run demand (~4.4 K live) still overflowed; the value test held, the bound discharged. `AI-PILLAR-ASSESSMENT.md` :: `no consumer is arena-bound` · `2048` kept. |
| **G-5** | **The `assist_history_<sid>` namespace bound** | Closed by construction (G-corr-2): per-session naming + owner-keyed lineage — *"a session can never name — and so never load — another session's transcript"*. The residual consequence is m-G3-5's forgery shape — **G-corr-3 owns it at whatever shape it lands** (provenance mechanism or declared shared-trust); recorded at branch state, never pre-staged. | The bound stands; its residual rides the corrective lane's outcome. | `shared/src/assist_contract.rs` :: `assist_history_<sid>` · `a session can never name`. `REVIEW-INTERNAL-TRACKG3-2026-09-22.md` :: `m-G3-5`. |
| **G-6** | **ASSIST v2's window discipline** | `ASSIST_VERSION = 2` pinned; server window **`[1, 2]`**; HELLO `w[1]` = client `ver_min | ver_max<<32`; `assist_negotiate_version` max-of-intersection (VB1 rule); closed flag alphabet (`ASSIST_FLAGS_KNOWN` = `RESUME` only); a v1 epoch refuses v2 ops `unsupported-version`. | Direction only: a v3 (or narrower) is an amendment, not a direction item. | `shared/src/assist_contract.rs` :: `ASSIST_VERSION: u16 = 2` · `ASSIST_REQUEST_OPS_V2` · `unsupported-version`. |
| **G-7** | **The tool-use v1 alphabet + honest bound** | Closed verb alphabet **`ls, cat, lookup, ps, status`** (`TOOL_VERBS: [&str; 5]` by match-arm construction); first-tag-wins; `TOOL_BUDGET=4`/`TOOL_ROW_MAX=16`/`TOOL_RESULT_MAX=896`/`TOOL_TAG_MAX=96`; the `t\n` splice rides ordinary v2 PROMPT (zero new wire ops — *"no v3 amendment exists"*); exec via the caller's own doors. **The bound verbatim: the staged 260k-class model emits prose** — `TOOL_LIVE tag=prose calls=0` on every live leg; the machinery proven end-to-end on the scripted emitter. | Future-model grounding — real tag emission is future-model work, never a 1.0 claim. | `shared/src/assist_toolcall.rs` :: `TOOL_VERBS` · `TOOL_BUDGET`. `kernel/logs/solo-integration/ai-g11.cmd.txt` :: `TOOL_LIVE tag=prose`. `shared/src/assist_contract.rs` :: `no v3 amendment exists`. |
| **G-8** | **The K-parked pillar legs** | **G7** — the LDD bridge oracle (ASSIST-CONF drives both providers identically; every leg needs a running guest → **K**; option-C LDD-hosted stays the conformance oracle only, never product). **G8-far** — the RX 7600 accelerator path (HW; Phase-38+ territory; R-AI-3/R-AI-4 posture: no GPU-compute claims, sized-to-hardware fail-closed). | The same K/HW legs the audit carries — user-owned boxes. | `kernel/docs/ARCH-DECISION-4-NATIVE-AI-PILLAR.md` :: `R-AI-3` · `R-AI-4` · `conformance oracle`. `AI-PILLAR-ASSESSMENT.md` :: `K-parked`. |

R-AI-3's honesty boundary rides the whole section: candidates named as
candidates; evidence classes never promoted; CPU-only near-term.

## 5. The Track-U residual set

Post-U10 residuals — each with owner + venue verbatim (the track
closed at `fbb68be`/`e8ae3eb` with carries owned, never skipped):

| id | residual (verbatim) | owner/venue | evidence cites |
|----|----------------------|-------------|----------------|
| **U-1** | **Write-path/tmpfs posture stands per R-U-4** — tmpfs is the write venue; VRD1FS-on-blk RO. | Stands as-is; a write-through blk path is an amendment question, never scheduled. | `TRACK-U-NATIVE-USERLAND.md` :: `R-U-4` · `tmpfs provider`. `kernel/docs/ARCH-DECISION-5-NATIVE-USERLAND.md` :: `R-U-4`. |
| **U-2** | **Registry withdrawal/lease sweep deferred per R-U-7** — *"stale doors fail typed on CALL anyway"*. | Deferred — a later hygiene item when a sweep owner exists. | `TRACK-U-NATIVE-USERLAND.md` :: `R-U-7` · `Deferred`. |
| **U-3** | **The in-init scaffolding residual** — R-U-1's disposition: *"init slims to boot+spawn+bookkeeping over time"* (the console/fixture surface stays as boot-evidence scaffolding). | Incremental slimming across future work — never a milestone. | `TRACK-U-NATIVE-USERLAND.md` :: `init slims to boot+spawn+bookkeeping` · `in-init`. |
| **U-4** | **n-U-2 — kernel debug prints over a claimed UART** — *"claim-owned once bound is not TX-exclusive"*. | Hygiene carry — gate-or-throttle when a legibility-preserving split exists; the interleave is the TCG evidence channel today. | `TRACK-U-NATIVE-USERLAND.md` :: `n-U-2` · `TCG evidence channel`. |
| **U-5** | **The ASSIST pull-arm generation/epoch tag + `ask`'s bounded-stale drain** — the in-epoch twin hazard; same fix class as U8's flagged NEXT-pull row-word misclassify (pid 119/120 or a 1-char `w`/`x` name — latent today). | The G-track contract v2 note — lands with the next ASSIST touch. | `TRACK-U-NATIVE-USERLAND.md` :: `generation/epoch tag` · `bounded-stale` · `in-epoch twin`. |
| **U-6** | **`MAX_CDT_NODES=2048` node-count ceiling** — shared with G-track; *"unratified pending a real ceiling need"* (G8's hugepage ruling addressed frame granularity, not nodes). | The §4 G-4 bound record — the two tracks share the one disposition. | `TRACK-U-NATIVE-USERLAND.md` :: `MAX_CDT_NODES=2048` · `unratified pending`. `kernel/src/cap/cdt.rs` :: `MAX_CDT_NODES: usize = 6144` — **Re-aim (w4-bzimage-consumer)**: the "real ceiling need" ratified at the KI-2 payload window; see §4 G-4. |
| **U-7** | **`IPC_TIMEOUT_ARMED` COM1 print throttle** — discharged at 39.8 (`1b09b7e1`); **`vfs-v2` bulk-read op** — landed at U.12. | Record-only rows — discharged, carried here so the residual list is complete. | `TRACK-U-NATIVE-USERLAND.md` :: `IPC_TIMEOUT_ARMED` · `bulk-read`. |

## 6. The refusals carried forward — 1.x's refusals-until-amended

The roadmap's *"deliberately does not do"* list, verbatim — these are
1.x's standing refusals; each lifts only through the
amendment/conformance route its own clause names, and a refusal is a
standing ruling, never a gap (boundary §5 carries the same set with
normative cites):

> - Write any new native device driver (R-RM-1).
> - Write Linux kernel code; only `vbridge` in userland (R-31-2).
> - Put device models, virtqueues or PCI knowledge into Ring 0 beyond
>   what R0_5/R0_6/R0_8 already ratified (RING0_SCOPE).
> - Claim hardware support from TCG or KVM runs.
> - Rewrite ratified contracts in place; every change is an amendment
>   filed by the phase that needs it (A-32-1, A-36-1..3, A-38-2 named
>   here).
> - Replace the per-phase `PLAN-PHASE<N>.md` discipline — each phase
>   still gets its own plan, rulings, ledger and sign-off.
>
> And DQ-RM-6 verbatim: *"Who owns the hardware campaign schedule
> (37/41)? — User; the roadmap parks, never skips."*

Normative anchors: `docs/ring0/RING0_SCOPE.md` (the Ring-0 scope
charter), `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` (the
LDD boundary rulings), `docs/ring0/ABI-FREEZE-1.0.md` §8 (the
amendment gate itself), `docs/ring0/R0_14_BOUNDARY_1.0.md` §5 (the
R-1..R-6 cells with cites).

## 7. Findings for the architect

- **No weak cells** — every cite resolved at lane HEAD; the doc makes
  no commitments by construction (the honesty bar is the §1 text, not
  a per-row disclaimer).
- **The in-flight set is recorded at branch state verbatim** —
  `G-corr-3` (the named corrective owner; the review's row shapes
  stand as its scope: transcript reclaim, DONE-tail drain, tag bound,
  truncation markers, sink boundary, ASCR provenance or declared
  shared-trust — the ASCR-forgery consequence's resolution lands
  there) and `42.3` (release machinery absent at HEAD) — never
  pre-staged, never marked done (DQ-42-5(a)).
- **No fourth-class item** — every roadmap verbatim-list item landed
  in §2 (D-1..D-4); every carried-into-1.x audit row landed in §3
  (name-diff = empty); the continuations landed in §4/§5; the
  refusals landed in §6.

## 8. The lane's own pins

`kernel/tests/r01a-host/src/r42_5.rs` — structural pins over this
document: the doc present with its authority block; §2 carries exactly
the roadmap's four verbatim items each with prerequisite + venue
cells; the frozen-reserved set cited verbatim (rows 67–69/72/78–79,
cap type 12, `SYS_VCPU_SREGS`/`SYS_DMA_DOMAIN_SET_NOTIFY`, the DQ-31-3
trigger unmet); every `carried-into-1.x` audit row lands in §3 (the
name-diff is empty); the Track-G continuation rows at branch state
(REVISE owners, G-corr-3 in flight, the SmolLM2 bound,
`MAX_CDT_NODES=2048`, the `assist_history_<sid>` namespace, the v2
window, the tool alphabet + prose bound); the Track-U residual set;
the refusal list verbatim; the in-flight set recorded, never done;
sidecar fields present; the 42.5 ledger row at END.

---

*Sidecar: `kernel/logs/solo-integration/r42-5-direction.cmd.txt`.
Suite at lane HEAD: **2915 passed / 0 failed / 19 ignored + 19
doctests** (`r42_5` ×11 pins on the 2904 floor);
`tools/check-abi-freeze.sh` exit 0; both cargo checks clean.*
