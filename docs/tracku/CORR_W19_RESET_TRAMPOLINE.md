# CORR-W19 Reset Trampoline -- corrective leg

Lane `corr-w19-reset-trampoline` (corr/w19-reset-trampoline off
origin/wave1/integration @26dd4ef91) closing all four findings of
the hostile review `rev-w19-reset-trampoline`
(`kernel/logs/rev-w19-reset-trampoline/
REVIEW-W19-RESET-TRAMPOLINE.md`, verdict REVISE 0c/1M/2m/1n,
merged via PR #256). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w19_reset_trampoline.rs`) and
zero edits to the review doc's findings (append-only corrective
addendum) -- all four `defect_*_w19rt_rev*` pins flip green via
the production fix in `vmm_smoke/src/linux_leg.rs` only. Zero
`kernel/src`/`shared`/`tools` bytes.

## Finding -> fix map

**F-W19RT-REV-1 (M) -- escalated inject is entry-invalid under
PE=1.** `w19_deliver_verdict` now takes the reported exception's
error code (`err_code: Option<u64>`, handed `_err_code` at the
arm) and gates every emitted inject on the VM-entry legality
rule it can predict: `carry(v)` = not code-carrying(v), or
`(v == reported && code present) == CR0.PE`. The escalated
`Inject(fault_vec)` stage (fault_vec in {11,13,14} -- all
code-carrying, none the reported vector, so unpaired by
construction) now fires only when `carry(fault_vec)` holds --
i.e. under PE=0+UG, where an unpaired code-carrying vector is
legal. Under PE=1 the stage is bounded and the cascade falls
through to the gate-8 stage (BoundDf/Triple), exactly the
prescribed bound. A new `W19Dlvry::BoundDoor` verdict names the
class of "the cascade picked a vector the door cannot legally
carry this pass": the arm prints `w19 bound: inject door cannot
pair v=` once per storm, latches the same reset door the triple
arm rides (`w17r reset req bound @exits=` -- reqs/pending, not
the triple counter), and past `W17R_MAX_RESETS` ends the leg at
`w19 bound: door past reset door`. The doomed inject the w16
pfprobe abort recorded (`ii=0x8000030e` ->
`vm_instruction_error=0x7` -> `w4 vcpu_run FAILED`) is never
emitted.

**F-W19RT-REV-2 (m) -- "#DF inexpressible" was wrong.**
`Inject(8)` is legal when the report pairs: SDM 24.8.3
prescribes vec 8 / hw-exception / bit 11 = 1 / code 0, which is
exactly what the door produces for `reported_exception` =
(8, Some(0)). The vec==8 case now decides on gate 8 itself,
ahead of the pinned Ok-early-return arm: `Ok + carry(8)` ->
`Inject(8)` (a reflected #DF rides the pinned
`vm_inject_interrupt(vm_cptr, vec8)` call), `Ok` uncarryable ->
`BoundDoor`, else `Triple`. The surviving constraint is named
honestly: a #DF *synthesized* by the cascade (vec!=8 report)
carries no pairable code. Enum and arm comments corrected; the
impl pin's proven-absent assertion now says the literal arg is
absent while the semantic inject is reachable.

**F-W19RT-REV-3 (m) -- real-mode delivery mis-modeled.**
`w19_gate_state` models CR0.PE=0 as the IVT it is: 4-byte far
pointers at `vec * 4`, `gate_size = 4u64`, IDTR.limit bounding
the 4-byte unit (SDM 20.1.1), four readable bytes as the whole
verdict -- no present bit is invented. The wedge census reads
the same geometry. The inject side is PE-aware through
`carry()`: under PE=0+UG a paired code forces bit 11 = 1 where
the SDM requires 0, so the paired inject goes entry-invalid and
bounds instead.

**F-W19RT-REV-4 (n) -- residual honesty.** The wedge census now
prints the gate verdict the cascade consumes (via
`w19_gate_state`: `present`/`notpres`/`blim`/`unmap`) beside the
translation verdict (`ok`/`np`/`hole`), and a Hole that maps to
Ok prints `unproven` rather than `present` -- the re-wedge
residual named at the source. The impl doc names the Hole -> Ok
residual (a truly dead table page the gmap cannot read still
lets the plain reflect land, re-wedging the storm class). The
lib.rs END-side drift `w19_deliver_vector` is corrected to
`w19_deliver_verdict`.

## Discipline kept

- Zero `kernel/src`, `shared/`, `tools/` bytes -- vmm_smoke is
  the test domain; the fix lives in `w19_gate_state`,
  `w19_deliver_verdict`, `w19_wedge_census`, and the delivery
  arm only.
- Frozen verbatim needles preserved: the pinned match arms
  (`W19Gate::Ok => return W19Dlvry::Inject(vec)`, the
  BeyondLimit/Unmapped/NotPresent vector literals,
  `W19Gate::Ok => W19Dlvry::BoundDf`, `_ => W19Dlvry::Triple`),
  `off + gate_size - 1 > idt_limit`, `idt_base & 0xFFFF_FFFF`,
  `lo & (1 << 47) == 0`, `W19Walk::Hole => return W19Gate::Ok`,
  `vm_inject_interrupt(vm_cptr, vec8)`, the `w16 inj`/`w16 ref`
  literals, the `w17r reset req triple @exits=` latch line, and
  both bound prints `w19 bound: gate8 ok,` / `w19 bound: triple
  past reset door`.
- Two needles re-aimed inside this lane's own pin file only
  (`/* Re-aim (corr-w19-reset-trampoline): ... */`): the vec-8
  arm shape (the old `if vec == 8 { return Triple }` is now the
  gate-8 match) and the call-site signature (`_err_code` arg).
- Same-door discipline: all delivery still crosses
  `vm_inject_interrupt(vm_cptr, ...)` -- no second inject path.
- The rev `cascade_structure_rederived` green pin asserts the
  pre-corr call-site literal `w19_deliver_verdict(&gmap,
  vcpu_cptr, vec8)` verbatim (close-paren included): the honest
  signature change re-derives it red. Zero rev-file edits --
  integrator-owned expected-red, classified in the sidecar.
  `review_bookkeeping` also re-derives red by design on any
  corr edit under `vmm_smoke/` (frozen scope predicate).

## Evidence

- Carrier re-run committed:
  `kernel/logs/corr-w19-reset-trampoline/
  carrier-release.host-smp1-m768.log` (+ `.cmd.txt`) -- same
  recipe (`--linux-guest-carrier --cpu host --smp 1 --memory 768
  --release`) with the ext-reset sysrq initramfs swapped over
  `target/linux-guest/initramfs.cpio` (the runner hard-reads
  that path; `tools/build-ext-reset-initramfs.sh` output, guest
  kernel .config sha identical to the canonical recipe),
  .gitignore negation
  `!kernel/logs/corr-w19-reset-trampoline/**/*.log`. The
  corrected census prints the two-field gate lines
  (`gate8=0x40:ok:notpres`, `gate14=0x70:ok:notpres` on the
  canonical wedge state) while the wedge still lands
  `v=0xe -> triple` + `w17r reset commit n=1 gen=1` verbatim.
- SURFACED DEFECT (integrator-owned, pre-existing at base --
  recorded in the sidecar, not chased): the committed log ends
  at `w17r reset commit n=1` -> `[USERFAULT] ring-3 fault ...
  parking thread 7` (vector 14, rip 0x4017a6 inside a
  `linux_leg::run` closure, cr2 1 KiB below the 32 KiB
  domain-stack floor) -- the w14-userfault stack-underrun class
  inside the SYS_VM_RESET commit rebuild. The identical park
  reproduces on the unmodified base leg (26dd4ef91, throwaway
  span bump only, rip 0x401772), so it is a pre-existing defect
  in the vm-reset-op-era commit path that no HEAD-level run had
  exercised under the ext-reset guest -- canonical's leg
  predates the current commit path (its log prints no `gen=`).
  Zero of this lane's functions are on that call chain.
- Sidecar `kernel/logs/solo-integration/
  corr-w19-reset-trampoline.cmd.txt` with VERDICT / SCOPE /
  FINDINGS CLOSED / EXPECTED-RED / GATES.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<worktree> cargo test --manifest-path
  <worktree>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src
  bytes)
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  clean
- rustfmt (+nightly-2026-09-02, edition 2021) on authored files
  only; US-ASCII on all authored lines.
