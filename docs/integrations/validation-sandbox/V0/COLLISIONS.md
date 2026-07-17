# Collision Map

> Catalogues every structural collision detected between the Validation
> Sandbox and VeridianOS so that V1+ do not discover them after integration.
> Each row is **scheduled** at a specific phase and explicitly **forbids**
> any silent fix.

---

## 1. Crate / module name collisions

| Sandbox path | VeridianOS equivalent | Severity | Handling | Phase |
|---|---|---|---|---|
| `veridian-validation-core` | none | low | integrate (gated) | V1 |
| `veridian-state-machine` | none | low | integrate (gated) | V1 |
| `veridian-fault-injection` | none | low | integrate (gated) | V1 |
| `veridian-trace` | none | low | integrate (gated, serde) | V1 |
| `veridian-vfs-model` | potential future `crates/vfs/*` | medium | name chosen first for the VOS model crate; Sandbox model adapted/re-rooted | V2 |
| `veridian-abi-check` | none | low | reference only | V2 |
| `veridian-validation-cli` | none, but plan has single `veridian-validation-cli` binary | low | adapt (rehost clap) | V5 |
| `veridian-adapters` | potential future `crates/adapters/*` | medium | name reserved; Sandbox adapter shape adapted to VOS naming | V2/V3 |
| `veridian-campaign` (V8-only) | none | low | blocked (depends on VFS) | V4 |
| `veridian-vfs-campaign` (V8-only) | none | low | blocked (depends on VFS) | V4 |
| Validation-Sandbox tool name `veridian-validation-integration` (separate product) | VeridianOS future `validation-integration` branch in `veridian-os-validation-worktree` | high | distinct paths — Sandbox product path is **`excluded`**, VeridianOS branch lives under `.gemini/.../veridian-os-validation-worktree`. Never mixed. | V0 |

---

## 2. Path / filesystem collisions

| Issue | VeridianOS expects | Sandbox provides | Handling | Phase |
|---|---|---|---|---|
| Where to mount sandbox tests inside VeridianOS | alongside `kernel/tests/` or under workspace `crates/*` | root-level `tests/` and `src/` of sandbox | do **not** copy `tests/` into VeridianOS; create `crates/veridian-validation-*` workspace members instead | V1 |
| Manifests `.cargo/config.toml` rustflags | `-C no-redzone=yes` (pre-existing, unowned) | none specific | do **not** merge sandbox flags into VOS `.cargo/`. Either use default or copy needed flag under flag doc | V1 |
| `.gitignore` patterns | excludes `target/`, `*.img`, `*.log`, `scratch/qemu-*.txt` | excludes `target/` only | Do **not** merge `.gitignore`. New sandbox artefacts under `docs/integrations/validation-sandbox/**` ignored via that directory's `.gitignore` if needed | V1 |
| `docs/integrations/validation-sandbox/V0/` | reserved for VOS | not used in V7.3R7 | reserved | V0 |
| `docs/ring0/R0_2B_I3AR2_*` | hand-off (NOT STARTED) docs | none | preserved; never imported | V0 |

---

## 3. Cargo manifest / version collisions

| Field | Sandbox (`@ e2cf830`) | VeridianOS (`@ c63927e`) | Impact | Handling |
|---|---|---|---|---|
| `edition` | `2021` | `2024` | edition mismatch in any integrated crate | integrate pass to **2024** when grafted into VOS; do **not** retcon the sandbox tree |
| `version` (workspace) | `0.1.0` | workspace version is the VeridianOS one | workspace conflict | do **not** import sandbox `version`; assign per VOS conventions |
| `resolver` | unspecified / default | `2` | do **not** mutate VOS resolver | VOS kept as-is |
| `panic = "abort"` | not enforced | enforced | consistency | VOS stays enforced |
| `opt-level = 2` | default `0/3` | enforced `2` | consistency | VOS stays enforced |
| `[build-dependencies]` in `veridian-abi-check` | yes | varies | import only when actually consuming ABI checks | V2 |

---

## 4. Dependency collisions

| Sandbox dep | VeridianOS usage | Collision? | Handling |
|---|---|---|---|
| `serde` (with `derive`) | likely already present in VOS | medium | **do not** vendor; depend through VOS workspace once integrated |
| `serde_json` | likely in VOS | medium | same |
| `clap` (`derive`) | likely in VOS | medium | clamp clashes at MSRV; choose VOS MSRV |
| `toml` (in `veridian-abi-check`) | likely in VOS or absent | medium | decide at V2 |
| `veridian-validation-core` as a deep dep | not in VOS | no | added by V1 |

If a conflicting version is found at graft time, raise **as a blocker**
in `RISKS-AND-BLOCKERS.md` rather than silently picking the higher one.

---

## 5. Environment / platform collisions

| Issue | Sandbox | VeridianOS | Handling |
|---|---|---|---|
| PowerShell runner required | yes (`run-final-gates.ps1`) | mostly yes (`tools/run-qemu.ps1`, `verify-*-log.ps1`) | integrated runner must continue to propagate exit codes through `LASTEXITCODE` |
| Linux/KVM dependencies | none | `run-qemu-linux-kvm.sh`, `run-r02b-ilc-kvm.sh`, `run-r02bi3a-kvm.sh`, `run-r02bi3af-kvm.sh` | sandbox tests **must not** rely on KVM; pure Rust only |
| Windows-only assumptions | none in V7.3R7 final | several pwsh scripts | sandbox must not introduce Windows-only constructs |
| Cargo workspace expectations | sandbox workspace has 8 members | VOS workspace has its own members | integrate sandbox members as **additional** VOS members in V1+, never as replacements |

---

## 6. Branch / ref assumption collisions

| Sandbox assumption | VeridianOS reality | Handling |
|---|---|---|
| Sandbox treats `validation-v7.3r7-final @ e2cf830` as final | master is at `V7.3R6`; V8 has multiple rounds | do **not** assume sandbox is at VFS-final. Treat `e2cf830` as the frozen contractual baseline and report divergences. |
| Sandbox dike at `c9b88a7` is dirty and unpinned | VOS dev tree is full of paused work | refuse to read `c9b88a7`. Read **only** via `git show e2cf830:<path>` |
| V8 VFS integration "Not started" | VOS has no live VFS in production code so far | mark VFS-derived contracts as **blocked** until kernel ring0 brings live VFS |
| Sandbox assumes `veridian-validation-cli` binary exists in PATH | none in VOS | runner must call the binary by cargo path (`cargo run -p veridian-validation-cli --`) |
| Sandbox's `veridian-adapters` is a thin trait stub | VOS has kernel-side capability adapters that could be reused | do not delete or rename Sandbox traits; evolve via VOS-side `Adapter` reimplementation that **wraps** the Sandbox trait where possible |

---

## 7. Test / gate collisions

| Sandbox gate | VeridianOS gate | Collision? | Handling |
|---|---|---|---|
| `FINAL_GATES.txt` (transcript-only text file) | `tools/verify-*-log.{sh,ps1}` (in-tree log verifiers) | none in format today, but trackers live in different codex cells | do **not** import `FINAL_GATES.txt` into VOS; produce a new in-tree transcript that contains both sandbox and VOS gate results, gated by the runner |
| `LOCKED_TESTS.sha256` (digest manifest of test files) | none today | none | kept in VOS under `docs/integrations/validation-sandbox/V0/`; VOS produces its own canonical hashes once a sandbox crate is grafted |
| V8 `V8*_LOCKED_TESTS.sha256` | none | none | **must not** be propagated to VOS; their digests cover V8 sources, not VOS |
| Trace replay equality | none | none | integrate through new VOS crate shells V1/V2 |
| Determinism two-run equality | none | none | integrate |

---

## 8. Documentation collisions

| Sandbox doc | VeridianOS doc | Collision? | Handling |
|---|---|---|---|
| `INVARIANTS.md` (VFS) | `docs/ring0/KERNEL_INVARIANTS.md` (CAP/IPC/SCHED/MM/VIRT/DMA) | none — separate scopes | cross-link only |
| `PHASE_STATUS.md` (Sandbox phases) | Ring0 phases (`I.3A` etc.) | none | cross-link only |
| `RELEASE_NOTES.md` (Sandbox) | none | none | kept under V0 docs only |
| `docs/INTEGRATION_PLAN.md` (Sandbox plan) | n/a | none | kept reference-only |
| `docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md` | — | **already documented as REJECTED — NOT STARTED** | do not "fix" by adding sandbox contracts; the rejection is itself the contract |

---

## 9. Pre-existing-modification collisions at parent

The VeridianOS dirty worktree (NOT the integration worktree) has:

- `.cargo/config.toml` — added rustflags
- `docs/ring0/RING0_ROADMAP.md` — modifications
- Two untracked handoff docs (`R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md`,
  `R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md`).

V0's working worktree mounts an un-modified `c63927e` and therefore carries
**none** of these modifications. There is no collision at integration time;
the modifications live exclusively in the parent worktree. V0 records this so
that any future hand-off between the parent and the integration worktree does
not silently destroy the parent's content.

---

## 10. Summary totals

| Collision class | Count |
|---|---|
| Crate name collisions (medium + high) | 4 |
| Path collisions | 6 |
| Manifest / version collisions | 6 |
| Dependency collisions (medium) | 4 |
| Environment / platform collisions | 4 |
| Branch / ref assumption collisions | 5 |
| Test / gate collisions | 5 |
| Doc collisions | 5 |
| Pre-existing-modification collisions | 3 |
| **Total collision rows recorded** | **42** |

Each row above is owned by exactly one phase in `PLAN-V0-V7.md`.
