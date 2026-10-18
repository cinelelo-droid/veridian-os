# Lane-07 service-lifecycle gate — reproducible invocation.
#
# Ordered-marker gate over the lifecycle proof on the NORMAL boot profile:
#   [L07] ...      real naming server (registry.elf, OP_* reply/recv
#                  protocol) — 'svc-dead': kill → unrelated lookup →
#                  dead-owner DENIED still holds → lazy tombstone →
#                  tombstone persists → cached-cap call PEER_DEAD →
#                  respawn fresh-binds → supervisor dereg on the rebound
#                  binding.
#   [L07-REV] ...  revoke-drain fixture on the main init path (runs right
#                  after the [L07] lifecycle proof, before llm_agent is
#                  spawned) — a last-capability SYS_CNODE_REVOKE on
#                  endpoints holding a parked receiver and a queued
#                  sender; both workers must resume with
#                  SYS_ERR_IPC_PEER_DEAD, never wedge on a dead letter.
# -ExtraShellSteps adds one post-fixture shell round-trip: the console
#   serial->shell->echo path must still be alive after both kills.
#
# MERGE NOTE (integration fc3b4b3): the embedded twin ([L07-EMB],
# validate_multi_process) and the rest of the destructive bootstrap
# diagnostics moved behind init's `boot-self-tests` feature — they run
# under the apex diagnostic profile, not the normal boot this gate
# drives. The revoke-drain fixture itself is non-destructive (fresh
# endpoints, owned worker TCBs, cleaned up) so it lives on the normal
# path where this gate can observe it.
#
# NOTE: -Markers is bound through -Command (not -File) so the array
# binds element-wise; with -File each argv token binds positionally.
# Exit codes per ci-boot-smoke.ps1: 0 PASS / 1 BOOT_FAIL / 2 LOCK / 3 FATAL.
#
# -QemuTimeoutSec 720: the expanded 73-step scripted shell under TCG needs
# headroom past the markers (all 25 land by ~25s; the shell chain runs
# ~3-8s/step with multi-nudge recovery under shared-machine contention —
# 180s died at step 44/73 and even 420s only reached 71/73, always after
# every L07 marker had already passed).

$ErrorActionPreference = "Stop"
# kernel\logs\lane07\run-gate.ps1 -> four parents = repo root
$repo = Split-Path -Parent (Split-Path -Parent (
        Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)))

& (Join-Path $repo "tools\ci-boot-smoke.ps1") `
    -BuildTimeoutSec 900 `
    -QemuTimeoutSec 720 `
    -ScriptedShell `
    -ExtraShellSteps @('echo l07-shell-alive=>l07-shell-alive') `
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
        # L07-REV: the main init thread runs the fixture inline, right
        # after the lifecycle proof and before the llm_agent spawn.
        '[L07-REV] endpoints revoked with waiters parked',
        '[L07-REV] parked receiver -> SYS_ERR_IPC_PEER_DEAD',
        '[L07-REV] queued sender -> SYS_ERR_IPC_PEER_DEAD',
        '[L07-REV] revoke-drain PASS',
        "[init] Found and spawning 'llm_agent.elf'",
        '[llm_agent] Heap initialized',
        '[vision_agent] Booting'
    )
exit $LASTEXITCODE
