# REV-PM-REGISTER-R1-1 — hostile review of merged `corr/pm-register-r1` (R-PMREG-1 corrective)

**Lane:** `rev/pm-register-r1-1` off `hoplite/parion-f1e092d0` (base `978fe764`, post-corr-merge). Review-only — zero production bytes moved. Reviewed: squash `9d336025` (`pm-register-r1: ×1`), merge `a2025ace`. Docs under review: `docs/audits/DIAG-PM-REGISTER.md` (dispositions section), `docs/audits/REV-PM-REGISTER-1.md` (unchanged record).

**Verdict: SOUND — 0c/0M/0m/1n.** The twin mint is now literal-identical to the init-side fix and the `grant_untyped:false` guard still narrows what it claims; every re-derived pin asserts the repaired shape and would fail on the pre-fix tree; no assertion was weakened; no other bootstrap-untyped mint remains WRITE-only; the R-PMREG-2/-3/-4 dispositions are honest. One comment-precision nit.

## Mechanism verification

**The twin mint is now identical in rights to the init-side mint.** `pm/src/pm_loader.rs` (`spawn_driver_domain`, the `if spec.grant_untyped && cnode_mint(CPTR_BOOTSTRAP_UNTYPED, spec.cnode_slot, 1, …)` arm) carries `CapRights::RW.0 | CapRights::GRANT.0`, badge `0` — verbatim the `init/src/loader.rs` `spawn_driver_domain` arm. Both mints request `R|W|G` of a source carrying `GRANT` (init's root untyped is ALL-rights; pm's own slot-1 untyped is itself the R|W|G init-side mint, so the twin mint now *can* fire — `Capability::mint` (`capability.rs:449`) requires source `GRANT` and intersects rights, so `R|W|G ∩ R|W|G = R|W|G`). Under the pre-D-PMREG-1-fix init mint the twin arm was doubly dead (the source had no `GRANT`); post-fix it is armed with the correct ceiling.

**The `grant_untyped:false` guard is still correct under R|W|G.** The arm remains gated on `spec.grant_untyped` — it still narrows exactly what it claims (a program receives a bootstrap untyped iff its spec declares one). The only pm-side program spec (`pm/src/spawn_door.rs:708`) carries `grant_untyped: false` (M-U-2b), so the arm stays dead today; a future flip now delivers the repaired ceiling instead of the wedge. The R|W|G mint raises the armed shape's delegation surface, not the guard's scope — the guard is a spec predicate, not a rights gate.

**The ceiling reasoning re-verifies.** `created_cap_rights` (`kernel/src/cap/capability.rs:318`) computes `family ∩ (authority | ¬{R,W,G}) | (family ∩ REVOKE)`: with the authority at `R|W|G`, a retyped `Endpoint`/`Notification`/`CNode` (family `ALL`) lands `ALL` — identical to the pre-narrowing `ALL` mint's children for every retypable family, so the corrective restores exactly the pre-narrowing child-rights behaviour while keeping `X|V` dropped *on the untyped cap itself* (`mint` intersects `ALL ∩ R|W|G = R|W|G`). A `WRITE`-only mint lands children at `{W,X,V,REVOKE} ∩ family`: no `READ` → `SYS_RECV` refuses (`mod.rs:453`), no `GRANT` → IPC deposit and COPY/MINT-source refuse (`space.rs:1796`, `resolve_source_grantable` `:2455`). The claim "WRITE-only re-wedges any program retyping EPs/CNodes from it" is exactly true.

**Pin sharpness (fails on pre-fix tree).** All three re-derived pins (`r_least_privilege::pm_loader_minimal_root_narrowed`, `r_rev_least_privilege` pm_loader pair, `r_rev_pm_register_1::pm_loader_twin_mint_is_rwg`) assert the exact two-line `RW.0 | GRANT.0` literal AND `!contains("CapRights::WRITE.0,")` inside the arm window — both needles are absent/false at the pre-fix base (`4a81f5eb` tree). The `+`-pin in `r_pm_register_r1.rs` adds `Re-aim (pm-register-r1)` provenance + guard + dead-arm asserts. No assertion was weakened: the pins still constrain the mint to exactly one literal shape; the direction flipped, the strictness did not (the needle got *more* exact — a two-line literal instead of a single-line one). Window arithmetic verified live: the self-CNode `WRITE.0` literal sits 1161 chars back of the `Failed to inject bootstrap Untyped` marker — outside the 900-char window, so the `!contains(WRITE)` conjunct is sound.

**Census re-derivation exact.** `r_audit_door2`'s pm_loader cell 606→615: live `wc -l` = 615, and the diff is +9 lines — the exact init-side delta.

## The class — no other WRITE-only bootstrap-untyped mints

Tree-wide grep: the only `cnode_mint` calls sourcing a bootstrap untyped are the two fixed sites (`init/src/loader.rs:3187`, `pm/src/pm_loader.rs:352`). Every other `CPTR_BOOTSTRAP_UNTYPED`/`CPTR_FRAME_UNTYPED`/`AGENT_MEM_UNTYPED_SLOTS` reference in `init/`, `pm/`, `bootcheck/` is a `SYS_RETYPE` *use* (untyped as the *source* being carved — WRITE suffices and is correct there), not a mint of an untyped *cap* into a child cspace. `init/src/main.rs::provision_bootcheck_authority` mints `CPTR_FRAME_UNTYPED` → `BOOTCHECK_FRAME_UNTYPED_SLOT` at `CapRights::ALL` — the pre-narrowing shape, no wedge. The pm registry-endpoint mint (`pm_loader.rs:593`, `WRITE`-only onto a `WRITE|GRANT` source) is an *endpoint* mint, not an untyped mint — its WRITE-only stamp is the M-U-2a contract, verified unchanged and correct (children receive `WRITE` ∩ source).

## Disposition honesty

- **R-PMREG-1 (closed):** the twin mint is `R|W|G`; the "stays `WRITE`" claim in DIAG-PM-REGISTER.md was rewritten to record the corrective. Honest.
- **R-PMREG-2 (accepted widening):** the recorded mechanism is accurate — `resolve_source_grantable` (`space.rs:2437`) gates `SYS_CNODE_COPY`/`MINT` on source `GRANT`, the IPC-transfer gate (`space.rs:1796`) gates `GRANT` on the transferred cap, so the `R|W|G` untyped is itself delegable/IPC-sendable. The doc correctly bounds the claim ("delegation surface, not a verb") and correctly notes non-fixability absent ABI surgery (a DERIVE bit or per-spec ceiling). Honest.
- **R-PMREG-3 (closed):** `spawn_domain` → `spawn_driver_domain` landed; `kernel/logs/solo-integration/pm-register.cmd.txt` now reads `10,290,784`; the `W|X|V` shorthand carries the unconditional-`REVOKE` note. Verified in-file.
- **R-PMREG-4 (disposed):** the `SYS_CNODE_COPY: invalid source capability pointer` / `[init-tx] cnode copy failed` lines are attributed to the bootcheck `init-tx` battery — consistent with `resolve_source_grantable`'s `ok_or("invalid source capability pointer")` refusal string and the review's own finding text.

## Findings

### n-PMREG-R1-1 (nit) — pin comments cite a stale window-arithmetic figure

`r_pm_register_r1.rs` and `r_least_privilege.rs` both claim the self-CNode `WRITE.0` literal "sits 1082 chars back" of the untyped arm marker; the live distance is 1161 chars (measured `ut - wi` on tip). The conclusion the comments draw (outside the 900-char window) is correct — the number is just wrong. Doc-precision only; a fix needs no test-shape change.

## What verified clean (no findings)

- Twin-mint parity is literal-exact: same source CPTR, same dest slot 1, same rights expression, same badge 0, same guard predicate.
- `Capability::mint` (`capability.rs:449`): source-`GRANT` requirement + rights intersect — pm's R|W|G source serves the twin mint; Authority non-delegability precedes the rights check.
- Sharpness: new needles absent at `4a81f5eb`; the `!contains(WRITE)` conjunct trips on the pre-fix arm.
- No census/disjunct drift: pm_loader 615 live-verified; zero `||` disjuncts added (census held at 17); zero central-table additions.
- The `Re-aim (pm-register-r1)` marks are present at all five re-derived sites + lib.rs END decl.
- TRACK-U row, sidecar, MODS/ROWS `successor_admits` entries all present and sorted.

## Pins

`kernel/tests/r01a-host/src/r_rev_pm_register_r1_1.rs` binds: the twin-mint literal parity + guard + dead-arm at the pm arm; the inheritance-ceiling mechanism (`created_cap_rights` INTERSECTED set) and the three load-bearing gate strings (SYS_RECV READ, IPC-deposit GRANT, source GRANT); the no-other-WRITE-only-mint class pin (exactly two `cnode_mint` sites naming `CPTR_BOOTSTRAP_UNTYPED`, both `R|W|G`); the honest-disposition needles (R-PMREG-2/3/4 text + exact flood figure in the pm-register sidecar); the pin-sharpness invariant (WRITE.0 absent at the arm, RWG literal present); deliverables + `successor_admits` entries.
