# Lane-07 service-lifecycle gate — reproducible invocation.
#
# Ordered-marker gate over the FULL lifecycle proof:
#   [L07-EMB] ...  embedded twin (registry_srv, SEND-based reply protocol)
#                  inside validate_multi_process — kill echo → unrelated
#                  lookup → dead-name lookup LAZY TOMBSTONE (NOT_FOUND,
<<<<<<< HEAD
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
=======
#                  no deregister) → dependent typed timeout → respawn +
#                  re-register + echo.
#   [L07] ...      real naming server (registry.elf, OP_* reply/recv
#                  protocol) — same proof on 'svc-dead': kill → unrelated
#                  lookup → dead-owner DENIED still holds → lazy
#                  tombstone → tombstone persists → cached-cap timeout →
#                  respawn fresh-binds → supervisor dereg on the rebound
#                  binding.
>>>>>>> integration/native-alpha
# -ExtraShellSteps adds one post-fixture shell round-trip: the console
#   serial->shell->echo path must still be alive after both kills.
#
# NOTE: -Markers is bound through -Command (not -File) so the array
# binds element-wise; with -File each argv token binds positionally.
# Exit codes per ci-boot-smoke.ps1: 0 PASS / 1 BOOT_FAIL / 2 LOCK / 3 FATAL.

$ErrorActionPreference = "Stop"
# kernel\logs\lane07\run-gate.ps1 -> four parents = repo root
$repo = Split-Path -Parent (Split-Path -Parent (
        Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)))

& (Join-Path $repo "tools\ci-boot-smoke.ps1") `
    -BuildTimeoutSec 900 `
    -QemuTimeoutSec 180 `
    -ScriptedShell `
    -ExtraShellSteps @('echo l07-shell-alive|l07-shell-alive') `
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
<<<<<<< HEAD
        '[L07] dependent call -> SYS_ERR_IPC_PEER_DEAD',
=======
        '[L07] dependent bounded call -> SYS_ERR_IPC_TIMEOUT',
>>>>>>> integration/native-alpha
        '[L07] respawn re-register + call OK',
        '[L07] supervisor deregister OK; dead-name lookup -> not-found',
        '[L07] lifecycle PASS',
        "[init] Found and spawning 'llm_agent.elf'",
        '[llm_agent] Heap initialized',
        '[vision_agent] Booting',
<<<<<<< HEAD
        # L07-REV: printed by the init-tx validation thread, which reaches
        # Phase-4 (revoke-drain) after the agents are already spawned.
        '[L07-REV] endpoints revoked with waiters parked',
        '[L07-REV] parked receiver -> SYS_ERR_IPC_PEER_DEAD',
        '[L07-REV] queued sender -> SYS_ERR_IPC_PEER_DEAD',
        '[L07-REV] revoke-drain PASS',
        '[L07-EMB] service killed',
        '[L07-EMB] dead-name lookup -> not-found (lazy tombstone, no deregister)',
        '[L07-EMB] dependent send -> SYS_ERR_IPC_PEER_DEAD',
=======
        '[L07-EMB] service killed',
        '[L07-EMB] dead-name lookup -> not-found (lazy tombstone, no deregister)',
        '[L07-EMB] dependent bounded send -> SYS_ERR_IPC_TIMEOUT',
>>>>>>> integration/native-alpha
        '[L07-EMB] respawn re-register + echo roundtrip OK',
        '[L07-EMB] lifecycle PASS'
    )
exit $LASTEXITCODE
