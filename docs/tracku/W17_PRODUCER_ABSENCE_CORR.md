# W17-PRODUCER-ABSENCE CORR -- corrective lane

Closes all four findings of the hostile review
`rev-w17-producer-absence`
(`kernel/logs/rev-w17-producer-absence/REVIEW-W17-PRODUCER-ABSENCE.md`,
verdict REVISE -- 0c/0M/2m/2n). This branch
(`corr/w17-producer-absence`) is based on `wave1/integration`
tip `32c9bcca8` with the unmerged review head `1e82f48c8`
fused in (END-admit union on `TRACK-U-NATIVE-USERLAND.md` +
`kernel/tests/r01a-host/src/lib.rs`). All edits are leg-side
(`vmm_smoke`, test-domain) plus docs/bookkeeping -- zero
`kernel/src`/`shared/` bytes, zero edits to the review pin
file and zero edits to the review doc's findings (the addendum
is append-only).

## F-W17PA-REV-1 (m) -- rdmsr reply writes the EDX:EAX pair

Finding: the lane's fix wrote `VCPU_REG_RDX = 0` on every RAX
rdmsr reply, which truncates the door model's own 64-bit
answers -- `Lapic::read` returns `(icr_hi << 32) | low` for
`LAPIC_ICR` (0x830), `self.tsc_deadline` (u64) for
`LAPIC_TSCD_MSR` (0x6e0), `self.apic_base` (u64) for
`LAPIC_BASE_MSR` (0x1b), and `msr_read_kind` maps FS/GS base
(0xC000_0100/0101) onto the leg's u64 shadows.

Closure: `vmm_smoke/src/linux_leg.rs` rdmsr arm now writes
`VCPU_REG_RAX = v & 0xffff_ffff` and `VCPU_REG_RDX = v >> 32`
-- the architectural EDX:EAX pair. Unmodeled MSRs (v = 0)
still read EDX=0, so the original stale-RDX wedge fix is
preserved (`rdmsrq_safe` sees a real zero pair, the guest's
own `!base` skip still runs); modeled 64-bit replies now keep
their high half. The mechanism comment was rewritten to state
the pair shape while keeping the observed wedge narrative
verbatim (`rdmsr lands EDX:EAX`, `stale_rdx << 32`). The lane
doc's fix section and its "Discipline kept" line are updated
to match. `defect_m_w17pa_rev1_rdx_reply_shape` -> green.

## F-W17PA-REV-2 (m) -- exactly one park-drain arm

Finding: the pf-delivery merge union placed an identical
`w15_inj_in_flight` resume arm at the TOP of the park loop,
ahead of `w15_park_service`; nothing inside the service call
can flip the flag, so the lane's post-debit arm (which
carried `w15_slot_drains += 1` and the `halt_streak = 0`
progress reset) was unreachable dead code -- the drain census
could never increment again and the 48-streak bound class was
reopened.

Closure: the loop-head duplicate is deleted; the lane's arm
(after `w15_park_service` + the `polls` debit, before the
deliverable pick) is now the sole in-flight check in the park
loop and owns resume + drain census + progress reset
together. Position rationale: the post-service position is
the shape the impl lane froze and the canonical run measured
(249 drains = 249 polls at lane base) -- the service debit is
the poll's own accounting, and the flag cannot transition
inside the loop, so checking after the debit is equivalent
reachability with honest bookkeeping. The frozen impl pin's
400-byte drain window (anchored on `w15_park_service(&mut
park);`) resolves unchanged on the surviving arm.
`defect_m_w17pa_rev2_park_drain_single_arm` -> green.

## F-W17PA-REV-3 (n) -- `w17 task` prints split fields

Finding: `w17 task pid=` printed the packed
`(tgid << 32) | pid` u64 under the name `pid`
(`4294967297` for pid1 `swapper/0`).

Closure: the probe now prints `pid=<low32> tgid=<high32>` --
`pid & 0xffff_ffff` and `pid >> 32` decoded at print time;
the `w17 t` stack-correlation prefix prints the same low word
so stack rows still correlate with their task line. The lane
doc's instrument description names the `pid=/tgid=` field
split. `defect_n_w17pa_rev3_task_pid_fields` -> green.

## F-W17PA-REV-4 (n) -- single-ownership + census-site contract

Finding: the starvation-lane overlap contract -- a second
resume arm anywhere in the park loop shadows rather than
double-resumes (`w15_resume_pending` is idempotent), and the
door refusal census moved off the park pick (under merged
truth `defer=0` while refusals ride the serviced-exit storm).

Closure: verified and recorded. `w15_resume_pending` is a
bool latch -- a second `= true` cannot double-fire the
resume; the hazard class is reachability shadowing, exactly
F-2's lived example, so the surviving arm's comment now names
itself the sole in-flight check in the loop and warns that a
sibling arm would shadow rather than double-resume. The
refusal census site is named honestly: door refusals are
counted at the refusing `vm_inject_interrupt` callsites in
the serviced-exit chain (`w16_deferred` / per-callsite
refusal prints); the park pick is not the refusal counter --
it rides the drain arm instead.

## Discipline kept

- Zero `kernel/src`/`shared/` bytes -- the fixes are all
  leg-side (`vmm_smoke/src/linux_leg.rs`), test-domain only.
- Zero edits to `r_rev_w17_producer_absence.rs` and zero
  edits to the review doc's findings -- the addendum is
  append-only.
- The frozen impl pin's drain window still resolves on the
  surviving arm (service-debit position kept); only
  `rdmsr_rdx_zero_verbatim` goes red by design -- it asserts
  the superseded `VCPU_REG_RDX, 0` shape the review rejected.
- US-ASCII on all authored text; em-dash written `--`.
- `corr/w17-producer-absence` carries the fused review head,
  so the defect pins run on this tree.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
- `rustfmt +nightly-2026-09-02 --edition 2021 --check` on the
  touched files (own file clean; pre-existing lib.rs drift not
  reformatted).
- Carrier run `kernel/logs/corr-w17-producer-absence/
  carrier-release.host-smp1-m768.log` (leg behavior changed:
  reply pair, single drain arm, split print fields).

Verbatim gate tails + EXPECTED-RED list live in the sidecar
`kernel/logs/solo-integration/corr-w17-producer-absence.cmd.txt`.
