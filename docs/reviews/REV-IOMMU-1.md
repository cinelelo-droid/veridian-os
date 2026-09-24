# REV-IOMMU-1 — adversarial + fidelity review of a-iommu-corr

Lane `review/iommu-1` (cut from `hoplite/parion-f1e092d0` tip `87a2ce86` —
the merged tree carrying `a-iommu-corr` at `df159c3b` plus the u19 merge).
Reviewed corrective: `docs/corr/IOMMU-1-CORRECTIVE.md` (discharges
`docs/audits/AUDIT-REPORT-IOMMU-1.md`, verdict `findings-filed`
0c/1M/7m/8n + 9 notes, "ALL 16 FIXED zero carried"). Review lane: findings
are reported, never fixed — the only edits are this lane's own pins
(`kernel/tests/r01a-host/src/r_iommu_rev1.rs`), this report, one
`## U-ledger` row, and the sidecar
(`kernel/logs/solo-integration/iommu-rev-1.cmd.txt`).

Verdict: **REVISE** — 0c/0M/1m/2n (0 critical / 0 major / 1 minor / 2 notes)

Every corrective claim verifies mechanically against the merged source —
all 16 findings at the claimed shape or stronger, all 9 notes
dispositioned, the install/unwind census closed with no third path, the
ABI freeze intact (`AlreadyMapped` outside every manifest cell), and the
merged recount re-derived byte-exact (248 / 146,422 / 570 / 135). The
REVISE rests on fidelity gaps the claims themselves overstate:
F-IOMMU-1-8's `GateIrteLease` provenance is bypassed on the dominant
unwind arm (the "preserved byte-identical" promise is false there —
F-IOMMU-REV-1-1), the corrective's own f_1_8 pin slices past the function
it names so its teardown needle is vacuous (F-IOMMU-REV-1-2), and the fix
re-introduced silent-failure arms of the very class it eradicated — all
on practically-dead paths (F-IOMMU-REV-1-3). Nothing deny-side escapes;
nothing can mint a live unrecorded leaf.

## Findings

| ID | sev | site | what the review verified | disposition |
|----|-----|------|--------------------------|-------------|
| F-IOMMU-REV-1-1 | minor | `kernel/src/iommu/mod.rs:2146-2179` (`unwind_attached_device` — `unprogram_device_context` :2156 → `set_blocked_domain` :2171 → `unprogram_irte_under_lease` :2178) + `kernel/src/iommu/intel_vtd.rs:1487-1488` (`unprogram_device_context` calls `unprogram_device_irte` unconditionally — no provenance param) + `mod.rs:2052-2055` (the "preserved byte-identical" claim comment) | **The `GateIrteLease` is dead code on the unwind-mirror arms.** `unwind_attached_device` runs on the `ensure_domain_root` and `program_device_context` Err arms (:2074/:2093) — the two arms the corrective doc names as "the full detach mirror … IRTE teardown" gated by the lease. In reality step 1's `unprogram_device_context` already calls `unprogram_device_irte` unconditionally (intel_vtd.rs:1488: clears the IRTE hi/lo, `iec_invalidate_irte`, `forget_sid`) *before* the lease consult at :2178 — by then the sid record is gone, so `slot_preexisted()` is moot and the byte-identical-preservation promise in :2052-2055 and A-IOMMU-1-3 ("the lease now also gates teardown") is false on this path. Effect is deny-side and self-healing: a `program_blocked_domains`-provisioned sid record (`note_sid` without a written IRTE) is forgotten; re-attach re-notes idempotently and the device stays blocked — no misdelivery, no live route survives the failed attach. The lease does gate teardown on the `attach_device` Err arm (:2068 — direct `unprogram_irte_under_lease` call) and on the gate's own `unprogram_irte_for_attach` path (:2283-2286), so the claim is half-true at best. | corrective owner — hoist the provenance consult: either pass the lease (or `slot_preexisted`) through `unprogram_device_context` → `unprogram_device_irte`, or reorder so the IRTE leg runs at :2178 under the lease and `unprogram_device_context` skips the IRTE. Corrective owner re-aims the F-1-8 pin (F-IOMMU-REV-1-2) to actually bound the body. |
| F-IOMMU-REV-1-2 | note | `kernel/tests/r01a-host/src/r_iommu_corr.rs:461-465` (`fn_body(&modrs, "fn unwind_attached_device(")` then `unwind.contains("unprogram_device_irte")`) — `unwind_attached_device` at `kernel/src/iommu/mod.rs:2146-2179` | **The pin is vacuous by over-slice.** `fn_body` slices signature → the next `\n    fn ` (indent-4 only); `unwind_attached_device` is a column-0 free fn and no later `\n    fn ` exists in mod.rs, so the slice runs to EOF (:2146-2643). The needle `unprogram_device_irte` appears **zero times** in the real body (:2146-2179) — it matches only inside the over-sliced `attach_gate_program_irte` (:2261) and `unprogram_irte_for_attach` (:2289) below. Delete the unwind's IRTE leg entirely and the pin stays green — the same `fn_body` free-fn over-reach class the corrective itself fixed twice on this lane. | corrective owner — use `top_fn_body` (column-0 close) and a needle that exists in the body (`unprogram_irte_under_lease`, or the detach-mirror ordering tuple). |
| F-IOMMU-REV-1-3 | note | `kernel/src/iommu/mod.rs:479` (`if let Ok(aw)` in the `!recorded` belt — an aw-resolution Err silently skips the SLPT prefix clear, the only residue class in the belt with no serial log), `mod.rs:838` (`let _ = PMM.lock().free(phys, order)`), `mod.rs:844` (`let _ = self.table_pages.push(page)`) | **The corrective re-introduced the silent-swallow class it claims dead.** F-IOMMU-1-1's doc claims "every `let _ =` swallow" is gone and "every residue is serial-logged — never a discarded result". The merged code carries (a) the belt's Intel arm wrapping the prefix clear in `if let Ok(aw)` with no else-log — an aw-Err abandons the installed prefix unlogged (the arm is documented-dead: the `is_full` pre-check :431 under the same hold makes `push` infallible, but the totality claim is textual); (b) a fresh `let _ =` on a real `Result` in `allocate_table_block`'s staged-push Err arm (:838 — `PMM.free` returning `Result<(), PmmError>` discarded — the arm is dead by the same capacity pre-check :807); (c) `let _ = self.table_pages.push(page)` :844 on the commit loop (comment "the pushes cannot fail" — dead-fallible by the same pre-check). All deny-side dead arms today; the claim's "never a discarded result" is overclaim. | architect — optional: log the aw-Err arm (`map_iova unwind residue: aw resolve`); swap the two `let _ =`s for `map_err`/`debug_assert!` or honest comments naming the dead arm. |

## Adversarial axes

**Axis 1 — install/unwind census.** Closed. SLPT-leaf install sites are
exactly two: `intel_vtd::map_domain_page` (:739-758, leaf write :749 via
the allocating `slpt_leaf`) and `amd_vi::map_domain_page` (:318-331). Both
run only inside the `map_domain_range` twins, which have exactly two
callers — `map_iova`'s install legs (:444/:451); `extend_window` writes
the VTD register window through the host `map_page_no_flush` (a different
table space, not an SLPT leaf), and the selftest drives the public
`map_iova`/`unmap_iova` doors. Record-push sites: exactly one
(`domain.mappings.push` :463); record-remove sites: `mod.rs:567` +
`cap/space.rs:4361` (the claim ledger — a different object). Every Err arm
after partial install runs the reverse cleanup: intel's arm unwinds the
prefix through `unmap_domain_range` (the non-allocating
`slpt_leaf_existing` walk — `write_volatile(leaf, 0)`, no phantom pages),
fences, `flush_global`s, and serial-logs per residue before
`return Err(err)`; the AMD twin is identical in shape with
`flush_domain(manager, None)`. `map_iova`'s `!recorded` belt is
documented-dead armor (`mappings.is_full()` :431 pre-checks under the
same `&mut self` hold, so `push` cannot fail) and still tears down both
backends with typed `map_iova unwind residue:` logs — with the aw-skip
gap filed as F-IOMMU-REV-1-3. No third install path; no `?`-escape with
installed-but-unrecorded leaves.

**Axis 2 — hold/serialization.** Closed: `map_iova` runs entirely inside
the caller's `SMOKE_MANAGER` hold — AlreadyMapped consult (:417-423),
`is_full` reserve (:431), install (:441-454), record (:459-470) are one
`&mut self` critical section; no TOCTOU window between the ledger consult
and the install. A concurrent unmap/detach cannot interleave —
`unmap_iova`, `detach_and_deprogram`, and `revoke_domain_mappings` all
take the same lock.

**Axis 3 — amd/intel parity.** Verified: both twins carry the identical
unwind semantics (Err arm → non-allocating prefix clear → fence → flush →
residue logs → primary error verbatim). Residual parity nits, both
pre-existing and deny-side (not the corrective's): the AMD unmap lacks
intel's post-clear `fence(SeqCst)` — ordering is still guaranteed by
`flush_domain`'s internal fence (:498) before `cmd_tail` publishes — and
intel `map_domain_page` hardwires `read: true` where AMD forwards
`perms.read` (the carried F-20 note).

**Axis 4 — `let _ =` census.** The corrective's claim "every `let _ =`
swallow dead" is scoped to the unwind arms and holds there (zero
`let _ =` in either `map_domain_range` body or in the belt's logged
legs). The merged mod.rs has 18 `let _ =` sites: the two the corrective
added (:838, :844 — F-IOMMU-REV-1-3) plus pre-existing carry
(:2261/:2289 M-34-1 gate arms, :961 unprogram_msi_irte, :1867 smoke
flush, and dry-run/discards). No live-path resurrection beyond the filed
nit.

**Axis 5 — unwind self-failure.** Closed: the unwind's own teardown is
panic-free and total — `slpt_leaf_existing` returns `Option` and a miss
is skipped per page (never panics, never allocates); residue is counted
in a `u64` bounded by the page count; a flush Err is logged and the
primary error still propagates verbatim; the belt arms return typed
Errs. `unwind_attached_device` logs `attach unwind residue:` on every
leg (context clear / blocked re-point / IRTE teardown) — the IRTE leg
itself is the bypassed consult in F-IOMMU-REV-1-1.

**Axis 6 — generation/incarnation.** Closed: `DmaDomain` records die
with the domain object — `mappings` is per-domain-instance, a re-issued
DID gets a fresh ledger, and `revoke_domain_mappings` drains a snapshot
(`heapless::Vec<_, 8>` ≥ `MAX_DMA_MAPPINGS = 4`, no truncation). The
`AlreadyMapped` consult is overlap-based on the live ledger, so a
re-issued IOVA can't collide with a stale record — the stale-record
class needs a live leaf without a record, which is exactly what F-1-1
closed.

**Axis 7 — pin slicing.** Enumerated every `fn_body`/`top_fn_body`
call site in `r_iommu_corr.rs` (~30) and `r_iommu_audit1.rs` (~40). All
needle/absence claims verify in-body except the f_1_8 teardown needle —
F-IOMMU-REV-1-2. The audit file's over-slices (e.g. `pub fn map_iova(`
landing on the dry-run arm, `pub fn attach_gate_program_irte(` running
to EOF) are benign-in-effect: every asserted needle exists inside the
named function, and every asserted absence is absent file-wide.

## Per-finding verdicts on the corrective's dispositions

| finding | corrective claim | review verdict |
|---------|------------------|----------------|
| F-IOMMU-1-1 (M) — mid-range install, no unwind | FIXED | **VERIFIED** — total unwind on both twins, non-allocating walks, per-residue logs, primary Err verbatim; install/record census closed |
| F-IOMMU-1-2 (m) — amd flush hardcodes domain 0 | FIXED | **VERIFIED** — `Option<DmaDomainId>` through `encode_invalidate_iommu_pages`; callers forward `Some(did)`/`None`; encode shape kept |
| F-IOMMU-1-3 (m) — dma_domain_map double-claims | FIXED (option b) | **VERIFIED** — `iommu_domain.is_some()` → typed `InvalidState` at cap/space.rs:4273-4277; unmap stays a subtractive drain |
| F-IOMMU-1-4 (m) — no same-IOVA dedup | FIXED | **VERIFIED** — overlap consult :417-423 runs BEFORE install inside the same hold; `AlreadyMapped` outside the frozen manifest (Axis 8) |
| F-IOMMU-1-5 (m) — alloc-block mid-loop leak | FIXED | **VERIFIED** — capacity pre-check :807 before `pmm.allocate(order)` :811, staged `PreparedTablePage`s commit all-or-nothing, block freed on Err |
| F-IOMMU-1-6 (m) — `cap_nfr` u8 wrap | FIXED | **VERIFIED** — u16 widenings: `cap_nfr`/`fault_regs`/`frcd_offset`/`drain_order`; NFR=0xFF→256; `fri` stays u8 |
| F-IOMMU-1-7 (m) — unmap allocates pages | FIXED | **VERIFIED** — `slpt_leaf_existing`/`page_table_leaf_existing` are non-allocating; unmap walks never mint table pages |
| F-IOMMU-1-8 (m) — IRTE before attach, no unwind | FIXED | **PARTIAL — residual filed** — every post-IRTE Err arm is covered and the bare boot-selftest caller is unchanged, but the lease's provenance gate is bypassed on the unwind-mirror arms (F-IOMMU-REV-1-1) and the coverage pin is vacuous (F-IOMMU-REV-1-2) |
| F-IOMMU-1-9..F-IOMMU-1-16 (n) — nit set | FIXED | **VERIFIED** — single-hold `armed_notify_for_bdf`; `hardware_programmed` deleted (0 occurrences); `qi_submit_sync` production `CapacityFull`; `ivhd_entry_len` variable stride; `unmap_iova` authority gate gone; RMRR `read_u16(bytes,4)` + `is_address_in_usable_ram`; `invlpg` on both register-window paths; `quiesce_msi_route` `try_lock` + `irte_index >= entries` bound |
| A-IOMMU-1-1..9 | dispositions | consistent with code — A-4 (slpt_index ≥64→0), A-5 (unconditional hpa free), A-6 (devid ≥256 bound) verified FIXED; A-3's "lease now also gates teardown" is overclaim — folded into F-IOMMU-REV-1-1 |

## Axis-3 gate sufficiency

- `tools/check-abi-freeze.sh` — **PASS** verbatim in sidecar.
- `AlreadyMapped` — outside every manifest cell: the manifest sections
  cover shared/kernel syscall consts, structs, dispatch rows, reserved
  rows, feature-matrix, wires, amendments, and decisions; `IommuError`
  is a kernel-internal enum in `kernel/src/iommu/mod.rs` with zero
  manifest rows. Confirmed.
- Recount — mechanically re-derived at `87a2ce86`:
  **248 files / 146,422 LoC / 570 lexical unsafe / 135 asm!** — matches
  the merged-truth claim byte-exact (the byte-count method mirrors
  `recount_kernel_src`; a `grep -c '\n'` pass reads 146,447 because it
  also counts the 25 files' unterminated final lines — the pin's truth
  is the `\n`-byte count). Every cell agrees: r42_2 `EXPECT_LOC`,
  r42_6 `RECOUNT_CELL`/`DOC_CELL`, the three inventory doc tails
  (+489 a-iommu-corr row), R0_14 hop (xxx) total row, and the
  cross-lane pins `r_iommu_audit1`/`r_urt_audit1` all carry
  248/146,422/570/135. No stale cell survived.

## Whitelist fallout (expected, verbatim)

Appending `| iommu-rev-1 |` after `| U19 |` breaks every prior lane's
U-ledger END/whitelist pin — the same sanctioned fallout each review
lane recorded. `| iommu-` is a first-of-family prefix the whitelists
never needed (same class `| vmm-`/`| cnode-`/`| tcb-` were). This lane's
own END pin whitelists the current family set — and does NOT add
`| iommu-`: the row introduces the family; the NEXT corrective re-aims
the whitelists. Prior lanes' pins untouched per convention.

## Gates

- host suite `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — verbatim
  output in the sidecar (new pins pass; expected whitelist-fallout
  failures on prior lanes' pins recorded verbatim).
- `tools/check-abi-freeze.sh` — verbatim in sidecar.
- `cargo check -p veridian-kernel` — verbatim in sidecar.
- mechanical recount (248/146,422/570/135) — verbatim in sidecar.

TCG-only evidence; no hardware claims.
