# REVIEW-REVISAO1.md — independent full-tree review at `52d048e41`

**Verdict: findings filed — 1 critical, 3 major, 4 minor. Report-only lane:
nothing was fixed, nothing was touched.**

- Lane: `revisao1` (branch cut from `origin/wave1/integration` @ `52d048e41`)
- Reviewer: independent review pass (read-only). No implementer record was
  trusted; every claim below was re-derived by running the gate or the
  grep, and every one carries an evidence row.
- Date: 2026-10-02
- Host: WSL2, rustc `1.100.0-nightly (5db7f4be8 2026-09-01)` (the pinned
  `nightly-2026-09-02`), 12 vCPU / 7.8 GB RAM, repo on an NTFS mount.
- Evidence file: `kernel/logs/solo-integration/revisao1-review/EVIDENCE-REVISAO1.txt`
  — 39 rows (E1–E38 plus E1b), each `command` → verbatim output. Every
  finding cites its rows.
- Sidecar: `kernel/logs/solo-integration/revisao1-review.cmd.txt`

## Severity scale

`C` critical · `M` major · `m` minor · `n` nit — the scale CONTRIBUTING.md
names for review lanes ("report-never-fix").

---

## C-1 — The integration tip does not pass the project's own pin suite

**Filed. Severity C.**

Run exactly as the three newest lanes record running it (`cd /tmp`, `--lib`,
`--locked`, `RUST_MIN_STACK`, `R01A_HOST_REPO_ROOT` set):

```
test result: FAILED. 8221 passed; 460 failed; 19 ignored; 0 measured; 0 filtered out; finished in 212.74s
```
— evidence **E1**

The three lanes that produced this merge recorded zero failures:

| lane | recorded | evidence |
| --- | --- | --- |
| `wave_a_c1` | `5758 passed; 0 failed` | **E3** |
| `wave_a_c2` | `5798 passed; 0 failed` | **E3** |
| `wave_a_c3` | `5834 passed; 0 failed` | **E3** |
| README (head) | `host pin suite 3050+ green / 0 failed` | **E2** |

Their totals (5853 max) are ~2850 tests short of the 8700 that exist at
`52d048e41`. Nobody re-derived the suite after the merges.

**This is not an environment artifact.** The failures are deterministic count
comparisons, and the pins demonstrably *read the tree* — one prints the live
declaration it found:

```
thread 'r26_2::tests::driver_domains_table_pairs_disjoint_source_pin' panicked at src/r26_2.rs:424:13:
table window drifted: stage_span:SlotSpan{base:3888,limit:3971,}
```
— evidence **E7**

Failure-message distribution (**E8**): the large majority are the project's own
bookkeeping/census pins, which hardcode counts into prose tables —
`TRACK-U row census drifted` (58), `kernel/src recount drifted` (30+22+17+7+6+6+3+3+2),
`TRACK-U '| ' census drifted`, `R0_14 total LoC drifted` (7),
`central-table user census pin != live recount` (7), `kernel/src LoC drifted` (8).

### Root cause A — a contract band moved and its pins did not

`init/src/loader.rs` now contradicts itself in the same file:

```
2377:        // free top of the root map: 3888..3947 abutting
2379:        // static row (3947..4096 stays the fence's headroom).
2434:        // PT_LOAD + 4 stack + DDENV), band 3888..3971 inside the
2435:        // same fence headroom (3971..4096).
```
— evidence **E4**

The pins still assert the old value (`kernel/tests/r01a-host/src/lib.rs:9285`,
`r41_ev.rs:34`, `r_rev_w1_linux_guest_kvm.rs:122`, `r_slot_498.rs:61`) —
evidence **E5**. The widening landed in `5bdada383` ("w13-virtio-rng:
virtio-rng guest-entropy device beside merged blk/net") — evidence **E6**.

**Which value is correct is an architect decision, not a review finding.** The
finding is that source, pins and the same file's own comments disagree, and
that the merge did not re-run the suite.

### Root cause B — ~100 failures in the `sharedframe` / IRQ / W15 pin families

`r_w2/w3/w4/w5_sharedframe*`, `r_rev_w5_*`, `r_exp_irq`, `r_rev_w15_*`,
`r_rev_w13_pci_hostbridge`. **Not audited pin-by-pin in this pass** — see
"Limits". Flagged because this is the same wave that added syscall rows
78–86, which the boundary contract does not describe (M-1).

---

## M-1 — The normative boundary contract understates the syscall surface by 15 rows

**Filed. Severity M.** Owner: `docs/ring0/R0_14_BOUNDARY_1.0.md`.

The contract's S-6 cell, verbatim from the committed doc (**E9**):

> **The 75-row frozen ABI** — the implemented syscall surface is frozen
> verbatim: rows **0–66, 70–77** implemented; reserved-typed **67–69**
> (`SYS_ERR_DMA_UNSUPPORTED`); reserved-unknown **78, 79** (`u64::MAX`); …

and G-12 repeats `reserved-unknown **72/78/79** (`u64::MAX`)`.

Against the machine-derived manifest — the authority the freeze guard
regenerates (**E11**): 102 `SYS_` rows in the syscall section, highest row
number **92**, and **13 rows numbered above 79**.

Rows 78 and 79 are **implemented and dispatched**, not reserved (**E12**):

| row | constant | dispatch arm |
| --- | --- | --- |
| 78 | `SYS_SHAREDFRAME_PROTECT` | `kernel/src/syscall/mod.rs:8206` |
| 79 | `SYS_SHAREDFRAME_DMA_BIND` | `kernel/src/syscall/mod.rs:8088` |

Rows 80–92 exist and every one has a dispatch arm (**E13**) — 13 ring-3
reachable syscalls: `TCB_EXIT_STATUS`, `SHAREDFRAME_DERIVE/MAP/UNMAP/
DMA_PROGRAM/DMA_UNBIND/DMA_WIDEN`, `TCB_SET_IPC_BUFFER`, `IRQ_CONTROL`,
`NBSEND`, `NBRECV`, `REPLY`, `TCB_BIND_NOTIFICATION`.

None of these names appears anywhere in the boundary contract (**E14** —
`grep -c` returns **0** for `SHAREDFRAME|TCB_EXIT_STATUS|IRQ_CONTROL|NBSEND|
NBRECV|TCB_BIND_NOTIFICATION`). So 15 rows of ring-3-reachable attack surface
are classified in no cell of §3 (SUPPORTED), §4 (GATED) or §5 (REFUSED).

**Why CI does not catch it:** `tools/check-abi-freeze.sh` compares
*derived vs committed manifest* and passes (**E26**). It never compares prose
against the manifest, which is where the drift is.

### n-1 — three different figures for one frozen surface

| figure | where |
| --- | --- |
| `74 rows` | `CONTRIBUTING.md:13` (**E10**) |
| `75-row frozen ABI` | boundary S-6 (**E9**) |
| 102 `SYS_` rows, max 92 | the manifest (**E11**) |

Also: S-6 cites `1014 committed lines`; the manifest has **1776** (**E15**).

---

## M-2 — The gate command as documented does not compile

**Filed. Severity M.** Owner: `CONTRIBUTING.md` §Build.

CONTRIBUTING documents:

```sh
cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
```

Run verbatim from `/tmp`, it fails with **5 compile errors** (**E16**):

```
error[E0432]: unresolved import `veridian_ipc_model`
error[E0425]: cannot find function `clear_last_switched_out` in module `crate::sched::scheduler`
error[E0425]: cannot find function `block_current_unless` in module `crate::sched::scheduler`
error[E0425]: cannot find function `create_kernel_thread` in module `crate::sched::scheduler`
error[E0599]: no variant … named `BlockedOnReclaim` found for enum `ThreadState`
error: could not compile `r01a-host-invariants` (lib) due to 5 previous errors
```

**Cause A — a dev-dependency reached by a non-test module** (**E17**):
`veridian-ipc-model` is declared under `[dev-dependencies]`
(`kernel/tests/r01a-host/Cargo.toml:22`), but `pub mod r_corr_ipc_fase0;`
is declared at `lib.rs:15574` with no `#[cfg(test)]`, and that module imports
`veridian_ipc_model` at `r_corr_ipc_fase0.rs:59`. Dev-dependencies do not
exist for the lib target.

**Cause B — the harness's shadow scheduler has fallen behind the kernel**
(**E18**): the harness mounts the real `kernel/src/cap/space.rs` via
`#[path]`, and that file calls four symbols the harness's shadow
`crate::sched::scheduler` does not define — all four return a definition count
of **0** in `r01a-host/src/lib.rs`:

| symbol | real kernel call site |
| --- | --- |
| `clear_last_switched_out` | `kernel/src/cap/space.rs:1745` |
| `block_current_unless` | `kernel/src/cap/space.rs:1757` |
| `create_kernel_thread` | `kernel/src/cap/space.rs:1770` |
| `ThreadState::BlockedOnReclaim` | `kernel/src/cap/space.rs:1759` |

Introduced by `0e9384d5a` ("w1-reclaim-thread") (**E19**).

Every lane in fact runs `--lib`, which compiles the lib *as a test target*
(so dev-deps resolve) and therefore hides Cause A. The `--lib` flag is
documented nowhere. Per CONTRIBUTING's own rule — "A command that fails on
the documented path is a finding — report it, don't document around it" —
this is filed, not documented around.

---

## M-3 — G-13 asserts a bound that was discharged nine days before HEAD

**Filed. Severity M.** Owner: boundary G-13, line 104.

The cell says (**E20**):

> the **TCG unmap→reclaim consumer** (zero in-tree `virtio_dma_unmap`
> callers post-39.4 — the leg rides the first in-tree consumer)

`28af08bde` (2026-09-23) says in its own subject line (**E20**):

> first in-tree SYS_VIRTIO_DMA_UNMAP consumer (vmm_smoke vblk_ev_unmap_reclaim
> arc); **discharges 41-corr's zero-consumer bound** …

and the callers are in the tree — `vmm_smoke/src/pt_leg.rs:1195, 1216, 1224`
(**E21**). HEAD is 9 days later. The normative contract still states the
discharged bound.

---

## m-1 — `cargo clippy` does not compile the workspace

**Filed. Severity m.** Owner: `shared/src/sched_gate.rs:21`.

```
error: right-hand side of `&&` operator has no effect
  --> shared/src/sched_gate.rs:21:5
21 |     cpu < TRACKED_CORES && cpu < 64 && (online_mask >> cpu as u64) & 1 != 0
note: `if `cpu < TRACKED_CORES` evaluates to true, cpu < 64` will always evaluate to true
error: could not compile `veridian-shared` (lib) due to 1 previous error
```
— evidence **E22**, source at **E23**

`TRACKED_CORES = 4`, so the second comparison is unreachable-as-a-guard and
`clippy::redundant_comparisons` is deny-by-default. The predicate itself is
correct and fail-closed; the defect is that the lint is an error. Note the
file is frozen wire surface *and* pinned by the harness, so the fix rides the
§13 amendment route (or a justified `allow`), not a drive-by edit.

---

## m-2 — Reachability debt in the shipping configuration

**Filed. Severity m.** Informational for the architect.

In the configuration the boot runner actually uses
(`r02b-i1-logical-topology,pci-program,iommu-program-confirm`, per
`tools/run-userland-tcg.sh --help`): **1026 warnings**, 631 "never used"
occurrences (**E24**). Categories are exclusively dead-code and unused
imports — **no** `unused_mut`, **no** `unreachable_code`, **no** arithmetic
lints in either the bare or the boot configuration.

Triaged the 335 distinct flagged functions against the edges rustc cannot see
(`global_asm!` `sym`, `#[unsafe(no_mangle)]`, cross-module references): **132**
are referenced elsewhere (cfg/test-only edges, i.e. false positives) and **203
appear genuinely unreferenced** (**E38**). That set includes ARM code in an
x86_64-only kernel (`classify_arm_gic`, `arm_timer_kinds_from_encoding`,
`arm_timer_kinds_from_names`).

Not filed as a defect: much of this is intentionally gated future work. Filed
as debt because implemented-but-unreachable surface inflates what "we built X"
can mean.

---

## m-3 — `unsafe` has no invariant documentation

**Filed. Severity m.** Process finding, per the honesty doctrine.

With `#[cfg(test)]` regions stripped from production sources (**E27**):

| construct | production count |
| --- | --- |
| `unsafe` blocks | **1404** |
| `unsafe fn` | 92 |
| `SAFETY` comments | **30** |
| `panic!` | 37 |
| `.unwrap()` | 341 |

~2% `SAFETY`-comment coverage on 1404 unsafe blocks. Concentrated in
`shell/src/main.rs` (211), `arch/x86_64/vmx.rs` (112),
`libveridian/src/syscalls.rs` (97), `bootcheck/src/gauntlet.rs` (70) (**E37**).
The project's own doctrine is "evidence is a log or a pin, never prose" —
`unsafe` is the largest surface carrying neither.

---

## m-4 — `manifest.py` expected-member count (nit)

`tools/manifest.py check` prints "all **16** expected members declared" while
`tools/manifest.py members` emits **21** rows (**E35**). Recorded as **n**; not
investigated — likely a hardcoded expectation that outgrew its table.

---

## Verified sound (re-derived, not assumed)

Recorded because a review that only lists negatives misrepresents the tree.

- **F-21-2-1 — the phase-21 open product defect is genuinely fixed.** The
  handoff no longer publishes at the sink: it stages, and publication is the
  release edge *after* the deferred save, in `clear_last_switched_out`
  (**E28**, `scheduler.rs:2089-2098` and the post-save publish). Rollback is
  present on mailbox failure and defensively if no switch occurred.
- **The work-steal / `PULL_TASK` offload path is not a second instance of that
  bug.** It runs in interrupt context and scans the victim's *own* ready queue,
  where an outgoing thread sits with `switch_out_pending` set — but
  `begin_remote_migration` re-checks `active_on_cpu.is_some()` under the TCB
  lock and refuses (**E29**, `scheduler.rs:1166-1172`), and in the normal
  timeslice `active_on_cpu` is only cleared post-save.
  `delete_thread_impl` also fails closed on `switch_out_pending`.
- **DMA/IOMMU fails closed.** `dma_domain_process_fault` sets
  `containment_confirmed = false` without an `iommu-program` backend (**E30**);
  attach does bookkeeping *after* the hardware step and unwinds hardware on any
  failure. The boot configuration does compile that backend — `default = []` in
  `kernel/Cargo.toml` affects the bare cargo build only.
- **`usercopy` holds up.** U/S required at every walked level, `PAGE_TABLE_EDIT_LOCK`
  held across inspect-and-store in the by-VSpace path, VSpace liveness checked,
  and a `gs:`-based recovery window for the non-atomic validate-then-copy (**E31**).
  All 12 production call sites propagate the `Result` — none discards it (**E32**).
- **`SYS_SHAREDFRAME_DMA_WIDEN` enforces widen-only** — mask validated, WRITE
  right required, CDT valid, object live, `(current_eff & !new_eff) != 0`
  refuses, and `Quarantined`/`Faulted` domains are refused by the lifecycle
  gate (**E33**).
- **Syscall dispatch fails closed** on the default arm (`u64::MAX`) (**E34**).
- **Documented gates GATE1 and GATE2 pass** (**E25**, `GATE1_RC=0`,
  `GATE2_RC=0`), as do `tools/check-abi-freeze.sh` and `tools/manifest.py check`
  (**E26**).

---

## Gates re-derived at HEAD

| gate | result | evidence |
| --- | --- | --- |
| `cargo check -p veridian-kernel --target x86_64-unknown-none` | **PASS** (550 warnings) | **E25**, **E36** |
| GATE2, userland + features, verbatim from CONTRIBUTING | **PASS** (1044 warnings — the kernel is rebuilt with the feature set, so this count exceeds the bare one) | **E25**, **E36** |
| boot-config check (`pci-program,iommu-program-confirm`) | **PASS** (1026 warnings) | **E24** |
| `tools/check-abi-freeze.sh` | **PASS** (exit 0) | **E26** |
| `tools/manifest.py check` | **PASS** (exit 0) | **E26** |
| `cargo clippy -p veridian-kernel --target x86_64-unknown-none` | **FAIL** | **E22** |
| host suite, documented command | **does not compile** (5 errors) | **E16** |
| host suite, `--lib` as the lanes run it | **460 failed / 8221 passed** | **E1** |

## Limits of this review (stated so they are not over-read)

1. **No TCG boot was run.** QEMU/OVMF were not exercised in this environment.
   Cells **S-1 … S-5** and **G-1 … G-10** of the boundary contract are therefore
   **not re-derived**. This review establishes *docs↔code* consistency and
   static/host evidence only — it does **not** validate any boot evidence.
2. **Not a full read.** ~875k lines total (161k kernel production, 545k tests).
   Method was: run the gates, sweep statically, read the critical paths
   (scheduler migration, usercopy, DMA domain, capability space, syscall
   dispatch, ABI boundary). Coverage outside those is unmeasured.
3. **The 460 failures were categorised, not triaged one-by-one.** The
   distribution is measured (**E8**); the `sharedframe`/IRQ/W15 subset is
   flagged, not diagnosed.
4. **Two numbers in my running commentary were wrong and are corrected here:**
   "461 failures" was my own `grep` matching cargo's summary line (correct:
   **460**, **E1b**); "6 compile errors" counted cargo's summary line (correct:
   **5**, **E16**).

## Never touched

`kernel/src/**`, `shared/src/**`, `init/src/**`, `crates/**`, all `docs/**`,
all `PLAN-*.md` / `WORKORDER-*.md`, `conformance/**`, `manifest/**`,
`tools/**`, every ledger, `.claude/APPROVED`, and every existing sidecar. This
lane adds exactly three files and changes no existing byte.

Carried forward for a corrective lane: **C-1** (root causes A and B),
**M-1**, **M-2**, **M-3**, **m-1**, **m-2**, **m-3**, **m-4**.

---

## Corrective addendum — `feat/w16-harness-m2`

M-2 closed. At this lane's head the documented command carried **six**
errors — the review's five plus a sixth that landed post-review:
`r_w15_net_bind`'s `mod tests` lacked the `#[cfg(test)]` gate its
siblings carry, so the non-test lib build reached the cfg-gated
`r31_2::host` (E0432). Pin file
`kernel/tests/r01a-host/src/r_w16_harness_m2.rs` (6 tests); lane doc
`docs/tracku/W16_HARNESS_M2.md`; TRACK-U `| w16-harness-m2 |` END row;
sidecar `kernel/logs/solo-integration/w16-harness-m2.cmd.txt`.

| finding | status | closure |
| --- | --- | --- |
| M-2 (M) | **Closed** | Cause A: `veridian-ipc-model` promoted to `[dependencies]` in `kernel/tests/r01a-host/Cargo.toml` — `pub mod r_corr_ipc_fase0` is a non-cfg module the non-test lib target compiles, so the dep is real, not dev. Cause B: the shadow `sched` grew `ThreadState::BlockedOnReclaim` (+ its `unblock_thread` arm), `clear_last_switched_out`, `block_current_unless`, and `create_kernel_thread` as host mirrors. Sixth error: `#[cfg(test)]` restored on `r_w15_net_bind`'s `mod tests`. CONTRIBUTING §Run now documents the `--lib` invocation every lane records, beside the bare command — which compiles and runs the same suite again. |

Still carried forward: **C-1** (root causes A and B), **M-1**, **M-3**,
**m-1**, **m-2**, **m-3**, **m-4**.

---

## Corrective addendum -- `feat/w16-doc-drift`

M-1, M-3 and m-4 closed -- a normative-doc + tooling corrective with
zero `kernel/src` or `shared/` wire-surface bytes. Pin file
`kernel/tests/r01a-host/src/r_w16_doc_drift.rs`; lane doc
`docs/tracku/W16_DOC_DRIFT.md`; TRACK-U `| w16-doc-drift |` END row;
sidecar `kernel/logs/solo-integration/w16-doc-drift.cmd.txt`.

| finding | status | closure |
| --- | --- | --- |
| M-1 (M) | **Closed** | `docs/ring0/R0_14_BOUNDARY_1.0.md` gains **§9 -- Normative corrective amendments**, an append-only table naming all fifteen post-75 rows (78 `SYS_SHAREDFRAME_PROTECT`, 79 `SYS_SHAREDFRAME_DMA_BIND`, 80 `SYS_TCB_EXIT_STATUS`, 81 `SYS_SHAREDFRAME_DERIVE`, 82 `SYS_SHAREDFRAME_MAP`, 83 `SYS_SHAREDFRAME_UNMAP`, 84 `SYS_SHAREDFRAME_DMA_PROGRAM`, 85 `SYS_SHAREDFRAME_DMA_UNBIND`, 86 `SYS_SHAREDFRAME_DMA_WIDEN`, 87 `SYS_TCB_SET_IPC_BUFFER`, 88 `SYS_IRQ_CONTROL`, 89 `SYS_NBSEND`, 90 `SYS_NBRECV`, 91 `SYS_REPLY`, 92 `SYS_TCB_BIND_NOTIFICATION`) with every dispatch arm verified in `kernel/src/syscall/mod.rs`, plus the alias-pair story (`SYS_DEVICE_RESERVED_78/79` stay declared aliases beside the armed names, the rows 71-77 pattern). S-6's "75-row" and G-12's "reserved-unknown 72/78/79" claims keep their committed prose verbatim under `<!-- Amended (w16-doc-drift, REVISAO1 M-1) -->` markers -- corrective amendment, never a silent rewrite. |
| M-3 (M) | **Closed** | G-13's TCG unmap->reclaim carry updated in place to **discharged**: the "zero in-tree `virtio_dma_unmap` callers post-39.4" bound was retired at `28af08bde` (41-ev's vmm_smoke `vblk_ev_unmap_reclaim` arc -- `vmm_smoke/src/pt_leg.rs:1195/1216/1224`), the TCG leg landed at w1-dma-unmap-tcg. The §4.3 row's disposition flips open -> discharged. `R0_14_GATE_AUDIT.md` §5 stays the unedited point-in-time snapshot its committed pins bind verbatim. |
| m-4 (m) | **Closed** | `tools/manifest.py`'s `EXPECTED` was a stale 16-member roster against a 21-member `manifest/userland.toml` -- `bulkread`, `fsbind`, `fsprobe`, `pmprobe`, `echo` were never added, so `check` neither validated nor counted them. Roster grown to 21: `check` now validates the full member set and prints "all 21 expected members declared". |

Still carried forward: **C-1** (root causes A and B), **m-1**, **m-2**,
**m-3**.
