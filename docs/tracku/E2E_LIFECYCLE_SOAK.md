# e2e-lifecycle-soak -- prolonged lifecycle + recovery soak

Lane: functional-development (`e2e-lifecycle-soak`), heals land
`corr-e2e-lifecycle-soak`.
Base: `origin/wave1-integration` tip `34fbad1e8`.
Vehicle: `tools/run-userland-tcg.sh --e2e-soak --timeout 3000`
(QEMU TCG, COM1 FIFO injection, prompt-gated; `E2E_SOAK_CYCLES`
tunes the cycle count, default 20).

## Harness

`--e2e-soak` shares the e2e-vfs harness surface: it stages the same
three corrupt `user-*.elf` DATA members (bad-magic
`user-corrupt.elf`, short `user-tiny.elf`, phdr-past-EOF
`user-phdr.elf`) and appends `,uart-claim-mirror` to the kernel
feature set (deduped, opt-in only). After the stock U7 chain it
injects the soak block: `E2E_SOAK_CYCLES` cycles of a lifecycle
round plus a per-cycle recovery check. Every send gates on the
next `veridian> ` prompt, never wall-clock; a leg that misses its
prompt inside the budget is recorded, not silent. CHAIN_SOAK (one
`SOAK_CYCLE <n> PASS` marker per cycle + `SOAK_VERDICT PASS n/n`)
and ORDER_PAIRS_SOAK gate the evidence on the deinterleaved
`.scan.log`; the census cells are `iter<i>_soak_*` rows.

Per-cycle legs:

* L1 spawn + complete -- `run echo s<c>` (odd cycles; exits
  `code=argc`) / `run bye` (even; exits `code=0`).
* L2 park-live + kill-by-name -- `run hello` parks live, `ps`
  lists its `pid N live hello` row, the injector resolves the pid
  off that row and sends `kill <pid>` (the shell only takes a
  numeric pid).
* L3 tmpfs round-trip -- `write tmp:sk SOAK-<c>-DATA`, `cat
  tmp:sk`, `rm tmp:sk`.
* L4 blk run -- `run fetch` (vfs `hello.txt` off virtio-blk).
* L5 parked-session probe, rotating c%3: `run bulkread`
  (parks `[BR] parked`, killed by the recovery leg) / `run
  fsprobe` (session-admission read-out, exits) / `run
  filereader` (parks `[FR] parking epochs-held`, killed by the
  recovery leg -- epoch teardown on kill).
* L6 deliberately-failed exec, rotating c%4: `run corrupt` /
  `run missing` / `run tiny` / `run phdr` -- the typed
  `malformed` / `no-such-program` refusals paired with
  `leg run-<tag>: PASS`, followed by continued use.
* L7 recovery check -- `ps`, kill-all cleanup (every
  still-live spawned pid >= 8 in the last LIST gets `kill`),
  then a teardown-verify `ps` asserting no spawned row stays
  live.
* L8 verdict -- `echo SOAK_CYCLE <c> PASS|FAIL` (PASS only when
  every leg marker landed in the cycle's log window).

After the last cycle: `run pmprobe` (exits without CLOSE -- the
dead-epoch leak is the sanctioned residual since the blind
reclaim was retired) then `ps`, which earns the typed `pm: door
absent or epoch busy` refusal while the console prompt stays
alive: door/epoch sanity exercised on the wire. Then
`echo SOAK_VERDICT PASS|FAIL <n>/<n>` and `quit`.

## Healed defects

| id | sev | defect | heal | site |
|----|-----|--------|------|------|
| F-E2E-SOAK-1 | m | the scripted injector called `nxt` after every U7 leg but `nxt` was never defined anywhere in the runner -- under `set -e` the inject subshell dies with command-not-found right after `help`, stalling every scripted session; it survived only where a `nxt` function happened to leak in through an exported shell environment (the committed runs were generated that way) | `nxt` restored as the prompt-gated inter-leg wait inside the inject subshell (`next_prompt "$(prompt_n + 1)"`) | `tools/run-userland-tcg.sh` |

## Ambient residuals exercised

The soak stresses the exact paths of the two OPEN ambient
findings -- they are recorded, not healed in this lane:

* F-E2E-VFS-5 -- spawned-domain service cptrs intermittently
  resolve to non-Endpoint objects (`SYS_CALL: capability has
  unexpected type`; `run echo` -> `unknown-op`).
* F-E2E-PLT-6 -- late-boot IPC livelock wandering inside the
  domain sweep.

## Evidence

`kernel/logs/e2e-lifecycle-soak/track-u7-userland-tcg.log` -- the
committed N-cycle soak run: U7 session, every `SOAK_CYCLE <n>`
marker, `SOAK_VERDICT`, the kill-all + teardown LISTs, the typed
exec refusals, and the pmprobe dead-epoch leg. Sidecar
`kernel/logs/solo-integration/e2e-lifecycle-soak.cmd.txt` carries
the exact invocation + gate tails.

Ledger: `docs/tracku/AUDIT_FINDINGS.md` section
`e2e-lifecycle-soak` -- `| F-E2E-SOAK-1 | ... |
e2e-lifecycle-soak | corr-e2e-lifecycle-soak | MERGED |`.

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<clone> \
  CARGO_TARGET_DIR=/tmp/cargo-target-<you> \
  cargo test --manifest-path <clone>/kernel/tests/r01a-host/Cargo.toml \
  --lib r_e2e_lifecycle_soak
bash tools/check-abi-freeze.sh
```
