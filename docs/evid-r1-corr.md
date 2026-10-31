# EVID-R1-CORR — corrective for the evid-rev-1 REVISE

Lane: `evid-r1-corr` · branch `corr/evid-rev-1` · one commit
`evid r1 corr: ×1` · cut from `hoplite/parion-f1e092d0` tip `8ffac4b8`.
Subject: the evid-rev-1 adversarial review of the a-evid-corr freeze
tooling (`docs/evid-rev-1.md`, verdict **REVISE — 0c/1M/1m/9n**).
Scope: `tools/` + `conformance/` + `docs/ring0/ABI-FREEZE-1.0.md` +
`kernel/tests` pins — **zero `kernel/src` bytes** (tooling, not kernel
code). Sidecar: `kernel/logs/solo-integration/evid-r1-corr.cmd.txt`.

Verdict: **CLOSED** — F-EVID-REV-1-1 + F-EVID-REV-1-2 fixed and
adversarially re-proven; all 9 notes dispositioned; the manifest
honestly grows (+8 rows, purely additive) and the scope check covers
that growth under the new binding.

---

## F-EVID-REV-1-1 (major) — FIXED

**Finding.** `collect_items`' FN_RE branch underflowed `depth` on
multi-line `pub fn` signatures: the sig accumulator advanced `i`, then
`depth += bd(raw)` counted only the stale FIRST line — a `{` landing
on a later signature line was never counted, the fn's `}` drove depth
to −1, and every `pub` item below was permanently unenumerated.

**Fix.** `tools/freeze_manifest.py` — the FN_RE branch now records
`sig_lo = i` before the while-accumulator and sums braces over the
WHOLE consumed signature span:

```python
for k in range(sig_lo, i + 1):
    depth += bd(lines[k])
```

— the exact per-line accounting the `#[` attribute branch already
carried (`for k in range(i, j + 1)`). `depth += bd(raw)` is gone from
the branch.

**Post-fix enumeration census (the recovered eight).** The regenerated
manifest enumerates, in `kernel/src/syscall/abi.rs` (below the
multi-line `unbind_irq_lines_for_claim` sig at :640): **`SyscallFrame`**
(:780 — `#[repr(C)]`, the 16-field register frame the ABI exists to
describe — emitted WITH its field list), **`RecvOutput`** (:801 —
`pub(crate)`, `#[repr(C)]` IPC copyout layout), `pub fn
reap_dead_bound_interrupts` (:691), `pub fn msi_rearm` (:733), `pub fn
irq_ack_allowed` (:755); and in `kernel/src/syscall/mod.rs` (below
`validate_dma_window` :6850): `pub fn deferred_proofs_self_test`
(:6883), `pub(crate) fn cspace_dispatch_self_test` (:7265), `pub fn
trigger_hardware_interrupt` (:7407). Manifest 1410 → 1418 rows; the
old→new diff is purely additive (8 added, 0 removed — the other two
drift rows are the §8 prose sha256 cell, replaced in place). The
remaining multi-line trigger sites (ddenv.rs:296 `impl Ddenv`,
inventory.rs:226 `impl InventoryPage`) underflow but swallow nothing —
verified: no `pub` items follow them, and the manifest rows are
unchanged there.

**Proof (the review's verbatim leg, inverted).** On the byte-identical
shadow `/tmp/evid-shadow2` (tools/ + conformance/ + docs/ring0/ +
shared/src/ + kernel/src/syscall/ copied + git init): `pub
escape_field: u64` injected inside `SyscallFrame` plus `pub const
REV_PROBE_BELOW: u64 = 0xdead;` at file end — pre-fix produced a
byte-identical manifest; **post-fix the derived manifest DIFFERS**
(`SyscallFrame` gains `escape_field: u64`, `REV_PROBE_BELOW` added) and
the scope check reports the drifted rows uncovered → **FAIL exit 1**.
The escape class is dead; drift below multi-line sigs is loud.

## F-EVID-REV-1-2 (minor) — FIXED

**Finding.** `check_abi_scope.py` under-bound the doc side: `where_alts`
derived §N from the section ref (absent on `[doc-hashes]`), `what_keys`
returned `None` for `§N sha256:` rows, generic `abi-freeze`/`freeze doc`
alternatives covered any doc-hash drift, and <3-cell §13 rows widened
to whole-row corpus.

**Fix.** `tools/check_abi_scope.py`:
- `where_alts` returns **groups** — every group must hit. A doc ref
  carrying `§N` (the `[rows §3]`/`[reserved §4]`/`[feature-matrix §5]`/
  `[wires §7]`/… section refs) binds only `§N`/`§ N`/`section N`
  alternatives; the generic doc-name group remains ONLY for refs that
  carry no §N at all (`[doc-hashes docs/ring0/ABI-FREEZE-1.0.md]`).
- `what_keys` gives `§N sha256:` rows their real keys —
  `[f"§{n}", f"§ {n}", f"section {n}"]` (the §N IS the row's key; it
  is never in `where` on the doc-hashes section).
- `key_hit` matches `§N`/`section N`/`§ N` keys on word boundary —
  `§30` cannot ride `§3`.
- `marker_surface_amendment` returns `""` on <3-cell rows — a
  malformed row names nothing (fail closed, no whole-row widening).
- F-EVID-REV-1-5 folded in: arm/body/stub/tail/cfg-block rows whose
  pattern carries no `SYS_*` token fall back to their pattern-name
  tokens instead of empty what (the wedge was fail-closed the wrong
  way — now keyable, still boundary-matched).

**Proofs (verbatim).** On the same shadow: §8 prose rewrite + marker
naming only `conformance/abi-freeze-1.0.manifest.txt` → **FAIL** (was
PASS); §8 drift + marker `ABI-FREEZE-1.0.md §8` → **PASS**; §3 row
drift + `§30` marker → **FAIL**; <3-cell §13 row + drift → **FAIL**;
§3 row drift + generic `abi-freeze` marker → **FAIL**; §3 drift +
`§3 row N` marker → **PASS**.

## 9 notes — dispositioned

| Note | Disposition |
|---|---|
| F-EVID-REV-1-3 bounds-statement incompleteness | **Documented** — §8 now enumerates the residual classes verbatim: impl-private decls, macro-generated items, `use`, fn-local items, derive/doc attr content, comment-only edits, `pub union`, lowercase `pub const`/`pub static`, `pub extern` blocks, multi-line/generic impl heads, brace-next-line struct/enum heads (`NAME ;` unit rows). **Proof**: `pub union`/`pub static`/`pub extern`/lowercase `pub const` census across all 15 watched files → zero hits — none live in the watched set today. |
| F-EVID-REV-1-4 ilc mask left-boundary | **Fixed** — `(^|[[:space:]])mask=` and `(^|[[:space:]])target_count=` on all three greps in `tools/verify-r02b-ilc-log.sh`; right anchors preserved; `premask=` no longer rides. |
| F-EVID-REV-1-5 empty-what arms wedge | **Fixed** — non-SYS arm/stub/tail/cfg-block rows fall back to pattern tokens (folded into the 1-2 fix above); self-test legs 10/11 assert PASS-under-key + FAIL-unmarked. |
| F-EVID-REV-1-6 decisions/ subdirectory invisibility | **Fixed** — census is `rglob("*")`; a file in any subdirectory hashes under its relative path (`nested/SUB-0001.md sha256:` asserted in self-test leg 10; the flat output is byte-identical on the live tree — decisions/ has no subdirs today). |
| F-EVID-REV-1-7 match-sites comment inflation | **Fixed** — dispatch-start and match-sites count `match syscall_num` on `strip_comment(l)` only; `//` mentions cannot inflate or mislocate (self-test legs assert `match-sites = 1` next to a comment carrying the phrase; live tree unchanged — count stays 1). |
| F-EVID-REV-1-8 slicer under-slice | **Leave-inert (proven)** — the under-slice needs a dedented `//` comment or item at ≤ the fn-decl indent inside a fn body; the watched sources are rustfmt-shaped — body comments sit at body indent, always > decl indent. **Named proof**: census of every `//` line inside fn bodies across `kernel/src/syscall/{abi,mod}.rs` + `shared/src/*.rs` → all at indent ≥ fn-decl indent; zero violation shapes. The bound stays theoretical, exactly as the review assessed. |
| F-EVID-REV-1-9 decision-file self-attestation | **Leave-inert (inherent bound)** — a decision row names its own surface; the check binds drift to names, never names to intent. **Named proof**: the contract itself — `marker_surface_decision` reads only the file's own surface/referenced-rows section; no external oracle exists at this layer. Documented bound, unchanged. |

## Manifest regeneration honesty

The committed manifest was regenerated (`python3
tools/freeze_manifest.py -o conformance/abi-freeze-1.0.manifest.txt`)
AFTER the §8/§13 doc edits so its own sha256 cells are included.
`ABI-FREEZE-1.0.md` §8 gained the literal-§N-binding clause + the
residual-bounds enumeration; §13 gained the `| evid-r1-corr |` row
whose **Surface-touched cell names all eight recovered rows** plus the
tool/doc changes — verified: old committed → new derived drift (10
rows) is covered by that single marker under the NEW binding
(`PASS (amendment-backed drift): 10 drifted row(s) covered`), and the
regenerated committed manifest is byte-identical to re-derived
(`tools/check-abi-freeze.sh` → `PASS: frozen surface identical`). A
manifest that fails its own scope check is not a fix; this one passes
on the same gate.

## Self-test corpus — extended at equal-or-greater

- `tools/test-freeze-manifest.sh` — **15 legs, green**: the underflow
  class's adversarial leg (multi-line `pub fn` sig + `pub struct`/
  `pub const` below → enumeration asserted, incl. impl-member
  `Self::` qualification past a multi-line member sig); the review's
  `pub escape_field` drift verbatim (manifest MUST differ);
  `;`-terminated decl member-depth; single-line parity; comment-exact
  match-sites; subdirectory decisions census.
- `tools/test-check-abi-scope.sh` — **11 legs, green**: generic-marker
  §8/§3 FAIL (the review's verbatim escapes), real-§N PASS,
  `§30`-boundary FAIL, malformed <3-cell FAIL, non-SYS fallback
  PASS/FAIL pair, identical PASS, unmarked FAIL.
- The four predecessor `test-verify-*` scripts keep their adversarial
  fixtures untouched (asserted in `r_evid_r1_corr.rs`).

## Re-aims — equal-or-greater

Every predecessor pin this tree change flips admits
`r_evid_r1_corr` / `| evid-r1-corr |` at equal-or-greater, each marked
`// Re-aim (evid-r1-corr): …`: the `r_evid_rev1` mechanism pins flipped
to assert the FIXED mechanisms (the FN_RE span accounting, the census
now asserting the eight items ARE enumerated, the doc-hash binding
fixes, the ilc left-anchor, the rglob census); last-mod disjunctions
admit `pub mod r_evid_r1_corr;`; last-row gates admit
`| evid-r1-corr |`; SUCCESSORS unions and the nine-file size censuses
grew +1 again (52/45/43/40/39/36/46/48/35). Manifest hash cells in
existing pins re-derive to the NEW manifest — they pin shape and
drift-resistance, not the old manifest bytes.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — green.
- `tools/check-abi-freeze.sh` — `PASS: frozen surface identical to
  committed manifest` on the regenerated manifest.
- `cargo check -p veridian-kernel` — clean.
- `tools/test-freeze-manifest.sh` 15/15 ·
  `tools/test-check-abi-scope.sh` 11/11.
