# REVIEW-EXTERNAL — Phase 24 step 24.7a: code-vs-contract fidelity audit (R0.8)

- **Date:** 2026-09-19
- **Audited tree:** `hoplite/parion-f1e092d0` merge head `a7b6c1af773267d1f2e6da449bb2cef7f9024b0c` ("Merge p24/d2-hostpins: 24.6a adversarial host pins")
- **Audit lane:** read-only review lane (branch `p24/g-review-fidelity`).
- **Provenance:** this is a **Devin-produced internal audit** prepared as an input to the named external reviewer (GLM-5.3)'s fidelity pass. It is not a substitute for, and does not claim, external provenance.
- **Method:** line-by-line contract-vs-code read of every R0.8 contract clause listed in the step brief, with file:line evidence for each enforcement site. `cargo check -p veridian-kernel --target x86_64-unknown-none` passes on the default profile and with `--features r02b-i1-logical-topology`. No r01a-host runs were needed for the findings below; the r24_* host-test files exist as the ledger claims (see §6).

## Verdict

**FIDELITY: DEVIATION — 5 deviations (4 major, 1 minor), 3 notes. Everything else audited is CONFORMANT.**

The R0.8 claim machinery itself (decode, profile gate, atomic install, lifecycle, authority model, inventory/DDENV publication, ABI surface) is conformant line-by-line. The deviations are:

1. **Two confinement holes in the delegation gates** — retype-produced IoMem caps carry no `(DeviceId, generation)` binding at all, and a foreign *interior* CNode destination resolves to the caller's root — both breach INV-DD-3 on reachable paths, and the former also breaches INV-DD-4 (stale caps survive claim revocation).
2. **One unimplemented contract channel** — DDENV is never delivered via initial `RDI` (it is hardwired 0); only the `SYS_THREAD_ARG0` read-back door exists.
3. **One integration regression** — the authored inventory declares the exact physical ranges init/console reach via legacy foreign untypeds, so the contract's own feature profile (`r02b-i1-logical-topology`, required by the 24.6b evidence fixture) stalls init's boot self-tests before any driver domain spawns.
4. **One rights-stamp mismatch** — the claim-installed `VirtioDevice` handle is minted `ALL` (includes `EXECUTE`) where §4 row 13 fixes `R|W|G|V`.

---

## 1. Findings

| # | Severity | Contract citation | Verdict | Code citation |
|---|---|---|---|---|
| F-1 | **major** | R0.8 §1.1 ("every cap covering a device resource … carries an implicit `(DeviceId, claim_generation)` binding"), §1.4, §4.4; INV-DD-3, INV-DD-4; ADR-0011 | DEVIATION | `kernel/src/cap/space.rs:1679–1707` (declared-window gate), `:1793–1807` (cap installed via `insert_cap_slot` → fresh CDT-root edge, **no `bind_cap`**), `:1890–1891` (gate treats unbound as non-device) |
| F-2 | **major** | R0.8 §1.4 ("copies only into the CSpace of its owning root"), INV-DD-3, §9 kernel-enforced column | DEVIATION | `kernel/src/cap/space.rs:1860–1877` (`dest_cnode_root_packed`: interior → caller's root), call sites `:1913` (COPY), `:1956` (MINT), `:4243` (MOVE) |
| F-3 | **major** | R0.8 §3 (doc lines 246–249: "delivers its address via the existing entry-register convention (initial `RDI` …)") | DEVIATION | `kernel/src/sched/scheduler.rs:2914–2920` (`new_user_thread(…, 0, 0)` — rdi/rsi hardwired), `kernel/src/sched/tcb.rs:174–183` (`CpuContext::new_user` zeroes rdi), `kernel/src/syscall/mod.rs:1759–1763` (`SYS_THREAD_ARG0` is the only door) |
| F-4 | **major** | R0.8 §1.3 row-3 consequence + §9 SystemManager-policy obligations; PLAN-PHASE24 24.5a/24.6b intent | DEVIATION | `kernel/src/platform/wiring.rs:140–148` (reserved-page device id=2 declared over the slot-20 untyped's range), `:126–136` (framebuffer device id=1), `init/src/main.rs:3328` (`SYS_RETYPE(20→IoMem)` inside `validate_iomem`), `:2318–2321` (failure → `loop { yield_now() }`), `init/src/main.rs:4653` (console-srv framebuffer retypes) |
| F-5 | minor | R0_E1 §4 row 13 (`VirtioDevice` rights "`R|W|G|V` (fixed at bind)") | DEVIATION | `kernel/src/cap/space.rs:2168–2172` (`ClaimSlot::DeviceHandle` stamped `CapRights::ALL`, incl. `EXECUTE`); cf. correct `R|W|G|V` at `kernel/src/syscall/mod.rs:4452–4486` |
| F-6 | note | PLAN-PHASE24 ledger hygiene | NOTE | `PLAN-PHASE24.md:94–108` — rows 24.0–24.4 duplicated (first block mojibake-damaged `â†’`, second clean `→`); ledger rows labelled 24.5b/24.5c carry each other's summaries vs the Steps table (Steps: 5b=lifecycle lane B, 5c=authority lane C; Ledger: 5b=authority, 5c=lifecycle) |
| F-7 | note | R0_E1 row 36 | NOTE (conformant) | `kernel/src/syscall/mod.rs:3889–3918` — `SYS_IRQ_ACK` unmasks the IRQ without checking it is currently bound; contract requires only singleton + Interrupt+READ, so conformant — flagged for completeness |
| F-8 | note | R0.8 §2.4 (OwningRoot resolution) | NOTE (conformant) | `kernel/src/sched/scheduler.rs:2929–2944` — `Minimal` registration happens only on `SYS_TCB_CONFIGURE`; `create_managed_user_thread` (`scheduler.rs:1698`) binds a CSpace root without registering a profile → claims into such roots fail closed. Driver domains use TCB_CONFIGURE, so intended path covered |

### F-1 detail — retype-produced IoMem caps escape the binding discipline

`SYS_RETYPE → IoMem` correctly gates *creation* on live ownership (row 3): `space.rs:1690–1707` rejects the retype when a declared window overlaps and the caller root is not `is_owned_by` under the live generation. But the produced cap is installed by `insert_cap_slot` (`:1807`), which stamps a fresh **CDT-root** edge (`ensure_root_cdt_node`, `:1064`) and is never `bind_cap`'d — unlike claim-installed caps (`:2426–2461`).

Consequences:

- **INV-DD-3:** `delegation_binding_gate` (`:1890`) returns `Ok(None)` for unbound caps → the OwningRoot can COPY/MINT/MOVE it into any root, or IPC-deposit it into any CSpace, with no gate applied.
- **INV-DD-4 / §4.4:** the cap is not a CDT child of the claim anchor and carries no generation, so `CNODE_REVOKE(anchor)` does not reach it and `resolve_swept_claims`/`kill_claim_edges` never see it → the device MMIO stays mappable after the claim is revoked, and survives into a successor generation (re-claim grants a new owner while the old cap remains live).

Reachable by any registered root that both owns a declared-window device under a live claim *and* holds a foreign untyped over that window — today only init (slots 20/21), which is exactly the actor §9's kernel-enforced column says must not be able to violate confinement.

### F-2 detail — foreign interior CNode resolves to caller's root

`dest_cnode_root_packed` (`:1860–1877`) resolves a destination CNode to "itself if registered root, else the caller's root". When the destination is a **non-root CNode object physically inside a different domain's CSpace** (a cap the target domain minted and handed over — CNode caps are delegable and IPC-depositable), the gate attributes the destination to the caller's root. If the caller is the OwningRoot, COPY/MINT/MOVE of a bound device-resource cap into that foreign interior CNode passes — the foreign domain can then address the cap through its own root. Row 7/21/22's "only into the CSpace of its owning root" is violated. Reachable but requires the receiving domain to expose an interior-CNode cap to the owner.

### F-3 detail — DDENV address never reaches initial RDI

R0.8 §3 specifies the DDENV address is delivered "via the existing entry-register convention (initial `RDI` …)". `configure_user_thread` builds the entry frame with `new_user_thread(kernel_stack_top, entry, user_stack_top, 0, 0)` — rdi/rsi hardwired to 0 — and `tcb.user_arg0` (set by `SYS_TCB_CREATE` RSI) is never written into the frame. A domain that reads initial RDI per contract sees 0. In-tree consumers (`vmm_smoke`, `tcg_driver`) use the `SYS_THREAD_ARG0` read-back door and are unaffected; the deviation is that the contract-named channel does not exist.

### F-4 detail — gated profile stalls init before any domain spawns

`author_declared_resources` (`wiring.rs:140–148`) unconditionally declares reserved-page device id=2 with MMIO window `(reserved_page, 0x1000)` — deliberately "the same source" as init's slot-20 foreign untyped (`main.rs:648–655`). Device id=1 declares the framebuffer extent (slot 21) when bootinfo carries one. Under `r02b-i1-logical-topology` these records make `claim_inventory_tree()` non-empty, so the row-3 gate fires on every IoMem retype over them:

- `init::validate_iomem` step 3 (`main.rs:3328`) retypes slot 20 → IoMem with no claim held → `u64::MAX` → `main.rs:2318` enters `loop { yield_now() }` → init stalls permanently before the `DRIVER_DOMAINS` spawn section (`main.rs:2665`). The claim→DDENV→driver path can never run.
- The console server retypes the framebuffer untyped (`main.rs:4653`) with no claim → same fail-closed stall.

Each kernel site is contract-conformant in isolation; the deviation is that the SystemManager's own foreign-untyped consumers were never migrated to claim-first (or excluded from authored records), so the only profile in which the contract is active — the one PLAN-PHASE24 24.6b mandates for TCG evidence — cannot complete a boot. Default-profile builds (feature off) are unaffected.

### F-5 detail — claim-installed VirtioDevice handle rights

§4 row 13 fixes `VirtioDevice` rights at `R|W|G|V`. `SYS_VIRTIO_BIND` mints correctly (`mod.rs:4466`, fixed `READ|WRITE|GRANT|REVOKE`), but the claim-installed handle (`ClaimSlot::DeviceHandle`, `space.rs:2168–2172`) is stamped `CapRights::ALL` — adding `EXECUTE`. The insert funnel (`space.rs:1212–1216`) polices EXECUTE only for Vm-family/`DmaDomain`/`Authority`, so it installs unfiltered. No verb consumes EXECUTE on a device handle; this is a rights-hygiene deviation against a "fixed at bind" row.

---

## 2. INV-DD invariants (`R0_8_DRIVER_DOMAINS.md` §8, lines 468–485)

| ID | Verdict | Enforcing code site(s) |
|---|---|---|
| INV-DD-1 | CONFORMANT | Creation gates: claim install `space.rs:2278–2309`; VIRTIO_BIND `space.rs:2020–2056`; retype gate `space.rs:1690–1707`. (Binding completeness: see F-1.) |
| INV-DD-2 | CONFORMANT | `ownership.rs:251–266` — `grant()` rejects when ANY record exists; claim matrix `space.rs:2234–2241` maps Live→`CLAIMED`, Indeterminate→`INDETERMINATE`, Failed→`FAILED`. |
| INV-DD-3 | **DEVIATION** | Gates exist and are correct on the covered paths: COPY `space.rs:1913`, MINT `:1956`, MOVE `:4243`, IPC deposit `:4636–4650` (receiver-root packed at `:4869–4877`; deposit errors fail closed at `mod.rs:3007–3016` and reply paths). **Gaps:** F-1 (unbound retype-produced caps) + F-2 (foreign interior CNode dest). |
| INV-DD-4 | **DEVIATION** | Bound caps are `(cdt_node, cdt_gen)`→`(device, gen)`-exact (`ownership.rs` `DeviceBindingTable`), generation-exact owner checks `space.rs:1894–1899`; stale edges die via `kill_claim_edges` `:4514–4524` / CDT subtree sweep. **Gap:** F-1 — unbound retype-produced caps carry no generation and survive revocation. |
| INV-DD-5 | CONFORMANT | Single `CAP_SPACE` hold; preflight before mutation `space.rs:2312–2366`; install failure → `revoke_cap_in_slot(anchor)` cascade `:2421–2424`; publication unwind (unbind → release ownership → anchor revoke) `:2445–2461`. |
| INV-DD-6 | CONFORMANT | Claim installs one singleton per declared ISA source only (`space.rs:2300–2304`, MSI sources skipped per §5 deferral); singleton encoding `(line<<16)|line` `:2153–2162`; bind/ack multi-line reject `mod.rs:2631`, `:3910`. `deliver_irq`-side: the bound Notification receives only lines for which a cap exists — declared-source-only by construction. |
| INV-DD-7 | CONFORMANT | `device_tree.rs` `register_device` enforces global MMIO non-overlap + DMA-scope containment/non-overlap (fail-closed); claim installs exact record windows (`space.rs:2283–2298`). |
| INV-DD-8 | CONFORMANT | `resolve_swept_claims` `space.rs:4485–4506`: Phase A `kill_claim_edges` then Phase B release only when bindings empty **and** `claim_containment_confirmed` (`:4542–4548` — no live claim-bound `DmaDomain`); unconfirmed → `mark_claim_indeterminate`. `recheck_indeterminate_claim` (`:4558–4568`, driven by `free_dma_domain` `:7426–7431`) can only complete to `Revoked` (record removal) — indeterminate never restores authority. R-19-3 quiesce/drain machinery pre-existing (`space.rs:401–475`). |
| INV-DD-9 | CONFORMANT | `mark_failed` (`ownership.rs:301`) matches any state, no exit path; claim maps Failed→`SYS_ERR_DEVICE_FAILED` (`space.rs:2236`); `complete_indeterminate` excludes Failed records (`ownership.rs:315–330`). |
| INV-DD-10 | CONFORMANT | `CapType::Authority=18` `capability.rs:243`; rights fixed `R|W` at the insert funnel `space.rs:1220–1224`; non-retypeable (absent from `parse_cap_type` `helpers.rs:59–80` + retype catch-all); `mint()` rejects `capability.rs:449–452`; COPY/MINT reject `space.rs:1844`; MOVE reject `:4233`; IPC deposit reject `:4628`; claim is the only production issuance site (`install_claim_slot` `:2099–2175`); `test_install_authority_cap` is `#[cfg(test)]`-only (`:2562–2586`). |
| INV-DD-11 | CONFORMANT | Inventory page mapped read-only (`PRESENT|USER`, no WRITABLE) at `INVENTORY_MAP_VADDR` in `loader/inventory.rs:21–46`, published only into init's VSpace (sole `spawn_user_process` call `main.rs:1111`), `INVT` v1 versioned; DDENV `DDEV` v1 mapped read-only per-domain (`init/src/loader.rs:1098–1121`, flags=0), layout const-asserted. |
| INV-DD-12 | CONFORMANT | Gate fires only on declared-window overlap (`space.rs:1695–1706`); undeclared foreign ranges unaffected. |
| INV-DD-13 | CONFORMANT | `space.rs:2234–2241` — Live/Indeterminate/Failed all reject; re-claim only by record absence (`Revoked`) → `allocate_claim_generation` (`ownership.rs:610–614`, starts 1, `checked_add`, never reuses). |
| INV-DD-14 | CONFORMANT | Only `SYS_DEVICE_CLAIM`=70 added; 71–79 reserved → `u64::MAX` (`mod.rs:4875–4883`, `:4926–4929`); inventory/DDENV are mapped pages, no query syscall. |

## 3. ABI rows (`R0_E1_RING3_ABI_CONTRACT.md`)

| Row | Item | Verdict | Evidence |
|---|---|---|---|
| §3.7 block 70–79 | `SYS_DEVICE_CLAIM` decode + reserved rejection | CONFORMANT | Dispatch arm `mod.rs:4884–4925`: R9/R12–R15 must be 0 → `SYS_ERR_CLAIM_INVALID`; packed-RDI decode `space.rs:859–892` (bits 55:48 nonzero → `Invalid`; ns0 PCI-BDF field validation; ns1 platform; ns2 authority); access>1 → `Invalid` `space.rs:2204`; SystemManager-profile gate `:2210–2215`; success `RAX=0`+`RDX=generation` `mod.rs:4910–4925`; target must be a registered root `space.rs:2257–2266`. |
| §2 error band | `SYS_ERR_DEVICE_*`/`CLAIM_INVALID` = `u64::MAX-11..15` | CONFORMANT | `kernel/src/syscall/abi.rs:202–212`; twins identical `shared/src/syscall_abi.rs:312–322`; `ClaimError::as_return_code` `space.rs:753–763`. |
| §4 | `CapType::Authority` = 18 | CONFORMANT | `capability.rs:243`; twin `shared/src/syscall_abi.rs:431`; grant classes 1/2/3 `:436–440`; rights `R|W` funnel `space.rs:1220–1224`; non-delegable on all channels incl. IPC deposit (see INV-DD-10 row). |
| §4 row 13 | `VirtioDevice` `R|W|G|V` fixed | **DEVIATION** | See F-5. |
| row 1 | `SYS_SEND` ownership gate | CONFORMANT | `deposit_ipc_caps_transactional` `space.rs:4577–4807`; device-resource deposit only when `owner_of == (bound_gen, receiver_root)` `:4636–4650`; `Authority` rejected `:4628`; fail-closed before commit `mod.rs:3007–3016`. |
| row 3 | `SYS_RETYPE`→IoMem declared-window gate | CONFORMANT (gate) / see F-1 | `space.rs:1690–1707`; produced cap unbound (F-1). |
| row 7 | `SYS_CNODE_COPY` gate | CONFORMANT (with F-2 caveat) | `mod.rs:694–726` → `space.rs:1903–1931`+; Authority reject `:1844`; binding gate `:1913`; child rebinds before install `:1927–1931`. |
| row 21 | `SYS_CNODE_MINT` gate | CONFORMANT (with F-2 caveat) | `mod.rs:1816`; `space.rs:1956` gate; rights masked by source. |
| row 22 | `SYS_CNODE_MOVE` gate | CONFORMANT (with F-2 caveat) | `mod.rs:1855`; `space.rs:4210–4268` — Authority reject `:4233` (MOVE skips GRANT); gate `:4243`. |
| row 32 | `SYS_INTERRUPT_BIND` singleton | CONFORMANT | `mod.rs:2601–2690`; `interrupt_singleton_line()` check `:2631` (`capability.rs:504–508`); `note_bound_cap_use` on success `:2679–2682`. |
| row 33 | `SYS_CALL` gate | CONFORMANT | Same deposit path as row 1 (`ipc_deposit_and_commit` `mod.rs:2873`); `Deposit` → `u64::MAX` `:3007–3016`. |
| row 34 | `SYS_REPLY_RECV` gate | CONFORMANT | Reply deposit into caller root via `deposit_root=None` (peer's `cspace_root` in-hold) `space.rs:4837+`; next-client caps into `Some(server_root)` `mod.rs:3537` — both roots correct per contract. |
| row 36 | `SYS_IRQ_ACK` singleton | CONFORMANT | `mod.rs:3889–3918`; singleton check `:3910`. (F-7: no bound-check — not contract-required.) |
| row 47 | `SYS_VIRTIO_BIND` claim-equivalent | CONFORMANT | `mod.rs:4452–4486`: fixed `R|W|G|V`, `bind_virtio_to_cnode_slot` `space.rs:2020–2056` — `claim_state` non-empty → reject (both directions incl. claim↔bind mutual exclusion), fresh generation + `grant_ownership` + `bind_cap` + unwind; mint-once latch kept. |
| row 50 | `SYS_VM_CREATE` authority re-point | CONFORMANT | `mod.rs:4489–4546` → `lookup_vm_authority` `space.rs:2532–2552` (Authority+`VM_HOSTING`+WRITE+valid CDT); `AuthorityConsumed` one-live-Vm per grant identity `:2620–2628`; Vm derives CDT-child of authority `:2664–2678`. |
| row 60 | `SYS_DMA_DOMAIN_CREATE` authority re-point | CONFORMANT | `lookup_dma_creation_authority` `space.rs:2704–2727` (Authority `DEVICE_DMA`\|`VM_HOSTING`, or Vm cap, each +WRITE+valid CDT); `dma_domain_create` copies `claim_binding` `:2762–2768`. |
| §2/§9 reserved | 67–69 → `SYS_ERR_DMA_UNSUPPORTED`; 71–79 reserved | CONFORMANT | `mod.rs:4875–4883`; unknown-syscall arm `:4926–4929`. |

## 4. ADR-0011 (RATIFICADO)

| Clause | Verdict | Evidence |
|---|---|---|
| `SYS_DEVICE_CLAIM`=70; RDI packed ns\|id; RSI dest CNode; RDX window base; R10 access; R8 caller-root anchor slot | CONFORMANT | `mod.rs:4884–4925`; `space.rs:859–892`, `:2189+`. |
| `RAX=0`+`RDX=generation`; typed `SYS_ERR_DEVICE_*` MAX-11..15 | CONFORMANT | `mod.rs:4910–4925`; `abi.rs:202–212`. |
| Whole set minted as CDT children of the `BROKER_FACING` anchor; `CNODE_REVOKE(anchor)` is the release path | CONFORMANT | Anchor `space.rs:2376–2394` (`Authority`/`RW`/`BrokerFacing`, caller-root `anchor_slot`); `insert_derived_cap` `:2095–2112` parents every window cap to the anchor; sweep → `resolve_swept_claims` `:4298–4433`, `:4485–4506`. |
| `Authority`=18, u8 grant class, fixed `R|W`, non-retypeable, mint-once, generation-exact, non-delegable | CONFORMANT | See INV-DD-10 row. |
| Rows 50/60 re-pointed; `VirtioDevice` pure handle | CONFORMANT | `space.rs:2532–2552`, `:2704–2727`; tagged path deleted (`VM_AUTHORITY_TAG` absent from tree). |
| C1 fix (F-23-01): IPC deposit covered by the same gate, fail-closed pre-commit | CONFORMANT | `space.rs:4577–4807`; `mod.rs:3007–3016`. |
| "Claims entregam autoridade, nunca domínios" (DEVICE_DMA authority, not domain) | CONFORMANT | `space.rs:2305–2307` — `ClaimSlot::Authority(DeviceDma)`; domain creation stays with the domain (`SYS_DMA_DOMAIN_CREATE`). |

## 5. PLAN-PHASE24 ledger verification

| Ledger step | Claim vs code | Verdict |
|---|---|---|
| 24.1 | `MmioWindow`/`DeviceResources`/`AuthorityRecord` + `register_device` fail-closed authoring (`device_tree.rs`); `owns(DeviceId,gen)→OwningRoot` table under `CAP_SPACE` (`ownership.rs`); authored TCG/fb/reserved-page/VM_HOSTING records (`wiring.rs:103–158`) | CONFORMANT — but see F-4: declaring the slot-20/21 ranges regresses init's own paths |
| 24.2 | Authority type + twins + non-delegable all channels | CONFORMANT |
| 24.3 | Dispatch + atomic install + SystemManager gate + inventory accessor + lifecycle matrix + anchor cascade | CONFORMANT — all claims verified at `mod.rs:4884–4925`, `space.rs:2189–2464` |
| 24.4 | Gates wired (RETYPE/COPY/MINT/MOVE/IPC deposit/singletons/VIRTIO_BIND) | CONFORMANT with F-1/F-2 gaps |
| 24.5a | DDENV + inventory + init integration; `configure_user_thread` Minimal registration; per-request claims; RO DDENV; `arg0=DDENV_MAP_VADDR` | CONFORMANT except the Steps-table's "initial-RDI delivery" claim — see F-3 |
| 24.5b | authority consumption re-point (VM_CREATE/DMA_DOMAIN_CREATE; `AuthorityConsumed`; `test_install_authority_cap`) | CONFORMANT (row carries 5c's number — see F-6) |
| 24.5c | lifecycle coupling (Bound→Active edges; sweep unbind; anchor-death kill; indeterminate/complete; `recheck_indeterminate_claim`) | CONFORMANT (row carries 5b's number — see F-6) |
| 24.5e | libveridian wrapper coverage incl. `device_claim`/`device_claim_target`, `Authority=18` parity | CONFORMANT (`libveridian/src/syscalls.rs:660–715`; spot-checked wrapped verbs exist) |
| 24.6a | 26 adversarial r24_6a tests | CONFORMANT — `kernel/tests/r01a-host/src/r24_6a.rs` exists (1620 lines); r24_2/3/4/5b/5c + abi_gates present |
| 24.6b | TCG QEMU fixture | NOT RUN — no ledger row; and per F-4 the fixture profile stalls at init before the demo path. Flag to whoever runs the integration. |

## 6. Required checks — explicit list from the step brief

- `SYS_DEVICE_CLAIM` packed-RDI decode + reserved-bits rejection — CONFORMANT (`mod.rs:4884–4925`, `space.rs:859–892`).
- SystemManager root-profile gate — CONFORMANT (`space.rs:2210–2215`; `root_profile` generation-exact `:2065–2093`; registered at root creation `:1473` and `Minimal` at configure `scheduler.rs:2929–2944`).
- Atomic install + unwind — CONFORMANT (`space.rs:2312–2461`).
- Claim generation monotonicity — CONFORMANT (`ownership.rs:610–614`).
- `Authority` non-retypeable/non-delegable on ALL channels incl. IPC deposit — CONFORMANT (INV-DD-10 row).
- Ownership gates on RETYPE/COPY/MINT/MOVE/INTERRUPT_BIND/IRQ_ACK/VIRTIO_BIND — CONFORMANT except F-1/F-2.
- DDENV `corroborate()` order + sentinels — CONFORMANT (`shared/src/ddenv.rs:218–273`; §2.2 window order; `DDENV_SLOT_NONE=0xFFFF`; authority-only entries carry only the grant cap).
- Inventory fail-closed `resolve()` — CONFORMANT (`shared/src/inventory.rs:195–232`).
- Lifecycle Bound→Active→Revoked/Indeterminate edges — CONFORMANT (`space.rs:2964–2968` map-commits mark Active; `mod.rs:2493–2496`, `:2679–2682` `note_bound_cap_use`; revoke path `:4298–4568`).
- `AuthorityConsumed` one-live-Vm enforcement — CONFORMANT (`space.rs:2620–2628`).

## 7. Scope notes

- No code was modified; the only repo writes are this report and the 24.7a ledger row.
- Host test suites were not re-run (optional for this lane); compile verification only. All findings are static-evidence findings; F-4's stall is additionally derivable from the code paths cited.
- The retype gate only exists under `r02b-i1-logical-topology`; under the default profile `claim_inventory_tree()` returns `None` and every claim resolves `DEVICE_UNKNOWN` — fail-closed by design (documented in the ledger's feature ruling).
