# DIAG-PM-REGISTER — the tcg-gate-r1 residual resolved: pm never registered because its self-minted caps were rights-crippled, not because TCG was slow

**Lane:** `diag/pm-register` off `hoplite/parion-f1e092d0` (base `0f4cfe4d`, post-audit-door-2). Evidence lane — the question was TCG-depth slowness vs a post-claim wedge, inseparable on the wire because pm's prints divert to the UART held ring the moment the console claims COM1 (`kernel/src/serial.rs` `uart_claim_poll`; `[uart] claimed by` marks the diversion point). Method: boot the smoke profile with the claim gate unarmed (one-line early `return` in `uart_claim_poll`, diagnostic build only — never committed) so pm's masked prints reach the wire.

**Verdict:** **wedge, two defects — both fixed, verified on the wire.** pm was never TCG-slow; it was executing a tight denied syscall loop whose diagnostic prints were held-ring masked. Post-fix unclaimed TCG run: `[SPAWN] door thread armed` → `[SPAWN] registered as pm`, then `ps` answers over the door (evidence log `diag-pm-fixed` run; see sidecar).

## What the held ring was hiding (pre-fix wire, unclaimed diagnostic build)

```
[SPAWN] delegation pack mapped (frames+seeds)
[SPAWN] door thread armed
[SYSCALL] SYS_CALL: capability missing GRANT right for IPC transfer   ×64 (OP_REGISTER retries)
[SPAWN] registry register failed; serving unregistered
[SYSCALL] SYS_RETYPE: TCB retype expects size_bits=11
[SYSCALL] SYS_RECV: capability rights check failed                    ×10,290,784
```

pm armed its door, failed all 64 OP_REGISTER attempts, dropped into the serve loop, and spun on a permanently-refused `SYS_RECV` — one kernel diagnostic per iteration, all swallowed by the held ring once the console claimed COM1. Ten-million-line flood in ~10 minutes of TCG time. (Pre-fix excerpt committed at `kernel/logs/solo-integration/pm-register.evidence.txt`.)

## Findings

### D-PMREG-1 (critical) — `grant_untyped` bootstrap Untyped minted WRITE-only cripples every object the domain retypes from it

**Site:** `init/src/loader.rs` (`spawn_driver_domain`, `if spec.grant_untyped && cnode_mint(CPTR_BOOTSTRAP_UNTYPED, spec.cnode_slot, 1, …)`).

**Mechanism.** The least-privilege sweep (c70e0229) narrowed this mint `ALL → WRITE` on the reasoning "SYS_RETYPE is the only verb on the bootstrap untyped — WRITE gates it". The verb argument is correct *for the untyped itself* but misses the second role the untyped's rights play: `created_cap_rights` (`kernel/src/cap/capability.rs:318`) computes a retyped object's rights as `(family_mask ∩ {R,W,G} ∩ authority.rights) | REVOKE-if-family | EXECUTE-if-family`. The authority's `R/W/G` bits are the **inheritance ceiling** — they are not merely the untyped's own verb mask. With the mint at `WRITE`, every object pm retypes lands with `{W,X,V,REVOKE} ∩ family` (`W|X|V` below is shorthand — `REVOKE` is unconditional under `created_cap_rights` and rides every child regardless):

- pm's door Endpoint (`SPAWN_DOOR_EP_SLOT`, retyped in `pm/src/spawn_door.rs::spawn_door_server_entry`) → `W|X|V` (+`REVOKE`): **no `READ`** — `SYS_RECV` gates `Endpoint+READ` (`kernel/src/syscall/mod.rs:453`), so `ipc_receive` refuses forever, non-blocking, in the tight serve loop; and **no `GRANT`** — IPC cap transfer gates `GRANT` on the resident cap (`resolve_ipc_send_caps`, `kernel/src/cap/space.rs:1796` "capability missing GRANT right for IPC transfer"), so all 64 OP_REGISTER attempts refuse at the SYS_CALL leg before reaching registry.
- the same refusal visible on the wire for `SYS_CNODE_COPY: source capability missing GRANT right` (pm pack probe `cnode_copy` source) — a `GRANT`-gated source can't come out of a `GRANT`-less untyped either.
- bootcheck retypes its gauntlet endpoints/notifications/cnodes from the same shape of mint (`bootcheck/src/runtime.rs::retype_endpoint/retype_cnode_into`, `grant_untyped: true` in its spec) — `sys_wait` needs Notification `READ`, `ipc_receive` needs Endpoint `READ`, cap-transfer legs need `GRANT`; the same inheritance ceiling silently denied every one of those legs.

**Fix (landed):** the mint is re-derived to `R|W|G` (`CapRights::RW.0 | CapRights::GRANT.0`). That stays least-privilege at the cell: the only verb the untyped itself still supports is `SYS_RETYPE` (WRITE-gated), `X|V` remain dropped, and the rights a domain can hand itself by retyping are exactly what the pre-narrowing `ALL` mint produced minus the bits that never did anything on an untyped. `r_least_privilege.rs`'s mint-site pin was re-aimed in place (`Re-aim (pm-register)`); `LEAST-PRIVILEGE.md` row 7 is the historical record of the narrowing and is superseded by this document's mechanism paragraph. pm_loader's program-side twin mint (`pm/src/pm_loader.rs`, slot 1 for spawned programs) is re-derived to the same `R|W|G` ceiling by `corr/pm-register-r1` — it was an armed copy of this defect (`grant_untyped: false` on every pm-spawned program kept the arm dead, but a spec flip would have re-wedged a pm-spawned program identically; REV-PM-REGISTER-1 finding R-PMREG-1).

### D-PMREG-2 (minor) — pm's `retype_tcb` passed `size_bits=0`

**Site:** `pm/src/runtime.rs::retype_tcb` passed `0` where the kernel requires `TCB_SIZE_BITS` (11) — `kernel/src/cap/space.rs:1840` `SYS_RETYPE: TCB retype expects size_bits=11`. init's twin `retype_tcb` passes `TCB_SIZE_BITS as u64` (`init/src/runtime.rs`); the pm move carried the literal `0`.

**Effect:** `retype_tcb(SPAWN_DOOR_PROBE_TCB_SLOT)` in `spawn_door_server_entry` refused → `probe_tcb_armed` stayed false → the door's tid-liveness probe (HELLO dead-epoch reclaim) degraded permanently to the conservative `busy` answer — unreachable by the `ps` probe while pm couldn't register anyway, but a live defect once registration worked.

**Fix (landed):** `0` → `TCB_SIZE_BITS as u64` (`veridian_shared::syscall_abi::TCB_SIZE_BITS`, already in scope via `use veridian_shared::syscall_abi::*`).

## What this was not

- **Not TCG slowness.** The 900s probe window was never the constraint — pm could not have registered in any window. `TCG_SMOKE_PROBE_TIMEOUT` needs no change.
- **Not a claim-gate bug.** The held-ring masking behaved exactly as designed; it concealed a real wedge, which is why the diagnostic build (never armed) was needed to see it.
- **Not a pm-only problem.** The inheritance-ceiling defect sits on every `grant_untyped` domain's bootstrap mint; pm was the first domain to depend on it (self-retyped door EP + self-minted child cnodes + IPC-transferred door cap), bootcheck's gauntlet legs were silently denied alongside it.

## Post-fix wire (unclaimed diagnostic build, same smoke profile)

`[SPAWN] door thread armed` → `[SPAWN] registered as pm` with **zero** `capability missing GRANT` / `SYS_RECV: capability rights check failed` lines attributable to pm, no `TCB retype expects` refusal, and the bootcheck gauntlet leg `[REG] reply-failure tolerated: PASS` (a pre-fix `marker_missing`, denied by the same inheritance ceiling) now lands. All three pre-fix missing markers — pm registration, the bootcheck leg, `[CONSOLE] provider ready` — plus `veridian> ` are present; the tcg-gate-r1 residual is resolved as *product defect fixed*, not gate tuning. The one `SYS_CNODE_MINT: source capability missing GRANT right` still on the wire is init's own negative test (`[init-tx] cnode mint negative test OK` follows it) — intentional.

**Remaining gate constraint (not pm):** under a claimed boot, pm's prints divert to the held ring by design — pm can never be observed there — and the `ps` probe cannot be injected at all on this tip because the pre-existing UART RX-drain regression (TCG-GATE.md "First observed result": `rx_silent=1`, bytes consumed but never drained, no `irq4`/`rx byte`) is still open. A post-fix claimed-mode run reproduces exactly that signature. Claim state does not change pm's IPC semantics — only print visibility — so the unclaimed run is the authoritative registration evidence.

## Review dispositions (REV-PM-REGISTER-1)

- **R-PMREG-1 (closed by `corr/pm-register-r1`):** the `pm_loader` twin bootstrap-untyped mint was an armed WRITE-only copy of D-PMREG-1; it is re-derived to `R|W|G` and its pins re-aimed at the repaired shape.
- **R-PMREG-2 (accepted widening):** G-as-ceiling makes the bootstrap untyped itself delegable — it now satisfies `resolve_source_grantable` and the IPC-transfer GRANT gate, so a `grant_untyped` domain can COPY/MINT its raw memory authority and IPC-send it onward. Inherent under `created_cap_rights` (children's GRANT requires parent GRANT); not fixable without ABI surgery (a DERIVE bit, or a per-spec ceiling field). "SYS_RETYPE is the only verb on the bootstrap untyped" stays true at the syscall-dispatch level — GRANT adds *delegation* surface, not a verb. Recorded as a conscious acceptance.
- **R-PMREG-3 (doc precision, fixed):** `spawn_domain` → `spawn_driver_domain` above; the flood figure is 10,290,784 denied iterations (~10.3M); `W|X|V` shorthand now carries the unconditional `REVOKE` note.
- **R-PMREG-4 (attribution):** the committed excerpt's `SYS_CNODE_COPY: invalid source capability pointer` ×5 and `[init-tx] cnode copy failed` lines are bootcheck `init-tx` gauntlet-battery chatter — consistent with cascade-from-denied-copy / pre-existing probe noise, distinct from the GRANT-refusal class; not pm-attributable and not part of the wedge signature.

## Pins

`kernel/tests/r01a-host/src/r_pm_register.rs` binds: the re-derived mint (`RW|GRANT` literal at the `Failed to inject bootstrap Untyped` site), `TCB_SIZE_BITS` in pm's `retype_tcb`, the inheritance-ceiling mechanism in `created_cap_rights` (R/W/G intersect, REVOKE/EXECUTE rules), the kernel refusal strings that fired on the wire, pm's register loop markers, TCG-GATE.md's resolved residual, this doc, the TRACK-U row, the sidecar, and the `successor_admits` table entries.
