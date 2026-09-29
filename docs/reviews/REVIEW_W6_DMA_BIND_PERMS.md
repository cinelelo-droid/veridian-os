# REVIEW — w6-dma-bind-perms (A-D1-10, `SYS_SHAREDFRAME_DMA_BIND` RDX `bind_perms`)

Hostile independent review of `impl/w6-dma-bind-perms` @ `43d2f334`
(impl PR #84 → `wave1/integration`). Read-only on production files
and the lane's own files. Evidence class: host-model only — door
bodies run verbatim inside `CapabilitySpace`; no hardware claim is
made or verified (the claim ledger is kernel bookkeeping;
IOMMU-programmed domains refuse bind and map unchanged).

**Verdict: REVISE — 0c/0M/0m/2n**

## Claims re-derived

| Claim | Verdict | Evidence |
|---|---|---|
| Row 79's RDX becomes `bind_perms` on both ABI twins + dispatch + libveridian | Verified | `kernel/src/syscall/mod.rs` arm passes `frame.rdx` into `space.sharedframe_dma_bind(caller_root, frame.rdi, frame.rsi, frame.rdx)`; both `kernel/src/syscall/abi.rs` and `shared/src/syscall_abi.rs` carry the row-79 RDX cell `— → bind_perms` + the A-D1-10 note; `libveridian/src/syscalls.rs:1081` wires `bind_perms` as arg 2. |
| `bind_perms == 0` = pre-amendment semantics exactly | Verified | `SharedFrameObject::new` zeroes `dma_bind_perms`; `bind_dma_domain` is the only other writer (sets both fields together); the consult narrows only `if bound_bind_perms != 0`. All 32 moved callsites pass `0` with `Re-aim (w6-dma-bind-perms)` markers. |
| Nonzero narrows planted rows to `install_perms & bind_perms` | Verified | `sharedframe_map` computes `perms = R | (W if FRAME_MAP_WRITE)` then `perms &= bound_bind_perms` inside the bound consult; the narrowed word lands in `DmaMapping{.., perms}` and the install-side `SharedDmaInstall` record in one hold, pre-PTE-commit. `&` can never widen. |
| Empty effective row refuses pre-commit | Verified | `eff_perms == 0 → InvalidMapping("bound install narrowed to empty domain visibility")` inside the bound consult — strictly before `vmm.map_page`, `frame.add_mapping`, `add_install`, the row push, and the refcount bump. All leaf classes share the consult (it precedes the leaf-size branch). |
| Out-of-mask bits refuse | Verified | `(bind_perms & !(R|W)) != 0 → InvalidArgument("unknown dma bind perms")` before the existing-binding consult — both fresh-bind and re-bind paths. Re-executed: `bind(4)` and `bind(8)` refuse on both paths. |
| Same-domain re-bind narrows only (`0 ≡ R|W`) | Verified + re-executed | Effective-mask compare: identical → `Ok` no-op (precedes installs-live); strict subset → falls through installs-live + lifecycle + iommu refusals then `bind_dma_domain(domain, perms)` re-stamps; `(new & !current) != 0 → InvalidMapping`; different live domain refuses; dead domain overwrites with the NEW word (re-executed end-to-end: dead-domain re-bind restamps R, installs narrow under it). |
| Protect demotes narrow planted rows in lockstep | Verified + re-executed | `update_shared_install_flags`: `narrowed = dma.mapping.perms & DMA_PERM_READ` when WRITE is dropped — narrows from the planted row (ceiling preserved), never re-widens; `narrowed == 0 → drop_shared_dma_record` + record cleared; `!= 0` → row rewrite only under a live-domain slot check; `update_install_dma` rewrites the record to match. Re-executed incl. W-ceiling drop + refcount release, and a parent-scope demote narrowing a DESCENDANT window's row (the lane pinned only the target window). |
| Lifecycle sweeps release narrowed rows symmetrically | Verified | `drop_shared_dma_record` exact-tuple `position`, decrement only `if removed`; `dma_domain_unmap` is perm-blind (`iova == iova && len == len`); `free_dma_domain` swap-drains every row. Re-executed on unmap + destroy + quiesce/revoke legs. |
| Derived children never inherit the binding | Verified | `sharedframe_derive` mints via `SharedFrameObject::new` — `dma_binding: None, dma_bind_perms: 0` always; no constructor path stamps either field. |
| Census + conventions | Verified | kernel/src **154,020**, `cap/` 15,420, `syscall/` 9,807, `space.rs` 13,581, libveridian 1,979, TRACK-U `| ` rows 496 (lane head) — all recounted live at the lane head; manifest row-79 body sha `a2d6bbeb… → 34e11be8…`, `arms = 82`, `members = 84`, A-D1-10 doc-hash row adjoined; sidecar carries verbatim gate tails. |
| Gates | Verified | Independent re-run at `43d2f334`: host suite **7347 passed / 0 failed / 19 ignored**; `bash tools/check-abi-freeze.sh` PASS ×17 transitions; `cargo check -p veridian-kernel --target x86_64-unknown-none` finished (545 pre-existing warnings). |

## Findings

### F-W6DBP-REV-1 — the amendment's "frame-side record unwound inside the hold" overclaims mechanism (severity: n)

`docs/ring0/decisions/A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md` says the
empty-effective refusal lands "before the PTE commits, with the
frame-side record unwound inside the hold". The bound consult runs
~80 source lines before `frame.add_mapping` is attempted — no
frame-side record ever exists on this path, so nothing is unwound.
The end state the sentence intends (nothing committed) is correct;
the mechanism it describes is not. Same class as F-W5SN-REV-4's
amendment overclaim.

*Fixed shape*: reword to the real ordering — the refusal precedes
both the PTE commit and the frame-side record; the plant's own
`add_install`-failure unwind (which does exist, post-commit) is a
different clause. Expected-red pin:
`defect_n_w6dbp_rev1_amendment_unwound_overclaim`.

### F-W6DBP-REV-2 — `update_shared_install_flags` commits the ledger effect before the record consult (severity: n)

The new dma half narrows or drops the domain-ledger row
(`drop_shared_dma_record` / `domain.mappings.iter_mut`) and only then
consults `sf.update_install_dma(record, dma_update)` — folding the
result into `hits` after the ledger has already moved. If the
record-side update ever missed its exact-match, the ledger would
carry a narrowed/dropped row the install's stale `dma` tuple can no
longer reach — out of the exact-tuple sweeps' reach (orphaned row +
leaked refcount). Unreachable under the model's same-hold
exact-match invariant today, but the lane introduced the ordering
and the rest of the function's `hits` discipline does not cover a
two-store non-atomicity. A consult-then-mutate ordering (record
first, ledger second) removes the asymmetry — or at minimum the
ordering deserves a comment where `drop_shared_dma_record` runs
before the record consult it pairs with.

*Fixed shape*: evaluate `sf.update_install_dma(record, dma_update)`
before the `domain.mappings` mutation / `drop_shared_dma_record`
call. Expected-red pin:
`defect_n_w6dbp_rev2_ledger_effect_before_record_consult`.

## Verified sound (no findings)

- Wire plumbing end-to-end (dispatch → space → domain ledger →
  install record) is single-sited and generation-exact.
- `bind_perms` cannot be nonzero on an unbound window (only the
  paired `bind_dma_domain` writes it); `0 ≡ R|W` normalization on
  compare is total over the mask.
- The empty-perms consult is leaf-class blind by construction —
  huge/gigantic installs share it; verified with a 2 MiB leaf under
  an R ceiling (`len = 2 MiB` row narrows to R) and a W-ceiling
  non-writable leaf refused pre-commit.
- Re-widen through protect is unreachable: the demote-only gate
  fires on the target's live installs before any commit, and
  descendants receive `m.map_flags & new_flags` only.
- Descendant windows' dma rows narrow under a parent-scope demote —
  the child's own ceiling word rides its own record.
- Dead-domain re-bind re-stamps the fresh word; installs narrow
  under it; the stale binding's rows were already swept at domain
  free (refcount accounting stays symmetric).
- The IOMMU escape class stays closed: claim-ledger rows are
  software-only and `iommu_domain.is_some()` refuses at both bind
  and map exactly as before.

## Artifacts

- `kernel/tests/r01a-host/src/r_rev_w6_dma_bind_perms.rs` — 13 tests
  (census, wire/dispatch/twin source pins, door-shape pins,
  consult/plant ordering pins, lockstep/release source pins, 4
  adversarial runtime attacks, 2 expected-red defect pins,
  bookkeeping).
- `lib.rs`: sorted MODS/ROWS inserts + END decl block.
- `TRACK-U-NATIVE-USERLAND.md`: this END row (496 → 497).
- `kernel/logs/solo-integration/rev-w6-dma-bind-perms.cmd.txt` —
  verbatim gate tails.

## Gates

- Host suite on the rev head: **7281 pass / 79 fail / 19 ignored** —
  75 batched lane-head drift cells (TRACK-U census 497 vs pinned 496
  across prior lanes, expected review-lane drift, not re-aimed),
  2 expected-red defect pins, 2 first-iteration pin fixes that went
  green on re-run — see sidecar.
  Baseline at feat head (re-derived): **7347/0/19** — the two
  defect pins are the authored delta, modulo any drift rows other
  lanes own.
- `bash tools/check-abi-freeze.sh`: PASS (the review adds no
  production bytes).
- `cargo check -p veridian-kernel --target x86_64-unknown-none`: clean.

## Corrective guidance

- Corrective lane `corr/w6-dma-bind-perms` should close both nits;
  the defect pins then flip green. F-1 is a one-line doc reword;
  F-2 is an ordering swap (or an explicit ordering comment) inside
  `update_shared_install_flags`'s dma half — zero wire-surface drift
  either way.

## Corrective addendum — `corr/w6-dma-bind-perms`

Per-finding closure on this corrective head (`corr/w6-dma-bind-perms`
carries `rev/w6-dma-bind-perms` merged on top of `wave1/integration`
with the w6-sf-dma-program chain fused into A-D1-10's bound consult +
protect demote; the 154,020/497 census figures in the original findings
are the rev head's — the corr re-derives at the merged head: kernel/src
**155,247**, `cap/` **16,146**, TRACK-U `| ` rows **504**):

| Finding | Closure |
|---|---|
| F-W6DBP-REV-1 (n) | **Closed — clause reworded.** The A-D1-10 amendment's empty-effective paragraph now reads the real ordering: a bound install whose ceiling empties the row refuses `InvalidMapping` inside the bound consult — strictly before the PTE commits and before the frame-side record is ever written, so on this path nothing exists to unwind; the post-commit `add_install`-failure unwind is named as a separate clause. Expected-red pin `defect_n_w6dbp_rev1_amendment_unwound_overclaim` greens (both overclaim needles gone). |
| F-W6DBP-REV-2 (n) | **Closed — consult-first ordering.** `update_shared_install_flags`'s dma half now builds `record`/`dma_update` and consults `sf.update_install_dma(record, dma_update)` strictly inside the `narrowed != dma.mapping.perms` block BEFORE any domain-ledger effect commits (`drop_shared_dma_record` on the emptied row, else the narrowed `row.perms` rewrite under the live-domain check). A record-miss can no longer strand a narrowed/dropped ledger row against a stale tuple. Expected-red pin `defect_n_w6dbp_rev2_ledger_effect_before_record_consult` greens (`update_install_dma(record, dma_update)` precedes `drop_shared_dma_record`/`mappings.iter_mut`). The fused w6-sf-dma-program chain is preserved: `narrow_shared_dma_claim`'s claim-row narrow + SLPT-twin drain/replant still follows the paired records under the same hold, now bind-ceiling-aware (the narrowed word never exceeds `install_perms & bind_perms`). |

Corr conventions: pins at `kernel/tests/r01a-host/src/r_corr_w6_dma_bind_perms.rs`
(8 tests); `pub mod r_corr_w6_dma_bind_perms;` at lib.rs END; sorted
MODS/ROWS inserts; TRACK-U END row `| corr-w6-dma-bind-perms |`
(census 503→504) + impl/rev Evidence cells amended; sidecar
`kernel/logs/solo-integration/corr-w6-dma-bind-perms.cmd.txt`; lane doc
`docs/tracku/CORR_W6_DMA_BIND_PERMS.md`. Production edits live in
`kernel/src/cap/space.rs` only (the consult-first reorder inside
`update_shared_install_flags`'s dma half, fused with
`narrow_shared_dma_claim` on the merged head) — kernel-internal, zero
wire drift (`tools/check-abi-freeze.sh` PASS — no amendment needed).
Own-lane census cells re-aimed in place (`rows, 496`/`497` → 504;
space.rs `13_581` → `14_274`; libveridian `1_979` → `2_020`; kernel/src
`154_020` → `155_247`; R0_14 `cap/` 15,966→16,146 + `**total**`
155,060→155,247 at the corr-merge live recount; lib.rs
`recount:kernel_loc` tip arm `155_247` first per merge convention)
carrying `Re-aim (merge-w6-dma-bind-perms)` / `Re-aim
(corr-w6-dma-bind-perms)` markers; 14 dma-program pin
`sharedframe_dma_bind` callsites re-aimed to the 4-arg signature;
other lanes' census literals stay integrator-owned expected-red.

