# REVIEW-W4-VCPU-SREGS-LIVE-WRITE — hostile independent review of `w4-vcpu-sregs-live-write`

Lane under review: `feat/w4-vcpu-sregs-live-write` @ `bc431d4d` (PR #60),
base `wave1/integration` @ `f032cb11`-era lineage (the feat branch's own
merge point; this review was cut on the feat head, not the integration
tip). Claim: the SYS_VCPU_SREGS `OP_WRITE` live-write gap question left
open by `w2-vcpu-sregs-72` (A-30-1) is answered **verified-complete** —
the mechanism was already end-to-end in production code (door write →
staged `VcpuSregImage` + dirty bit; a KICK-consume run never dispatches
a backend so dirty survives; the next real entry's resume arm applies
only the dirty set; post-exit sync folds the VMCS back into the image),
and the lane's deliverable was the missing K-class evidence leg: a
mid-run `ds.base 0x4000→0xc000` write on a parked, previously-entered
vCPU that rode through two KICK-consume runs and applied as exactly one
door field at the post-kick `vmresume`, shifting the zeros-tail
`add [bx+si],al` fault to `EPT_VIOLATION p0=0xc000` under nested-VMX KVM.

**Verdict: REVISE — 0c/0M/0m/3n.** The mechanism and the evidence leg
both survived hostile re-derivation on this host: the whole source path
(door → image → dirty → resume-apply → post-exit sync) re-reads exactly
as claimed, the parked-window in-flight shape is airtight at the latch
semantics, and the lane's own QEMU/KVM nested-VMX run reproduced
byte-for-byte on independent re-execution (LAPIC calibration jitter, one
serial-interleave order, and the timeout pid excepted). The three
findings are evidence/doc accuracy nits only — a stale carrier label
institutionalized in the new chain gate, a mechanism misattribution in
the honest bounds, and a loose defined-term in the ledger row. No
production-code change is required.

## Method (independent; nothing trusted from the lane's own pins)

All re-verification is against the lane head `bc431d4d`, read-only on
production files (`kernel/src`, `docs/ring0`, the frozen surface). The
lane's pin file was read for scope; every assertion below was re-derived
from source and from this host's own runs.

1. **Full host suite re-run** — `cd /tmp && RUST_MIN_STACK=16777216
   R01A_HOST_REPO_ROOT=~/worktrees/rev-w4-sregs-live cargo test
   --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`:
   7104 passed / 51 failed / 19 ignored at the feat head — identical to
   the lane sidecar's tail; all 51 failures are the batched lane-head
   census-drift class (`left: 475 right: 474`), and the lane's 8 pins
   are green.
2. **K-class leg re-executed on this host** — `tools/
   run-w4-sregs-live-write.sh` (the lane's tracked runner) under KVM
   nested-VMX (`/dev/kvm` needed `sudo -n chmod 0666` — the same
   workaround the lane's sidecar records for its own host; kvm_intel
   `nested=Y`; host CPU Xeon Platinum 8559C vs the evidence host's
   8375C — sidecars record per-run hardware verbatim). CHAIN_EXEC
   consumed all 69 markers in order; `marker_misses=0`; the panic gate
   clean; PASS. The serial diff vs the committed
   `kernel/logs/w4-vcpu-sregs-live-write/w4-sregs-live-write.log` is
   exactly three lines: the LAPIC calibration constant, the
   `[vmm_smoke] alive tid=` interleave order with the init line, and
   the timeout pid — no content drift. The committed log's sha256
   recomputes to the lane's recorded value
   (`3df2aa3a387c67b583da32df14d4a85117fe4f60bbee045727893e24c6ef6c11`).
3. **Source-path re-derivation, line by line** —
   `cap/space.rs::vcpu_sregs` (door: CSpace-root gate, `Vcpu`+WRITE,
   `require_valid_cdt`, blocking `latch.lock()`, `dying` →
   `VcpuDying`, `run_state != Parked` → `VcpuNotParked`, then
   `VcpuObject::sregs`); `vm.rs::sreg_write` VMX arm →
   `vmcs.sregs.set` → `self.dirty |= 1 << idx` (vm.rs
   `VcpuSregImage`); `vmxrun.rs` resume arm — `first_entry =
   vmcs_clear || !ever_entered`, else-arm runs
   `vmx::apply_sregs_to_vmcs` (dirty-only `vmwrite_checked` of
   `sreg_effective`, `clear_dirty` after the loop, returns the count)
   and prints `door fields applied` only `if applied > 0`; post-exit
   `mark_vmcs_launched` → `sync_sregs_from_vmcs` (all 40 fields via
   `sregs.sync` — writes `fields[]` only, dirty untouched) →
   `advance_guest_rip` → exit-fold `kick_pending.swap` → pause fold.
4. **Parked-window audit** — `VcpuRunState` has exactly two variants
   (`Parked`, `Entered { cpu, runner }`); `Entered` is assigned only
   inside `run()` at vm.rs:1470 under the latch and `Parked` is
   restored at :1586 on every return path before the guard drops.
   The door takes the same latch *blocking* — so it can only ever
   observe `Parked` and `VcpuNotParked` is unreachable today (a
   typed backstop, exactly as the doc names it).
5. **Kick-consume non-dispatch** — the generic
   `kick_pending.swap(false, AcqRel)` at vm.rs:1477 sits *before*
   `entered_backend = true` and returns `Ok(VmExit::Kick)` — no
   backend dispatch, no apply, no sync. Verified in serial: zero
   `door fields applied` and zero `VM-entry` lines between the write
   marker and the post-kick apply marker.
6. **Guest-only table + wire space** — `SREG_VMCS_FIELDS` recounted:
   exactly 40 `VMCS_GUEST_*` encodings, zero `VMCS_HOST_*` in the
   table span; `sreg_effective` clamps CR0 `(v|(f0&!(PE|PG))|NE)&f1`
   and CR4 `(v|f0)&f1`, every other field verbatim; wire ids 19–58
   (`VCPU_REG_END=19`, `VCPU_SREG_END=59`); `SYS_VCPU_SREGS=72`
   dispatch at `syscall/mod.rs:6661` → `space.vcpu_sregs(...)`.
7. **Blob disasm re-derived** — `vmm_smoke/payload/blob.bin`: 0x27
   `mov ax,[0x2000]` (→ EPT@0x6000 door-shifted), 0x2a `hlt` (→
   `advance_guest_rip` to 0x2b), 0x2b+ zeros tail `add [bx+si],al`
   with bx=si=0 → the post-kick fault gpa is `ds.base + 0` exactly.
   The counterfactual is pinned: without the mid-run write the fault
   would land at 0x4000 (the first-entry image's ds.base) — the
   shifted 0xc000 proves the write reached the VMCS, not just the
   staged image.
8. **Bookkeeping** — zero production bytes verified (9-file diff:
   doc + TRACK-U row + pin file + lib.rs ×3 + runner + committed
   serial/sidecar — kernel/src/shared/init/bootloader untouched);
   `check-abi-freeze.sh` PASS; `cargo check -p veridian-kernel
   --target x86_64-unknown-none` clean; TRACK-U census recounted
   (feat head = 475 rows; the brief's "477+1" figure is a miscount —
   this lane's own row makes it 476).

## VERIFIED (the claims that held)

- **The live-write mechanism is real and already end-to-end.** Every
  step re-read at source: `sregs.set` marks `dirty |= 1 << idx` at the
  door; the else-arm in `vmxrun.rs` applies only dirty fields via
  `vmwrite_checked(sreg_effective(...))` and clears the mask after the
  loop; `sync_sregs_from_vmcs` folds all 40 VMCS fields back through
  `sregs.sync` which touches `fields[]` only — an authored field that
  never applied stays dirty AND stays authored (the sync comment says
  exactly this). There is no path where a parked-window write is lost:
  if the VMCS is still current it applies on the next entry; if the
  VMCS was displaced (`vmcs_clear`) the entry takes the first-entry arm
  and `configure_vmcs_guest_state` writes the whole image including the
  authored field; if the entry faults after apply, dirty is already
  cleared but `fields[]` still holds the authored value for the next
  configure; if the apply itself faults mid-loop, `clear_dirty` never
  runs and the next entry retries idempotently.
- **The parked window is the only door-visible state — proven, not
  assumed.** Two-variant enum, both writes inside the latch span, the
  door's blocking `lock()` before the `run_state` read. A door write
  while the vCPU is inside VMX non-root cannot be expressed;
  `VcpuNotParked` is the typed backstop exactly as the doc claims.
- **Kick-consume runs never dispatch a backend.** Source ordering plus
  the committed serial both show the bit riding through untouched —
  this is the load-bearing sub-claim for "dirty survives mid-leg
  kicks", and it held.
- **Host-only fields stay unreachable by construction.** 40-entry
  guest-only table, no host id in the wire space — counted, not
  trusted.
- **The evidence leg is genuine K-class and means what the doc says.**
  Reproduced on this host: write → two `KICK (class 16)` consumes →
  `1 door fields applied` (exactly ds.base, no flood apply) →
  `EPT_VIOLATION p0=0xc000`. The doc's own honest bound is accurate —
  this proves one field on one backend; the machinery is field-agnostic
  over the 40-entry table.
- **The CR0/CR4 clamps are the only field conditioning** — re-derived
  at `sreg_effective`; all other fields apply verbatim.
- **Evidence hygiene otherwise clean.** The committed serial sha256
  recomputes exactly; the run sidecar carries the verbatim
  `carrier_cpu=` line and env probe; the chain gate's 69 markers all
  exist in order; the timeout-kill line is present by design (guest
  idles after the terminal marker); `ever_entered=true` at teardown;
  zero production bytes confirmed by my own diff.
- **Lane grammar.** TRACK-U END row present at 475 with correct cells;
  MODS/ROWS sorted inserts correct; `pub mod` at lib.rs END; PR base
  `wave1/integration`.

## FINDINGS

**F-W4VSL-REV-1 (n) — the committed serial's `vcpu paused
(never-entered)` marker asserts a false posture on this leg, and the
lane's new chain gate institutionalizes it.**

`vmm_smoke/src/main.rs:824` prints `[vmm_smoke] vcpu paused
(never-entered)` after `vcpu_pause(vcpu_cptr)` — the same `vcpu_cptr`
that on the K-class leg has already run six named exits
(`vcpu_run[4] exit=EPT_VIOLATION p0=0x6000`, the post-run sreg
read-backs, the mid-run write itself at :367, and `[TEARDOWN] vCPU 1
freed ever_entered=true` 25 lines later at :408). The parenthetical is
a stale label from the marker's TCG-posture origin (phase 30.6, where
`vcpu_run` refused before any entry and the vCPU genuinely was
never-entered). The lane authored a new `CHAIN_EXEC` ordered gate
(`tools/run-w4-sregs-live-write.sh:418`) that *requires* this marker on
a leg where it is false, and committed the serial unannotated — so the
evidence file internally contradicts itself (paused "(never-entered)"
vs teardown `ever_entered=true`). Harmless to the claim but sloppy
evidence hygiene in the exact artifact this lane exists to produce.
FIX: make the carrier marker posture-neutral (`vcpu paused`) or honest
(`paused (ever_entered)`-style), update the chain marker to match, and
note the rename against the committed serial. Expected-red pin
`defect_n_w4vsl_rev1_never_entered_label_stale`.

**F-W4VSL-REV-2 (n) — the honest bound attributes "the staged-image
contract" to the SVM arm, which has no staged image.**

Doc §Honest bounds: "the apply/sync machinery is field-agnostic over
the 40-entry table and the SVM VMCB arm shares the staged-image
contract". Re-derived at `vm.rs::sreg_write`: `VcpuBackendState::Svm {
vmcb, .. } => vmcb.sreg_write(...)` — the Svm variant carries no
`sregs` field at all; the door write lands directly on the VMCB save
area, which IS the guest state (the file's own comment says so). There
is no staged image, no dirty bitmap, and no resume-apply on SVM — the
staged-image contract is the VMX mechanism (ModelOnly stages too but
has no backend apply). The bound's *intent* — "one backend's evidence
covers the claim because the contract is shared" — is also subtly off:
SVM satisfies live-write by construction (direct write), not by sharing
the VMX machinery, so the doc borrows the wrong justification for an
otherwise-true bound. FIX: name the actual SVM shape ("the SVM arm
writes the VMCB save area directly — live by construction, no apply
needed") rather than attributing VMX's staged-image contract to it.
Expected-red pin `defect_n_w4vsl_rev2_svm_staged_image_overclaim`.

**F-W4VSL-REV-3 (n) — the TRACK-U row says "the bit survives
mid-flight kicks"; the leg's kicks were parked-latched, and
"mid-flight" is the subsystem's defined term for the other case.**

The lane's impl row (TRACK-U-NATIVE-USERLAND.md:838): "a KICK-consume
run never dispatches a backend (kick consumed at generic entry →
`VmExit::Kick`), so the bit survives mid-flight kicks". But the kicks
in the evidence leg were latched while the vCPU was **Parked** — the
only posture the door can produce — and consumed at generic entry.
`vm.rs` itself defines "mid-flight" for the opposite case: "a kick
latched mid-flight is instead consumed at the backend's own consume
point (the exit fold)" — a run whose dirty set is applied *before* the
kick consume, so the mechanism the row cites (generic-entry consume →
no dispatch) does not describe it. The claim is true under either
reading — the bit does survive both kick postures — but the ledger row
that later lanes cite mislabels the latch posture and mis-attributes
the protective mechanism. FIX: "parked-latched kicks" (or "kicks
consumed at generic entry"). Expected-red pin
`defect_n_w4vsl_rev3_midflight_kicks_loose_term`.

## VERDICT summary

The live-write claim is **sound at the mechanism and at the evidence**:
the door write lands on the staged image and marks dirty; kick-consume
runs provably never dispatch; the resume arm applies exactly the dirty
set (`1 door fields applied` — no flood apply); post-exit sync folds
the VMCS back without touching dirty; and the shifted-gpa fault is a
counterfactually-pinned proof that the mid-run write reached real VMCS
state under nested-VMX KVM — reproduced byte-for-byte on this host.
`verified-complete` is the right verdict for the lane's own claim. The
three findings are accuracy nits in the lane's evidence/doc surface (a
stale carrier label baked into the new chain gate, a mechanism
misattribution in the honest bounds, and a loose defined-term in the
ledger row) — REVISE requests a wording/marker-level corr pass; no
production-code change is required.

Review pins:
`kernel/tests/r01a-host/src/r_rev_w4_vcpu_sregs_live_write.rs`
(door-path re-derivation, parked-window latch audit, kick non-dispatch
source+serial window pin, dirty-only apply / sync-preserves-dirty
ordering pins, guest-only table recount + wire-space pin, first-entry
image path pin, ordered committed-serial chain re-derivation, SVM
direct-VMCB ground-truth pin, F-1/F-2/F-3 expected-red defect pins,
review bookkeeping incl. census 476 — 11 tests). Gates: verbatim tails
in `kernel/logs/solo-integration/rev-w4-vcpu-sregs-live-write.cmd.txt`.

## Corrective addendum — `corr/w4-vcpu-sregs-live-write`

Per-finding closure on this corrective head:

| Finding | Closure |
|---|---|
| F-W4VSL-REV-1 (n) | **Closed at the carrier + gates.** `vmm_smoke/src/main.rs` no longer prints `vcpu paused (never-entered)` — the marker is posture-honest: `vcpu paused (ever_entered=<bool>)` driven by a carrier-side mirror of the kernel's `entered_backend` predicate (a non-KICK `Ok` exit ⇒ entered; a KICK-consume return dispatches no backend, so it cannot mark entry). On this leg it prints `ever_entered=true` (matching the teardown line 25 lines later); on the 30.6/refusal TCG legs it prints `ever_entered=false`. Every chain gate that carried the stale label re-aimed — split by what consumes the needle: the reviewed leg's own gate carries `vcpu paused (ever_entered=true)`; the never-entered TCG legs (`run-r30-6-tcg.sh`, `run-r36-1-tcg.sh`) keep `(ever_entered=false)` (`r41_3`'s runner needle re-aimed in place); the sibling KVM runners (`run-w1-vmx-kvm.sh`, `run-w2-sregs-kvm.sh`) shortened to the posture-neutral `[vmm_smoke] vcpu paused` because their chain markers are ordered-matched onto committed serials that keep the stale line verbatim. The committed serial keeps the stale line verbatim (sha256-pinned evidence); the rename is noted in its `.cmd.txt` sidecar. Expected-red pin `defect_n_w4vsl_rev1_never_entered_label_stale` goes green. |
| F-W4VSL-REV-2 (n) | **Closed at the doc.** The honest bound no longer attributes "the staged-image contract" to the SVM arm — it names the real shape: `VcpuBackendState::Svm { vmcb, .. }` carries no `sregs`/`VcpuSregImage`; `sreg_write` lands directly on the VMCB save area (live by construction — no dirty bitmap, no resume-apply; the staged image is the VMX mechanism). Expected-red pin `defect_n_w4vsl_rev2_svm_staged_image_overclaim` goes green. |
| F-W4VSL-REV-3 (n) | **Closed at the ledger.** The impl row's kick cell reads parked-latched — the leg's kicks were latched while `Parked` and consumed at generic entry (`VmExit::Kick`, no dispatch). The defined in-flight term ("a kick latched mid-flight is instead consumed at the backend's own consume point" — vm.rs, latched-while-`Entered`, dispatched and applied first) is no longer borrowed. Expected-red pin `defect_n_w4vsl_rev3_midflight_kicks_loose_term` goes green. |

Corr conventions: pins at `kernel/tests/r01a-host/src/r_corr_w4_vcpu_sregs_live_write.rs` (5 tests); `pub mod r_corr_w4_vcpu_sregs_live_write;` at lib.rs END; MODS/ROWS sorted inserts; TRACK-U END row (census 476→477) + impl/rev Evidence cells amended; sidecar `kernel/logs/solo-integration/corr-w4-vcpu-sregs-live-write.cmd.txt`; lane doc `docs/tracku/CORR_W4_VCPU_SREGS_LIVE_WRITE.md`. Zero kernel production bytes — the diff is `vmm_smoke/src/main.rs` (marker + `entered_backend` mirror flag), five runner scripts' chain needles, `r41_3`'s re-aimed needle, docs, ledger, and pins. ABI surface untouched (`tools/check-abi-freeze.sh` PASS). The chain's own census cells (`rows, 475`/`rows, 476`) are re-aimed to 477 in place with `Re-aim (corr-w4-vcpu-sregs-live-write)` markers; the batched lane-head census drift stands per convention.
