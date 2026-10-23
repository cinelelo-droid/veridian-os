# Lane-07 service-lifecycle gate — reproducible invocation.
#
# Ordered-marker gate over the FULL lifecycle proof:
#   [L07-EMB] ...  embedded twin (registry_srv, SEND-based reply protocol)
#                  inside validate_multi_process — kill echo → unrelated
#                  lookup → dead-name lookup LAZY TOMBSTONE (NOT_FOUND,
#                  no deregister) → dependent send PEER_DEAD (dead-latched
#                  endpoint) → respawn + re-register + echo.
#   [L07] ...      real naming server (registry.elf, OP_* reply/recv
#                  protocol) — same proof on 'svc-dead': kill → unrelated
#                  lookup → dead-owner DENIED still holds → lazy
#                  tombstone → tombstone persists → cached-cap call
#                  PEER_DEAD → respawn fresh-binds → supervisor dereg on
#                  the rebound binding.
#   [L07-REV] ...  init-tx Phase-4 revoke-drain fixture — final-capability
#                  revoke on endpoints with a parked receiver and a queued
#                  sender; both must resume with SYS_ERR_IPC_PEER_DEAD.
#                  Runs AFTER agent spawn, BEFORE the [L07-EMB] twin.
# -ExtraShellSteps adds one post-fixture shell round-trip: the console
#   serial->shell->echo path must still be alive after both kills.
#
# NOTE: -Markers is bound through -Command (not -File) so the array
# binds element-wise; with -File each argv token binds positionally.
# Exit codes per ci-boot-smoke.ps1: 0 PASS / 1 BOOT_FAIL / 2 LOCK / 3 FATAL.
#
# BASE DRIFT (post-987dc9931): the init-tx validation gauntlet —
# including the [L07-EMB] twin and the L07-REV fixture call — is
# `boot-self-tests`-gated out of the interactive profile. The gate must
# therefore build init with that feature: ci-boot-smoke.ps1 and
# create-disk.ps1 gained a -InitFeatures passthrough for exactly this
# (init-only feature; the kernel --features side is unaffected).

param(
    # Reuse the existing target\esp image (skip the create-disk build +
    # .lck-build wait). For lock-congested shared CI hosts: build once
    # locally, then gate with -SkipBuild.
    [switch]$SkipBuild,
    # Pass QEMU -D/-d int,cpu_reset: captures the exception vector when
    # QEMU exits silently mid-gate (observed 3x: markers 16/31/35) —
    # distinguishes a guest triple fault from a host-side QEMU crash.
    [switch]$QemuDebug
)
$ErrorActionPreference = "Stop"
# kernel\logs\lane07\run-gate.ps1 -> four parents = repo root
$repo = Split-Path -Parent (Split-Path -Parent (
        Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)))

& (Join-Path $repo "tools\ci-boot-smoke.ps1") `
    -SkipBuild:$SkipBuild `
    -QemuDebug:$QemuDebug `
    -BuildTimeoutSec 900 `
    -QemuTimeoutSec 600 `
    -LockTimeoutSec 2400 `
    -ScriptedShell `
    -ExtraShellSteps @(
        'echo l07-shell-alive=>l07-shell-alive',
        # Lane-07 faulted-reap supervisor proof: `run` a component that
        # crashes (ud2 -> Faulted park), let the spawn-srv sweep's
        # SYS_TCB_STATE probe count the FAULT_REAP_GRACE window, then
        # read the epitaph — a FREE row keeps `last:` forever, so the
        # check is monotonic once the reap lands. The mem/ps/tasks
        # steps between give the ~1 s grace + reap wall time.
        ('run spawn_fault=>component spawned ' + [char]39 + 'spawn_fault' + [char]39),
        'tasks=>spawn_fault',
        'mem=>',
        'ps=>',
        'tasks=>last: spawn_fault faulted'
    ) `
    -InitFeatures 'boot-self-tests' `
    -Markers @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[SCHED] Scheduler started',
        '[init] Initramfs loaded successfully at ring 3!',
        "[init] Found and spawning 'registry.elf'",
        '[L07] service killed',
        '[L07] unprivileged deregister denied',
        '[L07] dead-name lookup -> not-found (lazy tombstone, no deregister)',
        '[L07] tombstone persists (repeat lookup -> not-found)',
        '[L07] dependent call -> SYS_ERR_IPC_PEER_DEAD',
        '[L07] respawn re-register + call OK',
        '[L07] supervisor deregister OK; dead-name lookup -> not-found',
        '[L07] lifecycle PASS',
        # L07-MID: callers still blocked ON the service when it dies -
        # phase A deletes mid-request (reply-waiter + queued sender must
        # both wake SYS_ERR_IPC_PEER_DEAD), then the respawned endpoint
        # must answer the PRE-KILL cached cap (object-level reopen, no
        # re-resolve), then phase B crashes the service (ud2 -> Faulted
        # park): waiters stay blocked through the documented wedge window
        # and the supervisor reap delivers the typed failure.
        '[L07-MID] both callers parked mid-request (pre-kill)',
        '[L07-MID] service deleted mid-request',
        '[L07-MID] reply-waiter -> SYS_ERR_IPC_PEER_DEAD',
        '[L07-MID] queued caller -> SYS_ERR_IPC_PEER_DEAD',
        '[L07-MID] phase A (mid-request delete) PASS',
        '[L07-MID] pre-kill cached cap answered post-respawn (endpoint reopened)',
        '[L07-MID] faulted server: callers still blocked (wedge window, reap required)',
        '[L07-MID] post-reap reply-waiter -> SYS_ERR_IPC_PEER_DEAD',
        '[L07-MID] post-reap queued caller -> SYS_ERR_IPC_PEER_DEAD',
        '[L07-MID] mid-request kill PASS',
        "[init] Found and spawning 'llm_agent.elf'",
        '[llm_agent] Heap initialized',
        '[vision_agent] Booting',
        # L07-REV: printed by the init-tx validation thread, which reaches
        # Phase-4 (revoke-drain) after the agents are already spawned.
        '[L07-REV] endpoints revoked with waiters parked',
        '[L07-REV] parked receiver -> SYS_ERR_IPC_PEER_DEAD',
        '[L07-REV] queued sender -> SYS_ERR_IPC_PEER_DEAD',
        '[L07-REV] revoke-drain PASS',
        '[L07-EMB] service killed',
        '[L07-EMB] dead-name lookup -> not-found (lazy tombstone, no deregister)',
        '[L07-EMB] dependent send -> SYS_ERR_IPC_PEER_DEAD',
        '[L07-EMB] respawn re-register + echo roundtrip OK',
        '[L07-EMB] lifecycle PASS'
    )
exit $LASTEXITCODE
