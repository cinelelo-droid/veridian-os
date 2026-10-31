# WAVE-A-C1 — bootcheck skeleton

Lane `feat/wave-a-c1` · commit `wave-a-c1: ×1` · base `d1257b96` (post
ci/host-1 + plan/wave-a-prep merges).

First implementation lane of `docs/plans/WAVE-A-INIT-SLIM-MAP.md`,
under PLAN-TRACKU-NEXT §4 **ruling 1 → (c)**: the in-init boot-evidence
stack extracts to a dedicated `bootcheck` service domain; init keeps
only init duties. A-c1 lands the skeleton only — a crate, a claims-free
`DRIVER_DOMAINS` spec, packing, and runner coverage. No evidence moves
yet; init behavior is byte-unchanged outside `loader.rs`.

## What landed

- `bootcheck/` crate — workspace member, `no_std`/`no_main`,
  `userland_rt::domain_entry!()` + `rust_entry` shape identical to
  console/shell. `_start` (via `rust_entry`): check `entry_rdi ==
  DDENV_MAP_VADDR` (`[BOOTCHECK] FAIL reason=rdi-door` + `park()`
  otherwise), corroborate the claims-free DDENV (`FAIL
  reason=ddenv-not-claims-free` otherwise), print `[bootcheck] up`,
  park. The panic handler prints `[BOOTCHECK] PANIC` — the runner's
  panic scan catches it.
- `manifest/userland.toml` — `[[member]] name="bootcheck"
  kind="service" elf="bootcheck.elf" package="bootcheck"`;
  `tools/manifest.py` EXPECTED roster gains `"bootcheck": "service"`.
  `tools/release.sh` needs no edit — the roster is manifest-derived
  (r42_3's no-hardcode list now names `bootcheck.elf`).
- `init/src/loader.rs` — spec appended at table END (spawn-last: the
  domain's job is verifying the result of boot, so it runs after every
  service it will eventually check). Slots: `cnode_slot 944`,
  `tcb_slot 945`, `anchor_base 946`, `stage_span 947..987` — the
  U.8-vacated band, bounded below by shell's band (935..943) and above
  by the `CPTR_CON_*` rows at 1000 (window surveyed in r29_5).
- `tools/run-userland-tcg.sh` — `CHAIN_BC` presence check for
  `[bootcheck] up` (a presence chain, not a CHAIN_A ordering member —
  the print races the pm-door arm), `bc_ok` in the verdict gate and
  the per-chain log letters.
- Pins: `r_wave_a_c1` (this lane's mechanical pins) + re-aims in
  r29_5 (25-row window list, count 10, +2 declared-cell tokens),
  r28_1 (count/requests/service:None cells, last-entry re-aimed to
  bootcheck), r27_3 (`service:None` 3→4), g4_staging (count 10,
  `mem_grant:None` 9), track_u10 (roster 19 + bootcheck tokens).

## Cap list — declared honestly, minted at first use

The A-c1 spec carries **zero** optional authority: `requests: &[]`,
`claim_span: SlotSpan::EMPTY`, `service: None`, `sync: None`,
`mem_grant: None`, `platform_claim: None`, `aux_tcb: None`,
`registry_door: false`. `grant_untyped: true` is the uniform domain
machinery (the child needs an untyped to mint its own cnode/tcb/anchor
resources at 944..946 and stage itself into 947..987) — it is what
every service domain carries and is not evidence-stack authority.

Capabilities the real gauntlet will need, each minted no earlier than
the step that first consumes it:

| cap | why | first consuming step |
| --- | --- | --- |
| (none yet) | skeleton only — announce + park | A-c1 |
| `service: Some(DomainServiceSpec { name: "bootcheck", … })` | other domains must resolve bootcheck's door (the shell/pm will drive checks) | A-c4 (first door-bound check) or whenever the first caller exists |
| `registry_door` | the gauntlet verifies the registry namespace (service registrations, leases) | A-c2 — first check that queries the registry (the A-c2+ gauntlet steps are when it must resolve vfs/tmpfs/console) |
| `requests: &[IoPortRange …]` / `platform_claim` | **none ever** — bootcheck consumes *observable* evidence (registry, services, proc table, staged files); hardware legs stay parked per the K-parked ruling and the evidence stack's own no-hardware posture | — |
| `mem_grant` (staged payload) | none at A-c scope; if a check needs a fixture payload it becomes a staged `SlotSpan` like assistant's WGT arena | when a check needs one (post-map) |
| `aux_tcb` | a second thread only if a check needs a concurrent actor (e.g. IRQ/timeout watchdog) | when a check needs one |

If a later step finds the honest cap list wants more, it is amended in
that step's lane with the consumer named — nothing is minted "for
later".

## Init untouched

`init/src` outside `loader.rs` names `bootcheck` zero times; the spawn
loop, proc table, spawn door, and all choreography are byte-identical.
`session 443252dd`'s `feat/exit-status-1` (init exit handling) does not
conflict: this lane touches only the spec table + a comment block.

## Gates

Host suite, `check-abi-freeze.sh` (PASS), `cargo check` ×7, initramfs
build — verbatim tails in
`kernel/logs/solo-integration/wave_a_c1.cmd.txt`. The TCG chain is
wired (`CHAIN_BC`) but this lane's evidence is host-side; no hardware
claims.
