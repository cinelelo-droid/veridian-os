# corr-w25-ept-fixes -- corrective leg of rev-w25-ept-fixes

Lane: `corr/w25-ept-fixes` off `origin/wave1/integration`
@ `b0484eaf2` -- the review merge itself (parents `8b6624299` /
`8d21dbe0e`; the merge carries the review file
`docs/tracku/reviews/w25-ept-fixes.md`, the frozen pin module
`kernel/tests/r01a-host/src/r_rev_w25_ept_fixes.rs`, and the
integrator's own heal commits).

Verdict: **all four findings CLOSED** -- two integrator-side,
verified green at this base untouched; two fixed here on the
sanctioned defect sites, flipping their frozen defect pins
green by the real code, not by pin edits.

## F-W25EF-REV-1 (m) -- CLOSED (integrator-healed, verified)

The review found TRACK-U:1375 carrying committed diff3
base-marker residue authored by the merge. At this base the
document contains no `|||||||`-leading line;
`defect_m_w25ept_rev1_tracker_orphan_marker` is green.
No lane edit -- verified only.

## F-W25EF-REV-2 (m) -- CLOSED (fixed here)

`invept` issued without an INVEPT capability gate --
`init_bsp_probe` read `IA32_VMX_EPT_VPID_CAP` (MSR 0x48C) but
recorded only the 4-level/WB/AD bits; SDM Vol.3C A.10 bit 20
(INVEPT supported) and bit 25 (type-1 single-context,
informational) went unrecorded, so `flush_retired_invept`
executed the privileged instruction unconditionally.
EPT-capable/INVEPT-less silicon would #UD at teardown rather
than fail closed.

Fix, on the defect site only:

- `EPT_CAP_INVEPT = 1 << 20` and
  `EPT_CAP_INVEPT_SINGLE_CONTEXT = 1 << 25` join the existing
  EPT_VPID_CAP decodes;
- `init_bsp_probe` records `invept_supported` (bit 20) and
  `invept_single_context` (bit 25) into `VmxCapabilities`,
  next to the existing decoded bits;
- `Ept` carries `invept_supported` from the probe;
- `flush_retired_invept` gates the
  `invept_single_context(self.eptp)` issue site on
  `self.invept_supported` -- unsupported returns
  `Err(VmxError::MissingEptCapability)` on the existing
  fail-closed path (root retained, never the instruction).

`defect_m_w25ept_rev2_invept_capability_unchecked` flips
green by the real fix.

## F-W25EF-REV-3 (n) -- CLOSED (fixed here)

The F-EPT-1 path split its error type --
`invept_single_context` returned `Result<(), VmxError>` (the
instruction-helper convention) while `flush_retired_invept`
returned `Result<(), &'static str>` and string-mapped the
typed error away mid-path.

Fix -- one error type on the pair, one flatten at the
boundary:

- `flush_retired_invept` now returns
  `Result<(), VmxError>`; the remote-CPU refusal carries
  `VmxError::InveptUndeliverable` (new enum arm holding the
  teardown-bound reason verbatim), the capability refusal
  `VmxError::MissingEptCapability`, and the helper's
  `VmxInstructionFailed` propagates via `?` typed;
- the vm.rs teardown arm keeps its `Result<(), &'static str>`
  signature and flattens the typed error once at that
  boundary via `invept_err_reason` -- the remote-CPU and
  capability strings reach the caller verbatim, the
  instruction failure keeps its original
  `"VMX EPT flush (INVEPT) instruction failed"`.

`Result<(), &'static str>` stays at teardown because the
SVM arm, the ModelOnly arm, and the quarantine reason strings
are frozen-pinned bytes -- the flatten point is exactly the
type boundary the review named.

`defect_n_w25ept_rev3_error_type_inconsistent` flips
green by the real fix.

## F-W25EF-REV-4 (n) -- CLOSED (integrator-healed, verified)

The merge-resolution heals r41_1 received (`invept` leaving
the absent census; the strict-gpa bound count re-aimed) were
not mirrored onto r41_2:928 and r_vmm_rev1:90. At this base
r41_2:928 carries `heal (integrator, rev-w25-ept-fixes
F-W25EF-REV-4)` with `invept` removed from the absent set,
and r_vmm_rev1's bound census asserts the merged `5usize`;
`defect_n_w25ept_rev4_sibling_lexical_heal_incomplete` is
green. No lane edit -- verified only.

## Discipline kept

- kernel/src grant: **only** `vmx.rs` (consts, `VmxError` arm,
  two `VmxCapabilities` fields, `Ept` field + probe decode +
  issue gate + `invept_err_reason`) and `vm.rs` (the Vmx
  teardown arm `.map_err`). Zero other production bytes;
  zero `vmm_smoke`/`init`/`tools`/`shared`/`libveridian`/`pm`.
- Record surface `docs/verification/ept-products.rs` gains
  the two new caps fields in its `VmxCapabilities` literal --
  required for the extraction to compile; the fixture models
  a part supporting both, so every product count and issue
  tally stands verbatim (re-executed, identical output).
- Frozen surfaces byte-identical: `r_rev_w25_ept_fixes.rs`,
  `r_w25_ept_fixes.rs`, the impl/rev lane docs and sidecars,
  the evidence dirs. The review doc is append-only (the
  addendum above adds, never deletes).
- `limit: 4066` stage_span band unchanged -- the kernel/src
  diff cannot reach the `vmm_smoke` ELF, so the armed literal
  still covers the merged-tip FEATURED demand.
- Per the ext-smp precedent, the pre-corr wire forms are
  preserved verbatim in provenance comments (the old
  `&'static str` signature inside the flush body; the old
  delegation arm above the new one) -- frozen flat needles
  that must keep finding those bytes still do.

## Pins

`kernel/tests/r01a-host/src/r_corr_w25_ept_fixes.rs`:
per-finding healed-state re-derivation (probe decode +
issue gate; unified error type; remote-bound and mask-0
behaviors re-executed on the extracted products), the
defect-pin verbatim check, the literal-window scope guard,
and lane bookkeeping. lib.rs: sorted MODS insert
(`r_corr_w25_epoll` < `r_corr_w25_ept_fixes` <
`r_corr_w25_eventfd`), pair-adjacent ROWS insert
(`| corr-w25-ept-fixes |` after `| w25-ept-fixes-rev |`),
END decl appended after `pub mod r_rev_w25_ept_fixes;`.
TRACK-U: +1 END row `| corr-w25-ept-fixes |`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/
  Cargo.toml --lib -- r_corr_w25_ept_fixes
  r_rev_w25_ept_fixes` -- own pins green; both defect pins
  flipped green; `rev_bookkeeping` red (EXPECTED -- the END
  decl moved, successor-scope drift, integrator-owned).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo +nightly-2026-09-02 check -p veridian-kernel
  --target x86_64-unknown-none --features guest-apic-bus`
  -- clean (pre-existing warnings only).
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none` -- clean.
- Sibling modules re-run: `r_w25_ept_fixes` 5/5,
  `r_ext_ept_correctness` 10/10, `r41_1`/`r41_2`/`r_vmm_rev1`
  43/43 -- all green.

Verbatim tails and the EXPECTED-RED classification live in
`kernel/logs/solo-integration/corr-w25-ept-fixes.cmd.txt`.
