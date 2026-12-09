# Lane 8 wave-39 verification — grant-arm census, transport-true route, serial suite, vb_decide, partial-grant honesty

Base: 9d8933df8 (dashboard wave-39 tip; integrator flips
5b77fbaa5).
Branch: orch2/lane8-verify39. Scope: tests/docs only (one
pin module, this doc, and its lib.rs registration lines);
no production code changed. No defect demonstrated in
items 1 to 5. Host-only: QEMU is absent, nothing here was
booted. Evidence grade: TESTED only.

## Verdict

PASS on all five items. The grant landed as one arm: the
reply parent is retyped once, both shell caps mint once
each with badge zero, a refused grant falls back to
SeamBlocked, and MarkReady returns Ok. The transport flag
stands true once, so the production route from Ready is
Server. The serial suite runs 50 tests live, the shared
vb_decide source holds 135 test attributes, and the grant
join short-circuits in retype, slot 12, slot 13 order, so
a partial grant can never advance.

| Item | Verdict |
|---|---|
| (1) Grant-arm census | PASS, reply retype 1 and cnode_mint 2 in the boot window; SeamBlocked fallback 1, MarkReady Ok 1, combined seam arm 0; badge zero 2 with slot and rights literals once each |
| (2) Transport true + ready route | PASS, true declaration 1 and false declaration 0; production guest_route from Ready is Server, Ready without transport and CapGranted stay Conditional |
| (3) Serial suite | PASS, live run Ran 50 tests OK; textual def test_ census 50 |
| (4) vb_decide recount | PASS, source census 135 test attributes |
| (5) Partial-grant honesty | PASS, two short-circuit ANDs and three not-MAX checks in retype, mint 12, mint 13 order by index; false maps to SeamBlocked |

## (1) Grant-arm census — PASS

Recount in lane8_wave39_grant_arm_census_pin over
init/src/main.rs, boot window from boot_vfs_server to
sender_loop. The reply retype
retype_endpoint(vfs_boot::CPTR_VFS_REPLY_ENDPOINT)
censuses once in the window and once file-wide. The
window holds two cnode_mint calls, one
StepOutcome::SeamBlocked (the grant refusal fallback,
also once file-wide), one Step::GrantShellCap block arm,
and one Step::MarkReady to StepOutcome::Ok arm; the old
combined GrantShellCap-or-MarkReady seam arm censuses
zero times file-wide. Badge literals: both mints pass
badge 0 (two occurrences of the zero-comma token in the
arm), the first with SHELL_VFS_ENDPOINT_SLOT and
VFS_SHELL_GRANT_RIGHTS, the second with
SHELL_VFS_REPLY_SLOT and VFS_SHELL_REPLY_RIGHTS, once
each. The granted print (shell caps granted, slots
12/13) and both refusal prints (shell cap grant refused,
readiness publish refused) census once each. The slot
and rights definitions in init/src/vfs_boot.rs census
once each (slots 12 and 13, rights 1 shifted by 1 and
by 0).

## (2) Transport true census + ready route — PASS

Recount in lane8_wave39_transport_true_ready_route_pin.
The declaration pub const GUEST_TRANSPORT_PRESENT bool
true censuses once in init/src/vfs_boot.rs and the false
declaration zero times; the name censuses three times
(doc link, declaration, route use), and the route gate
(state Ready and transport present) censuses once in
route. Behaviorally through the production functions
(the init_vfs_boot module links the production source):
the flag itself is true, guest_route from Ready is
Server, route from Ready with transport true is Server,
route from Ready with transport false stays Conditional,
and both route and guest_route from CapGranted stay
Conditional, so the Server route still requires the
published Ready state.

## (3) Serial suite — PASS

The count 50 is fixture-side execution. Live recount on
this base ran python3 tools/test_serial_log_markers.py
to exit 0 with the unittest summary Ran 50 tests in
0.129s and OK, matching the wave39 growth from 45 to 50.
The pin lane8_wave39_serial_suite_recount_pin
cross-checks the suite textually: 50 test definitions by
independent matches() over def test_, including the
wave39 grant/ready step literals test once. Textual and
live counts agree, so no test reaches the runner by a
generated alias.

## (4) vb_decide recount — PASS

Recount in lane8_wave39_vb_decide_recount_pin over
shared/src/vb_decide.rs by independent matches() over
the test attribute token: 135, matching the integrator
wave39 pin flip from 132 through three more HelloAck
lane5 tests over the 124 pre-wave35 baseline (3 wave35
plus 2 wave36 plus 1 wave37 plus 2 wave38 plus 3 wave39).

## (5) Partial-grant honesty — PASS

Recount in lane8_wave39_partial_grant_honesty_pin over
the grant arm window in init/src/main.rs. One granted
flag joins the reply retype and both mints with two
short-circuit ANDs and three not-MAX checks: the arm
holds one retype and two mints. By index the order is
strict: reply retype, first mint (endpoint slot 12
inside it), second mint (reply slot 13 inside it), so a
failed retype or first mint short-circuits the rest and
no later mint runs after an earlier refusal. The flag
then gates once: true takes the single StepOutcome::Ok
arm, false takes the single StepOutcome::SeamBlocked
fallback in the else branch, in gate, Ok, else,
SeamBlocked order. A partial grant therefore stops the
plan honestly instead of publishing readiness.

## Evidence

Host gates (cargo from /tmp, shared target dir, filtered
runs):

    CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target RUST_MIN_STACK=67108864 cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml lane8_wave39

Result: 5 passed, 0 failed (2209 filtered out). The wider
lane8_ filter: 320 passed, 0 failed (1894 filtered out).
Fixture live run: Ran 50 tests in 0.129s, OK, at exit 0.
Independent recount printed the same counts for items
1, 2, 4, and 5 before the pins were written. QEMU
absent: TESTED only, no boot claim.

Files: kernel/tests/r01a-host/src/lane8_wave39_pins.rs
(new), kernel/tests/r01a-host/src/lib.rs (registration
lines only), docs/validation/2026-12-09-lane8-wave39-verify.md
(this doc).
