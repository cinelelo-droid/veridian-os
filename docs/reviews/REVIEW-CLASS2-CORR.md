# REVIEW-CLASS2-CORR — adversarial review of the a-class2-corr corrective

Date: 2026-09-27. Branch `rev/class-2-corr` off `corr/class-2` tip
`01e18398` ("corr class-2: ×1"), base `audit/class-2` @ `5750e517`.
Review lane — findings filed, no code fixed (pin module + this report +
ledger row + sidecar only; zero kernel/src and zero init/src source
bytes moved). Commit `class2-corr-rev-1: ×4`; pins module
`r_class2_corr_rev1` (`kernel/tests/r01a-host/src/r_class2_corr_rev1.rs`).

Under review: `docs/a-class2-corr.md` — 7/7 findings claimed closed
(audit `docs/audit-class-2.md`, 0c/0M/2m/5n): F-CLASS-2-1 spawn_agent
PT_LOAD staging loop hardening, F-CLASS-2-2 IRQ dead-notification
MSI-X/IRTE ownership race, F-CLASS-2-3..7 nits (checked region end,
derived refusal strings, SHELL_VARS_MAX pin, MAX_STANDARD_CAP_HOPS,
name cites, TOOL_WIN_MAX tie). The corrective touched a FROZEN ABI
surface (`MsiRoute.irte_owner_tag` + two dispatch arm bodies) —
§13-recorded, manifest regenerated.

Verdict: **REVISE** — `0c/0M/2m/2n` (0 critical / 0 major / 2 minor /
2 notes). F-CLASS-2-1 and F-CLASS-2-3..7 verify at mechanism level;
F-CLASS-2-2's owner-generation machinery is sound, but the quiesce's
present-bit write still executes after the `SMOKE_MANAGER` try-lock
guard drops — the C15 check-then-use window survives, narrowed from
registry-drop→write to guard-drop→write, with the same SMP
ISR-vs-teardown reach the audit filed. The second minor is a
pre-existing adjacent leak the review's "does a dead route stay live
forever?" probe surfaced; the notes are bookkeeping precision.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|----------------------------|------------------|
| R-CLASS2-CORR-1-1 | **minor** | `kernel/src/iommu/mod.rs:2423-2445` | **The owner-verdict is taken under `SMOKE_MANAGER.try_lock()`, but the `write_volatile` runs after the guard drops.** `let still_owned = …try_lock().and_then(|manager| …(entries, owned)).unwrap_or((0,false))` — the `MutexGuard` is consumed by the closure and dies at the end of the statement (:2440); the early-return check (:2441) reads the escaped tuple, and `core::ptr::write_volatile(slots.add(irte_index*2), 0)` at :2445 executes on no lock at all. A teardown (`release_msi_route` → `irte_band.free(index)`, e.g. `unbind_irq_lines_for_claim`/`reap_dead_bound_interrupts` on a still-registered entry) plus a fresh `msi_bind_route` (`alloc_stamped` re-minting the same index under tag′ ≠ tag) landing between the guard drop and the write still clobbers the re-minted IRTE's present bit — exactly the F-CLASS-2-2 consequence, in a window narrowed from registry-drop→write to guard-drop→write. Reach identical to the audit's: SMP ISR-vs-teardown interleaving, latent (single-CPU fixtures never interleave). The report's claim "clears the present-bit only while `is_allocated && owner == tag` inside the same SMOKE_MANAGER try-lock" and the :2407-2416 comment block describe the check, not the write — the mechanism the audit filed survives, narrowed. | Move the `write_volatile` inside the closure while the guard is live (the write needs nothing from `manager` — hoist `slots`/`write_volatile` into the `map` arm gated on `owned && index < entries`), or hold the guard across the write by binding it to a `let _guard`. |
| R-CLASS2-CORR-1-2 | **minor** (pre-existing, corrective-adjacent) | `kernel/src/syscall/mod.rs:7541-7566` vs `kernel/src/syscall/abi.rs:648-687,699-732` | **A dead-notification eviction leaks the route's IRTE band slot and MSI vector permanently — the "release lands at claim teardown" contract is false for this path.** The ISR sweep evicts `*slot = None` under `BOUND_INTERRUPTS` (:7551-7562), drops the registry, and only quiesces — it never calls `release_msi_route`/`msi_vector_free`. But both release paths (`unbind_irq_lines_for_claim` :660-675, `reap_dead_bound_interrupts` :712-728) only free routes of entries still registered when they run — an already-evicted entry is invisible to them (reap's `same_entry` re-check even skips `None` slots). Census of every `irte_band.free`/`release_msi_route` call site (cap/space.rs:3729/3751/3774/3789 bind-unwind — own route only; abi.rs:674,726 — registry-held routes only) confirms: nothing references the orphaned route, so the slot stays allocated with its minted tag forever. Reach: notification cap dies while its IRQ is still delivering — the ordinary F-2-family teardown order, sweep-first wins. Consequence: each occurrence permanently burns one IRTE band slot (≤64/unit) + one band vector (16 total) → repeated dead-notification cycles exhaust `msi_vector_alloc` → `MsiBindError::BandExhausted` forever; and on a `try_lock` failure the dead route's IRTE additionally stays present=1 forever (the orphaned slot can never be re-minted, so a present IRTE can only ever alias a delivery to no entry — dropped, but the resource stays burned). Pre-existing — the sweep shape predates this corrective; filed because the review's "dead route stays live forever?" probe answers yes, permanently. | Track evicted-route records in a side list (or mark-evict the entry and let `reap_dead_bound_interrupts`/claim teardown do the route release — it already owns the machinery), so every eviction is paired with a deferred release the ISR itself cannot perform (release needs `SMOKE_MANAGER.lock()`, un-takeable in interrupt context). |
| R-CLASS2-CORR-1-3 | note | `docs/a-class2-corr.md` header vs commit `01e18398` | **Header/commit tally mismatch**: the report's header says "closed in ONE commit `corr class-2: ×7`"; the landed commit title is `corr class-2: ×1`. (Task-flagged; verified via `git log`.) | Amend the header to ×1 (or the convention used elsewhere in the file). |
| R-CLASS2-CORR-1-4 | note | `kernel/src/iommu/intel_ir.rs:130-133,219` | **`stamp_seq` saturates, it doesn't wrap**: `saturating_add(1).max(1)` pins the sequence at `u64::MAX` once reached — every post-saturation mint on that band carries tag `u64::MAX`, so two live allocations can then alias the same tag (owner check satisfied by a foreign mint). The doc comment's "u64 wrap needs 2^64 mints — unreachable" describes wraparound; the landed mechanism is saturation with aliasing at the ceiling — the conclusion (unreachable) stands, the mechanism wording doesn't. | Wording only; optionally `wrapping_add` + re-mint-on-`0`-collision to make the comment literally true. |

## Axis dispositions

**Axis 1 — F-CLASS-2-2 owner-tag mechanism: MACHINERY VERIFIED,
CLOSURE REFUTED (R-1).** The token design is right: `alloc_stamped`
mints `stamp_seq` inside `msi_bind_route` at :961 — called only via
`SMOKE_MANAGER.lock().msi_bind_route` (:2366); `owner[bit]` is stamped
in the same move that clears the free bit, `free` clears the tag
(:240-244), `owner` reports `Some` only while `is_allocated` (:229) —
a re-minted slot can never satisfy a stale route's claim. `alloc()`
delegates to `alloc_stamped` (:204) — no unstamped production mint
path exists. Every `irte_band.free`/`release_msi_route` caller is
censused (bind-unwind ×4 in cap/space.rs — own route only;
abi.rs:674/726 — registry-held routes only); tags are per-band so no
cross-unit aliasing. Vector-keying is correctly rejected (teardown
frees the vector in the same window → rebind re-mints it). Lock order
holds: `SMOKE_MANAGER` bodies take no inner locks
(`program_msi_irte`/`unprogram_msi_irte` are lock-free), the ISR
try-lock is acquired bare, and the only cross-lock edge is the
pre-existing `BOUND_INTERRUPTS → SMOKE_MANAGER` at abi.rs:726 —
"stays leaf" verified. The hole is what the guard doesn't cover: the
`(entries, owned)` verdict escapes the closure, the `MutexGuard` dies
at statement end, and `write_volatile` at :2445 runs unlocked — a
free+re-mint landing in that window still takes the clobber.
(REVISE driver.)

**Axis 1b — frozen-surface honesty: VERIFIED.** `MsiRoute` is
kernel-internal: `pub` fields, no `repr(C)`, constructed only at
iommu/mod.rs:974, zero hits across `shared/`, `libveridian/`,
`init/`, `userland_rt/`, `shell/` — it never crosses the user-visible
wire, so §13 record-class is the correct amendment channel (a §8 wire
amendment would be wrong). The manifest row carries
`irte_owner_tag: u64` and the two regenerated dispatch-arm body hashes
(`body SYS_SEND sha256:275c3d56f262acd4`, `body SYS_CALL
sha256:ed8d8892c3a996ef`); `check-abi-freeze.sh` rerun on this branch
re-derives and passes — provenance genuine, not marker-laundered.

**Axis 2 — F-CLASS-2-1 spawn_agent: VERIFIED.** Enumerated all 48
`agent_unwind` call sites myself (grep count == 48, matching the
report): the five pre-mint edges (:978/:989/:1012/:1021/:1027) carry
no mint and correctly don't unwind; every post-mint `return` unwinds.
`phdr_table_in_bounds(ehdr, elf_data.len())` gates exactly the four
phdr consumers (`agent_staged_pages`, `spawn_agent`,
`elf_load_pages`, `spawn_driver_domain`) — checked
`e_phoff + e_phnum*sizeof(Phdr)` arithmetic, `p_filesz > p_memsz`
refused, `frame_band_limit` on all four staging loops, map-after-
success ordering. `agent_unwind` revokes provision stores
`store_floor..PROVISION_STORE_NEXT`, `AGENT_MEM_GRANT_SLOT`, the frame
band `band_base..current_frame_slot`, LLM worker TCB/notif bands,
VFS slots, registry probe/endpoint/scratch slots, `tcb_delete` only
when `tcb_bound` (3 sites), then `cnode_revoke` ×2 — idempotent
revokes, no double-free (each revoked slot is minted at most once per
spawn; the per-kind band floors are single-spawn because agent_idx is
fixed per call site — Registry@0/Llm@1/Vision@2/VfsServer@3). Leak or
partial-map residue: only the documented ones (phys-addressed
VSpace on post-vspace failures, `AGENT_MEM_NEXT_SRC` watermark,
`LLM_BANDS_POPULATED` staying set — conservative direction).

**Axis 3 — F-CLASS-2-3..7 nits: ALL VERIFIED.** 2-3
`region.start.checked_add(region.size) else continue` + `window_end
<= region_end` (cap/space.rs:~8613). 2-4 kernel refusal text derives
`MAX_MSG_WORDS - 1` live ×2 sites (fmt-rendered bytes identical —
`"…must be <= {}"` with `MAX_MSG_WORDS-1` = `7`); shell literal pinned
`const _: () = assert!(SHELL_VARS_MAX == 16)` with the two
`"(16 vars)"` sites intact. 2-5 door MSI-X walk on
`capchain::MAX_STANDARD_CAP_HOPS` (=48 `usize`) with self-loop
refusal; `hops` strictly increments to the cap — terminates. 2-6 all
three `:NNNN` cites now name symbols (`spawn_agent` PT_LOAD loop,
`mark_dying_commit_pending_exit`, `cap_names_live_object`) — the
stale-cite pins in r_class_audit2 were converted to absent-shapes,
not deleted. 2-7 `const _: () = assert!(TOOL_WIN_MAX <= u16::MAX as
usize)` ties the `as u16` narrowing (TOOL_WIN_MAX = 4096 < 65535).

**Axis 4 — pin sweep: VERIFIED.** 102 files carry
`Re-aim (a-class2-corr)` markers; the diff removes zero `#[test]`/fn
declarations — every removal is a recount-constant update
(148_753→148_868 verified by independent recount: syscall/ 5 files /
9,100 LoC / 47 unsafe; iommu/ 14/8,530/47; cap/ 8/12,677/12; pci/
5/1,294/3; sched/ 8/7,391/20; total 246/148,868/574 counted via
`unsafe (fn|{|impl)` / 138 `asm!`), a union-admit extension, or a
finding-pin flip. Spot-checked r36_3 (`irte_owner_tag: 1` fixture —
consistent: first mint stamps 1), r42_2/r42_6/r_boot_rev1 recount
cells, r_class_audit2 flips (offending shapes pinned absent + closed
shapes present — equal-or-stronger; `spawn_agent_staging_loop` slice
cap 4000→12000 follows the hardened block), r_g18_r1_corr TOOLCALL
3943→3948 (toolcall.rs +5 lines), r_iommu_audit1. The two
`assert_ne!(flip, 1271)` → `assert!(flip > 0)` conversions retire a
staleness-check the name-based cites made obsolete; the stale `:NNNN`
text itself is pinned absent. `r_class2_corr` declared once at
lib.rs END; `successor_admits` MODS/ROWS extended by sorted inserts —
no vacuous admits.

## Sweep notes

- `git log`/`git diff` used throughout; no host-side functional
  execution of kernel paths (TCG-only evidence convention — no
  hardware claims made).
- Recounts re-derived independently with the same counting
  conventions the report names; all cells match.
- The try-lock failure path answers the prompt's probe: a contended
  `try_lock` skips the write (documented best-effort), and — via R-2 —
  the dead route's band slot/vector stay allocated permanently and
  its IRTE stays present on skip.
