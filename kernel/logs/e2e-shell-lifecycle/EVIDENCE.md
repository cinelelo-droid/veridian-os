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

## healed5 (2026-10-12) — F-E2E-SH-4 verified live

`healed5-prompt-and-death-window.log`: the injected LF surfaced via the
READ-arm drain fallback (`[CONSOLE] rx byte=0xa` — IRQ-4 never fired),
the evidence client closed its epoch (`close ack`), the shell HELLOed
in, and `[SHELL] prompt up` printed — first interactive session in the
lane's history at this tip. Phase-7-Part-4 also passed again
(`declared-device retype refused without ownership`).

Residual signature observed: after `[inject] sent: help` the guest
halted within seconds — QEMU exited with no further wire output.
Post-claim kernel prints ride the held ring by design (n-U-2), so a
fatal fault prints blind; the signature matches upstream's OPEN
F-E2E-VFS-5 (spawned-domain door cptrs intermittently resolve
non-Endpoint — `SYS_CALL unexpected-type` on a first dispatch path).
The Phase-8 demand-paging leg also parks at `recv_word` (documented
residual — fault forward never arrives under this QEMU route).
