# Collision Map — V0.R1

> V0.R1 reconciliation on top of V0 commit `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`.
> The V0 phrasing *"likely already present"*, *"and others"*, and `≥`-prefixed
> counts is removed in V0.R1. Each collision row now records an exact
> fact or an explicit *Not found at authoritative HEAD* marker.

---

## 1. Crate-name collisions (exact)

| Sandbox path | VeridianOS equivalent (`veridian-os-validation-worktree` @ `c63927e`) | Severity | Handling |
|---|---|---|---|
| `veridian-validation-core` | none of the 11 VOS workspace members match | low | reference (V1, generic foundation) |
| `veridian-state-machine` | none | low | reference (V1) |
| `veridian-fault-injection` | none | low | reference (V1) |
| `veridian-trace` | none | low | reference (V1) |
| `veridian-vfs-model` | none of the 11 VOS members; live VFS not yet imported | high | **blocked** until live VFS import in VeridianOS |
| `veridian-abi-check` | none | low | reference (V2) |
| `veridian-validation-cli` | none of the 11 VOS members match | low | reference (V5) |
| `veridian-adapters` | none | medium | adapt (V2/V3); VOS-side adapter reimplementation expected |
| `veridian-campaign` (V8-only) | none | low | reference (V4); upstream V8 marks *No live VFS integration* |
| `veridian-vfs-campaign` (V8-only) | none | low | reference (V4); upstream V8 marks *No live VFS integration* |
| Sandbox product `veridian-validation-integration` directory (`/mnt/c/Users/leo1l/veridian-validation-integration`) | VeridianOS future `validation-integration` branch on `veridian-os-validation-worktree` | high | **exclude** (separate product; not the same path) |

VOS 11-member list (verbatim): `shared`, `kernel`, `bootloader`, `init`,
`read_elf`, `libveridian`, `registry`, `llm_agent`, `vision_agent`,
`crates/microtensor-kv-cache`, `crates/microtensor-core`.

## 2. Path / filesystem collisions (exact)

| Issue | VeridianOS expects | Sandbox provides | Handling | Phase |
|---|---|---|---|---|
| Where to mount sandbox tests in VeridianOS | tests live alongside `kernel/tests/` or as workspace `crates/veridian-validation-*` members | root-level `tests/` and `src/` of sandbox | **do not copy** `tests/` into VeridianOS root. Generic foundation (the four pure crates) becomes a workspace member; VFS-specific tests stay within `crates/veridian-vfs-model` until V2/V3 unlock | V1–V3 |
| Manifests `.cargo/config.toml` rustflags | pre-existing `-C no-redzone=yes` (unowned, in main repo) | not in canonical V7.3R7 | Do NOT merge sandbox flags into VOS `.cargo/`. Either accept the existing flag verbatim, or scope VOS additions per flag doc | V1 |
| `.gitignore` patterns | excludes `target/`, `*.img`, `*.log`, `scratch/qemu-*.txt` | excludes `target/` only | Do NOT merge `.gitignore`. V0.R1 directories stay ignored via the existing patterns | V1 |
| `docs/integrations/validation-sandbox/V0/` | reserved for the integration | not used in V7.3R7 | reserved | V0 |
| `docs/ring0/R0_2B_I3AR2_*` | hand-off (NOT STARTED) docs | none | preserved; never imported | V0 |
| `docs/ring0/R0_2B_I3AF0E_*` | hand-off (NOT STARTED) docs | none | preserved; never imported | V0 |

## 3. Cargo manifest / version collisions (exact)

| Field | Sandbox at `e2cf830` | VeridianOS at `c63927e` | Impact | Handling |
|---|---|---|---|---|
| `edition` | `2021` | `2024` | edition mismatch in any integrated crate | integrate pass to `2024` when grafted into VOS; do NOT retcon the sandbox tree |
| `resolver` | default | `2` | none | VOS kept as-is |
| `panic = "abort"` | not enforced | enforced | consistency | VOS stays enforced |
| `opt-level = 2` | default `0/3` | enforced `2` | consistency | VOS stays enforced |
| `[build-dependencies]` in `veridian-abi-check` | yes (build-deps `toml`, `serde` (derive)) | varies | import only when actually consuming ABI checks; `toml` would introduce a build-runtime dep that VOS does not yet have | V2 |

## 4. Dependency collisions (exact; no `likely`, no `and others`)

The V0 phrasing *"likely already present"* and *"and others"* is **removed**.
The four candidate dependencies are claimed **as fact against the
VeridianOS workspace at `c63927e`**:

| Dependency | Present in any VOS `Cargo.toml` of the 11 members at `c63927e`? | Present in `Cargo.lock`? | Sandbox would carry as transitive |
|---|---|---|---|
| `serde` | No | No | of `veridian-trace`, `veridian-vfs-model`, `veridian-abi-check`, `veridian-validation-cli` |
| `serde_json` | No | No | of `veridian-trace`, `veridian-validation-cli` |
| `clap` | No | No | of `veridian-validation-cli` (binary target, derives `clap`) |
| `toml` | No | No | of `veridian-abi-check` (build-dep) |

All four are explicitly absent at `c63927e` and would have to be added
as new VOS workspace deps before any of the four sandbox crates that
depend on them can be wired in. The audit gate in
`DECISIONS-PER-COMPONENT.md §1.1` includes adding these four deps.

## 5. Environment / platform collisions (exact)

| Issue | Sandbox | VeridianOS | Handling |
|---|---|---|---|
| PowerShell runner required | `tools/run-final-gates.ps1` | existing pwsh scripts (`tools/run-qemu.ps1`, `verify-*-log.ps1`) | integrated runner must continue to propagate exit codes through `LASTEXITCODE` |
| Linux/KVM dependencies | none | `run-qemu-linux-kvm.sh`, `run-r02b-*-kvm.sh` | sandbox tests **must not** rely on KVM; pure Rust only |
| Windows-only assumptions | none in V7.3R7 final (canonical e2cf830) | several pwsh scripts | sandbox must NOT introduce Windows-only constructs |
| Cargo workspace expectations | 8 members (verbatim §3 of `INVENTORY-SANDBOX.md`) | 11 members (verbatim §1 of `INVENTORY-VERIDIANOS.md`) | integrate sandbox members as additions, never as replacements |

## 6. Branch / ref assumption collisions (exact)

| Sandbox assumption | VeridianOS reality | Handling |
|---|---|---|
| Sandbox treats `validation-v7.3r7-final @ e2cf830` as final | master is at `V7.3R6`; V8 has multiple rounds | Do NOT assume sandbox is at VFS-final. Treat `e2cf830` as the frozen contractual baseline and report divergences. |
| Sandbox dirty `c9b88a7` is dirty and unpinned | VOS dev tree is full of paused work | refuse to read `c9b88a7`. Read **only** via `git show e2cf830:<path>` |
| V8 VFS integration "Not started" | VOS has no live VFS in production code so far | mark VFS-derived contracts as **blocked** until kernel ring0 brings live VFS |
| Sandbox assumes `veridian-validation-cli` binary exists in PATH | none in VOS | runner must call the binary by `cargo` workspace member path |
| Sandbox's `veridian-adapters` is a thin trait stub | VOS has kernel-side capability adapters in `kernel/tests/r01a-host` | do NOT delete or rename Sandbox traits; VOS-side reimplementation that **wraps** the Sandbox trait where possible |

## 7. Test / gate collisions (exact three-vs-six split)

| Sandbox gate | VeridianOS gate | Collision? | Handling |
|---|---|---|---|
| `FINAL_GATES.txt` (transcript-only, 422 lines / 15,603 bytes / sha256 `339759c01f…`) | `tools/verify-*-log.{sh,ps1}` (in-tree log verifiers) | none | do NOT import `FINAL_GATES.txt` into VOS; produce a new in-tree transcript containing both sandbox and VOS gate results |
| `LOCKED_TESTS.sha256` (locks **three** files: `tests/replay.rs`, `tests/shrinking.rs`, `tests/fault_rollback.rs`) | none today | none | kept in V0 under `docs/integrations/validation-sandbox/V0/`; VOS produces its own canonical hashes once a sandbox crate is grafted |
| V8 `V8*_LOCKED_TESTS.sha256` | none | none | **must not** be propagated to VOS; their digests cover V8 sources, not VOS |
| Trace replay equality | none in VOS | none | integrate through new VOS crate shells (V1/V2) |
| Determinism two-run equality | none | none | integrate (V2) |

## 8. Documentation collisions (exact)

| Sandbox doc | VeridianOS doc | Collision? | Handling |
|---|---|---|---|
| `INVARIANTS.md` (VFS) | `docs/ring0/KERNEL_INVARIANTS.md` (CAP/IPC/SCHED/MM/VIRT/DMA) | none — separate scopes | cross-link only |
| `PHASE_STATUS.md` (Sandbox phases) | Ring0 phases (`I.3A` etc.) | none | cross-link only |
| `RELEASE_NOTES.md` (Sandbox) | none | none | kept under V0 only |
| `docs/INTEGRATION_PLAN.md` (Sandbox plan) | none | none | kept reference-only |
| `docs/VFS_EVIDENCE_MATRIX.md` (12 properties, all Blocked) | none | none | quoted as is; Phase 4I evidence remains a Blocked external dependency |
| `docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md` | — | **already documented as REJECTED — NOT STARTED** | do not "fix" by adding sandbox contracts; the rejection is itself the contract |

## 9. Pre-existing-modification collisions (verbatim)

The VeridianOS dirty worktree (parent, NOT the integration worktree)
has:

- `.cargo/config.toml` — added rustflags
- `docs/ring0/RING0_ROADMAP.md` — modifications
- Two untracked handoff docs (`R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md`,
  `R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md`).

V0.R1's working worktree mounts an un-modified `c63927e` and therefore carries
**none** of these modifications.

## 10. Collision count (V0.R1 — exact, no `≥`)

| Collision class | Rows |
|---|---|
| Crate-name collisions (medium + high) | **11** |
| Path collisions | **6** |
| Manifest / version collisions | **5** |
| Dependency collisions (exact, factual) | **4** |
| Environment / platform collisions | **4** |
| Branch / ref assumption collisions | **5** |
| Test / gate collisions | **5** |
| Documentation collisions | **6** |
| Pre-existing-modification collisions | **3** |
| **Total collision rows** | **49** |

The V0 number was `42`. The increment is in §4 (dependency collisions),
which now list the four absent deps row-by-row instead of "and others",
and in §8 (doc collisions) which now include `VFS_EVIDENCE_MATRIX.md`.
