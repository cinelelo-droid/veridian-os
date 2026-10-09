# FIX lane `w25-capspace` -- F-CS-1..3

Branch `fix/w25-capspace`, cut at `wave1/integration` tip
`d287f7a23` (integrator merge tip carrying the w25-audit-capspace
record lane). Closes the three findings of `w25-audit-capspace`
(`docs/tracku/reviews/w25-capspace.md`, merged PR #728; ledger
rows F-CS-1..3 in `docs/tracku/AUDIT_FINDINGS.md`).

Scoped grant: `kernel/src/cap/` only -- `cdt.rs` + `space.rs`
edited. ZERO other `kernel/src` production bytes; zero audit-pin
re-aims (the audit module's defect needles flip red on the heals
naturally -- expected, integrator re-aims them at merge).
Evidence `kernel/logs/fix-w25-capspace/`; sidecar
`kernel/logs/solo-integration/fix-w25-capspace.cmd.txt`; pin
module `kernel/tests/r01a-host/src/r_fix_w25_capspace.rs` (9
tests).

## F-CS-1 (n) -- alloc_node consumed a retired head before judging exhaustion

**Defect.** `cdt.rs::alloc_node` popped `free_head` and advanced
to `next_sibling` BEFORE the `NODE_GEN_RETIRED` check that
returned `None` outright. A retired node parked at the free head
made one allocation report a spurious `None` while live free
nodes queued behind it (practically unreachable -- generation
must hit u32::MAX; still a real defect per the audit).

**Fix.** A skip loop now runs ahead of the exhaustion check:
while `free_head` is a `NODE_GEN_RETIRED` entry, the node is
consumed and parked (allocated + invalid + counted -- the
intended retire mechanics, permanently shrinking the arena;
`free_node` never re-links an invalid node), then the loop walks
on. Only when the head is live does the pop + generation bump
run. The two surviving `return None` arms keep their shapes: the
real exhaustion refusal (with its `[CDT] node arena exhausted`
serial line) and the F-CNODE-1-5 documented-dead `checked_add`
witness arm.

**Needle.** `while self.free_head != CDT_NONE` +
`self.nodes[self.free_head as usize].generation ==
NODE_GEN_RETIRED` precede the first
`self.free_head = self.nodes[idx].next_sibling` pop; the loop
body carries `allocated = true` / `valid = false` /
`count += 1` parking and no `return None`.

**Sibling audit.** The audit pin's F-CS-1 assert
(`advance < retired` ordering on the defective layout) flips red
on the healed ordering -- by design; the integrator re-aims it.

## F-CS-2 (n, latent) -- insert edge-leak + move non-transactional pair

**Defect (a).** `space.rs::insert_cap_slot` minted the CDT root
edge (`Self::ensure_root_cdt_node(&mut cap)?`) BEFORE the
fallible `cnode.insert(slot, cap)?` -- on an insert error, the
freshly minted edge stayed allocated and unreferenced forever.

**Fix (a).** The call now captures
`minted_edge = cap.cdt_node == CDT_NODE_NONE` before the mint,
matches on `cnode.insert`, and in the Err arm revokes the edge
via the file's own rollback idiom (`CDT.lock().revoke(edge)` --
the convention at copy/mint rollback sites :3595/:3640). A cap
that arrived already stamped keeps its edge (`if minted_edge`
guard); only a node minted in this call is rolled back. The
`debug_assert!(replaced.is_none())` postcondition is unchanged.

**Defect (b).** `space.rs::move_cap_between_slots` removed the
source slot (`cn.remove(source_slot)` `?`-propagated) BEFORE the
fallible `dest_cnode.insert(dest_slot, cap)?` -- on an insert
error the cap was gone from the source and never landed in the
dest.

**Fix (b).** The fallible insert commits first -- the verbatim
line `let replaced = dest_cnode.insert(dest_slot, cap)?;` is
kept -- and the source remove runs after, its result consumed by
the IoPort verdict via `moved.unwrap_or(source_cap)` with a
`debug_assert!(moved.is_some())`: the source slot was verified
occupied inside the same hold and the insert only wrote the
pre-checked empty dest slot, so the remove cannot fail in
flight.

**Defense-in-depth.** Both Err arms are unreachable behind the
pre-checks (slot-range + occupancy + empty-dest, verified inside
the same hold) -- the audit says so itself; the heals harden the
ordering against any gate landing between the checks and the
writes, and are commented as such in the code.

**Needle (a).** `let minted_edge = cap.cdt_node ==
CDT_NODE_NONE` -> `Self::ensure_root_cdt_node(&mut cap)?` ->
`match cnode.insert(slot, cap)` -> Err arm `if minted_edge`
guarding `CDT.lock().revoke(edge)` + `return Err(err)`; the bare
`cnode.insert(slot, cap)?` form is gone.

**Needle (b).** `dest_cnode.insert(dest_slot, cap)?` precedes
`cn.remove(source_slot)`; the remove feeds
`moved.unwrap_or(source_cap)` into `Ok(moved_ioport)`.

**Sibling audit.** The audit pin's F-CS-2a `ins_pos` probe
expects the `cnode.insert(slot, cap)?` literal -- it panics on
the healed `match` (red). F-CS-2b's `rm_pos < dins_pos` ordering
assert fails on the healed order (red). Both flips are the
intended behavior; integrator re-aims at merge.

## F-CS-3 (n, SUSPECT) -- dma_ref_count asymmetric saturation

**Defect.** `frame.dma_ref_count` incremented via
`checked_add(1).unwrap_or(u32::MAX)` at three sites
(`dma_domain_map` :5548, `dma_retain_phys_range` :5813,
`sharedframe_map` :8040) while all four decrement sites ran
`saturating_sub(1)` -- asymmetric saturation, undocumented; the
audit flagged it SUSPECT because the asymmetry could mask a
double-unmap and the retention direction was nowhere written
down.

**Fix.** All three increment sites are now explicit
`frame.dma_ref_count.saturating_add(1)` -- symmetric with the
four `saturating_sub(1)` decrement sites -- and the first site
carries the pinned invariant comment: a count that reaches
u32::MAX is retained forever in the fail-closed direction
(retention, never wrap-to-0, never a premature free), and every
increment site saturates the same way so no path can wrap a
live count to 0.

**Needle.** Zero occurrences of
`checked_add(1).unwrap_or(u32::MAX)` in space.rs; exactly three
`frame.dma_ref_count = frame.dma_ref_count.saturating_add(1);`
sites; exactly four `saturating_sub(1)` sites kept; the
`F-CS-3: saturate, never wrap` comment present. The pin also
re-derives the retention model behaviorally
(`u32::MAX.saturating_add(1) == u32::MAX`, wrapping would hit 0,
a saturated count unwinds honestly via `saturating_sub`).

**Sibling audit.** The audit pin's F-CS-3 census asserts the
`checked_add(1).unwrap_or(u32::MAX)` literal exists in space.rs
-- it is gone (red). Integrator re-aims at merge.

## Discipline kept

- Grant: `kernel/src/cap/` only -- `cdt.rs` + `space.rs`
  edited. ZERO other `kernel/src` bytes, ZERO audit-pin re-aims
  (all three defect needles flip naturally on the heals).
- `docs/tracku/AUDIT_FINDINGS.md` F-CS rows stay
  `OPEN -> fix-w25-capspace` -- the integrator flips ledger
  status post-merge; the lane does not.
- US-ASCII on every authored surface (this doc, the pin module,
  the sidecar, the TRACK-U row); comments inside the two edited
  production files match each file's own style (cdt.rs carries
  em-dashes; space.rs uses `--`).
- rustfmt ran on the pin module only; the production files keep
  their established formatting.
- Defense-in-depth disclosure: the F-CS-2 Err arms are
  unreachable behind the pre-checks today (per the audit) -- the
  heals are ordering hardening, commented as such in code.

## Gates

1. `cargo +nightly-2026-09-02 check -p veridian-kernel --target
   x86_64-unknown-none` -- PASS (pre-existing ambient warnings
   only); `--features iommu-program` check covers the gated
   `dma_retain_phys_range` / `sharedframe_map` sites.
2. `cargo test --manifest-path kernel/tests/r01a-host/
   Cargo.toml --lib r_fix_w25_capspace` -- PASS (9/9).
3. `cargo test --manifest-path kernel/tests/r01a-host/
   Cargo.toml --lib r_audit_capspace` -- `defect_state_pins`
   flips red on all three findings as required (the flip tails
   are in `kernel/logs/fix-w25-capspace/`); the
   `lexical_recount_matches_doc` pin goes red by construction
   (the doc's line/lexeme census counted pre-fix text --
   expected-red, integrator-heal class).
4. `bash tools/check-abi-freeze.sh` -- PASS.
5. US-ASCII gate on the authored surfaces -- PASS.
