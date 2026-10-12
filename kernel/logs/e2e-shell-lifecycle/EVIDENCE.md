# e2e-shell-lifecycle — evidence index

## Before/after: the claim-mute wedge (F-E2E-SH-2)

- `preheal2-uart-claim-mute-window.log` — pre-heal boot
  (`/tmp/e2e-run/preheal2`, killed at 1692 lines): `[uart] claimed
  by 17` at line 1687 is the LAST domain output in the log; the
  tail shows only GP-DEBUG noise until `timeout` kills QEMU.
  `uart_claim_poll` diverted ALL `serial_print!` output — including
  the domain `SYS_PRINT` path — into the held ring, muting the
  session ~25min into every boot.
- `healed1-uart-claim-window.log` — same boot point under the heal
  (`/tmp/e2e-run/healed1`): `[uart] claimed by 19` prints, then
  `[CONSOLE]` / `[SHELL] shell registered` / `[init] Phase 7 …`
  markers keep flowing — `serial::print_domain` routes SYS_PRINT
  past the held ring while kernel prints still divert.
- `healed1-phase7-window.log` — init's Phase-7 battery running
  under the heal (Parts 1/2/4 reached on a 2M-line boot under TCG).

## Dead-holder lease sweeps (F-E2E-SH-1)

Session legs driving the sweeps live in
`tools/run-e2e-shell-lifecycle.sh` stages F (filereader + fsbind x3
→ `[VFS] session reaped tid=` / `[TMPFS] session reaped tid=`) and
K (pmprobe exits holding the pm door epoch → `[SPAWN] pm epoch
reclaimed dead-tid=`). Oracle: `OP_PROBE_DEATH` on the registry
(`libveridian/src/ipc.rs`, `registry/src/main.rs`), gated to
badge-0 callers owning a registry row, fail-closed on live/unprovable
targets.

## Run notes

- TCG boot to prompt is ~25+min on this box; prolonged sessions
  need `--timeout` ≥ 3600.
- `/tmp/e2e-run/healed2` is the prolonged run (skip-build, 5400s):
  session-marker harvest lands there; this file updates when it
  completes.
