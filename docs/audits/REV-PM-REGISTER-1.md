# REV-PM-REGISTER-1 — hostile review of merged `diag/pm-register` (D-PMREG-1/2)

**Lane:** `rev/pm-register-1` off `hoplite/parion-f1e092d0` (base `0a38d615`, post-merge-dedupe). Review-only — zero production bytes moved. Reviewed: squash `b28e4132` (`pm-register: ×2` over `6b4fb723`), merge `d975be2b`, follow-up dedupe `0a38d615`. Doc under review: `docs/audits/DIAG-PM-REGISTER.md`.

**Verdict: SOUND — 0c/0M/1m/3n.** Both claimed mechanisms verify at kernel level; the fix is provably minimal under the current rights algebra; all seven in-place pin re-derivations assert post-fix truth and none weaken; the committed serial excerpt carries the real wedge signature. One minor latent-defect finding (the twin mint in `pm_loader.rs` stays armed WRITE-only) and three nits.

## Mechanism verification

**D-PMREG-1's core claim is exactly true.** `created_cap_rights` (`kernel/src/cap/capability.rs:318`) computes `family_mask ∩ (authority | ¬{R,W,G}) | (family ∩ REVOKE)` — the authority cap's R/W/G bits are literally intersected into every retyped child's rights, REVOKE is unconditional, EXECUTE comes from the family mask alone (never intersected). A `WRITE`-only bootstrap untyped therefore yields `{W,X,V,REVOKE} ∩ family` children — the doc's "W|X|V" shorthand drops REVOKE but the denial classes are unaffected.

Every gate the diagnosis names exists and binds:

- `SYS_RETYPE` gates `Untyped+WRITE` (`kernel/src/syscall/mod.rs:750`) — the mint's "only verb" premise is right *for the untyped itself*.
- `SYS_RECV` gates `Endpoint+READ` (`mod.rs:453`) — a `W|X|V` door EP refuses forever; pm's serve loop `continue`s on `u64::MAX` (`pm/src/spawn_door.rs:1039`), reproducing the ~10.3M denied-iteration flood.
- IPC cap transfer gates `GRANT` **on the transferred cap** (`resolve_ipc_send_caps`, `kernel/src/cap/space.rs` "capability missing GRANT right for IPC transfer") — pm's OP_REGISTER deposits its own door EP (`spawn_door.rs:988-994`), so the EP itself needs G; all 64 retries (`for _ in 0..64`, `:996`) refuse.
- `SYS_CNODE_MINT`/`COPY` sources gate `GRANT` (`resolve_source_grantable`, `space.rs:2455`) — retyped cnodes under a W-only ceiling can't be mint/copy sources, matching the wire's `SYS_CNODE_COPY: source capability missing GRANT right` and `[init-tx] cnode copy failed` (bootcheck's gauntlet battery — the doc's bootcheck claim checks out).

**R|W|G is provably minimal — no tighter triple works.** W is the untyped's own verb. R is required because a `grant_untyped` domain's retyped EPs must serve `SYS_RECV`. G is required because the door EP is *itself* the transferred object in OP_REGISTER (it's not enough for some other cap to carry G). R|W alone re-breaks registration; W|G alone re-breaks receive. So the fix cannot be narrowed within the existing algebra — see R-PMREG-2 for the accepted widening.

**Nothing legitimately needs WRITE-only.** The narrowing's premise conflated the untyped's verb mask with its rights-ceiling role; there is no second caller that *depends* on retyped children being non-delegable. The one other bootstrap-untyped mint — `pm/src/pm_loader.rs:351` — stays `WRITE`, but only under a dead arm (R-PMREG-1).

**D-PMREG-2 verified exactly.** Kernel requires `object_size_bits == TCB_OBJECT_SIZE_BITS` (=11, `space.rs:163`, refusal at `:1840`); `shared/src/syscall_abi.rs:778` has `TCB_SIZE_BITS = 11`; pm now passes `TCB_SIZE_BITS as u64` into r10 (arg4), matching the kernel's `frame.r10` decode — not a magic literal, and identical to init's twin (`init/src/runtime.rs:400`).

## Re-derivation check (7 sites, none weakened)

Re-derived UPWARD only, all live-verified: `lib.rs` loader cell 4062→4071 (file is 4071 lines), `r_audit_merge8` total 6132→6141 (live recount = 6141) + expected_count cell list, `r_wave_a_c6` 6132→6141, `r_mm_audit1` 4062→4071, `r_least_privilege` mint pin (window widened 400→900 to span the provenance comment; the needle got *stricter* — exact two-line `RW.0 | GRANT.0` literal) + GRANT census 5→6 (live count = 6, exactly +1 for the new literal), `r_rev_least_privilege` tuple re-aimed to the same literal. All marked `Re-aim (pm-register)`. The merge window briefly committed a self-contradictory census list (spawn_door at both 1317 and 1332 inside `r_audit_merge8`) — dedupe commit `0a38d615` fixed it within the same window; final state consistent.

## Serial evidence

`kernel/logs/solo-integration/pm-register.evidence.txt` is a real wedge excerpt: GRANT-refusal spam interleaved with unrelated traffic and cut at an explicit `----GRANT-REFUSAL-INTERLEAVE----` marker, then `[SPAWN] registry register failed; serving unregistered` → `SYS_RETYPE: TCB retype expects size_bits=11` → an unbroken `SYS_RECV: capability rights check failed` tail. Internally consistent with the claims; the ×64 / ×10,290,784 counts come from the uncommitted full log (sidecar names it) — honest truncation, not fabricated.

## Findings

### R-PMREG-1 (minor) — the twin mint in `pm_loader.rs` is an armed copy of D-PMREG-1

`pm/src/pm_loader.rs:351` still mints the program bootstrap untyped `WRITE`-only, guarded by `if spec.grant_untyped`. Dead today — the only program spec (`spawn_door.rs:708`) carries `grant_untyped: false` (M-U-2b) — but the trap is armed *and pinned in the wrong direction*: `r_least_privilege.rs::pm_loader_minimal_root_narrowed` asserts the `WRITE.0` stamp. The DIAG doc acknowledges this ("the mint never fires") but a spec flip silently re-introduces the full D-PMREG-1 wedge for a pm-spawned program with zero test coverage on that path. Fix direction: re-derive the twin mint to `RW|GRANT` (and re-aim the least-privilege pin), or delete the dead arm — the ceiling rationale is identical.

### R-PMREG-2 (nit) — the fix widens delegation: the bootstrap untyped is now itself transferable

A side-effect of G-as-ceiling: the untyped cap now satisfies both `resolve_source_grantable` and the IPC-transfer GRANT gate — a `grant_untyped` domain can COPY/MINT its bootstrap untyped and IPC-send its raw memory authority to any reachable endpoint. Inherent under `created_cap_rights` (children's G requires parent G), so not fixable without ABI surgery (a DERIVE bit, or a per-spec ceiling field). Recorded so the widening is a conscious acceptance; the DIAG doc claims "SYS_RETYPE is the only verb on the bootstrap untyped" — true at the syscall-dispatch level, but G adds *delegation* surface, not a verb.

### R-PMREG-3 (nit) — doc precision

Doc says `spawn_domain`; the function is `spawn_driver_domain`. Sidecar says "10.2M denied lines"; the doc's exact figure is 10,290,784 (~10.3M). "W|X|V" omits the unconditional REVOKE bit children actually carry.

### R-PMREG-4 (nit) — unattributed refusal classes in the committed excerpt

The excerpt also carries `SYS_CNODE_COPY: invalid source capability pointer` ×5 and `[init-tx] cnode copy failed`, which the doc doesn't attribute (distinct from the GRANT class it does explain). Verified as bootcheck `init-tx` battery chatter consistent with cascade-from-denied-copy or pre-existing probe noise — doesn't falsify the diagnosis, but a hostile-reading reader can't distinguish that from the excerpt alone.

## What verified clean (no findings)

- Kernel decode order: arg4→r10 is `object_size_bits`; pm's fix lands in the right register.
- `Capability::mint` clamps `rights = source ∩ requested` and requires source GRANT (`capability.rs:449`) — init's ALL-rights root untyped mints the child's `RW|G` intact.
- Diag pins fail pre-fix by construction: `bootstrap_untyped_mint_is_rwg` and `pm_retype_tcb_size_bits` needles are absent at the pre-fix base.
- `Capability::mint`'s Authority arm precedes the rights check — no rights mask can mint Authority; unrelated but re-verified.
- The kernel's private `TCB_OBJECT_SIZE_BITS=11` duplicates shared `TCB_SIZE_BITS=11` — consistent today, both pinned.

## Pins

`kernel/tests/r01a-host/src/r_rev_pm_register_1.rs` binds: the post-fix R|W|G mint literal *and* the absence of the pre-fix WRITE-only shape at the grant_untyped arm; the three load-bearing gate literals proving R|W|G minimality; pm's `TCB_SIZE_BITS` + both kernel/shared constants at 11; R-PMREG-1's defect pin (pm_loader twin mint still `WRITE` under `grant_untyped: false` — flips when a corrective lands); the evidence file's wedge signature; deliverables + `successor_admits` entries.
