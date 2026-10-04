# CORR-W25 VCPU-INJECT -- corrective leg

Lane `corr-w25-vcpu-inject` (corr/w25-vcpu-inject off
origin/wave1/integration @4743cfa20, the tip carrying the
review's merge) closing the two findings of the hostile
review `rev-w25-vcpu-inject`
(`docs/reviews/REVIEW-W25-VCPU-INJECT.md`, verdict REVISE --
0c/0M/1m/1n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_vcpu_inject.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via real
fixes. Zero `kernel/src`/`shared`/`init`/`libveridian`/
`tools` bytes; the `vmm_smoke` delta is exactly the two
`smp_entry.rs` comment blocks the review named.

Both fixes are narration-layer only: no corrective carrier
re-run is owed -- no runtime bytes changed -- and the
committed carrier
(`kernel/logs/w25-vcpu-inject/carrier-release.host-smp1-m768.log`)
stays the runtime evidence under the frozen pins. Each fix's
obligation is re-derived host-side by
`r_corr_w25_vcpu_inject.rs`: the carrier's `w23` commit
census re-parsed live (21 `w23 inj src=` trace lines, the
per-src fields re-summed) and the full vCPU-cptr door set
re-enumerated off the ABI constants and the libveridian
wires.

## Finding -> fix map

**F-W25VI-REV-1 (m) -- the counters' "BY CONSTRUCTION"
justification was false.** The carrier's own `w23` census
records 21 commits through `SYS_VM_INJECT_INTERRUPT` (row
56) on this very run (`ipi=1 due=11 wake=4 refl=5` at
:29772, one `w23 inj src=` trace line per commit), and every
>=32 commit broadcast-staged on every populated non-dying
vCPU including the AP (`src=ipi vec=0x0xfb` staged the AP's
own call-function vector back onto it). The bound stands --
no scoped commit was ever attempted, and `ap_delivered`/
`bsp_staged` are declared-0 fields nothing can move -- but
"the leg never calls row 56 / no broadcast was committed"
was contradicted by committed bytes. CLOSED: every carrying
surface now names the real reason --

  * `docs/tracku/W25_VCPU_INJECT.md` -- "no scoped commit
    was ever attempted ... no AP-bound send ever rode the
    broadcast door"; the counters never observe row 56's
    commits (the 21 broadcasts that ran were BSP-bound
    deliveries and exception reflections, none an AP-bound
    send).
  * `kernel/logs/solo-integration/w25-vcpu-inject.cmd.txt`
    -- "no scoped commit was ever attempted -- the row-56
    broadcasts that ran were BSP-bound deliveries, none an
    AP-bound send" (the "no broadcast path was exercised"
    claim is gone).
  * TRACK-U `| w25-vcpu-inject |` impl row -- "no AP-bound
    send ever rode the broadcast door" (the "no broadcast
    ever committed" claim is gone).
  * `kernel/tests/r01a-host/src/r_w25_vcpu_inject.rs` --
    prologue + the `bsp_staged=0` census comment carry the
    scoped-commit framing (the "no broadcast was ever
    committed" claim is gone).
  * `vmm_smoke/src/linux_leg/smp_entry.rs` -- the
    `ap_delivered`/`bsp_staged` field docs and the `w25inj
    done:` census comment name the real reason (the
    "leg never calls"/"never commits it" claims are gone).

Re-derived in `corr_rev1_real_reason_named` (the 21 commits
re-counted on the committed carrier, the census src-fields
re-summed, the leg's six `vm_inject_interrupt` callsites
re-grepped, every surface re-read false-literal-free AND
naming the real reason).

**F-W25VI-REV-2 (n) -- "the only vCPU-addressed door"
misenumerated the surface.** RUN (52), PAUSE (53), REGS
(71), SREGS (72) all take `vcpu_cptr`; KICK is the only
vCPU-addressed *event* door and it is vectorless. CLOSED:
every carrying surface now scopes the claim to the event
door --

  * `docs/tracku/W25_VCPU_INJECT.md` -- "the only
    vCPU-addressed *event* door", with the full five-door
    vCPU-cptr set now stated (RUN 52 / PAUSE 53 / REGS 71 /
    SREGS 72 / KICK 76; the four state doors move control
    state, not interrupt vectors).
  * TRACK-U `| w25-vcpu-inject |` impl row -- "the only
    vCPU-addressed *event* door".
  * `kernel/tests/r01a-host/src/r_w25_vcpu_inject.rs` --
    prologue + the `kick_scoped_but_vectorless` comment
    scope to the event door and name the four state doors.

Re-derived in `corr_rev2_enumeration_scoped` (the five-door
set re-enumerated live: the ABI rows re-anchored, every
`pub fn` door body pairing a `SYS_VCPU_*` constant with
`vcpu_cptr` on RDI collected into a set and compared to
exactly {RUN, PAUSE, REGS, SREGS, KICK}; KICK's wire
verified vectorless; row 56's wire verified `vm_cptr +
vector`; every surface re-read overclaim-free).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_vcpu_inject.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- The two defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`
  production bytes; the `vmm_smoke` delta is exactly the
  two named `smp_entry.rs` comment blocks (test domain --
  the review's own enumeration puts them in scope).
- No corrective carrier re-run owed -- no runtime bytes
  changed; the committed carrier stays the evidence.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim gate
  logs committable: `!kernel/logs/corr-w25-vcpu-inject/
  **/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_*_w25vi_rev{1,2}` flip green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs +
  sorted FAILED lists in
  `kernel/logs/corr-w25-vcpu-inject/`.
- `bash tools/check-abi-freeze.sh` -- FAIL `lost marker:
  ee1cbf3a`, PRE-EXISTING and base-identical (audit-30's
  deaf14cb5 healed the stray `||||||| ee1cbf3a` row out of
  ABI-FREEZE-1.0.md section-13 but the manifest was never
  re-baked; the gated regen refuses absent a naming
  section-13 amendment). Integrator-owned, listed not
  chased -- the same classification every lane since
  audit-30 records.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
  -- PASS (the `vmm_smoke` delta is comment text only;
  `linux_leg.rs` itself is untouched -- this gate runs
  because a file under `vmm_smoke/src/linux_leg/` was
  touched).
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file and the corrected impl pin; lib.rs is
  NOT rustfmt-normalized (the crate tree is not
  rustfmt-clean at tip; authored hunks follow file house
  style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The two defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U
  row counters, decl-count censuses,
  `successor_admits`-class last-row/last-mod pins on other
  lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`
  and `r_w24_http_complete`-class hard last-decl asserts)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading
  this lane's docs/TRACK-U/lib.rs/kernel-tests/vmm_smoke
  edits as a touch inside their frozen scopes
  (`zero_(unowned)_production_bytes` /
  `review_bookkeeping` / `lane_scope_is_evidence_only`
  classes) -- the same class every later lane records;
  integrator-owned, green again at the next fuse.
  `r_rev_w25_vcpu_inject::impl_scope_and_merge_topology`
  joins this class: the reviewed lane's frozen scope pin
  asserts zero `vmm_smoke` bytes in its own head-relative
  window, and this lane's declared `smp_entry.rs` comment
  fix lands inside it -- red-by-design on head, classified
  here and in the sidecar.
