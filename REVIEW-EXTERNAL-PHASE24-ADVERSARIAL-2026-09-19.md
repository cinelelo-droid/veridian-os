# REVIEW-EXTERNAL — Phase 24 step 24.7b: adversarial soundness re-hunt (R0.8)

- **Date:** 2026-09-19
- **Audited tree:** `hoplite/parion-f1e092d0` merge head `7da8bfb` (contains 24.6a host pins + 24.7a fidelity audit).
- **Audit lane:** read-only adversarial lane (branch `p24/h-review-adversarial`).
- **Provenance:** this is a **Devin-produced internal audit** prepared as an input to the named external reviewer (GLM-5.3)'s pass. It is not a substitute for, and does not claim, external provenance.
- **Method:** treat the 26 landed 24.6a pins and the 24.7a fidelity findings as the covered ground; hunt only what they did NOT cover — generation/aliasing corners, ownership-bypass channels that skip `delegation_binding_gate`, CDT rebinding escapes, DDENV/inventory edge cases, lifecycle ordering, lock-order/TOCTOU, profile-gate corners. Every candidate was either killed against a cited guard or written up below. `cargo check -p veridian-kernel --target x86_64-unknown-none` was not re-run (read-only; no code changed).

## Verdict

**SOUNDNESS: DEVIATION — 3 major findings, 3 minor, 4 notes. The claim/ownership/delegation core survives the re-hunt; the weak surface is the IRQ path (line-identity truncation, an immortal bind registry, an unauthenticated ACK) plus IoMem window shape validation.**

None of the majors require the SystemManager to misbehave — all are reachable by a Minimal-profile driver domain holding only the caps a claim delivered.

---

## 1. Findings

| # | Severity | Area | Summary | Code citation |
|---|---|---|---|---|
| F-1 | **major** | IRQ binding | Declared `LegacyIsaLine` is `u16` and unbounded, but `SYS_INTERRUPT_BIND`/`SYS_IRQ_ACK` truncate to `u8` — a claimed line ≥ 256 binds/unmasks the WRONG line; `IOREDTBL_BASE + 2*irq` overflows `u8` (debug-build panic / release wrap into non-RTE registers); `IRQ_BASE + irq` can also wrap | `kernel/src/platform/device_tree.rs:200–209` (no bound at declare); `kernel/src/cap/space.rs:2153–2161` (claim installs `(line<<16)|line` for any u16); `kernel/src/syscall/mod.rs:2637`, `:3916` (`irq as u8`); `kernel/src/arch/x86_64/ioapic.rs:43–44,65,74` (u8 register arithmetic) |
| F-2 | **major** | IRQ binding | `BOUND_INTERRUPTS` entries are immortal — no unbind exists anywhere; a dead domain's entry permanently wedges the line ("already bound" rejects every future bind, incl. after re-claim), retains a dead notification cap, and the 16-entry table is exhaustible → system-wide IRQ-delivery DoS | `kernel/src/syscall/abi.rs:311–318` (fixed `[Option;16]`); `kernel/src/syscall/mod.rs:2640–2664` (insert only, no remove); `:5553–5574` (`trigger_hardware_interrupt` — dead notif drops silently, entry persists) |
| F-3 | **major** | IoMem mapping | Claim installs IoMem caps for ANY declared pow2 window, but `SYS_VSPACE_MAP_FRAME` only maps `size_bits==12` (len≠4096 → dead cap) and writes `phys.as_u64() \| flags` into the PTE with no alignment check — an unaligned declared phys maps the aligned-DOWN page, reaching undeclared memory | `kernel/src/cap/space.rs:2284–2298` (plan gates `len.is_power_of_two()` only); `kernel/src/platform/device_tree.rs` `MmioWindow::new` (len>0 + no-overflow only); `kernel/src/syscall/mod.rs:2417` (`size_bits != 12` reject); `kernel/src/mm/vmm.rs:481` (raw PTE write) |
| F-4 | minor | cap resolution | `lookup_cptr`/`lookup_typed_cptr`/`lookup_slot_cap` never check the *resolved* cap's liveness — only the caller root's — so edge-dead ("corpse") or object-dead caps still resolve for encoding-only verbs (`SYS_INTERRUPT_BIND`, `SYS_IRQ_ACK`, `SYS_IOPORT_ENABLE`, `SYS_VIRTIO_*`); the `kill_claim_edges` comment "they can never resolve" is false for these verbs; today reachable only via stray-bound-edge Phase A (no production producer found) | `kernel/src/syscall/helpers.rs:39–57`; `kernel/src/cap/space.rs:1288–1340` (`lookup_slot_cap`), `:5365–5371` (`lookup_cap` checks root only); `:4514–4524` (`kill_claim_edges` leaves corpses "for the sweeps' next pass"); `:6763–6822` (`orphan_sweep` reclaims objects, never clears CNode slots — a Phase-A corpse survives every drain) |
| F-5 | minor | inventory | `fill()` silently truncates — >16 claimable devices and >2 ISA lines per record are dropped with no error/diagnostic — while `SYS_DEVICE_CLAIM` resolves against the full device tree → devices are claimable-but-unpublished ("the published set is exactly the records a `SYS_DEVICE_CLAIM` target can name" is violated) and the kernel installs more Interrupt caps than the published `irq_count` → `device_window_len` under-counts the real install | `kernel/src/loader/inventory.rs:66–67` (`device_count >= 16` → break), `:116` (`irq_count >= 2` → break); `kernel/src/cap/space.rs:2300–2304` (plan iterates ALL declared ISA sources); `shared/src/inventory.rs:10–14` (exactness claim) |
| F-6 | minor | provisioning | `SYS_VIRTIO_BIND` carries NO SystemManager-profile gate — any registered root (a Minimal driver domain) self-provisions any unclaimed handoff device first-come (mint-once latch only) — asymmetric with §2.4's "the claim is init's provisioning verb"; creates real ownership/binding records out-of-band | `kernel/src/syscall/mod.rs:4452–4486` (arm: only a WRITE CNode cap is required); `kernel/src/cap/space.rs:1991–2057` (`bind_virtio_to_cnode_slot` — no `root_profile` check); `kernel/src/virtio/handoff.rs:198–221` (`mint_device_capability` authz = active+!handed_off+non-empty rights) |
| F-7 | note | reachability | OwningRoot confinement is enforced on *delegation* only — no use-verb (`VSPACE_MAP_FRAME`, `INTERRUPT_BIND`, `IOPORT_ENABLE`, `IRQ_ACK`) checks that the caller's root IS the OwningRoot; anyone whose CSpace reaches the cap (e.g. via a handed-over interior CNode cap — see 24.7a F-2) can use it; claim caps carry `ALL` so the cross-root `REVOKE` check at `mod.rs:2418` is vacuous for them | `kernel/src/cap/space.rs:1884–1901` (gate is copy/mint/move/deposit only); `kernel/src/syscall/mod.rs:2418–2421` (owner!=caller needs REVOKE — always present on claim caps) |
| F-8 | note | profile gate | `configure_user_thread` registers ANY unprofiled bound `cspace_root` as `Minimal` — a CNode that is *interior* to a live CSpace becomes a registered root while remaining reachable from the parent → claims/deposits can target it (`dest_cnode_root_packed` returns it as itself) — "a domain is exactly one CSpace root" is not structural | `kernel/src/sched/scheduler.rs:2929–2944`; `kernel/src/cap/space.rs:1860–1877` |
| F-9 | note | corroboration | 24.7a F-5 stands and extends: claim-installed `VirtioDevice` handle is stamped `CapRights::ALL` (incl. `EXECUTE`) vs contract `R\|W\|G\|V`; additionally its `object_ref = packed_target \| CLAIM_HANDLE_TAG` makes it inert on every `SYS_VIRTIO_*` verb (index bounds reject) — the handle is decorative, the index-vs-tagged-encoding discipline is implicit | `kernel/src/cap/space.rs:810`, `:2168–2172`; `kernel/src/syscall/mod.rs:4134–4138` (`cap.object_ref as usize`) |
| F-10 | note | corroboration | 24.7a F-1/F-2 corroborated with extra legs: retype→IoMem gate correctly requires ownership of EVERY overlapping declared device (`space.rs:1689–1707` iterates all windows) but the produced cap is unbound → survives revoke, delegable anywhere (INV-DD-3/4); `dest_cnode_root_packed` interior→caller-root attribution confirmed at `space.rs:1860–1877` | as cited |

---

## 2. Finding details + exploit sketches + suggested pins

### F-1 (major) — IRQ line identity is truncated u16→u8 at bind/ack

**Chain:** `push_irq_source` accepts `LegacyIsaLine{line: u16}` with only capacity/dedup checks (`device_tree.rs:200–209`) — nothing bounds `line` to ≤255. A declared line of, e.g., 300 (plausible for ACPI GSI numbers on multi-IOAPIC systems) flows into the claim plan (`space.rs:2300–2304`) and is installed as a singleton `Interrupt` cap `object_ref = (300<<16)|300` (`:2157–2161`). `SYS_INTERRUPT_BIND` then does `let irq = irq as u8` (`mod.rs:2637`) — 300 becomes 44 — and calls `ioapic::configure_irq(44, …)`, arming the RTE for *line 44*, then records `bound.irq = 44`.

**Consequences:**
- The claimed device's real line (300) is never routed; line 44's hardware interrupts are delivered to *this domain's* notification via `trigger_hardware_interrupt(44)` (`mod.rs:5553`) — cross-device IRQ mis-wiring, violating INV-DD-6 (only declared sources may be delivered).
- If another domain legitimately claimed/bound line 44, both now alias the same RTE; dedup by the truncated value makes line-300's bind report "IRQ 44 is already bound" or silently shares the entry.
- `ioapic::configure_irq` computes `low_reg = IOREDTBL_BASE + 2 * irq` in `u8` (`ioapic.rs:43`) — for a minted singleton at line 255 (the SM grant range `0xFF0000` covers 0..255, `space.rs:1541`), `2*255` overflows `u8`: **kernel panic on debug builds** (overflow checks) / wraps to register index 14 on release — writes outside the RTE table entirely.
- `SYS_IRQ_ACK` repeats the truncation (`mod.rs:3916`) and — per F-2/24.7a F-7 — has no bound/ownership check at all, so a line-300 cap unmasks line 44 with no evidence the caller owns either.

**Exploit sketch:** author/register a device with `LegacyIsaLine{line: 300}`; init claims it into a driver domain; the domain binds the delivered singleton — the bind "succeeds" while arming line 44 and wedging it (F-2). The domain now receives IRQ deliveries intended for whatever owns line 44 (and denies them that line permanently).

**Suggested pins:**
- `r24_7b_irq_line_gt255_claim_installs_singleton_but_bind_truncates` — behavioral: claim a device with `line: 300`, assert the installed cap decodes to singleton 300 (`interrupt_singleton_line()` == Some(300)); abi-gate: `SYS_INTERRUPT_BIND`/`SYS_IRQ_ACK` arms must not contain `as u8` on the singleton result (or must range-check `irq > u8::MAX` first).
- `r24_7b_ioapic_register_index_no_u8_overflow` — abi-gate: `ioapic.rs` RTE index arithmetic must not be `u8` (e.g. assert absence of `2 * irq` on a u8 operand, or presence of a bounds check `irq < MAX_RTE`).

### F-2 (major) — `BOUND_INTERRUPTS` is write-once: no unbind, no death, no owner

**Chain:** `SYS_INTERRUPT_BIND` inserts `{irq, notification_cap.clone(), badge}` into `BOUND_INTERRUPTS` (`mod.rs:2656–2664`); the only removal path in the codebase is **none** — there is no unbind syscall and no teardown hook. `trigger_hardware_interrupt` reads the table and drops deliveries silently when the stored notification cap is dead (`with_notification_mut` → `cap_usable` fails, `:5563–5574`) — the entry stays.

**Consequences:**
- **Line wedge across re-claim:** domain claims device → binds its IRQ → claim revoked (anchor revoke) → re-claim by the same or a different domain delivers a fresh singleton cap → `SYS_INTERRUPT_BIND` hits `bound.irq == irq` → "already bound" → the device's IRQ can *never* be delivered again. The §4.4 re-claim lifecycle silently dies at the IRQ step — no claim error, no diagnostic — the cap is live, the line is dead. A pinned adversary can wedge every IRQ line it ever held.
- **Table exhaustion:** 16 slots, insert-only. Eight devices × 2 ISA lines claimed, bound, and revoked = permanent global IRQ-bind outage.
- **Notification-cap retention:** each zombie entry holds a cloned `Capability` — the notification object can't be fully reclaimed while reachable… (it is not registry-referenced through the cap — cap_usable fails post-free — but the entry persists as stale state).

**Exploit sketch:** a driver domain that knows it is being torn down (or simply a buggy one) binds every delivered IRQ line; every subsequent claim of those devices can never receive interrupts. With enough claimable lines, IRQ delivery is dead system-wide until reboot.

**Suggested pins:**
- `r24_7b_bound_irq_entry_survives_claim_revoke` — behavioral: claim → bind line L → revoke anchor (kill claim) → assert `BOUND_INTERRUPTS` still contains L and a re-claim's bind reports "already bound".
- `r24_7b_irq_bind_table_exhaustion_is_permanent` — behavioral: fill 16 slots (via the registry's pub surface), assert later binds fail even for lines whose owners are dead.
- `r24_7b_irq_unbind_path_exists` — abi-gate: assert the presence of an unbind path keyed on the binding's owner/claim (the fix direction).

### F-3 (major) — claim-installed IoMem windows: unmappable if len≠4096, mis-mapped if phys unaligned

**Chain (a) — shape:** `MmioWindow::new` validates `len>0` and no `phys+len` overflow only. The claim plan requires `len.is_power_of_two()` (`space.rs:2285`) — so a declared `len=4096`·n or `len=2048` window claims fine — but `SYS_VSPACE_MAP_FRAME` rejects any `frame_obj.size_bits() != 12` (`mod.rs:2417`). A claimed 8 KiB (`size_bits=13`) or 256 B (`size_bits=8`) IoMem cap is permanently unmappable: the claim *succeeds* (slot installed, bound, counted), the resource is unreachable, and re-claim is blocked while the record is Live — a claim that delivers a dead cap.

**Chain (b) — alignment:** nothing anywhere validates `phys` page-alignment (not `MmioWindow::new`, not the claim plan, not `map_page`). `map_page_no_flush` writes `pt.entries[idx] = phys.as_u64() | flags.bits()` (`vmm.rs:481`). For a declared phys like `0xFE80_0123`, hardware takes the PTE's address bits 12..51 — the low `0x123` bytes OR into the flag field — the mapped frame is `0xFE80_0000` (aligned *down*), so the domain reaches `phys&~0xFFF … phys&~0xFFF+0xFFF` — **up to 4095 bytes of undeclared physical memory before the declared window**, plus the flag bits are contaminated by `phys&0xFFF` (e.g. phys bit 4 could set WRITABLE-adjacent bits — actually those bits are the PTE flag positions, so low-order phys bits OR directly into page flags: `phys&0x001` → PRESENT already set; `phys&0x002` → sets WRITABLE even when the caller asked read-only!). An unaligned phys both widens the mapped range AND can elevate mapping permissions beyond the requested flags.

**Exploit sketch:** a declared MMIO window `[0xFE80_0100, +0x1000)` claims and maps → the domain touches `0xFE80_0000–0xFE80_00FF` — undeclared memory adjacent to the device — and a read-only map request of an unaligned cap yields a WRITABLE mapping when `phys&2 != 0`. Firmware tables are trusted-but-unvalidated input — the fail-closed check belongs at `MmioWindow::new`/claim time.

**Suggested pins:**
- `r24_7b_iomem_non_4k_window_claim_dead_cap` — behavioral: author a device with `len=0x2000`; claim succeeds; assert the installed IoMem cap is rejected by the map path (`size_bits != 12`).
- `r24_7b_iomem_unaligned_phys_maps_neighbor_page` — behavioral (or abi-gate): a `phys&0xFFF != 0` window must be rejected at `MmioWindow::new` or claim; a source pin asserting the PTE write masks/validates phys alignment.

### F-4 (minor) — resolved-cap liveness gap: metadata verbs read dead caps

`lookup_typed_cptr` (`helpers.rs:44–57`) → `lookup_cptr` → `lookup_cap` (`space.rs:5365`) checks `cap_usable(root)` — the *root* — then `lookup_slot_cap` returns the slot's cap with no `cap_usable`/`is_valid_at` on the resolved cap. Any cap whose edge died *after* the slot-sweep that would have cleared it still resolves for verbs that consume `cap_type`+`object_ref` directly: `SYS_INTERRUPT_BIND`, `SYS_IRQ_ACK`, `SYS_IOPORT_ENABLE` (which writes `allowed_io_ranges` into a TCB, `mod.rs:2559–2579`), `SYS_VIRTIO_*` (`object_ref as usize`).

`kill_claim_edges` (`space.rs:4514–4524`) explicitly manufactures such corpses — "the caps themselves are corpses after this … the sweeps collect them on their next pass" — but `orphan_sweep` (`:6763`) is object-level and never clears CNode slots, so a Phase-A corpse survives every drain until the *next* `CNODE_REVOKE`/destroy happens to re-run the slot sweep. Today no production path leaves a bound edge outside the anchor subtree (verified: every claim cap derives under the anchor at `:2107`, delegated copies derive under their source, virtio-bind caps are CDT roots but die with their domain's tree + sweep), so this is a latent/defense-in-depth gap — and the `:4510` comment asserting corpses "can never resolve" is *wrong* for these verbs, which is exactly how latent gaps age into exploits.

**Suggested pin:** `r24_7b_corpse_cap_cannot_bind_irq` — behavioral: kill a claim's edges via `kill_claim_edges` (or revoke-then-manually-reinsert a dead-edge cap through a test seam), assert `lookup_typed_cptr`-equivalent resolution + IRQ bind/ack fail on the corpse — i.e. the verbs must edge-check the resolved cap, not just the root.

### F-5 (minor) — `inventory::fill()` truncates silently; kernel-side claim set is larger than the published one

`fill()` stops at `INVENTORY_MAX_DEVICES=16` (`loader/inventory.rs:67`) and `INVENTORY_MAX_IRQ=2` (`:116`) with `break` — no error, no counter of dropped records, no flag on the page. `SYS_DEVICE_CLAIM` resolves against `claim_inventory_tree()` — the *device tree*, not the page — so a 17th claimable device remains claimable by id while invisible to init, contradicting `shared/inventory.rs:10–14`'s "the published set is exactly the records a claim target can name". For a 3-line device the page advertises `irq_count=2` → `resolve()`'s `device_window_len` under-sizes the claim window while the kernel installs all declared sources (`space.rs:2300–2304` iterates the tree) → the third Interrupt cap lands beyond the DDENV-advertised window — real bound caps init never corroborated.

**Suggested pin:** `r24_7b_inventory_fill_truncation_is_silent` — behavioral: author a tree with 17 devices / a 3-ISA-line device; assert fill() signals overflow (today: assert the page diverges from `tree.devices().count()` — the test documents the bug until fill becomes fail-closed).

### F-6 (minor) — `SYS_VIRTIO_BIND` self-provisions without the §2.4 SystemManager gate

The arm (`mod.rs:4452–4486`) requires only a caller-writable dest CNode cap; `bind_virtio_to_cnode_slot` (`space.rs:1991–2057`) checks `claim_state`/`bindings` for *mutual exclusion* with claims but never the caller's `root_profile`. `mint_device_capability` (`handoff.rs:198–221`) authorizes solely on `entry.active && !handed_off && non-empty rights`. A Minimal driver domain can therefore grab any unclaimed handoff-listed virtio device first-come-first-served, producing a real ownership record + bound cap — the same authority `SYS_DEVICE_CLAIM` reserves to SystemManager-profile callers at `:2210`. Contract row 47's "claim-equivalent" plausibly sanctions the bookkeeping; the *caller-gate* asymmetry is the flag — if §2.4's "init's provisioning verb" is meant to cover all device issuance, this is a bypass.

**Suggested pin:** `r24_7b_virtio_bind_requires_sm_profile` — behavioral: bind from a Minimal root must fail if the §2.4 gate is meant to apply (today it succeeds — the pin documents the gap pending a contract ruling).

### Notes

- **F-7:** delegation gates bound *delegation*, not *use* — `VSPACE_MAP_FRAME`'s cross-root check (`mod.rs:2418`) requires `REVOKE` on the cap — claim caps carry `ALL` — so any CSpace that reaches a claim cap can map/bind it. Combined with 24.7a F-2 (foreign interior CNode resolution), reachability ≠ OwningRoot.
- **F-8:** `configure_user_thread` (`scheduler.rs:2929–2944`) makes *any* CNode a `Minimal` root the moment a TCB binds it — the node keeps its position inside the parent CSpace. Intended spawn mechanism, but "root" is a registry fact, not a tree position; `dest_cnode_root_packed` resolves it as itself, so claims can target a subtree of another domain's CSpace.
- **F-9:** corroborates 24.7a F-5 (handle `ALL` incl. `EXECUTE`) + adds: claim handle `object_ref = packed_target|CLAIM_HANDLE_TAG` is structurally incapable of driving `SYS_VIRTIO_*` verbs — the "pure handle" is inert by encoding accident rather than by a typed distinction (a bind-minted cap's raw index does drive them).
- **F-10:** corroborates 24.7a F-1/F-2 with added detail: the retype gate requires ownership of *every* overlapping declared device (correct direction — `space.rs:1689–1707`); `dest_cnode_root_packed` interior→caller-root confirmed for COPY/MINT/MOVE/IPC deposit (call sites `:1913`, `:1956`, `:4243`, `:4636–4650`).

---

## 3. Attacks killed (evidence)

| Candidate | Killed by |
|---|---|
| Claim-generation reuse / wrap / forced reset | `next_claim_gen` monotonic `checked_add` → `None` on exhaustion (`ownership.rs:589–614`); `reset_ownership` reachable only from `broker_init` (`wiring.rs:451`) once at boot — no replay |
| Stale-gen cap regains effect after re-claim | records + bindings are gen-exact; `is_valid_at(node, gen)` (`cdt.rs:204`); `mark_claim_active`/`resolve_swept_claims` require live-gen match (`space.rs:4494`, `ownership.rs:706+`) |
| Recycled-slot profile inheritance | `root_profile` is gen-exact (`space.rs:2065–2071`); `register_root_profile` overwrites same-id records (dead gen evicted); slot gens bump `checked_add` → `GEN_RETIRED` on exhaustion |
| Mint widening a bound Interrupt singleton | `mint()` requires ordered **and contained** sub-range for Interrupt/IoPort (`capability.rs:449–491`) — singleton mints only the same line |
| Corpse-cap derivation (dead parent → live child) | `derive_cdt_node` is gen-exact on the parent (`space.rs:1078–1084`); IPC deposit re-checks `is_valid_at` under the CDT lock (`:4706`) |
| Bound caps laundered out of the anchor subtree (COPY/MINT/MOVE/IPC) | derived edges are children of the source edge — always inside the anchor subtree; `delegation_binding_gate` requires `owner_of(device) == dest_root_packed` on all four channels (`:1890–1901`, call sites above) |
| Authority cap delegated by any channel | rejected in `resolve_source_grantable` (`:1829–1848`), `mint` early-reject, `move_cap_between_slots` (`:4233`), IPC deposit (`:4628`); funnel pins `R|W` (`:1223`) |
| `SYS_DEVICE_CLAIM` TOCTOU (lifecycle vs target resolution) | the whole claim runs under one `CAP_SPACE` hold (`mod.rs:4910`); all claim tables are leaf-mutexed under it |
| Destroy-trigger race: `live_claims_of` vs sweep | pre-kill + tree removal + sweep all inside `reclaim_pass`'s single guard (`space.rs:5847–6066`); claim caps can't survive the same hold that frees the root |
| `Indeterminate → Revoked` without containment | `complete_indeterminate_revoke` requires `claim_containment_confirmed` (no live claim-bound `DmaDomain`, `:4542–4548`); recheck on `free_dma_domain` only (`:4558–4568`) |
| `Bound → Active` on unintended verbs | `note_bound_cap_use` fires only post-commit on VSPACE_MAP_FRAME / INTERRUPT_BIND / `dma_domain_map` success paths (`mod.rs:2493`, `:2679`; `space.rs:2966`) |
| CNODE_DELETE wedging bindings | no delete syscall exists — caps die only via `CNODE_REVOKE`/`destroy_cspace`, which always run the sweep + `note_swept_cap` unbind |
| Slot-overwrite leaking a bound cap | every `insert_cap_slot`/`cnode.insert` caller checks `destination_slot_is_empty`/`get().is_some()` first; the funnel's `debug_assert!(replaced.is_none())` is the only backstop and no unchecked path exists (`:1208–1230`) |
| IPC deposit laundering (cross-CSpace bound caps) | derived edges are children of the *sender's* bound edge → die with the sender's claim; `receiver_root` gen-exact; all-or-nothing rollback (`space.rs:4577–4809`) |
| Inventory `resolve()` selector collision / count smuggling | `(namespace, record_id)` first-match join + `(class, class_tag)` expected-check, counts clamped to array bounds (`shared/inventory.rs:195–232`) |
| DDENV corroborate() partial writes / sentinel confusion | `corroborate` clears the entry then writes the full record (`ddenv.rs:218–273`), called before the spawned thread starts; `DDENV_SLOT_NONE=0xFFFF` never aliases a radix-12 slot |
| Authority-claim entries carrying device resources | ns-2 plan is exactly one `Authority` slot (`space.rs:2279–2280`); resolve requires `class==DDENV_CLASS_AUTHORITY && class_tag==grant_class` |
| `SYS_VIRTIO_BIND` / claim overlap | `claim_state(device)` non-empty → reject, any bindings → "already bound elsewhere"; mint-once latch is last (`space.rs:2037–2055`); claim↔bind exclusivity pinned both directions (24.6a) |
| Claim-installed handle used as `SYS_VIRTIO_*` index | `CLAIM_HANDLE_TAG` (`1<<48`) makes `object_ref as usize` reject — fails closed (`space.rs:810`; `mod.rs:4134`) |
| `test_install_authority_cap` reaching production | `#[cfg(test)]` only (`space.rs:2562`) |

---

## 4. Bottom line for the GLM-5.3 pass

The claim pipeline's *core* (generation discipline, anchor subtree, binding carrier, lifecycle tombstones, containment, gates on all four delegation channels) survives an adversarial re-read — the killed list above is the evidence. The soundness debt is concentrated in the **IRQ resource surface** (`F-1`/`F-2`/`F-4`: u16→u8 truncation, an immortal 16-entry bind registry with no owner/death coupling, and no resolved-cap liveness check on the metadata verbs) and the **IoMem window shape** (`F-3`: unmappable + mis-mappable declared windows). `F-5`/`F-6` are publication/authorization asymmetries worth a contract ruling. Recommended pin names for the r01a-host suite are inline per finding; the kernel changes themselves are out of scope for this read-only lane.
