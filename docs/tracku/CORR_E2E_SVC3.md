# CORR lane: e2e-svc3 corrective (F-E2E-SVC-3)

Lane `corr/e2e-svc3`, base `wave1-integration` tip `a653081bc`
(PR #895 merged -- includes the claimed-COM1 door-receipt runner
re-keying + the SVC-1/SVC-2 heals). Closes `F-E2E-SVC-3` --
"post-claim IRQ4 never delivers (platform regression)" -- minted by
`docs/tracku/E2E_USERLAND_SERVICES.md` at PR #895 and carried
`| fix lane pending | OPEN |` in `docs/tracku/AUDIT_FINDINGS.md`.

## The defect, re-derived live

`tools/run-userland-tcg.sh` at the tip wedges identically to the
minted signature (evidence `kernel/logs/corr-e2e-svc3/repro-base/`):
the boot reaches `[uart] claimed`, `U3H`/`U3WIRE`/`U3P`/`U3C` land,
then the wire goes silent -- QEMU burns CPU under the watchdog until
the external timeout kills it (exit 124). Under the lane's
`uart-claim-mirror` diagnostic leg (the vfs lane's feature that
keeps kernel `serial_println!` on the wire post-claim -- evidence
`dbg-mirror/`), the hidden window shows the minted ordering:
`irq4 bound notif=102` + `irq4 armed` print, then -- inside the
pm-delegation window -- a `SYS_CNODE_REVOKE` arm runs
`reap_dead_bound_interrupts` and prints
`reaping dead binding on IRQ 4`; the IOAPIC line is masked
(`irq_line_still_bound` correctly reports no survivor -- SVC-2's
heal works) and no injected byte ever produces `irq4 fired`,
`rx drained`, or `read byte`. The evidence client's unbounded READ
poll then holds the console door epoch, every later
`CONSOLE_OP_HELLO` answers `reason=busy`, and `veridian> ` never
reaches the wire. IRQ1's mock binding reaps identically ~120
lines later.

## Root cause -- a false dead-cap verdict, not cap-tree death

The lane instrumented the reap and every userland/CDT revoke
(evidence `dbg-diag1/`): at the IRQ4 reap the binding's dead leg
is the *handler* (`dead=handler`), and its recorded CDT edge is
`alloc=true valid=true g=1` -- fully alive, parent chain alive.
The notification leg was live too. So `cap_still_live` -- the
verdict F-EXPIRQ-REV-2's reap consults on the handler -- returned
`false` on a *live edge*.

`cap_still_live` is `CapabilitySpace::cap_usable`, and `cap_usable`
computed its object leg through `slot_matches_handle(cap_type,
object_handle)` -- a registry-slot matcher whose `None` arm (every
non-registry `CapType`: `Interrupt`, `IoPort`, `VSpace`, `Policy`,
`Authority`, `VirtioDevice`, `Null`) returns `false` unconditionally.
The IrqHandler the `SYS_IRQ_CONTROL`/`SYS_INTERRUPT_BIND` doors mint
is a `CapType::Interrupt` singleton -- its "object" is the packed
line range, no registry slot exists to match -- so **every minted
IrqHandler was born dead to `cap_usable`**. The first
`SYS_CNODE_REVOKE` after a bind reaped the armed binding and
masked the line; IRQ4 died exactly there, ~57 lines after
`irq4 armed`, inside pm's delegation window (the probe's
`cnode_revoke(PROBE_SLOT)` happened to be the first reaper).

The bug sat latent since REV-01 (phase19, `a46d8191a`) -- every
existing `cap_usable`/`slot_matches_handle` caller passes registry
types or registry roots, so the `None => false` arm never fired
until F-EXPIRQ-REV-2's handler consult made the reap its first
non-registry caller. The `SYS_CNODE_COPY: invalid source` storm the
minted doc correlated is *not* causal: it is pm's pack-probe
spinning on the not-yet-delivered delegation sentinel -- benign
pre-delegation retries, present in the same window only because
pm spawns at that point in boot.

The canonical predicate for "does this cap name a live object"
already exists and encodes the non-registry arm correctly:
`cap_names_live_object` -- `registry_table() == None` caps are live
iff `object_gen == GEN_NONE` (the stamp `Capability::new` always
produces), and its registry arms are identical to
`slot_matches_handle`'s `matches` per table. It is the predicate
`lookup_slot_cap_coords`'s live-object arm already uses.

## The heal

`cap_usable` now computes its object leg through
`cap_names_live_object(cap)` (`kernel/src/cap/space.rs`) -- arm-
identical for every registry type, correct for the non-registry
family. One-line re-aim plus the documented why; `slot_matches_handle`
keeps its strict registry semantics for all its explicit-typed
callers (CNode/Untyped/Frame/DmaDomain roots). Healed at the deepest
correct layer -- the use-side liveness predicate, not the reap call
site -- so every future `cap_usable`/`cap_still_live` consumer of a
non-registry cap (IoPort grants, VSpace, Interrupt) is covered, not
just the IRQ reap.

## Companion heals in the same wedge

The scripted-boot wedge had two further independent contributors,
both healed so the acceptance surface runs end to end:

- **Shell spawn refused** -- `staging demand 95 exceeds declared
  span 1340..1434`: the e2e-svc wave's shared/libveridian growth
  carried shell.elf to 90 PT_LOAD pages (demand 95 = 90 + 4 stack
  + DDENV) one page past its U.40-declared stage span. The spec's
  documented drift convention extends `stage_span` one slot to
  `1340..1435` -- still inside the surveyed-free band (llm idx-1
  floor at 1500, 65 slots headroom). Without it `veridian> ` can
  never appear regardless of IRQ4.
- **Runner `nxt` undefined** -- `run-userland-tcg.sh`'s inject chain
  calls `nxt` ~40 times but the merged script never defined it
  (the e2e-svc merge's own gap): bash aborted right after `help`,
  truncating every scripted session at tip. `nxt` is restored as
  the auto-incremented form of the existing `next_prompt` helper.

## Verification

`tools/run-userland-tcg.sh` (default feature set,
`--repeat 3 --timeout 900`), evidence `verify-r3/`: every iteration
reaches `veridian> ` reproducibly -- `irq4 fired`, `rx drained`,
`read byte` all present, no `reaping dead binding on IRQ 4`, the
full scripted session runs (help/ls/cat/run legs + reprompts).
`tools/check-boot-smoke.sh` passes at the healed tip.
`git diff --check` scoped clean; `tools/check-abi-freeze.sh` PASS;
US-ASCII authored files; rustfmt on the authored pin only.

## Records

- `docs/tracku/AUDIT_FINDINGS.md` -- the `| F-E2E-SVC-3 |` row flips
  `| fix lane pending | OPEN |` -> `| corr-e2e-svc3 | MERGED |` with
  the heal cited.
- `TRACK-U-NATIVE-USERLAND.md` -- `| corr-e2e-svc3 |` row at END.
- `kernel/tests/r01a-host/src/r_corr_e2e_svc3.rs` -- defect-literal
  re-derivation + healed-literal pins + records asserts; sorted
  MODS seat, sorted ROWS seat, END decl in `lib.rs` with the lane
  comment.
- `.gitignore` -- `!kernel/logs/corr-e2e-svc3/**/*.{log,txt}` with
  the unbraced twins + `!kernel/logs/solo-integration/corr-e2e-svc3.cmd.txt`.
- Sidecar `kernel/logs/solo-integration/corr-e2e-svc3.cmd.txt`.
- Evidence `kernel/logs/corr-e2e-svc3/` -- repro wedge log,
  diagnostic excerpts, clean-boot verify logs.
