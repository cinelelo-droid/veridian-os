# W17-CLEAN-REBOOT CORR -- corrective lane

Closes all three findings of the hostile review
`rev-w17-clean-reboot`
(`kernel/logs/rev-w17-clean-reboot/REVIEW-W17-CLEAN-REBOOT.md`,
verdict REVISE -- 0c/0M/2m/1n). This branch
(`corr/w17-clean-reboot`) is based on the review's merge over
`wave1/integration`. All edits are leg-side (`vmm_smoke`,
test-domain) plus docs/bookkeeping -- zero `kernel/src`/
`shared/` bytes, zero edits to the review pin file and zero
edits to the review doc's findings (the addendum is
append-only).

## F-W17CR-REV-1 (m) -- the commit drains kernel-side inject parks

Finding: the commit's defer arm was a one-entry gate on the
leg-local `w15_inj_in_flight` flag (cleared on every counted
exit's RIP read), blind to `staged_inject` /
`staged_inject_tail` / `pending_vector` parks -- door state
`author_vcpu_entry` never touches, so a parked vector survived
the commit into the re-authored boot while the block comment
claimed "the door drains on a counted exit first".

Closure: the commit arm now runs a bounded drain before the
restage. `author_vcpu_entry` writes the regs/sregs image only,
so the kernel-side parks are drained into the pre-reset boot
they belong to: IF=1 is seeded in the about-to-be-discarded
image (an ext-int head then becomes deliverable at the first
clean interruptibility shadow) and at most `W17R_DRAIN_EXITS`
(8) `vcpu_run` entries are driven -- each consume pass lands
at most one head slot, and head + pending latch + the 4-deep
tail bound the queue at six vectors, so the budget covers it
with slack for non-consuming exits. Honest bound kept: the
ABI exposes no inject clear and no occupancy read whose probe
is not itself a destructive commit, so the drain is
best-effort -- a park that outlives the bound (a persistently
blocked interruptibility shadow) crosses the re-author, and
the new `drain=` census field counts drive entries rather
than claiming occupancy gone. The defer arm's comment and the
block comment are rescoped to what the defer actually is: a
leg-local ordering rule on this leg's own door commits, not a
drain. `defect_m_w17cr_rev1_defer_is_one_exit_not_drain` ->
green (the occupancy tokens land inside the defect pin's
commit window as the drain code, not a comment claim).

## F-W17CR-REV-2 (m) -- TRACK-U row reads the committed figures

Finding: the `| w17-clean-reboot |` row quoted :12146 /
"four accepted" / :39722 / exits=5095 against the committed
log's :12147 / five / :39694 / exits=5090.

Closure: the row now reads the committed canonical log's
figures verbatim -- probe skip :12147, five accepted
`w16 inj v=0xe` reflects, starve bound :39694,
`exits=5090`. The corr pin re-derives each cell from the
artifact (line numbers and ledger counts computed, not
trusted). `defect_m_w17cr_rev2_tracker_row_stale_figures` ->
green.

## F-W17CR-REV-3 (n) -- the probe-skip gate is removed

Finding: at merged truth the gate was dead protection --
`inject_demotable` / `inject_pending_demotable` admit the #PF
reflect over a parked 0x40, so the wedge cannot recur, while
the gate permanently dropped the contract probe's accepted
arm on the densest inject profile.

Closure: dropped, per the evidence. The wedge's precondition
is verifiably dead -- the demote machinery is merged at this
tree and pinned green by the review's own
`demote_fix_live_at_merge_tip`; an exception-class commit
demotes a parked ext-int head to `staged_inject_tail` instead
of starving behind it, so the universal #PF reflect always
reaches the guest and the livelock has no path. The gate's
residual effect was pure coverage loss. `main.rs` no longer
calls `w17r_payload_armed` (the helper is removed with it);
`vm_inject_interrupt(vm_cptr, 0x40)` runs unconditionally on
every profile and the refused arm follows as before. Verified
wedge-free on the carrier re-run
(`kernel/logs/corr-w17-clean-reboot/carrier-release.host-smp1-m768.log`:
the accepted probe commits, the early committed reflects land
through the storm window the bisect run wedged at, and the
run closes through the census + teardown). The re-aimed impl
pins assert the restored state; the frozen review pin
`mechanism_verbatim_at_merge_tip` goes expected-red by
design -- it asserts the dropped gate's tokens verbatim and
that drift is integrator-owned (classified in the sidecar,
zero edits to the review file).
`defect_n_w17cr_rev3_probe_gate_dead_protection` -> green
(the early return fires: `w4_payload_armed` is gone).

## Discipline kept

- Zero `kernel/src`/`shared/` bytes -- the fixes are all
  leg-side (`vmm_smoke/src/linux_leg.rs` + `main.rs`),
  test-domain only.
- Zero edits to `r_rev_w17_clean_reboot.rs` and zero edits to
  the review doc's findings -- the addendum is append-only.
- Expected-red by design: `mechanism_verbatim_at_merge_tip`
  (frozen) asserts the dropped gate's tokens in `main.rs`;
  sibling census/extent literals elsewhere are
  integrator-owned drift -- classified in the sidecar, not
  chased.
- The impl lane's `probe_skip_gate_verbatim` and
  `docs_hold_mechanism` pins are re-aimed to the restored
  state with `Re-aim (corr-w17-clean-reboot)` tags.
- US-ASCII on all authored text; em-dash written `--`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
- `rustfmt +nightly-2026-09-02 --edition 2021 --check` on the
  touched files (own file clean; pre-existing drift not
  reformatted).
- Carrier re-run `kernel/logs/corr-w17-clean-reboot/
  carrier-release.host-smp1-m768.log` -- the F-3 verification
  (accepted arm restored, no wedge recur).

Verbatim gate tails + EXPECTED-RED list live in the sidecar
`kernel/logs/solo-integration/corr-w17-clean-reboot.cmd.txt`.
