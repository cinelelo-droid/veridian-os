# REVIEW — `w7-sf-dma-unbind` (A-D1-9 `SYS_SHAREDFRAME_DMA_UNBIND`)

- **Lane under review:** `feat/w7-sf-dma-unbind` @ `0a2c90aa` (PR #88, base `wave1/integration`)
- **Review branch:** `rev/w7-sf-dma-unbind` — read-only on production files and the lane's own files; findings pinned expected-red in `kernel/tests/r01a-host/src/r_rev_w7_sf_dma_unbind.rs`
- **Verdict: REVISE — 0c/0M/0m/2n**

## Method

Independent re-derivation of every committed claim at source — the lane doc, A-D1-9 amendment, sidecar, and PR description were treated as claims only. Claim-by-claim:

1. **Wire shape (row 85: RDI=SharedFrame+WRITE, RSI=0 reserved, RDX=0-in / drained-out, RAX=0)** — partially verified: `SYS_SHAREDFRAME_DMA_UNBIND: u64 = 85` adjoined at `kernel/src/syscall/abi.rs` and `shared/src/syscall_abi.rs` (twins identical) plus the `//!` register-map row; the dispatch arm (`kernel/src/syscall/mod.rs:7161`–7196) resolves `space.sharedframe_dma_unbind(caller_root, frame.rdi, frame.rsi)` under the `CAP_SPACE` hold and writes `frame.rdx = drained` on the success leg only. The lane's own `mechanism_source_shapes` pin hard-codes the call shape. RSI's reserved word is validated (`reserved != 0 → InvalidArgument`, space.rs:8542); **RDX is not — see F-1**. `libveridian::sharedframe_dma_unbind` carries `inout("rdx") 0u64 => drained` — the wrapper honors the documented in-side zero that the kernel never checks.
2. **Gate ordering / fail-closed** — the door (`space.rs:8524`–8641) consults in order: `slot_matches_handle(CNode, root)` (shared pre-arm, all builds) → `reserved != 0` → sf cap present → type `SharedFrame` + WRITE → `cdt_node` valid (`CDT.lock().is_valid_at`) → `cap_names_live_object` (generation-exact) → `dma_binding()` present → `slot_matches_handle(DmaDomain, recorded handle)` (generation-exact on the recorded handle — index+generation, not id-only) → lifecycle `Created|Active` → `iommu_domain` stamp → `dma_programmed_device()` proof → drain loop → `clear_dma_programmed()` LAST. Every refusal precedes any mutation; the only post-refusal state is already-drained SLPT rows (documented, re-runnable). Ordering is fail-closed.
3. **Generation-exactness** — sf cap via `cap_names_live_object` (slot live + `generation == cap.object_gen`); the bound domain via `slot_matches_handle` against the handle recorded at bind (id AND generation — a recycled domain slot mis-resolves closed). Sound.
4. **Error alphabet** — `DmaDomainError::as_return_code` (dma_domain.rs:232-243): `UnsupportedBackend`/`NotImplemented` → `SYS_ERR_DMA_UNSUPPORTED`, all else → `SYS_ERR_DMA_DENIED` — so unbound → `InvalidState` → DENIED, unstamped/not-profiled → `UnsupportedBackend` → UNSUPPORTED, dead/quiescing bound domain → `InvalidState` → DENIED. Matches the claimed mapping verbatim.
5. **Drain-by-record, keyed on the commit tuple** — the drain calls `unmap_domain_iova(DmaDomainId(did), Iova(dma.mapping.iova), dma.mapping.len)` per live install carrying `install.dma` (space.rs:8618-8631). The claim tuple is what map-commit wrote to BOTH the domain ledger (`domain.mappings.push`) and the install record (`SharedDmaInstall.mapping = DmaMapping { iova: gpa, len: leaf_size, perms }`) — and what the program door planted onto the SLPT (`map_domain_iova(did, gpa, leaf_size)`). `unmap_iova` (iommu/mod.rs:541-583) runs the hardware unmap + flush unconditionally, then retires the record matched by `(iova, len)` — drain-by-record, no authority/assignment gate on the subtractive leg (F-IOMMU-1-13 — drains can't wedge). `Ok(Some)` counts, `Ok(None)` no-ops, `Err` → `map_iommu_error` mid-door refusal. Verified.
6. **Drain coverage == plant coverage** — `sharedframe_dma_bind` refuses windows with live installs ("bind precedes installation", space.rs:8117-8124), so every install on a bound window was committed with `bound_domain.is_some()` → carries `install.dma`. UC installs refuse on bound windows; installs on a re-programmed window plant their own twin at commit. No live install on a bound window can lack the claim tuple — the `install.dma.is_none() → continue` arm is unreachable-but-harmless belt-and-suspenders.
7. **Stale-domain installs still drain correctly** — `install.dma.domain` may name a dead old binding after re-bind (bind clears the proof, installs stay); production drains by `did` of the CURRENT binding + the claim tuple — the program door's plants used the same tuple on the same current domain. Consistent.
8. **Re-arm is verbatim** — the stamped-domain consult in `SYS_SHAREDFRAME_MAP` (`domain.iommu_domain.is_some() && dma_programmed_device.is_none() → InvalidMapping("bound dma domain is iommu-bound")`, space.rs:7682-7685) is the program-door-lifted refusal, re-armed by clearing the proof — a stamped, unprogrammed window refuses new installs exactly as before programming. Verified at source and re-executed in-model.
9. **Residuals stay** — the claim-ledger rows (`domain.mappings`, `install.dma`), `frame.dma_ref_count`, the append-only authorized iova span, and the device↔domain attachment + context slot all survive unbind — confirmed at source; `drop_shared_dma_record`'s unmap/destroy cascades remain the release path. Binding re-arms cleared proof on re-bind to a different live domain (639).
10. **cfg lattice** — production `all(not(test), iommu-program, virtio, r02b-i1-logical-topology)` / parked `all(not(test), not(all(...)))` / `#[cfg(test)]` — exactly one arm compiles per build; parked refuses `UnsupportedBackend` after the shared root check. Production leg `cargo check`s clean under the feature triad.
11. **Idempotency** — `dma_programmed_device().is_none() → Ok(0)` in both arms before the drain; mid-door refusal leaves the proof armed (clear runs only after the loop). Verified in-model: second unbind returns `Ok(0)`.
12. **Census cells** — manifest regenerated consistent with this head (`arms = 84`, `members = 86`, match-sites 1, `SYS_SHAREDFRAME_DMA_UNBIND` const twins + arm + body sha256 rows, §2 doc-hash drift recorded); freeze doc "95 `pub const SYS_*` names over 86 rows" — recount: 95 distinct names over 86 distinct values (9 reserved aliases); TRACK-U `| ` rows = 502 at lane head; kernel/src live recount **155,389**; R0_14 recounts verified live (cap/ 16,231 over 8, syscall/ 9,923 over 5, total 155,389). `libveridian` wrapper + `//!` register-map row present.

## Findings

### F-W7DU-REV-1 — row 85's `RDX = 0` reserved-in is documented but never validated (severity: n)

The wire contract claims `RDX = 0 reserved-in / installs-drained out` in four places — the A-D1-9 amendment (§Semantics), the freeze doc's §13 record row, the lane doc, and the dispatch arm's own comment (mod.rs:7165: `RDX = 0 reserved-in / installs-drained out`). But the arm never reads `frame.rdx` as an input at all: the call is `space.sharedframe_dma_unbind(caller_root, frame.rdi, frame.rsi)` (mod.rs:7183-7187) and the door's signature is `(root_cnode, shared_cptr, reserved)` — there is no rdx arg to check. RSI's reserved word IS validated (`reserved != 0 → InvalidArgument`). The sibling row 84 — carrying the identical `RDX = 0 reserved-in / count-out` shape — passes `frame.rdx` through and its door refuses `!= 0` (space.rs:8183+, mod.rs:7141-7147). A nonzero RDX on row 85 is silently accepted; if a future amendment assigns meaning to the slot there is no way to distinguish old callers that leaked garbage — the exact hazard the reserved-arg convention exists to close. The lane's own `mechanism_source_shapes` pin hard-codes the defective call shape as a "verified" anchor.

Fix direction: thread `frame.rdx` to the door as a second reserved arg (the sibling arm's shape) and refuse `!= 0` before any consult, or drop the "reserved-in" claim from the four doc sites — though convention favors enforcement. Expected-red pin `defect_n_w7du_rev1_rdx_reserved_in_unvalidated` asserts the bare `sharedframe_dma_unbind(caller_root,frame.rdi,frame.rsi,)` call shape is gone.

### F-W7DU-REV-2 — `cfg(test)` arm counts stale claim rows the production drain skips (severity: n)

The test arm (space.rs:8729-8741) returns `installed().iter().flatten().filter(|i| i.dma.is_some()).count()` — the claim-tuple stand-in for "records the production drain would retire". Production counts only `Ok(Some)` — records actually removed from the manager ledger; an absent record (`Ok(None)`) is a no-op and is **not counted**. A stale claim tuple is reachable in the served alphabet: the domain holder's own `SYS_DMA_UNMAP` (space.rs:5123-5146) exact-matches the shared ledger row, calls `unmap_domain_iova`, and decrements `frame.dma_ref_count` — but cannot reach the window-side `install.dma`, which stays `Some` with no manager record behind it. Afterwards production's drain hits `Ok(None)` and reports `N-1`; the model reports `N`. Same out-count divergence class as `F-W6DP-REV-4` — but the honest fix is cheaper here: the cap-side claim ledger (`domain.mappings`, the row `SYS_DMA_UNMAP` actually removed) is visible under `cfg(test)`; the model can count only installs whose `install.dma.mapping` still position-matches a live row — exactly `drop_shared_dma_record`'s own `position(|m| *m == dma.mapping)` pairing.

Expected-red pin `defect_n_w7du_rev2_test_arm_counts_stale_claims` drives the stale-claim fixture in-model — bind → install → stamp → program → domain-side unmap of the claim tuple → `sharedframe_dma_unbind` — and asserts `Ok(0)`, the production answer.

## Verified sound (no findings)

- **Gate order is fail-closed** — every consult precedes the first mutation; the proof check precedes the drain; `clear_dma_programmed` runs only after the drain completes; a mid-door `Err` leaves the proof armed and already-drained rows drained — re-runnable, documented.
- **Drain-by-record is complete and unconditional** — commit tuple == removal key == plant tuple; `unmap_iova` runs hardware unmap + flush then retires by `(iova, len)`; no authority/assignment gate on the subtractive leg; `bind` refusing windows with live installs makes `install.dma` total on bound windows — no live install can hide a twin the drain misses.
- **Re-arm is verbatim** — the same `stamped && !programmed → InvalidMapping` consult the program door lifted; re-program re-plants from surviving claims and the unbind/program cycle is repeatable.
- **Residuals honest** — claim rows, `dma_ref_count`, authorized span, and the attach pair all survive; unbind is not unmap; every surviving record has a named release path.
- **Generation-exact consults** — sf cap and the recorded domain handle both classify id+generation; a recycled domain mis-resolves closed.
- **cfg lattice exact** — one arm per build; parked arm is the negation of the production cfg; production leg compiles clean under the feature triad.
- **Error alphabet verified** — `as_return_code` maps the door's verdicts to the documented UNSUPPORTED/DENIED split verbatim.
- **Census/manifest honest** — all recounts re-derived live: 95 `SYS_*` names / 86 rows, arms 84 / members 86 / match-sites 1, TRACK-U 502 rows, kernel/src 155,389 LoC, cap/ 16,231, syscall/ 9,923; lib.rs END decl + sorted MODS/ROWS admits; sibling census re-aims in `r_w6_sf_dma_program.rs` are literal-correct.
- **Docs honest** — lane doc, amendment, sidecar, TRACK-U row and freeze §13 row all match the code (the sidecar even discloses the brief-file reconstruction). The only doc-code gap anywhere is F-1's.

## Pins & gates

- Pins: `kernel/tests/r01a-host/src/r_rev_w7_sf_dma_unbind.rs` — verified-good pins (refusal shapes re-derived, drain + proof-clear + residual preservation + idempotent + re-arm cycle re-executed in-model, source anchors incl. the `unmap_domain_iova` no-bdf signature and the verbatim re-arm consult site) + 2 `defect_*` expected-red pins (the fix contracts above) + bookkeeping (own mod at lib.rs END, MODS/ROWS sorted admits, own TRACK-U END row at census 503).
- Gates: host suite `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` (expected-red on the two defect pins + the `rows, 502` census cells in every prior lane's pin file — review-lane convention: sibling cells drift +1, not re-aimed, documented in the sidecar), `bash tools/check-abi-freeze.sh`, `cargo check -p veridian-kernel --target x86_64-unknown-none` (+ `--features iommu-program,virtio,r02b-i1-logical-topology`) — verbatim tails in `kernel/logs/solo-integration/rev-w7-sf-dma-unbind.cmd.txt`.
- Corrective lane: `corr/w7-sf-dma-unbind` should close F-1 (thread `frame.rdx` as a validated reserved arg — or re-scope the doc claim) and F-2 (count through the live claim ledger); the defect pins then flip green.

## Corrective addendum — `corr/w7-sf-dma-unbind`

Per-finding closure on this corrective head (`corr/w7-sf-dma-unbind`
carries `rev/w7-sf-dma-unbind` merged on top of `wave1/integration`
with the w6-gmem-large-map + w6-dma-bind-perms chains fused into the
A-D1 family; the 155,389/502 census figures in the original findings
are the rev head's — the corr re-derives at the merged head:
kernel/src **155,746**, `cap/` **16,516**, `syscall/` **9,939**,
TRACK-U `| ` rows **510**):

| Finding | Closure |
|---|---|
| F-W7DU-REV-1 (n) | **Closed — reserved-in enforced.** The dispatch arm now calls `space.sharedframe_dma_unbind(caller_root, frame.rdi, frame.rsi, frame.rdx)` — the sibling row-84 arm's shape — and the door's signature carries `reserved_in: u64`; every gated arm (production + `cfg(test)` mirror) refuses `reserved != 0 || reserved_in != 0 → InvalidArgument` before any consult, and the parked arm threads it through the sink tuple. The documented `RDX = 0 reserved-in / installs-drained out` contract is now enforced, not just claimed. Expected-red pin `defect_n_w7du_rev1_rdx_reserved_in_unvalidated` greens (the bare 3-arg call shape is gone). The 13+13 pin callsites carry the mechanical `, 0 /* Re-aim (corr-w7-sf-dma-unbind): +reserved_in arg */` adaptation every signature change requires — assertion text untouched. |
| F-W7DU-REV-2 (n) | **Closed — live-ledger count.** The `cfg(test)` arm no longer counts `install.dma.is_some()`; it counts a live install iff its recorded claim tuple still stands in the bound domain's `mappings` ledger — `domain.mappings.iter().any(|m| *m == dma.mapping)`, the `drop_shared_dma_record` pairing this review named. A domain-holder `SYS_DMA_UNMAP` retirement (shared row + twin + refcount pin gone, window-side `install.dma` unreachable) now no-ops exactly like production's `Ok(None)` skip — the stale-claim fixture answers `Ok(0)` and the proof still clears (the drain ran; nothing was counted). Expected-red pin `defect_n_w7du_rev2_test_arm_counts_stale_claims` greens. |

Corr conventions: pins at `kernel/tests/r01a-host/src/r_corr_w7_sf_dma_unbind.rs`
(9 tests — the two fix legs at source AND in-model, defect-green
re-derivation, review-addendum, census/evidence/bookkeeping);
`pub mod r_corr_w7_sf_dma_unbind;` at lib.rs END; sorted MODS/ROWS
inserts; TRACK-U END row `| corr-w7-sf-dma-unbind |` (census
509→510) + impl/rev Evidence cells amended; sidecar at
`kernel/logs/solo-integration/corr-w7-sf-dma-unbind.cmd.txt`
(verbatim gate tails). Gates at this head: host suite green (the two
defect pins flipped), `bash tools/check-abi-freeze.sh` clean, `cargo
check -p veridian-kernel --target x86_64-unknown-none` clean under
both the default profile and `iommu-program,virtio,r02b-i1-logical-topology`.
