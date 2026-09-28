# TCG-GATE — the runtime boot-smoke gate (feat/tcg-gate)

`tools/check-boot-smoke.sh` boots the real image headless under QEMU
**TCG** (no KVM required — a KVM-less box runs it, slower) on the
default manifest profile, captures the serial wire, and asserts that
the bring-up actually happened.

## Why this gate exists

Every host gate in the program — the `r01a-host` pin suite,
`check-abi-freeze`, `cargo check`/`test` — validates **source shape**.
None of them see **runtime shape**: which caps actually landed, which
doorbells actually fired, which FATAL arm actually tripped. Three
consecutive critical findings were runtime-only and invisible to all
of them:

| Finding | Runtime-only because |
|---|---|
| `PM_PACK_SCRATCH_SLOT` collision | two slots aliased only once the pack build ran against a live CNode layout |
| GRANT-less sentinel | the delegation endpoint minted without GRANT — host pins saw the mint call, not the rights bits the kernel rejected at runtime |
| slot-498 dual claim | the choreo doorbell slot collided only when the retype ran in boot order |

`FATAL` prints now guard exactly these paths — the pack build
(`pm_delegation.rs`), the doorbell retype/copy (`loader.rs`
`deliver_bootcheck_choreo`), and the pack mount arms (`pm/src/pack.rs`).
A zero-`FATAL` wire plus a complete marker chain is the runtime proof
the host gates cannot give.

## The UART-claim reality (why the gate has two modes)

The kernel's claimed-UART print gate (`kernel/src/serial.rs`, u4
`n-U-2`, landed after the historical TCG logs) diverts `SYS_PRINT`
into an 8192-byte held ring the moment a live thread's
`allowed_io_ranges` intersect COM1 `[0x3F8,0x3FF]`. The console domain
holds exactly that range for the life of the boot, so on the default
profile `[uart] claimed by <tid>` fires mid-boot and every later
`[X] ...` debug marker leaves the wire — including `[SHELL] prompt
up`, `[VFS] serving`, and the pm trio. Post-claim FATAL prints divert
too; a fired FATAL is still *caught* (its wedge starves the terminal
markers), it just can't be *read* off the wire.

What survives the claim is the console domain's own UART writes —
`outb` on COM1 bypasses the gated print path entirely. The gate
auto-detects the mode from the wire:

### claimed mode (default profile today)

| Proof | Marker | Path |
|---|---|---|
| init spine, program order, provably pre-claim | `[PCI] device bdf=0000:00:03.0` → `Initramfs loaded` → `Found and spawning 'registry.elf'` → `Spawning driver domain '{virtio_blk_driver,vfs_server,console}.elf'` | `SYS_PRINT` (claim can't bind before console's provider thread exists). The leading BDF line pins the virtio-blk slot itself — a device/NIC/order drift fails as a named missing marker instead of the silent claim-deny cascade (REV-TCG-GATE-R1 m-R1-1, closed by corr/tcg-gate-r2; parity with run-userland-tcg.sh's CHAIN_A). Multi-print markers are `\|`-fragment encoded — see below |
| console UART serving | `U3WIRE` banner, `veridian> ` prompt | console `outb` — claim-proof |
| registry + vfs + tmpfs serving | injected `ls` answers `vfs:`/`tmpfs:` namespaces as **sole header lines** | shell `con_write` → console → wire; success-only shape — the refusal `vfs: not registered` carries the bare `vfs:` substring but never satisfies the anchored-line marker (REV-TCG-GATE M-TG-1, closed by corr/tcg-gate-r1) |
| pm door serving | injected `ps` answers `processes (pm door LIST):` | pm door LIST → shell → console → wire |

`[uart] claimed by` itself is asserted — it is the signature of the
kernel's diversion arm binding correctly. bootcheck's own markers are
held in the ring in this mode: its evidence is transitive (no
forbidden line, prompt reached). Reading the held ring itself is a
panic-only path (`dump_held_ring`) — deeper inspection would need the
gdb stub and is deliberately out of scope for a smoke gate.

Probe answers are waited on for `TCG_SMOKE_PROBE_TIMEOUT` (default
300s) — and **re-asked** every `TCG_SMOKE_PROBE_RETRY` (default 30s)
inside that window: a TCG-slow service (pm spawns last and registers
only after `pack::mount` + door arm; `vfs` registers only after `blk`
resolves + D1 mounts) is legitimately minutes behind the prompt, so a
one-shot probe could not distinguish slow-but-live from wedged
(REV-TCG-GATE m-TG-1). Only the still-unanswered probe is re-injected.

A silent RX path — console TX proven live by `U3WIRE`/`veridian> ` but
**zero bytes** of post-injection log growth — is reported as
`probes-unanswered` BOOT-FAIL with `rx_silent=1` in the sidecar. When
the wire DID grow (echo/answers arrived but the expected markers never
did — service still absent, fallback path taken, marker renamed) the
sidecar records `probe_answers_unmatched=1` instead (REV-TCG-GATE
m-TG-2); suspect up-stack readiness, not the IRQ4→rx-drain path.
Note even with retry: a pm/vfs/blk that *never* registers (wedged
domain whose own markers sit in the held ring) still surfaces only as
`probes-unanswered` — the wire cannot separate >window-slow from
dead; that residual is inherent to the claim-mode evidence set.

### unclaimed mode (COM1 never granted)

If no `[uart] claimed` marker appears, the wire carries everything and
the gate asserts the full `SYS_PRINT` set: the extended init spine
(tmpfs/shell/bootcheck/pm spawns → `delegation pack delivered` → `pm
delegated`), the pm trio (`delegation pack mapped` → `door thread
armed` → `registered as pm`), the profile-conditional choreo arm
(`svc choreo suppressed` + `no doorbell cap` under `blk-conf-profile`;
`bundle installed` + `[init-svc] choreo up` otherwise), and the
racing-domain presence set (`[bootcheck] up`, `[REG] reply-failure
tolerated: PASS`, `[D3] vfs server: mount ok`, `[VFS] serving`,
`[CONSOLE] provider ready`, `[SHELL] prompt up`, `veridian> `).

### forbidden scan (both modes)

Any line containing `FATAL`, `PANIC`, `panic`, `FAIL`, `unhandled`,
`This is fatal`, `spawn denied`, `spawn deferred`, or `claim failed`
fails the run even when every marker completed. The three denial
tokens close a directness gap: the spawn spine markers print at
`spawn_driver_domain` ENTRY and prove attempt, not success — a denied
domain still satisfies its marker, so the denial print is forbidden
outright (REV-TCG-GATE-R1 m-R1-2, closed by corr/tcg-gate-r2; the
tokens were already forbidden by run-userland-tcg.sh's own rules).
Uppercase shapes only for the generic words — OVMF emits lowercase
`failed to load Boot0001` probe noise on every healthy boot, so
`failed` is not forbidden but `FAIL` (the userland verdict word) is.
`This is fatal` is the lowercase halting-exception discriminator
(`[EXCEPTION] #DE` → `This is fatal — halting.`) the uppercase
convention deliberately omits (REV-TCG-GATE m-TG-3).

The kernel-exception class additionally gets a **scoped** rule rather
than a pattern: any `[EXCEPTION]` line that is not `#BP` — or a second
`[EXCEPTION] #BP` — is a forbidden hit. The bare `[EXCEPTION]` token
can never be a pattern: the unconditional `int3` self-test
(`[KERN] Testing breakpoint exception`) emits exactly one benign
`#BP` line on every healthy boot, so a wholesale pattern would
false-positive every pass. Covered-vector note (REV-TCG-GATE-R1
n-R1-1, disposition recorded): the rule's net also catches NON-fatal
kernel exceptions — #DB/#OF/NMI are print+return dispositions like
#BP — which over-detects; that is the correct bias for a gate and is
deliberate, not an oversight. The rule's window is pre-claim only in
claimed mode (post-claim `[EXCEPTION]` prints sit in the held ring);
a spliced token escapes any line-scan but starves the markers —
fail-closed.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | PASS — all mode-appropriate markers observed, no forbidden line |
| `2` | BOOT-FAIL — a marker missing/out-of-order, a forbidden line, or QEMU died early |
| `3` | HARNESS-FAIL — build/tooling/environment error (no QEMU/OVMF/objcopy/cargo artifact) |

On BOOT-FAIL the script prints every expected-but-absent marker and
the last 10 lines on the wire — the wedge point sits between the last
spine hit and EOF. A `.cmd.txt` sidecar next to the log records
TIMESTAMP/BRANCH/BASE/COMMAND/mode/stop_reason/marker findings,
matching the lane-program sidecar convention.

## Mechanics

* Serial rides a `-chardev pipe` pair (`com1.in`/`com1.out` FIFOs, the
  `run-userland-tcg.sh` convention) — the guest's RX stays writable
  via a held `exec 8<>` fd, which is what makes the `ls`/`ps` probe
  injection possible; probes fire once `veridian> ` is on the wire.
  One `\n` is also fed as soon as `U3WIRE` appears on the wire: the
  console evidence client holds the single-requester door epoch in a
  `1<<22`-iteration READ poll until a byte arrives, so an early LF
  closes the epoch fast rather than grinding millions of TCG IPC
  rounds while the shell queues behind it.
* QEMU args are fixed: `-accel tcg -cpu max -machine q35 -m 256M -smp
  1` + intel-iommu + virtio-blk-pci with a D1/VRD1FS disk built by
  `tools/build_d1_disk.py`. The intel-iommu device probes
  `dma-translation` via `-device intel-iommu,help` exactly like
  `run-userland-tcg.sh` — on QEMU ≥7.x the gate exercises the same
  device model as the lane's evidence runner (REV-TCG-GATE n-TG-2).
* Staging is manifest-driven (`tools/manifest.py members`) — the gate
  tracks the default profile as the manifest evolves; `optional =
  "yes"` members (assistant) stage only under `--with-assistant`.
  init's own build features default to its manifest row's declared
  `features` (env override: `TCG_SMOKE_INIT_FEATURES`); kernel features
  stay env-pinned (`TCG_SMOKE_KERNEL_FEATURES`) because the kernel is
  not a manifest member (REV-TCG-GATE n-TG-3).
* TCG timing: boot-to-prompt is minutes, not KVM-seconds; the default
  `--timeout 900` is a safety rail — the poll loop early-exits as soon
  as the marker set completes (or fast-fails on the first forbidden
  line).
* Determinism: marker list fixed and pinned against source prints by
  `r_tcg_gate.rs`; the only nondeterminism the design absorbs is *where*
  the claim binds (the required ordered spine ends at `console.elf`,
  strictly before the earliest possible claim).

## Running it

```sh
tools/check-boot-smoke.sh                    # full build + TCG boot + assert
tools/check-boot-smoke.sh --skip-build       # reuse target/ artifacts
tools/check-boot-smoke.sh --timeout 300      # shorter bound
tools/check-boot-smoke.sh --log out.log --keep
```

Artifacts land under `target/runs/boot-smoke-<stamp>/` (serial log,
`boot-smoke.cmd.txt` sidecar, build log, ESP tree). The sidecar's
`TREE: dirty|clean` (git porcelain) + `FLAGS:` record pin provenance
to the tested tree, not just the checked-out commit (REV-TCG-GATE
n-TG-4); non-numeric `--timeout`/`--memory`/probe tunables exit 3
(HARNESS-FAIL) instead of escaping the documented 0/2/3 vocabulary
via a bare `set -e` exit (n-TG-6 — other unguarded failures such as
mkdir/cp remain a rare cosmetic residual). `kill_qemu` escalates
TERM → bounded wait → KILL so teardown itself is bounded (n-TG-1).

Known-shape disclosures (n-TG-5, n-TG-7): under the current kernel
the claim binds the moment a live thread holds a COM1-intersecting
range — which is precisely what console needs to emit `veridian> ` —
so unclaimed mode is reachable only on a profile/kernel without the
diversion; it is kept as a fail-closed hedge, not a live alternative.
And a marker line CAN splice mid-print with a racing domain's output
(observed live: `'vfs_server.elf[VBLK] boot arg0=...`) — n-TG-7's
fail-closed flake is now closed by corr/tcg-gate-r1: multi-print
markers are encoded as `|`-joined atomic fragments (one `print()`
call each), matched at non-decreasing line numbers, so an
interleaved write can no longer void the marker or starve probe
injection. Fragment-splitting is via `read -a` under `IFS='|'` — the
earlier `for frag in $marker` also pathname-globbed bracketed
fragments against the cwd (REV-TCG-GATE-R1 n-R1-3, closed by
corr/tcg-gate-r2). Residual recorded (n-R1-2): the non-decreasing
span does not require fragments from the same event — shared
frag1/frag3 plus an elf name printed in a choreo path could
composite a spawn marker that never printed (contrived today — every
DRIVER_DOMAINS entry is attempted in sweep order and denials don't
name the elf); if it ever matters, bound `last_line - first_line`
or make frag1 domain-unique.

Second-run shape disposed (REV-TCG-GATE note, investigated live on
this lane): "RX answered but pm/vfs/blk registered absent" was TWO
gate artifacts, not a product bug. (a) The gate passed `-vga none`,
which deletes the VGA PCI function and shifts every auto-assigned
q35 slot down one — virtio-blk landed at 00:02.0 while
`DRIVER_DOMAINS` claims the DMAR-joined endpoint record at BDF
0x1800 (00:03.0), so the spawn failed `[loader] request does not
resolve against inventory; spawn denied`, cascading to blk absent →
vfs never mounted/registered → pm never spawned. Headless mode now
uses `-display none` only, matching `run-userland-tcg.sh`'s device
layout (VGA@00:01.0, e1000@00:02.0, virtio-blk@00:03.0 — verified on
the wire). (b) is the interleave artifact above. Product side is
sound: with the correct layout the blk claim resolves, D1 mounts,
and `hello.txt` reads back over real virtio-blk.

**Residual flagged for a follow-up lane** (corr/tcg-gate-r1 live
runs): with the corrected layout, blk/vfs/console/shell/tmpfs all
register and `ls` answers with the real namespace listing — but `pm`
(+ its `spawn` name) stayed absent for the full 900s extended probe
window while every sibling service registered inside ~2min. Either
pm's delegation-pack build/boot is deeper under TCG than the window,
or pm's post-claim spawn hit a silent deny/wedge whose prints sit in
the held ring — the wire cannot separate the two (by design: claim
mode is exactly when SYS_PRINT diverts). Suggested follow-up: boot a
profile that leaves COM1 unclaimed, or read the held ring via the
gdb stub / `dump_held_ring`, to recover pm's spawn-side diagnostics.
The gate's classification is correct either way —
`probe_answers_unmatched=1` BOOT-FAIL is the honest verdict until pm
registers.

**Residual resolved** (diag/pm-register): neither hypothesis — it was
a wedge, not TCG slowness, and the held ring was masking it exactly
as predicted. An unclaimed diagnostic boot recovered pm's prints: the
`grant_untyped` bootstrap Untyped had been narrowed to WRITE-only
(least-privilege sweep), which — because `created_cap_rights`
intersects the authority's R/W/G into every retyped object — left
pm's self-retyped door Endpoint without READ (SYS_RECV refused in the
tight serve loop) and without GRANT (all 64 OP_REGISTER cap transfers
refused). pm also passed `size_bits=0` to `retype_tcb` (kernel
requires 11). Both fixed in-lane; pm registers on the post-fix
unclaimed wire (`[SPAWN] registered as pm`, `[REG] reply-failure
tolerated: PASS` — bootcheck's same-defect leg — `[CONSOLE] provider
ready`, `veridian> `). The claimed-mode `ps` probe still cannot answer
under TCG on this tip because of the separate pre-existing RX-drain
regression recorded below (`rx_silent=1` — input bytes consumed, never
drained); that is unrelated to pm and unchanged by this lane.
`TCG_SMOKE_PROBE_TIMEOUT` needs no change — pm was never
probe-window-bound. Full mechanism:
`docs/audits/DIAG-PM-REGISTER.md`.

## First observed result (lane-time run, base 1580fe7c)

**BOOT-FAIL `probes-unanswered` — and the failure looks like a real
runtime regression, not a harness artifact.** On tip the boot reaches
`veridian> ` cleanly (spine ordered, claim fired, `U3WIRE` +
prompt + shell banner on the wire, zero forbidden lines) — then every
injected byte (`\n`, `ls`, `ps`, 30-byte FIFO probe) is consumed by
QEMU into the guest UART RX FIFO but never drained: no `irq4 fired`,
no `rx byte` echo, no answers, `.in` backpressures once the 16-byte
guest FIFO fills. Console TX (the `outb` path) is fully live.

Scripted input demonstrably worked 3 days earlier on this box: the
committed g17 log `kernel/logs/solo-integration/ai-g17-run/logs/
track-g17-tcg.log` (commit a9a907a9, 2026-09-24) shows `irq4 fired` +
`rx byte` + `rx drained` + echoed commands.

**RESOLVED by corr/uart-rx — guest-side scheduler starvation, not a
UART/IRQ defect and not QEMU-side.** The UART-claim-held-ring read
(claim arm disabled) showed the wedge was `[init-tx] registry lookup
returned failure` inside bootcheck's `sender_loop`, not a console
`FAIL reason=` line. `sender_loop` self-elevates to pri 140; on
failure it parked in `loop { yield_now() }` — under strict-priority
pick an elevated yielder is re-picked forever, starving every
ambient-128 thread including the console's IRQ4/RX drain, so injected
bytes sat in the guest FIFO undrained. Live-gdb demote of the parked
thread to 128 un-wedged the machine instantly (byte -> irq4 -> drain
-> echo -> probes answered). The lookup failure itself raced the
spawn settle: a `for _ in 0..10 yield` at 140 gives the spawned
ambient-128 twins zero CPU, so the registry arm landed after the
single-shot lookup. Fix on this lane: terminal parks demote to
ambient first (`park_at_ambient`), the lookup became a bounded retry
rendezvous (each retry's recv parks the caller and hands the ambient
band CPU), and the Phase-9 soak demotes before its send loop. Gate
green again on tip: probes answered, zero forbidden lines.

The named suspects were eliminated: the u4 claim gate (86a6866c) only
masks prints — it did not create the wedge, and it hid the real
failure line; the class-rrc merge (5034c8e9) touched capability
mutation/ioport epochs, not scheduler select.

This is the gate doing its job: none of the host pins could see it.

## Gate status: OPTIONAL — explicitly not wired

The gate is a standalone script; it is **not** called by
`check-abi-freeze.sh` and **not** required in CI. TCG boot time
(minutes) plus the QEMU/OVMF dependency make a required-CI decision
belong to the orchestrator, not this lane. If promoted, the right
shape is a nightly/weekly scheduled job rather than a per-PR gate —
per-PR TCG would gate every lane on the slowest possible check.
