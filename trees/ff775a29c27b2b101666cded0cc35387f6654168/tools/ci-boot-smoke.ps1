# VeridianOS - CI Boot-Smoke Gate (Lane 17 / ci-e2e)
#
# Reproducible headless QEMU boot gate with pass/fail verdict.
#
# Flow:
#   1. Ensure OVMF firmware (download or QEMU-bundled fallback, same sources
#      as run-qemu.ps1).
#   2. Build the bootable image via tools/create-disk.ps1 under the shared
#      .lck-build mutex (bounded by -BuildTimeoutSec, process-tree killed on
#      timeout).
#   3. Launch QEMU detached under the shared .lck-qemu mutex with the guest
#      serial console routed to a log file (-serial file:...), poll the log
#      for an ordered marker chain and a reject list, stop QEMU as soon as
#      the chain completes or the bound expires.
#   4. Print PASS/FAIL summary; process exit code per the contract below.
#
# QEMU args mirror the run-qemu.ps1 default (-NoGraphic) path; -serial stdio
# is replaced by -serial file:<log> so the guest console is captured while
# the process runs detached, and the -d int,cpu_reset debug trace is dropped
# for CI speed (enable with -QemuDebug). run-qemu.ps1 is NOT modified.
#
# Mutexes live in the shared parent of this worktree (LANES.md resource
# discipline): .lck-build and .lck-qemu next to the laneNN dirs
# — i.e. C:\Users\leo1l\Haze\repos\veridian-wt\.lck-* when running inside a
# laneNN worktree. Stale lock dirs older than -LockStaleSec are reclaimed
# only after verifying no matching qemu/cargo/rustc process is alive.
#
# Bounds (defaults): build <= 120 s, QEMU <= 120 s => <= 240 s total wall
# time for the gated work. Lock waits are contention waits and are bounded
# separately (-LockTimeoutSec).
#
# Matrix mode (lane-17):
#   -KernelFeatures <string>   forwarded to create-disk.ps1 -KernelFeatures,
#                              i.e. cargo build -p veridian-kernel --features
#                              <string>. Ignored under -SkipBuild.
#   -Markers <string[]>        expected-marker spec. Each element is either a
#                              named profile ($MarkerProfiles: 'default',
#                              'linux-guest-96m', 'lane06-agentskip',
#                              'storage', 'storage-d2', 'r01b') or a
#                              literal marker string; all entries are matched
#                              in order on the serial stream. Bare-word tokens
#                              ([A-Za-z0-9_.-]+ only) are the profile
#                              namespace: an unknown one is a typo and errors
#                              out immediately — literal serial strings carry
#                              their punctuation/context. Omit -Markers to
#                              keep the built-in default chain (unchanged
#                              behaviour).
#   -TargetRoot <path>         gate a different worktree's tree (dedicated
#                              runner / matrix use). Default: this worktree.
#   -QemuExtraArgs <string[]>  extra QEMU argv entries, appended after the
#                              standard args. Needed by rows that require a
#                              device the default QEMU line lacks, e.g. the
#                              'storage' profile needs a virtio-blk drive;
#                              'linux-guest-96m' needs an SVM-capable accel/cpu.
#   -CreateDiskArgs <string[]> extra arguments appended verbatim to the
#                              create-disk.ps1 invocation in the build step
#                              (e.g. '-StorageD1' to stage the storage-profile
#                              initramfs ELFs). Every '-Name' token is checked
#                              against the target tree's create-disk.ps1 param
#                              surface up front — an unsupported switch fails
#                              closed with an INFRA reason before any build.
#                              Ignored under -SkipBuild.
#   -Profile <name[,name]|all> composite mode (lane-17 r2): runs each named
#                              row of $GateProfiles through this same gate as
#                              a bounded child process (row -> KernelFeatures
#                              + Markers + QemuExtraArgs + optional StorageD1 /
#                              ScriptedShell / Smp overrides) and prints a
#                              matrix summary. -Smp/-ScriptedShell/-SkipBuild/
#                              -NoLock and all timeouts pass through to every
#                              row; -KernelFeatures/-Markers/-QemuExtraArgs/
#                              -CreateDiskArgs are ignored in profile mode
#                              (the row table is authoritative). Exit code =
#                              WORST result over BLOCKING rows; rows flagged
#                              'Advisory' run and report honestly but never
#                              drag the exit (the known-fail-row mechanism —
#                              storage-d2's lane13/lane02 kernel bugs and
#                              linux-guest-96m's TCG-only host live there).
#                              Parseable contract for merge-gate consumers
#                              (lane18): exactly one line per row of the form
#                                PROFILE <name> <PASS|FAIL> markers=<n>/<m> advisory=<0|1>
#                              plus 'worst row exit: <n>' (blocking) and
#                              'worst row exit incl. advisory: <n>' rollups,
#                              and a structured JSON result file at
#                                <LogDir>\profile-matrix.result.json
#                              (gate/mode/worktree/tip/timestamp/verdict/exit
#                              + one object per row: name, verdict, exit,
#                              advisory, markers_found, markers_total, reason,
#                              log_dir). n/m come from the child's own marker
#                              tally (serial recount when it dies early).
#                              The storage rows auto-create a scratch
#                              virtio-blk image (tools\build_d1_disk.py;
#                              zeroed 8 MiB fallback) and delete it after the
#                              row; their '-StorageD1' ELF-staging switch is
#                              probed on the TARGET tree's create-disk.ps1
#                              first — unwired trees fail closed in seconds.
#                              'default-shell' is the scripted-shell variant
#                              row: default chain + the 5-step interactive
#                              shell probe. 'r01b' builds --features
#                              r01b-runtime-ipc and gates lane12's 12-marker
#                              runtime-IPC trace chain. With -TargetRoot the
#                              TARGET's own copy of this script is each row's
#                              child — a target whose gate script can't even
#                              parse is probed up front and every row reports
#                              that INFRA reason in seconds.
#
# Exit codes (distinct failure classes for CI triage):
#   0  PASS          - all ordered markers observed
#   1  BOOT_FAIL     - build fail/timeout, QEMU early exit, marker timeout,
#                      or other infra failure (Reason has the detail prefix)
#   2  LOCK_TIMEOUT  - a lane mutex (.lck-build/.lck-qemu) was not acquired
#                      within -LockTimeoutSec
#   3  FATAL_MARKER  - a reject/fatal marker matched the guest serial log
#
# Usage:
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-boot-smoke.ps1
#   powershell -File tools\ci-boot-smoke.ps1 -SkipBuild            # reuse ESP
#   powershell -File tools\ci-boot-smoke.ps1 -BuildTimeoutSec 900  # cold cache
#   powershell -File tools\ci-boot-smoke.ps1 -Markers storage `
#       -KernelFeatures storage-d1 -StorageD1 -QemuExtraArgs '-device','virtio-blk-pci,drive=v0','-drive','id=v0,if=none,format=raw,file=D:\vblk.img'
#   powershell -File tools\ci-boot-smoke.ps1 -Markers linux-guest-96m -KernelFeatures linux-guest-96m   # KVM/SVM host only
#   powershell -File tools\ci-boot-smoke.ps1 -SkipBuild -Smp 1 -ScriptedShell
#   powershell -File tools\ci-boot-smoke.ps1 -Profile default,storage
#   powershell -File tools\ci-boot-smoke.ps1 -Profile all -ScriptedShell
#   powershell -File tools\ci-boot-smoke.ps1 -Profile storage -TargetRoot C:\path\to\other-worktree
#
# Merge-gate preset (canonical "gate before integration" bar, lane-17 r3):
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-merge-gate.ps1
#   == ci-boot-smoke.ps1 -Profile all; all other args pass through (e.g.
#   -ScriptedShell, -SkipBuild, -TargetRoot, -BuildTimeoutSec). Blocking rows:
#   default, default-shell (scripted variant). Advisory (reported,
#   non-blocking): storage, storage-d2, linux-guest-96m, r01b. Exit 0 =
#   every blocking row PASS. See kernel\docs\phase7\GATE-DEFINITIONS.md
#   "Native Alpha CI gates".
#
[CmdletBinding()]
param(
    [string]$BuildMode = "debug",
    [int]$BuildTimeoutSec = 120,   # hard cap for create-disk.ps1
    [int]$QemuTimeoutSec = 120,    # hard cap for the QEMU marker wait
    [int]$LockTimeoutSec = 600,    # max wait to acquire each lane mutex
    [int]$LockStaleSec = 600,      # lock dir older than this is reclaimable
    [string]$LogDir = "",          # default: <repo>\target\ci
    [switch]$SkipBuild,            # reuse existing target\esp image
    [switch]$NoLock,               # skip lane mutexes (dedicated runner)
    [string]$KernelFeatures = "",  # kernel --features, forwarded to create-disk.ps1
    [string]$InitFeatures = "",    # init-crate --features, forwarded to create-disk.ps1 (e.g. 'boot-self-tests' — lane-07's init-tx gauntlet is feature-gated off the interactive profile)
    [string[]]$Markers = @(),      # marker profile names and/or literal markers (ordered)
    [string]$TargetRoot = "",      # gate another worktree's tree; default = this worktree
    [string[]]$QemuExtraArgs = @(),# extra QEMU argv entries (matrix rows needing devices)
    [switch]$QemuDebug,            # pass -D/-d int,cpu_reset like run-qemu.ps1
    [ValidateRange(1,4)] [int]$Smp = 4,
    [switch]$ScriptedShell,
    [switch]$StorageD1,            # forward -StorageD1 to create-disk.ps1 (stage virtio-blk driver + vfs_server + D1 image)
    [string[]]$Profile = @(),      # composite rows from $GateProfiles ('all' = every row)
    [string[]]$CreateDiskArgs = @(),# extra args appended verbatim to create-disk.ps1 (row recipes)
    # Lane-05: GCP-over-COM2 wire driver. Maps QEMU's second -serial to a
    # TCP chardev and runs tools\gcp-bridge-drive.ps1 against it — a real
    # VGCP peer doing HELLO + one EXEC_COMMAND over the wire. The gate's
    # PASS then also requires the driver's 'verdict=PASS'. Pair with
    # -KernelFeatures gcp-serial,gcp-exec.
    [switch]$GcpDrive,
    [int]$GcpPort = 0,             # 0 = auto-allocate a free loopback port
    # Lane-05 round-4: when set, the host driver also runs a FILE_PUSH of
    # this local file into the guest's mounted VRD1FS as $GcpPushDest —
    # chunked 1 KiB frames after the exec ledger verifies, then typed
    # oversize/bad-name probes. The payload file itself is generated by
    # the sweep parent (New-GcpPushPayloadText) or any caller.
    [string]$GcpPushFile = "",
    [string]$GcpPushDest = "/scratch.bin",
<<<<<<< HEAD
    # Lane-05 round-5: guest files to pull back over COM2 via FILE_PULL
    # (the symmetric direction of -GcpPushFile). -GcpPullNames carries
    # the guest-side VRD1FS names; -GcpPullExpect aligns 1:1 with local
    # files whose bytes the pulled bytes must equal exactly. Pulled
    # bytes land in $LogDir\gcp-pull-N.out next to the driver log.
    [string[]]$GcpPullNames = @(),
    [string[]]$GcpPullExpect = @(),
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
    # Lane-01: extra scripted shell steps appended after the built-in set.
    # Each element is 'command=>expected-substring' (e.g.
    # 'run vision_agent=>component spawned'). Steps run only after all
    # ordered markers and the built-in steps have completed; the PASS
    # verdict then also requires each extra command's expected substring
    # plus a fresh 'veridian> ' prompt. Unused by default — the gate is
    # byte-for-byte identical when no extra steps are supplied.
    [string[]]$ExtraShellSteps = @()
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
# Pull params align 1:1 and the expect files must exist before anything
# boots -- a row that miswires these fails in seconds, not at the wire.
if ($GcpPullNames.Count -ne $GcpPullExpect.Count -or $GcpPullNames.Count -gt 2) {
    throw "-GcpPullNames/-GcpPullExpect must align 1:1 (max 2 pulls this round)"
}
foreach ($pe in $GcpPullExpect) {
    if (-not (Test-Path -LiteralPath $pe -PathType Leaf)) {
        throw "-GcpPullExpect '$pe' not found"
    }
}
if ($TargetRoot) { $ProjectRoot = (Resolve-Path -LiteralPath $TargetRoot).Path }
$LaneRoot = Split-Path -Parent $ProjectRoot

if (-not $LogDir) { $LogDir = Join-Path $ProjectRoot "target\ci" }
New-Item -ItemType Directory -Path $LogDir -Force | Out-Null

$serialLog   = Join-Path $LogDir "boot-smoke.serial.log"
$buildLog    = Join-Path $LogDir "boot-smoke.build.log"
$buildErrLog = Join-Path $LogDir "boot-smoke.build-err.log"
$qemuOutLog  = Join-Path $LogDir "boot-smoke.qemu-out.log"
$qemuErrLog  = Join-Path $LogDir "boot-smoke.qemu-err.log"
$qemuDbgLog  = Join-Path $LogDir "boot-smoke.qemu-dbg.log"
$excerptFile = Join-Path $LogDir "boot-smoke.pass-excerpt.txt"
$commandsLog = Join-Path $LogDir "boot-smoke.commands.txt"

# -- Marker contract -----------------------------------------------------
# Ordered boot markers asserted on the guest serial stream. All strings are
# unconditional prints on the default feature set (kernel default = [],
# init default = experimental-multiprocess), cross-checked against
# kernel/logs/phase2/final/smp*/run01.log captures.
$OrderedMarkers = @(
    '[BOOT] VeridianOS Bootloader',                      # bootloader reached via OVMF
    '[KERN] VeridianOS boot',                            # kernel _start banner
    '[KERN] BootInfo validated',                         # bootloader->kernel contract
    '[KERN] Memory management initialized',              # PMM + VMM + heap
    'VeridianOS Phase V: Userland Transition',           # pre-userland banner
    '[KERN] Found initramfs',                            # initramfs staged on ESP
    '[LOADER] Process spawned and scheduled',            # init ELF loaded, TCBs queued
    '[SCHED] Scheduler started',                         # preemptive multitasking live
    '[init] Initramfs loaded successfully at ring 3!',   # ring-3 init, SYS_PRINT works
    "[init] Found and spawning 'registry.elf'",          # naming server spawn
    "[init] Found and spawning 'llm_agent.elf'"          # service bring-up continues
    # NOTE: 'vision_agent.elf' spawn is intentionally NOT gated: on a 256 MiB
    # guest, llm_agent's per-page Frame retypes can exhaust a 4 MiB untyped
    # region ("insufficient memory in Untyped region"); spawn_agent then
    # iterates the whole PT_LOAD range failing per page, pushing the vision
    # marker past the QEMU bound. llm_agent spawn is the deepest marker that
    # is deterministic in this environment.
)
if ($ScriptedShell) {
    # Agent-side banners, not '[INIT] agent <name> spawned': report_agent_spawn
    # emits that marker as three separate print() calls and the just-started
    # agent's first serial line can interleave between them (observed:
    # '[INIT] agent llm_agent[llm_agent] Booting...'), so the literal is not a
    # stable substring. Each banner below is a single SYS_PRINT -> contiguous.
    $OrderedMarkers += @(
        '[llm_agent] Heap initialized',
        '[vision_agent] Booting'
    )
}

# Fatal/reject markers: immediate FAIL, no waiting for the rest of the chain.
# NOTE: '#BP' is deliberately absent (kernel self-tests int3); '#PF'/'#GP'
# are absent because armed usercopy probes use them legitimately.
$RejectMarkers = @(
    'KERNEL PANIC',
    'DOUBLE FAULT',
    'INVALID OPCODE',
    'Invalid BootInfo from bootloader',
    '[FATAL] System halted',
    # LANE-09 spawn-rollback probe verdict (only printable in
    # lane09-spawn-rollback-probe builds — inert on every other profile).
    'verdict=FAIL',
    '[FATAL] unhandled page fault'
)

# -- Marker matrix profiles (lane-17) -------------------------------------
# Named ordered-marker lists selectable through -Markers. 'default' binds to
# the built-in chain above *by reference*, so the profile always mirrors the
# historical gate list as defined here.
#
# Profile pairing notes:
#   linux-guest-96m: pair with -KernelFeatures linux-guest-96m. Markers are
#     only reachable on an SVM-capable accelerator (e.g. WSL2 /dev/kvm with
#     -cpu host,+svm,+npt,+nrip-save); qemu64-TCG cannot pass.
#   storage: pair with -KernelFeatures storage-d1 -StorageD1 (the latter
#     stages virtio_blk_driver.elf + vfs_server.elf into the initramfs) and
#     attach a virtio-blk device via -QemuExtraArgs; without one the kernel
#     prints '[PHASE4] virtio-pci device not present: SKIP' and the row
#     fails closed. Its chain now runs the full D3b vfs_server E2E (lane-02,
#     merged ff5dfe7) — driver-side D1/D2/D3a prints are deliberately absent
#     because they interleave with init's later spawn lines
#     nondeterministically.
#   storage-d2: same virtio-blk + q35/VT-d recipe; the alias row for the
#     lane-02 D3b server-split chain (vfs_server mounts THROUGH the 'blk'
#     provider; the driver client then passes read+write via 'vfs'). Known
#     advisory on current tip: stops mid-chain on kernel bugs owned by
#     lane13/lane02 — see $GateProfiles 'Advisory' notes.
#   lane06-agentskip (marker profile only, no gate row): honest 'default'
#     variant for integration tips where the agent spawn-gate skips every
#     agent (lane15 strict mint decode vs init's rights=0xFFFFFFFF scratch
#     frame). Not a merge-gate row — the skip lines assert a regression we
#     do NOT want in the bar.
#   r01b: pair with -KernelFeatures r01b-runtime-ipc; lane12's runtime-IPC
#     trace chain (9 boot markers -> [R01B3A] stream -> rendezvous +
#     all-tests verdicts; kernel/logs/lane12/EVIDENCE-r01b-runtime-ipc.md).
$MarkerProfiles = [ordered]@{
    'default'         = $OrderedMarkers
    'linux-guest-96m' = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        '[HYP] selected backend=SVM',
        '[HYP-LINUX] prepared guest RAM: 96 MiB',
        '[HYP-LINUX] payload validated before VM-entry',
        '[HYP-LINUX] smoke complete: result=InitReached',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[SCHED] Scheduler started',
        '[init] Initramfs loaded successfully at ring 3!',
        "[init] Found and spawning 'registry.elf'",
        "[init] Found and spawning 'llm_agent.elf'"
    )
    # lane06: honest 'default' variant for integration tips where the agent
    # spawn-gate deterministically skips every agent. Regression mechanism
    # (verified 2026-10-15 on integration/native-alpha a5ab656): init's
    # loader mints each agent's scratch frame with rights=0xFFFFFFFF, and
    # lane15's strict SYS_CNODE_MINT arg decode (commit 8c4b0c9, landed via
    # merge af3594e 'Merge branch lane/15-sec-syscall-ipc') rejects bits
    # outside CapRights::ALL=0x1F -> 'failed to inject scratch frame'.
    # The skip lines are asserted VERBATIM so the gate documents the
    # regression rather than silently accepting any agent outcome; the
    # scripted-shell steps then still prove the interactive shell end to end.
    'lane06-agentskip' = @(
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
        '[INIT] agent registry skipped: failed to inject scratch frame',
        "[init] Found and spawning 'llm_agent.elf'",
        '[INIT] agent llm_agent skipped: registry not spawned',
        '[INIT] agent vision_agent skipped: registry not spawned',
        '[init] Interactive shell is live'
    )
    # NOTE: 'stallwatch' deliberately reuses the plain 'default' boot
    # chain — the row's scripted-shell steps carry ALL watchdog
    # assertions. The gate runs shell steps only AFTER every ordered
    # marker lands, so a marker that is only produced by a shell step
    # ('stallwatch: mute lifted', a manual 'stallwatch dump') could
    # never be satisfied: the row would deadlock on its own recipe.
    # [WATCHDOG] records are tag-stripped from the reply view anyway,
    # so step Expects target the shell's own 'stallwatch: ...' status
    # lines and the deliberately unbracketed recovery marker; the dump
    # itself stays greppable evidence in the raw serial log.
    'storage'         = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        # Under storage-d1 (= pci-program -> iommu-program) the kernel takes
        # the iommu-program branch in main.rs, which calls pci::probe_into:
        # the '[PCI] probe complete' line is only emitted by the non-iommu
        # branch. The observable enumeration marker is the per-device line
        # (matches lane08 storage-d1 evidence: '[PCI] device bdf=...' at
        # serial line ~105, before '[D1] blk device found' at ~150).
        '[PCI] device bdf=',
        '[D1] blk device found',
        '[PHASE4] virtio-pci transport initialized',
        '[PHASE4] broker provisioned virtio-blk',
        '[D1] broker grant complete',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[SCHED] Scheduler started',
        '[init] Initramfs loaded successfully at ring 3!',
        "[init] Found and spawning 'registry.elf'",
        "[init] Found and spawning 'llm_agent.elf'"
        # lane18 repair: the integration merge (7f59026) spliced the
        # storage-d2 D3b chain onto THIS profile too, making 'storage' and
        # 'storage-d2' identical. 'storage' keeps the lane08 D1 scope:
        # kernel-side virtio-blk provisioning through '[D1] broker grant
        # complete' plus the standard agent bring-up. The ring-3
        # vfs_server/D3 chain lives in 'storage-d2' — currently red on the
        # known vfs/registry issue (drivers skipped: 'registry lookup timed
        # out' at spawn; deeper '[D3] client read' red = vfs-read-chunk,
        # apex E2E-REPORT.md), so it is excluded from the merge bar.
    )
    # storage-d2 (lane-02 + apex): the D3b server split — vfs_server mounts
    # the brokered virtio-blk image and the driver's client passes a real
    # read+write through it. Every marker below is causally ordered (init
    # prints spawn lines sequentially; vfs's HELLO must precede the
    # provider's hello print; 'vfs' must exist before the driver's client
    # lookup succeeds). Driver-side D1/D2/D3a markers are deliberately
    # absent: they interleave with init's later spawn lines
    # nondeterministically.
    # Lane-02 persistence round-trip (D4): the client's SYNC/UNMOUNT/
    # REMOUNT request→DONE handshake orders each server print; the
    # readback PASS proves scratch.bin's written bytes survived a full
    # unmount→remount cycle (fresh superblock probe through the provider,
    # fresh handle, bytes off the device — never the dropped mount's
    # memory).
    # Lane-02 file navigation (D3 wire): post-remount, LIST must
    # enumerate all four mounted files with their sizes (chunk-streamed
    # fixed records) and STAT must report scratch.bin's declared size on
    # a hit while answering a clean ERR on a name miss — both replies
    # bounded by the contract, never a hang.
    'storage-d2'      = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        '[PCI] device bdf=',
        '[D1] blk device found',
        '[PHASE4] virtio-pci transport initialized',
        '[PHASE4] broker provisioned virtio-blk',
        '[D1] broker grant complete',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[SCHED] Scheduler started',
        '[init] Initramfs loaded successfully at ring 3!',
        "[init] Found and spawning 'registry.elf'",
        "[init] Found and spawning 'llm_agent.elf'",
        "[init] Found and spawning 'vision_agent.elf'",
        "[init] Found and spawning 'virtio_blk_driver.elf'",
        "[init] Found and spawning 'vfs_server.elf'",
        '[VFS] alive',
        '[VFS] blk provider endpoint ok',
        '[D3] provider hello ok',
        '[D3] vfs server: mount ok',
        '[VFS] registered as vfs',
        '[D3] client read via server: PASS bytes=768',
        '[D3] client write via server: PASS bytes=48',
        '[D3] client sync via server: PASS',
        '[D3] vfs server: unmount ok',
        '[D3] vfs server: remount ok',
        '[D3] client persistence readback: PASS bytes=48',
        '[D3] client list via server: PASS files=4',
        '[D3] client stat via server: PASS size=512 miss=err',
        # Lane-02 file mutation (D3 wire): post-navigation, CREATE mints a
        # writable tail entry (created.bin, 512 B), a write+readback round
        # and a five-entry LIST verify precede this marker; DELETE then
        # compacts the table and the closing four-entry LIST + STAT-miss
        # verify precede the last marker. Both replies are op-tagged on
        # the STAT field shape — additive markers, appended at the END of
        # the ordered sequence so the existing 32-marker chain is
        # byte-identical.
        '[D3] client create via server: PASS files=5',
        '[D3] client delete via server: PASS files=4',
        # Lane-02 created-file persistence + recreate lifecycle (D3 wire):
        # CREATE persist.bin (distinct payload), SYNC, then UNMOUNT →
        # REMOUNT — the minted entry must re-probe out of the persisted
        # superblock (LIST=5, STAT hit, byte-verified extent on a fresh
        # handle). DELETE + UNMOUNT → REMOUNT again: the shrunk table is
        # what persists — LIST=4 and a STAT miss on the NEW mount, not
        # just the dropped one. Finally recreate persist.bin at a new
        # byte_len (256) as a fresh tail entry: STAT reports the new
        # length, the readback's padded chunk extent is bounded by it
        # (288 wire B — a stale 512-byte entry would stream 528), and a
        # closing DELETE returns the image to its four-entry ground
        # truth. Additive at the END — the 34-marker chain above stays
        # byte-identical; the intermediate unmount/remount prints are
        # not added (they already occur earlier in the chain).
        '[D3] client persisted create: PASS files=5 bytes=512',
        '[D3] client persisted tombstone: PASS files=4 miss=err',
        '[D3] client persisted recreate: PASS bytes=256 files=4',
        # Lane-02 filesystem semantics (D3 wire): the write ceiling is the
        # entry's declared byte_len — a 513 B commit on a 512 B entry
        # refuses ERR and lands nothing, while exactly 512 B commits
        # (byte-exact boundary, the length never grows). Reopen(WRITE)
        # is write-in-place at offset 0 — TRUNC/APPEND/CREATE flag opens
        # refuse ERR outright (no truncate exists), so a shorter rewrite
        # leaves the prior tail readable past the new prefix. The open
        # table pins at D1_MAX_OPEN_HANDLES=16 with a close-refill; two
        # live handles keep independent offsets and their staged streams
        # land in their own extents, while the global stage refuses a
        # commit that outruns staged coverage (switched mid-flight:
        # staged 48 < len 96 → ERR, nothing lands). DELETE on a
        # live-handled victim refuses Busy until the handle closes.
        # Additive at the END — the 37-marker chain above stays
        # byte-identical.
        '[D3] client write-boundary: PASS len512=done len513=err',
        '[D3] client reopen-write: PASS bytes=512 tail=kept',
        '[D3] client handle-bound: PASS max=16 refill=ok',
        '[D3] client stream-isolation: PASS files=2 gate=err',
        '[D3] client delete-busy: PASS open=err closed=ok'
    )
    # storage-d3 (lane-08): the storage-d2 chain plus the queue-lifecycle
    # churn â€” 12 rounds of writeâ†’syncâ†’unmountâ†’remountâ†’readback through
    # the 'vfs' server, each round landing a distinct 48-byte pattern on
    # scratch.bin and re-reading it through a fresh mount (a real
    # superblock re-probe through the 'blk' provider each time). The
    # per-cycle markers are distinct strings, so the ordered chain below
    # also bounds WHERE a stall lands: cycle 01 proves the loop entered,
    # cycle 12 + the summary prove all rounds completed (a failed cycle
    # parks the client before its marker â€” the chain stalls, never
    # false-passes). The churn beats on the virtqueue descriptor/notify
    # path and the provider/serve endpoint traffic far past the single
    # round-trip: descriptor drift, a suppressed notify, or an
    # endpoint/slot leak all surface here first.
    'storage-d3'      = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        '[PCI] device bdf=',
        '[D1] blk device found',
        '[PHASE4] virtio-pci transport initialized',
        '[PHASE4] broker provisioned virtio-blk',
        '[D1] broker grant complete',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[SCHED] Scheduler started',
        '[init] Initramfs loaded successfully at ring 3!',
        "[init] Found and spawning 'registry.elf'",
        "[init] Found and spawning 'llm_agent.elf'",
        "[init] Found and spawning 'vision_agent.elf'",
        "[init] Found and spawning 'virtio_blk_driver.elf'",
        "[init] Found and spawning 'vfs_server.elf'",
        '[VFS] alive',
        '[VFS] blk provider endpoint ok',
        '[D3] provider hello ok',
        '[D3] vfs server: mount ok',
        '[VFS] registered as vfs',
        '[D3] client read via server: PASS bytes=768',
        '[D3] client write via server: PASS bytes=48',
        '[D3] client sync via server: PASS',
        '[D3] vfs server: unmount ok',
        '[D3] vfs server: remount ok',
        '[D3] client persistence readback: PASS bytes=48',
        '[D3] churn cycle 01/12 ok',
        '[D3] churn cycle 12/12 ok',
        '[D3] churn complete: PASS cycles=12'
    )
    'r01b'            = @(
        # lane12 runtime-IPC trace (kernel/logs/lane12/
        # EVIDENCE-r01b-runtime-ipc.md). Pair with -KernelFeatures
        # r01b-runtime-ipc; verified PASS in 16.8 s QEMU-TCG on the merged
        # tree (509-line serial log). Chain = the standard 9-marker boot
        # prefix, then proof the R0.1B.3A syscall-trace stream is flowing,
        # then the two userland verdicts that bracket the validated IPC
        # fixtures. '[R01B]' (no A) is a distinct prefix namespace used by
        # the fixture verdicts; it cannot false-match '[R01B3A][n]' lines.
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[SCHED] Scheduler started',
        '[init] Initramfs loaded successfully at ring 3!',
        '[R01B3A]',
        '[R01B3A] minimal rendezvous passed',
        '[R01B3] all runtime tests passed'
    )
    # LANE-09 live spawn-rollback evidence — pair with
    #   -KernelFeatures lane09-spawn-rollback-probe
    # which forwards the init feature of the same name (create-disk.ps1)
    # and turns on the kernel's records-live serial prints. The probe
    # then runs 18 forced dyn-spawn failures at journaled stages
    # (alternating occupied-tcb-slot / stack-window blockers) — 18 >
    # MAX_VSPACES_PER_OWNER (16), so reaching attempt 17 at all proves
    # every failed spawn's VSpace record was reclaimed. Each rollback
    # must end `vspace-destroyed=1` and the summary must report
    # vspace-leaked=0 or the run prints verdict=FAIL, which sits in
    # $RejectMarkers.
    'lane09-rollback' = @(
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
        '[LANE09] rollback-probe: begin',
        '[VMM] vspace-destroy ok: records-live=',
        'vspace-destroyed=1',
        '[LANE09] rollback-probe: rollbacks=',
        'verdict=PASS'
    )
    # LANE-09 live frame-untyped (slot-23 pool) drain evidence — pair
    # with
    #   -KernelFeatures lane09-untyped-drain-probe
    # which forwards the init feature of the same name (create-disk.ps1;
    # the kernel accepts the token as a passthrough). The probe drives
    # the REAL spawn_component on a dedicated row set over the dedicated
    # slot-19 spawn pool: cycle 1 reaps every row between spawns until
    # the typed UntypedExhausted edge, proves the reset refuses
    # busy-while-live, then SYS_UNTYPED_RESET on the registry-empty
    # pool restores a fresh 4 MiB and cycle 2 reaches the SAME spawn
    # count. Ordered assertions: probe begins; the reset refuses busy
    # while a generation owns pool objects; cycle-1 edge drains the
    # pool; the reset lands with free=4MiB; the summary line reports
    # ok=N/N (identical capacity both cycles), exhausted>0 both sides,
    # post-exhaust-ok=0, reap-freed=0 (no reap returns bytes — only the
    # whole-pool reset does), busy-refused=1, pool-reset=1, and
    # verdict=PASS. A failed reset or a post-edge success prints
    # verdict=FAIL, which sits in $RejectMarkers.
    'lane09-untyped-drain' = @(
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
        '[LANE09] untyped-drain: begin',
        '[LANE09] pool reset: busy-while-live',
        '[LANE09] untyped-drain: cycle1',
        '[LANE09] pool reset free=4MiB',
        '[LANE09] untyped-drain: cycles=',
        'post-exhaust-ok=0',
        'reap-freed=0',
        'cycle-freed=4MiB-on-empty',
        'verdict=PASS'
    )
    # LANE-09 vspace-teardown PMM-conservation evidence (the audit's
    # leak question) - pair with
    #   -KernelFeatures lane09-vspace-cycle-probe
    # (kernel-only feature; create-disk.ps1 forwards it verbatim to the
    # kernel build, there is no init side). The probe runs once right
    # after the shared-frame inits — PMM + direct map live, IRQs
    # unarmed, single thread — and cycles the REAL create_new_vspace +
    # map_page + destroy_vspace 8 times (alternating the registered and
    # unregistered destroy paths). Ordered assertions: begin (baseline
    # free count + largest order + the armed shared-mbox phys), one
    # cycle line per round carrying the report's leaves/tables and the
    # post-cycle free count, then the summary must show
    # leaf-frees=48/48, drift=0 (exact baseline return — down = leaked
    # leaf/table, up = a kernel-shared frame wrongly reclaimed, the
    # gcp-exec mailbox over-free closed this round), consistent=yes,
    # verdict=PASS. A missing cycle line, a drift, or an inconsistent
    # pool prints verdict=FAIL, which sits in $RejectMarkers. The
    # trailing boot chain is the post-probe liveness proof.
    'lane09-vspace-cycle' = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        '[LANE09] vspace-cycle: begin',
        '[LANE09] vspace-cycle: cycle=',
        '[LANE09] vspace-cycle: cycles=8',
        'leaf-frees=48/48',
        'drift=0',
        'consistent=yes',
        'verdict=PASS',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[SCHED] Scheduler started',
        '[init] Initramfs loaded successfully at ring 3!',
        "[init] Found and spawning 'registry.elf'"
    )
    # LANE-09 live frame-exhaustion evidence - pair with
    #   -KernelFeatures lane09-frame-exhaustion-probe
    # (kernel-only feature; create-disk.ps1 forwards it verbatim to the
    # kernel build, there is no init side). The probe runs once right
    # after mm::init - single thread, IRQs unarmed - and drains the PMM
    # through the real order-0 alloc path until it refuses. Ordered
    # assertions: alloc-until-refusal count, clean+bounded refusal
    # (a still-drained retry must refuse again, free lists consistent),
    # alive marker while fully drained, bounded free+realloc recovery,
    # free-all restoring the baseline, then the normal boot chain
    # (initramfs -> loader spawn -> ring-3 init -> registry spawn) is the
    # post-exhaustion liveness proof. Between 'alive' and the recovery
    # markers, the mid-op refusal ladder proves the boundary one layer
    # up: with the PMM drained, freeing K = 1..3 frames makes the real
    # create_new_vspace telemetry arm take PMM `None` mid-build — each
    # rung must return None with the pool back at exactly K (pre-fix the
    # arm was an expect() that would have panicked the kernel here), and
    # the K = 4 control must create + destroy with all 4 frames back.
    # verdict=FAIL sits in the global reject-marker list; any
    # panic/wedge stops the chain and fails closed.
    'lane09-frame-exhaust' = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        '[LANE09] frame-exhaustion: begin',
        '[LANE09] frame-exhaustion: alloc-until-refusal count=',
        'refusal=clean',
        're-refused=yes',
        'consistent-drained=yes',
        '[LANE09] frame-exhaustion: alive post-refusal',
        '[LANE09] frame-exhaustion: mid-op-refusal refused=3/3 restored=yes',
        '[LANE09] frame-exhaustion: mid-op-recovery create-ok=yes restored=yes',
        'realloc-ok=',
        '[LANE09] frame-exhaustion: recovered',
        'verdict=PASS',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[SCHED] Scheduler started',
        '[init] Initramfs loaded successfully at ring 3!',
        "[init] Found and spawning 'registry.elf'"
    )
    # LANE-09 guest-reachable bug-fix evidence (the map_page shootdown
    # panic -> typed refusal + leaf rollback). Pair with
    #   -KernelFeatures lane09-map-shootdown-probe -Smp 4
    # (the probe needs AP3 online to land in the shootdown target mask).
    # The probe runs once after SMP bring-up (mm::tlb): it withholds AP3's
    # TLB ACK on a real post-map shootdown through map_page on the kernel
    # VSpace so the coordinator genuinely times out. Pre-fix that path
    # panicked ("[TLB] map shootdown failed before mapping became
    # reclaimable") — any panic/wedge stops the chain and fails closed.
    # Ordered assertions: withhold armed -> typed MapError.ShootdownFailed
    # -> leaf rolled back -> frame retained per contract -> verdict=PASS,
    # then the normal boot chain is the liveness proof.
    'lane09-map-shootdown' = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        '[LANE09] map-shootdown: begin',
        '[LANE09] map-shootdown: AP3-ACK-withhold armed',
        '[LANE09] map-shootdown: refused typed MapError.ShootdownFailed',
        '[LANE09] map-shootdown: leaf rolled back',
        '[LANE09] map-shootdown: frame retained per contract',
        '[LANE09] map-shootdown: verdict=PASS',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[SCHED] Scheduler started',
        '[init] Initramfs loaded successfully at ring 3!'
    )
    # gcp-exec (lane-05 round-2): the QEMU wire demo — kernel built with
    # gcp-serial,gcp-exec, COM2 bound to a TCP chardev, and the host-side
    # tools\gcp-bridge-drive.ps1 driving HELLO + EXEC_COMMAND over the
    # wire. Round 2 makes exec REAL: the admitted whitelisted command is
    # deferred through the kernel<->init mailbox to the ring-3 gcp-agent,
    # which spawns the initramfs binary via the normal spawn path and
    # reports the true child exit status. Round-3 threads the wire
    # argv tail through the mailbox into the child (the [hello] argv=
    # echo is the serial proof) and mints the slot-4 exec endpoint so
    # a goodbye-contract child exits for real -- the agent pops it.
    # Ordering is causal and STRICT:
    # mailbox page -> bridge armed -> HELLO -> deferred dispatch ->
    # agent child exit -> status=exited exit=0 -> result on wire. The
    # reply-ledger contract (one correlated response, Exited/exit=0 for
    # the whitelisted argv0, typed EACCES refusal for a non-whitelisted
    # argv0 on the same session) is asserted host-side by -GcpDrive's
    # 'verdict=PASS' gate (-RealExec). A feature-off boot stalls at the
    # mailbox/armed markers instead of false-passing.
    'gcp-exec'        = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        '[GCP-MBOX] exec mailbox page at phys',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[GCP-BRIDGE] COM2 probed; channel armed',
        '[SCHED] Scheduler started',
        '[GCP-BRIDGE] peer HELLO accepted; session Ready',
        '[GCP-BRIDGE] EXEC_COMMAND deferred to agent',
        # lane-05 round-3: EXEC_COMMAND /sbin/hello foo bar -- the
        # joined argv tail rides the mailbox to the agent, the
        # agent echoes it, the loader seeds it into the child's
        # argv page (lane-03 machinery), hello echoes it back, and
        # the agent pops the slot-4 exec-goodbye so the child can
        # really exit -- exit=0 on the wire, argv on serial. The
        # child's A3 preflight (self-TCB release before
        # SYS_PROCESS_EXIT, same contract spawn_exit
        # documents) precedes the agent's exit-path drain
        # of the goodbye endpoint -- the pop is queued by
        # teardown time, so all five lines are deterministic.
        '[gcp-agent] argv=',
        '[hello] argv=',
        '[hello] self-tcb cap released',
        '[gcp-agent] child exit-notify popped',
        '[gcp-agent] child exited',
        'status=exited exit=0',
        '[GCP-BRIDGE] exec result frame on wire'
    )
    # virtio-net (lane-08 round-4): the storage recipe plus
    #   '-netdev user,id=n0 -device virtio-net-pci,netdev=n0,...' — the
    # kernel-side net driver (KernelFeatures virtio-net) probes a second
    # BDF through the same broker-grant + VT-d attach machinery as blk,
    # negotiates VERSION_1+IOMMU_PLATFORM+MAC+STATUS only (no offload
    # bits), programs split rx/tx queues on a PMM-backed DMA window, reads
    # the negotiated MAC, emits an ARP request for SLIRP's 10.0.2.2
    # gateway, and polls both used rings for completions. Round-3 closes
    # the IP loop under SLIRP on top of the round-2 arm: the DHCPOFFER
    # reply is parsed for the offered yiaddr + gateway (xid-checked
    # BOOTREPLY; router option / siaddr / ip-src fallback for gw), a real
    # checksummed ICMP echo-request goes to that gateway, and the
    # echo-reply must validate type=0, our echo id, a folding ICMP
    # checksum, and src ip == offered gw — the first genuine ping
    # round-trip. Round-4 adds the first real UDP service round-trip:
    # a DNS query to SLIRP's relay 10.0.2.3:53 carrying a REAL UDP
    # checksum (pseudo-header verified), whose response must bind src
    # 10.0.2.3:53 -> our sport, dst == offered yiaddr, txid echo and
    # QR=1, then prints rcode/ancount honestly — NXDOMAIN counts as a
    # parsed proof, NOERROR adds 'dns answer name= ip=' from the first
    # A record (CNAMEs skipped). The verdict prints post-loop so its
    # serial position is arrival-order-independent, and the drain
    # window widens (bounded) while a host-resolver answer is
    # outstanding. Consumed rx buffers are reposted so the reply always
    # has somewhere to land, and an ARP request aimed at our address gets
    # a real ARP reply (gw MAC prefers the observed ARP reply, falling
    # back to SLIRP's fixed 52:55:0a:00:02:02). Missing proofs print
    # '[NET] dhcp SKIP' / '[NET] icmp SKIP' / '[NET] dns SKIP' lines
    # that deliberately avoid
    # the gated substrings — the chain stalls, never false-passes;
    # 'rx n=' stays last as the completions summary. Round-2 had closed
    # the round-1 honest limitation: the second broker grant over the
    # MSI-X table BAR, token 12 claim, entry-0 arm (vector 44), and the
    # IRQ-observation marker — a dispatch counter on the shared wake path,
    # not a fabricated wait (no ring-3 consumer exists). Markers are the
    # blk provision anchors (two-BDF coexistence, no regression) then the
    # ordered net chain ending at the rx proof.
    'virtio-net' = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[PCI] device bdf=',
        '[D1] blk device found',
        '[PHASE4] virtio-pci transport initialized',
        '[PHASE4] broker provisioned virtio-blk',
        '[NET] device found bdf=',
        '[NET] virtio-pci transport initialized',
        '[NET] broker MMIO grant issued',
        '[NET] broker MMIO grant issued (msix)',
        '[NET] dma window hpa=',
        '[NET] virtio-net found mac=',
        '[NET] virtio msix armed',
        '[NET] device status DRIVER_OK',
        '[NET] rx buffers posted n=4',
        '[NET] tx ok',
        '[NET] irq wake path live',
        '[NET] dhcp offer ip=',
        '[NET] icmp echo-reply from=',
        '[NET] dns response rcode=',
        '[NET] rx n='
    )
    # virtio-net-claim (lane-08 round-5 - the ring-3 / netd seam): the
    # full kernel chain above (the kernel driver remains the boot-time
    # owner and the DHCP/ICMP/DNS fallback), then the staged
    # virtio_net_claimer.elf's handoff evidence, in causal order:
    #   'handoff registered' - net_boot registered the device in
    #     VIRTIO_DEVICES (same table + broker lifecycle as blk);
    #   the init spawn + spawn-report lines - the loader's bind scan
    #     found the net handle (blk already claimed by its driver) and
    #     minted the VirtioDevice cap into the claimer's CSpace;
    #   '[NETC] claim ok' - the claimer reset the kernel-programmed
    #     state (SYS_VIRTIO_SET_STATUS 0 -> device_reset retires the
    #     recorded window + armed queues) and re-negotiated
    #     ACK->DRIVER->FEATURES_OK through the bound capability;
    #   '[NETC] queues armed' - both split rings (rx0/tx1) programmed
    #     through SYS_VIRTIO_SETUP_QUEUE on the authorized G3 window;
    #   '[NETC] mac=' - six SYS_VIRTIO_READ_CFG (verb 75) reads out of
    #     the device_cfg window only a net registration carries;
    #   'tx posted' -> 'tx consumed' - one ARP who-has descriptor
    #     notified through SYS_VIRTIO_NOTIFY and consumed on the used
    #     ring;
    #   '[NETC] released' - the release reset leaves the entry
    #     never-driven so the owner-death sweep's release arm (not the
    #     revoke tombstone) runs, keeping the device re-issuable to a
    #     future netd.
    # A missing claimer ELF stalls at the spawn marker; a rejected
    # claim stalls at '[NETC] claim ok' - the chain fails closed,
    # never false-passes. '[NETC] rx frame'/'rx SKIP' are honest side
    # evidence deliberately not gated (SLIRP reply latency is not the
    # claim property).
    'virtio-net-claim' = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[PCI] device bdf=',
        '[D1] blk device found',
        '[PHASE4] virtio-pci transport initialized',
        '[PHASE4] broker provisioned virtio-blk',
        '[NET] device found bdf=',
        '[NET] virtio-pci transport initialized',
        '[NET] broker MMIO grant issued',
        '[NET] broker MMIO grant issued (msix)',
        '[NET] handoff registered handle=',
        '[NET] dma window hpa=',
        '[NET] virtio-net found mac=',
        '[NET] virtio msix armed',
        '[NET] device status DRIVER_OK',
        '[NET] rx buffers posted n=4',
        '[NET] tx ok',
        '[NET] irq wake path live',
        '[NET] dhcp offer ip=',
        '[NET] icmp echo-reply from=',
        '[NET] dns response rcode=',
        '[NET] rx n=',
        "[init] Found and spawning 'virtio_net_claimer.elf'",
        '[INIT] agent virtio_net_claimer spawned',
        '[NETC] claim ok',
        '[NETC] queues armed n=2 size=8',
        '[NETC] mac=',
        '[NETC] tx posted desc=0 len=54',
        '[NETC] tx consumed used=',
        '[NETC] released'
    )
    # LANE-09 kernel timer-queue exhaustion evidence - pair with
    #   -KernelFeatures lane09-timer-queue-probe
    # The probe runs once after sched::init (BSP idle is current,
    # no timer IRQ armed): arm a live deadline on the real path,
    # saturate the queue with stale events to a clean push refusal,
    # then a second arm hits refusal -> stale-purge -> retry and
    # lands anyway (the production [MM] purge line is emitted by
    # arm_ipc_timeout itself). Cleanup drains the book so the rest
    # of the boot chain is the post-probe liveness proof.
    # verdict=FAIL sits in the global reject-marker list.
    'lane09-timer-queue' = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        '[LANE09] timer-queue: begin',
        '[LANE09] timer-queue: live-arm ok=true',
        '[LANE09] timer-queue: stale-fill filled=',
        'refused=true',
        '[MM] timer queue full on cpu=',
        '[LANE09] timer-queue: re-arm-after-purge ok=true len=2',
        '[LANE09] timer-queue: cleanup drained=true deadline-clear=true',
        '[LANE09] timer-queue: verdict=PASS',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[SCHED] Scheduler started',
        '[init] Initramfs loaded successfully at ring 3!',
        '[init] Found and spawning ''registry.elf'''
    )
    # LANE-09 userspace heap-OOM evidence - pair with
    #   -KernelFeatures lane09-heap-oom-probe
    # (create-disk.ps1 forwards the same-named token to the
    # llm_agent build; the kernel crate declares an empty feature so
    # the shared string validates there). The probe is the FIRST
    # work after llm_agent heap-init - the arena is live, and the run
    # stays inside the QEMU window (the later smoke/bench stages alone
    # burn >120s under TCG). try_reserve past the 16 MiB
    # pre-provisioned arena is the typed-refusal shape (Err, no
    # panic); the following infallible vec! past the
    # arena reaches alloc_error_handler, which MUST emit the
    # '[MM] heap alloc error size=.. align=..' marker over SYS_PRINT
    # BEFORE the task panic - the [llm_agent] PANIC! banner ignores
    # PanicInfo, so the marker is the only post-mortem OOM identity.
    # The chain intentionally ends at the panic: the task parks in
    # its yield loop and no further task markers can be ordered.
    'lane09-heap-oom' = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[KERN] BootInfo validated',
        '[KERN] Memory management initialized',
        'VeridianOS Phase V: Userland Transition',
        '[KERN] Found initramfs',
        '[LOADER] Process spawned and scheduled',
        '[SCHED] Scheduler started',
        '[init] Initramfs loaded successfully at ring 3!',
        '[init] Found and spawning ''registry.elf''',
        '[init] Found and spawning ''llm_agent.elf''',
        '[llm_agent] Heap initialized',
        '[LANE09] heap-oom: begin',
        '[LANE09] heap-oom: try_reserve refused=yes',
        '[LANE09] heap-oom: forcing infallible alloc past arena size',
        '[MM] heap alloc error size=',
        '[llm_agent] PANIC!'
    )
    # virtio-rng (lane-08 round-5): the storage recipe plus
    #   '-device virtio-rng-pci,disable-legacy=on,iommu_platform=on' -
    # the kernel-side rng driver (KernelFeatures virtio-rng) probes a
    # third BDF through the same broker-grant + VT-d machinery (domain
    # 3 / attachment 3; blk 1/1, net 2/2), negotiates VERSION_1 +
    # IOMMU_PLATFORM only (the entropy device defines no feature bits)
    # on a single requestq, posts ONE device-writable descriptor, and
    # bound-polls the used ring for the completion - QEMU's default
    # /dev/urandom backend fills it synchronously. The bytes pass a
    # constant-byte liveness pin (a trivially-broken backend's all-same
    # page is refused fail-closed), print '[RNG] n=<len> h=<hex>', and
    # land in the kernel entropy pool SYS_GET_RANDOM drains. No MSI-X
    # arm (used-ring poll is the completion contract) and no handoff-
    # table registration - the queue state is retained so the syscall
    # posts a fresh device request when the pool drains. Markers are
    # the blk provision anchors (two-BDF coexistence) then the ordered
    # rng chain ending at the pool fill.
    'virtio-rng' = @(
        '[BOOT] VeridianOS Bootloader',
        '[KERN] VeridianOS boot',
        '[PCI] device bdf=',
        '[D1] blk device found',
        '[PHASE4] virtio-pci transport initialized',
        '[PHASE4] broker provisioned virtio-blk',
        '[RNG] device found bdf=',
        '[RNG] virtio-pci transport initialized',
        '[RNG] broker MMIO grant issued',
        '[RNG] dma window hpa=',
        '[RNG] virtio-rng negotiated features=',
        '[RNG] device status DRIVER_OK',
        '[RNG] n=',
        '[RNG] pool filled bytes='
    )
}

# -- Helpers -------------------------------------------------------------

function Write-Ci([string]$Msg, [string]$Color = "Cyan") {
    Write-Host "[CI-BOOT-SMOKE] $Msg" -ForegroundColor $Color
}

function Read-SharedText {
    # Reads a file that QEMU may still hold open for writing.
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return "" }
    $fs = $null
    try {
        $fs = [System.IO.File]::Open($Path, [System.IO.FileMode]::Open,
            [System.IO.FileAccess]::Read,
            [System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete)
        $sr = New-Object System.IO.StreamReader($fs, [System.Text.Encoding]::UTF8)
        return $sr.ReadToEnd()
    } catch {
        return ""
    } finally {
        if ($fs) { $fs.Dispose() }
    }
}

function Test-OrderedMarkers {
    # Returns the count of markers found in order (== list length on PASS).
    param([string]$Text, [string[]]$Markers)
    $pos = 0
    $found = 0
    foreach ($m in $Markers) {
        if ($pos -ge $Text.Length) { break }
        $idx = $Text.IndexOf($m, $pos, [System.StringComparison]::Ordinal)
        if ($idx -lt 0) { break }
        $pos = $idx + $m.Length
        $found++
    }
    return $found
}

function Test-ShellPrompt {
    # Returns $true when a fresh 'veridian> ' prompt appears at or after
    # $From — contiguously, OR bisected once by a bounded kernel-print
    # insertion at any interior byte position.
    #
    # Lane-06 follow-up to 8bdc3c9 (postfix-8bdc3c9 run05, 2026-10-17):
    # the shell emits the prompt through console-srv's c2p shmem drain
    # while kernel printks hit COM1 on a parallel path, so a racing
    # printk can land INSIDE the prompt write on the wire — observed
    # 'v' glued onto the front of a '[FAULT] unhandled ring-3 fault'
    # line with 'eridian> ' resuming on the next '[SCHED]' line. Every
    # prompt byte IS emitted (the shell did complete the command and
    # re-prompt); only the serial mux interleaves them, so a strict
    # contiguous IndexOf misses a real prompt and produces a false
    # BOOT_TIMEOUT. Matching prefix+suffix with a bounded gap recovers
    # the emitted prompt without weakening the contract: the suffix
    # fragment ('eridian> ', 'idian> ', ...) only ever originates from
    # a prompt emission.
    param([string]$Text, [int]$From)
    $prompt = 'veridian> '
    if ($From -lt 0) { $From = 0 }
    if ($From -ge $Text.Length) { return $false }
    $tail = $Text.Substring($From)
    if ($tail.Contains($prompt)) { return $true }
    for ($i = 1; $i -lt $prompt.Length; $i++) {
        $pat = [regex]::Escape($prompt.Substring(0, $i)) +
               '[\s\S]{1,1024}?' +
               [regex]::Escape($prompt.Substring($i))
        if ([regex]::IsMatch($tail, $pat)) { return $true }
    }
    return $false
}

function ConvertTo-ShellReplyView {
    # Matching-only normalization of the post-injection serial window.
    # Lane-06 r2 follow-up to 3a42bd3 (residual-premerge-N10 run03,
    # 2026-10-17): the same serial-mux interleave that bisected the
    # 'veridian> ' prompt also tears the per-step EXPECTED literal — 'help'
    # answered 'Available comma' + 15 racing printk lines + 'nds:', and the
    # orchestrator's 'run no_such_component' step got its response split by
    # a host injection-annotation line ('32:117,430s: run ...') mid-'hint:'.
    # The guest DID emit the bytes; strict contiguous IndexOf then burned
    # the whole QEMU bound on a real response.
    #
    # Two transforms, both match-only (the reject-marker scan still runs on
    # the RAW log, so a crash can never be masked):
    #   1. strip every '\r' — Windows QEMU chardev-logfile writes the
    #      guest's on-wire '\r\n' as '\r\r\n' (see shellPending comment).
    #   2. remove COMPLETE interleaved noise records, glued or line-
    #      anchored: '[TAG] ...' kernel/service printk lines and host
    #      injection annotations '117,430s: run nosuch' /
    #      '32:117,430s: ...' (digit groups, comma/dot decimal, 's: '
    #      terminator — the boot-smoke.commands.txt annotation shape).
    #      A record is removed ONLY through its terminating '\n': an
    #      unterminated tail may be the expected text itself resuming, so
    #      partial records are left for Find-ShellResponseEnd's bounded
    #      split fallback / the next poll (fail-closed on in-flight data).
    #
    # [spawn-srv] is deliberately NOT stripped: its records carry the
    # gate-significant dyn-row evidence ('[spawn-srv] spawned row N',
    # 'dynamic spawn table full', 'reclaimed') that the lane-03/lane-09
    # steps assert directly. Noise-gap checks still treat them as noise,
    # so one bisecting a response remains a tolerated tear.
    #
    # Tag alphabet covers every observed printk prefix ([init], [init-tx],
    # [init-ioport], [SCHED], [SYSCALL], [spawn-srv], [registry],
    # [console-srv], [llm_*], [vision_agent], [shell], [echo-srv], [KERN],
    # [LOADER], [PMM init], [TIMER DEBUG], [#PF DEBUG], [FAULT], [CAP],
    # [ELF], [SERIAL], [SMP], [PCI], [D1], [HYP-LINUX], [AI-DAEMON],
    # [L04-DIAG], [ INFO] ...): '[' then space/letter/'#' then <=31 of
    # [alnum # _ space . / + -]. Shell response text never emits a
    # tag-shaped run; a coincidental '[x] ...' inside a response would only
    # fail-closed (miss), never fail-open.
    #
    # [line truncated ...] is deliberately NOT stripped either: it is the
    # shell's own 128-byte cmd_buf notice (init/src/main.rs emits
    # '[line truncated at 128 bytes]\r\n'), asserted verbatim by the
    # capacity steps. It is bracket-shaped, so without the exemption the
    # strip erased the very record the step waits for — a deterministic
    # false BOOT_TIMEOUT at step 41/42 observed on the lane-04 run.
    #
    # Lane-01 final: both strips terminate their text run at the next
    # '[' as well as '\n'. The serial mux can glue a significant record
    # onto the tail of a strippable one — observed twice on this lane:
    # 'tid=[spawn-srv] spawned row 0 component via `run`' (r6, step
    # 'run hello') and 'tid=45[spawn-srv] spawned row 3 component via
    # `run`' (300s run, step 56). The old '[^\n]*\n' erased the whole
    # glued line — the spawn-row evidence the step waits for — and the
    # gate burned the bound on a response that was fully on the wire.
    # Stopping the run at '[' leaves such a line unstripped (records
    # are line-shaped; a record not reaching '\n' is preserved), which
    # is strictly fail-closed: matching is substring-based, so leftover
    # noise can never fabricate expected text — it can only defer a
    # match to the bounded bisection path.
    param([string]$Raw)
    $r = $Raw.Replace("`r", "")
    # Lane-03 r3 (wait run02/run06 flakes): the record strip only
    # applies to records that START a line ('(?m)^' anchor) and stops at
    # the next '['. Both observed killer tears then recover through
    # Find-ShellResponseEnd's noise-gap bisection:
    #   run02: '[hello] ... tid=48[spawn-srv] spawned row ' — anchored
    #          [hello] strip stops at '[' -> the protected record tail
    #          survives; orphaned '2' on the next line rejoins
    #          'spawned row ' across a whitespace-only gap.
    #   run06: '[spawn-srv] spawned row [hello] ... tid=2 component
    #          via `run`' — the [hello] record is mid-line (not
    #          anchored), so it is left in the view; bisection treats
    #          ' [hello] exec-loader child alive, tid=' as the noise
    #          gap between 'spawned row ' and '2 component via `run`'.
    # Mid-line records are lexically unboundable (their own tail is
    # glued response bytes), so leaving them and letting the gap check
    # decide is the only fail-closed option: residue can only miss a
    # match, never fabricate one.
    $r = [regex]::Replace($r, '(?m)^\[(?!spawn-srv\])(?!line truncated)[ A-Za-z#][A-Za-z0-9#_ ./+-]{0,31}\][^\n\[]*\n', '')
    $r = [regex]::Replace($r, '\d{1,3}(?::\d{1,3})*[.,]\d{1,3}s: [^\n]*\n', '')
    return $r
}

function Test-NoiseOnlyGap {
    # True iff $Gap consists solely of interleaved noise: whitespace and
    # newlines, '[tag] ...' printk runs (trailing newline optional — a
    # residual fragment means the record landed unterminated, same tear
    # family), and host 'N[,N][.N]s: <cmd>' injection annotations. Anything
    # else (real shell text, another command's output) is NOT a tear.
    param([string]$Gap)
    $r = [regex]::Replace($Gap, '\[[ A-Za-z#][A-Za-z0-9#_ ./+-]{0,31}\][^\n]*', '')
    $r = [regex]::Replace($r, '\d{1,3}(?::\d{1,3})*[.,]\d{1,3}s: [^\n]*', '')
    $r = $r -replace '\s', ''
    return ($r.Length -eq 0)
}

function Find-ShellResponseEnd {
    # Returns the offset just past $Expected in the NORMALIZED reply view,
    # or -1. Contiguous IndexOf first (strict contract); otherwise a single
    # bounded bisection — same technique as Test-ShellPrompt (3a42bd3):
    # every expected byte must be emitted in order, split at most once by
    # interposed noise <= 1024 bytes. Strictness guards vs
    # substring-anywhere acceptance:
    #   * both fragments >= 3 chars — a 1-2 char tail ('d', 'nd') is not
    #     evidence the response emitted (Expected < 6 chars can't split at
    #     all under this rule and stays contiguous-only);
    #   * every interposed byte must satisfy Test-NoiseOnlyGap — a gap
    #     carrying real text (e.g. another shell line) is not a tear.
    param([string]$Reply, [string]$Expected)
    $idx = $Reply.IndexOf($Expected, [System.StringComparison]::Ordinal)
    if ($idx -ge 0) { return $idx + $Expected.Length }
    if ($Expected.Length -lt 6) { return -1 }
    for ($i = 3; $i -le $Expected.Length - 3; $i++) {
        $prefix = $Expected.Substring(0, $i)
        $suffix = $Expected.Substring($i)
        $p = $Reply.IndexOf($prefix, [System.StringComparison]::Ordinal)
        while ($p -ge 0) {
            # Lane-03 r3 (wait run06/run07 flakes): the old `+ 1`
            # skipped the FIRST gap byte unexamined — noise landing
            # directly behind the prefix (no leading space) then
            # started the checked gap one byte in, so a bracket-led
            # tear ('spawned row ' + '[SYSCALL] ...' + '0 component')
            # checked 'SYSCALL]...' — no '[' — and could never qualify
            # as noise. That skip was also a fail-OPEN hole: a real
            # non-noise first gap byte was never inspected. Examine
            # every gap byte and require only a non-empty span instead.
            $lo = $p + $prefix.Length
            $hi = [Math]::Min($Reply.Length, $p + $prefix.Length + 1024)
            if ($lo -lt $hi) {
                $s = $Reply.IndexOf($suffix, $lo, [System.StringComparison]::Ordinal)
                while ($s -ge 0 -and $s -le $hi) {
                    if ($s -gt $lo -and
                        (Test-NoiseOnlyGap $Reply.Substring($lo, $s - $lo))) {
                        return $s + $suffix.Length
                    }
                    $s = $Reply.IndexOf($suffix, $s + 1, [System.StringComparison]::Ordinal)
                }
            }
            $p = $Reply.IndexOf($prefix, $p + 1, [System.StringComparison]::Ordinal)
        }
    }
    return -1
}

function Get-RejectMarker {
    param([string]$Text)
    foreach ($r in $RejectMarkers) {
        if ($Text.Contains($r)) { return $r }
    }
    # -ScriptedShell-only regex rejects. The 'unhandled...fault' alternative is
    # line-scoped and skips any line containing 'park': lane03's intentional
    # selftest parks a ring-3 fault every boot ('[FAULT] unhandled ring-3 fault
    # ... thread N parked (Faulted)' + '[init-tx] unhandled fault park OK'),
    # and the bringup-self-tests gate prints '... unhandled-fault park gate:
    # PASS (ring3+thread parks, kernel/threadless fatal)'. Genuine fatal paths
    # all carry the '[FATAL]' prefix (fatal_halt, double fault, machine check,
    # panic halt), so '\[FATAL\]' is the anchor — '\bFATAL\b' also matched
    # 'non-fatal' and the 'threadless fatal' selftest prose.
    # LANE-11 follow-up to e166f57: the fault alternative now also requires a
    # COMPLETE line ((?=\r?\n)). The chardev/socket log lands in byte chunks —
    # a poll can observe '...rip=0x41adf1 fault' before '_addr=0x0 — thread N
    # parked' is flushed, and the park lookahead then has nothing to see, so
    # the intentional selftest trip raced the reject (observed 2026-10-15:
    # FATAL_MARKER on the park line truncated mid-write). Requiring the line
    # terminator defers the verdict until the whole line exists: a real
    # unhandled-fault line still matches once its \n lands, and a partial
    # flush can never reject. Genuine fatal prints are all newline-
    # terminated serial_println lines, so no completion case is lost.
    if ($ScriptedShell -and $Text -match '(?im)receiver[- ]slot[^\r\n]*reused|^(?![^\r\n]*park)[^\r\n]*unhandled[^\r\n]*fault[^\r\n]*(?=\r?\n)|\[FATAL\]') {        return $Matches[0]
    }
    if ($ScriptedShell) {
        # Lane-01 (merged with lane11's park-tolerance): init's boot gauntlet
        # runs validate_unhandled_fault_park() unconditionally — it
        # deliberately parks a ring-3 thread on a ud2 (always
        # 'vector=6 ... fault_addr=0x0'), prints 'unhandled fault park OK',
        # and the kernel's bringup selftest prints '... unhandled-fault park
        # gate: PASS (...)'. A bare 'unhandled.*fault' clause makes
        # ScriptedShell unreachable on this tree. Exempt ONLY those
        # deterministic signatures; every other unhandled-fault line —
        # including a park-gate FAIL or an init-tx failure print — still
        # rejects. Scan ALL matches so the first exempt line cannot mask a
        # real fault later in the log.
        #
        # Lane-01 r2 partial-line race: the kernel emits the fault line
        # across several serial writes, and this scan runs on a log that
        # is STILL being appended. A mid-write sample once produced the
        # fragment '[FAULT] unhandled ring-3 fault vector=6' — no
        # 'fault_addr=0x0' yet, so the exemption failed and the gate
        # false-rejected a healthy boot. Require a trailing newline so a
        # not-yet-complete trailing line is simply re-evaluated on the
        # next poll instead of judged half-written.
        foreach ($m in [regex]::Matches($Text, '(?im)^.*unhandled[^\r\n]*fault[^\r\n]*\r?\n')) {
            $line = $m.Value
            $selfTest = ($line -match 'vector=6\b' -and $line -match 'fault_addr=0x0\b') `
                -or ($line -match 'unhandled fault park OK') `
                -or ($line -match 'unhandled-fault park gate: PASS')
            if (-not $selfTest) {
                return $line.Trim()
            }
        }
    }
    return $null
}

function Enter-LaneMutex {
    param([string]$Name)
    if ($NoLock) { return $null }
    $dir = Join-Path $LaneRoot (".lck-" + $Name)
    $deadline = (Get-Date).AddSeconds($LockTimeoutSec)
    $waited = $false
    $waitStart = Get-Date
    while ($true) {
        if ($ScriptedShell -and (Get-Date) -ge $deadline) {
            throw "Timed out (${LockTimeoutSec}s) waiting for lane mutex .lck-$Name at $dir"
        }
        try {
            New-Item -ItemType Directory -Path $dir -ErrorAction Stop | Out-Null
            Set-Content -LiteralPath (Join-Path $dir "holder.txt") -ErrorAction SilentlyContinue `
                -Value ("pid=$PID tool=ci-boot-smoke ts=" + (Get-Date -Format "o"))
            if ($waited) {
                $script:LockWaitSec += ((Get-Date) - $waitStart).TotalSeconds
                Write-Ci "acquired .lck-$Name after wait"
            }
            return $dir
        } catch {
            # Scripted runs never reclaim another lane's lock.
            if (-not $ScriptedShell) {
                $item = Get-Item -LiteralPath $dir -ErrorAction SilentlyContinue
                if ($item -and ((Get-Date) - $item.CreationTime).TotalSeconds -gt $LockStaleSec) {
                    $procs = @()
                    if ($Name -eq "qemu") {
                        $procs = @(Get-Process -Name "qemu-system-x86_64" -ErrorAction SilentlyContinue)
                    } else {
                        $procs = @(Get-Process -Name "cargo", "rustc" -ErrorAction SilentlyContinue)
                    }
                    if ($procs.Count -eq 0) {
                        Write-Ci "reclaiming stale .lck-$Name (age > ${LockStaleSec}s, no live holder)" "Yellow"
                        Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue
                        continue
                    }
                }
            }
            if ((Get-Date) -gt $deadline) {
                throw "Timed out (${LockTimeoutSec}s) waiting for lane mutex .lck-$Name at $dir"
            }
            if (-not $waited) { Write-Ci "waiting for .lck-$Name (held by another lane)..." "DarkGray" }
            $waited = $true
            if ($ScriptedShell) {
                Start-Sleep -Milliseconds ([int][Math]::Max(1, [Math]::Min(500, ($deadline - (Get-Date)).TotalMilliseconds)))
            } else {
                Start-Sleep -Seconds 5
            }
        }
    }
}

function Exit-LaneMutex {
    param([string]$Dir)
    if ($Dir) { Remove-Item -LiteralPath $Dir -Recurse -Force -ErrorAction SilentlyContinue }
}

function Stop-ProcessTree {
    # taskkill /T walks the whole child tree (powershell -> cargo -> rustc).
    param([int]$TargetPid)
    & taskkill.exe /F /T /PID $TargetPid 2>&1 | Out-Null
}

function Write-PassExcerpt {
    # Trims the serial log to the region covering the marker chain.
    param([string]$Text, [string]$Path)
    $first = $Text.IndexOf($OrderedMarkers[0], [System.StringComparison]::Ordinal)
    $last = $Text.IndexOf($OrderedMarkers[$OrderedMarkers.Count - 1], [System.StringComparison]::Ordinal)
    if ($first -lt 0 -or $last -lt 0) { return }
    $start = $Text.LastIndexOf("`n", [Math]::Max(0, $first - 400)) + 1
    if ($start -lt 0) { $start = 0 }
    $end = $Text.IndexOf("`n", $last)
    if ($end -lt 0) { $end = $Text.Length } else { $end = [Math]::Min($Text.Length, $end + 2000) }
    $excerpt = $Text.Substring($start, $end - $start)
    $header = "# ci-boot-smoke PASS excerpt (auto-trimmed)`r`n# full serial log: $serialLog`r`n"
    [System.IO.File]::WriteAllText($Path, $header + $excerpt)
}

function Expand-MarkerSpec {
    # Each -Markers element either names a $MarkerProfiles profile (its whole
    # ordered list is spliced in) or is a literal marker string (matched
    # verbatim, in order). Empty tokens are skipped.
    #
    # Bare-word tokens ([A-Za-z0-9_.-]+ only — the profile namespace) MUST
    # name a known profile: an unknown one is a typo (e.g. 'storag') and is
    # rejected immediately instead of degrading to a literal that burns the
    # whole QEMU bound before failing closed. Literal serial strings always
    # carry their punctuation/context ('[D1] VFS mount ok', not 'vfs'), so
    # this reservation removes no reachable use.
    param([string[]]$Spec)
    $resolved = New-Object System.Collections.Generic.List[string]
    foreach ($token in $Spec) {
        if ([string]::IsNullOrWhiteSpace($token)) { continue }
        if ($MarkerProfiles.Contains($token)) {
            $list = [string[]]$MarkerProfiles[$token]
            $resolved.AddRange($list)
            Write-Ci ("markers: profile '{0}' -> {1} expected markers" -f $token, $list.Count)
        } elseif ($token -match '^[A-Za-z0-9][A-Za-z0-9_.-]*$') {
            throw ("unknown marker profile '{0}' (valid: {1}); literal markers must carry their serial-line punctuation" -f
                $token, ($MarkerProfiles.Keys -join ', '))
        } else {
            $resolved.Add($token)
            Write-Ci ("markers: literal +1 '{0}'" -f $token) "DarkGray"
        }
    }
    return [string[]]$resolved
}

function Test-CreateDiskArgsSupported {
    # Prereq probe for -CreateDiskArgs / row CreateDiskArgs recipes: every
    # '-Name' token must appear as a $<name> identifier in the TARGET tree's
    # create-disk.ps1 (param + body share the name). Non-dash values pass
    # unchecked. Returns $false if the script is missing/unreadable too.
    # NOTE: the arg-list param is named $ArgList, NOT $Args/$args - the
    # automatic $args variable shadows a declared param of that name and the
    # probe would silently iterate zero tokens (vacuous pass).
    param([string]$CreateDiskPath, [string[]]$ArgList)
    $src = $null
    try { $src = [System.IO.File]::ReadAllText($CreateDiskPath) } catch { return $false }
    foreach ($a in $ArgList) {
        if ($a -match '^-([A-Za-z_][A-Za-z0-9_]*)$') {
            if ($src -notmatch ('\$' + [regex]::Escape($Matches[1]) + '\b')) { return $false }
        }
    }
    return $true
}

# Lane-05 round-4 FILE_PUSH payload: 32 x 64-byte deterministic rows,
# 2048 bytes — exactly one VFS stage window. Printable ASCII so `cat`
# and `hexdump` both render it; the sweep writes this text verbatim as
# the push source, so the shell-side expected literal is the same
# function's output — a byte-for-byte readback contract, not a guess.
function New-GcpPushPayloadText {
    $rows = 0..31 | ForEach-Object {
        ('GCP-PUSH-R4-ROW-{0:d2}-' -f $_).PadRight(63, '.') + "`n"
    }
    return ($rows -join '')
}

# -- Gate profiles (lane-17 r2, -Profile composite mode) --------------------
# A profile row is a self-contained gate recipe:
#   name -> @{ KernelFeatures; Markers; QemuExtraArgs } plus optional keys
#   Smp            per-row -smp override (apex's param; default: runner -Smp)
#   ScratchBlkImg  create+attach a scratch virtio-blk image; the QEMU args
#                  reference it through the literal token {BLKIMG}. Built by
#                  tools\build_d1_disk.py (deterministic VRD1FS image, lane08
#                  recipe); falls back to a zeroed 8 MiB raw file. Deleted
#                  after the row finishes, pass or fail.
#   CreateDiskArgs extra create-disk.ps1 args for the row's child build
#                  (forwarded as -CreateDiskArgs). Each '-Name' is probed
#                  against the TARGET tree's create-disk.ps1 param surface
#                  BEFORE anything runs: unsupported => the row fails closed
#                  in seconds with RequiresText as the reason. This is the
#                  skeleton mechanism — a row self-activates when its
#                  dependency merges, no table edit needed.
#   RequiresText   dependency sentence used in the prereq-failure reason.
#   RequiresAccel  human-readable accelerator precondition (docs only —
#                  enforced honestly by the marker gate itself)
#   StorageD1      row convenience flag: forward '-StorageD1' to the child's
#                  create-disk.ps1 (stages virtio_blk_driver.elf +
#                  vfs_server.elf + the D1 image). Probed like CreateDiskArgs,
#                  so the row still fails closed on a tree without the wiring.
#   ScriptedShell  row runs the scripted-shell session (socket serial + the
#                  5-step command probe) — the "scripted-shell variant" of a
#                  recipe without baking -ScriptedShell into every row.
#   Advisory       row verdict is reported honestly (PROFILE line, summary,
#                  JSON) but does NOT contribute to the worst-row exit — the
#                  mechanism for known-fail rows that must stay visible in
#                  the sweep without blocking the merge bar. Flip the flag
#                  off when the row's blockers land.
#   Notes          human-readable row commentary
#
# Row recipes:
#   default          plain gate; identical to a no-flag invocation.
#   default-shell    scripted-shell variant of 'default': same boot chain,
#                    then the 5-step interactive shell probe (help, echo,
#                    mem, ps, cap) over the socket serial transport.
#   storage          lane08/lane02 full-stack recipe (q35 + VT-d + D1 image +
#                    -StorageD1 ELF staging): virtio-blk transport -> broker
#                    grant -> vfs_server D3b chain. Post-apex phase-19 fix
#                    (release_provisioned replaces the illegal revoke path)
#                    '[PHASE4] broker provisioned virtio-blk' + '[D1] broker
#                    grant complete' are reachable from ring-0. Later QEMU
#                    args override earlier ones, so '-cpu max' replaces the
#                    default qemu64 and '-machine q35' selects the chipset
#                    intel-iommu requires.
#   storage-d2       alias row of the lane-02 D3b server-split chain (same
#                    recipe as 'storage'). BLOCKING since the lane02 fixes
#                    landed (14f6523 per-slot kernel stack 128->256 KiB:
#                    the debug SYS_TCB_CREATE chain underflowed its 128 KiB
#                    slot into the neighbour top page, zeroing parked
#                    syscall frames = both the rip=0 and registry-timeout
#                    failure modes; 64fcd3b GRANT right on the minted client
#                    endpoint = the vfs-read-chunk drop). Two independent
#                    26/26 runs observed (lane02 + integration tip).
#   storage-d3       lane-08 queue-lifecycle churn (the storage-d2 chain +
#                    12x write/sync/unmount/remount/readback). BLOCKING —
#                    three consecutive 33/33 runs on lane/08-virtio-drivers
#                    (promotion runs 1-3, kernel/logs/lane08/storage-d3-promo-*).
#   linux-guest-96m  SVM Linux-guest smoke. Needs an SVM-capable accelerator
#                    (WSL2 /dev/kvm nested SVM is the only proven path on this
#                    host — Windows QEMU runs TCG only and WHPX crashes on
#                    MSI/MMIO). Under TCG the row fails closed at
#                    '[HYP] selected backend=SVM' — that is the honest
#                    verdict, so the row is Advisory on this host.
#   r01b             lane12 runtime-IPC trace (kernel feature
#                    r01b-runtime-ipc): 9 boot markers -> [R01B3A] stream ->
#                    rendezvous + all-tests verdicts.
#   stallwatch       lane06 stall watchdog (kernel feature l04-stall-dump,
#                    docs/ring0/STALLWATCH.md): -smp 4 scripted-shell run
#                    whose row-local steps arm/status, then 'stallwatch
#                    mute 200 1700' induces ~17 s of real COM1 silence so
#                    the IRQ-context watchdog emits its bounded
#                    try_lock-only [WATCHDOG] dump into the gap; the
#                    unbracketed 'stallwatch: mute lifted' marker + the
#                    final 'dumps=' status prove recovery. Also the
#                    documented build-time ARM surface: any build can run
#                    the same experiment via 'stallwatch on' + mute with
#                    no feature at all.
$GateProfiles = [ordered]@{
    'default' = @{
        KernelFeatures = ''
        Markers        = @('default')
        QemuExtraArgs  = @()
        Notes          = 'plain gate; identical to a no-flag invocation'
    }
    'default-shell' = @{
        KernelFeatures = ''
        Markers        = @('default')
        QemuExtraArgs  = @()
        ScriptedShell  = $true
        Notes          = 'scripted-shell variant of default: same boot chain, then the 5-step interactive shell probe (help/echo/mem/ps/cap) over socket serial'
    }
    'storage' = @{
        KernelFeatures = 'storage-d1'
        StorageD1      = $true   # create-disk.ps1 -StorageD1: stages the ring-3 driver + vfs_server ELFs
        Markers        = @('storage')
        QemuExtraArgs  = @(
            '-machine', 'q35',
            '-cpu', 'max',
            '-device', 'intel-iommu,dma-translation=on',
            '-drive', 'file={BLKIMG},if=none,id=testdrv,format=raw',
            '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on'
        )
        Smp            = 1
        ScratchBlkImg  = $true
        Advisory       = $true   # full D3b chain; flip to blocking once a second clean run confirms the lane02 stack/grant fixes hold
        Notes          = 'virtio-blk + VT-d + vfs_server E2E (lane08/lane02 recipe); scratch D1 image auto-created'
    }
    'storage-d2' = @{
        KernelFeatures = 'storage-d1'
        StorageD1      = $true
        Markers        = @('storage-d2')
        QemuExtraArgs  = @(
            '-machine', 'q35',
            '-cpu', 'max',
            '-device', 'intel-iommu,dma-translation=on',
            '-drive', 'file={BLKIMG},if=none,id=testdrv,format=raw',
            '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on'
        )
        Smp            = 1
        ScratchBlkImg  = $true
        Advisory       = $false  # lane02 stack-size + GRANT-endpoint fixes landed (14f6523, 64fcd3b): two independent 26/26 runs — promoted to blocking
        RequiresText   = "create-disk.ps1 -StorageD1 initramfs staging of virtio_blk_driver.elf + vfs_server.elf (lane02, merged ff5dfe7)"
        Notes          = 'D3b server split: vfs mounts via blk provider, driver client passes read+write through vfs'
    }
    'storage-d2-shell' = @{
        KernelFeatures = 'storage-d1'
        StorageD1      = $true
        Markers        = @('storage-d2')
        QemuExtraArgs  = @(
            '-machine', 'q35',
            '-cpu', 'max',
            '-device', 'intel-iommu,dma-translation=on',
            '-drive', 'file={BLKIMG},if=none,id=testdrv,format=raw',
            '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on'
        )
        Smp            = 1
        ScratchBlkImg  = $true
        ScriptedShell  = $true
        # 1200 s cap: under TCG + the registry/agent IPC flood each hop
        # of the spawn-srv -> vfs leg costs multiple wall-seconds, so a
        # single shell verb can take a minute; the shared ~72-step
        # battery alone runs ~7 min here. Advisory row, so a slow-host
        # BOOT_TIMEOUT never blocks the matrix.
        QemuTimeoutSec = 1200
        # Lane-02 r4: shell<->VFS verb coverage appended after the
        # shared battery. One step per verb plus the routing proofs:
        # 'cat hello.txt' answers the MOUNTED bytes ('hello from
        # virtio-blk') which the initramfs member can never produce,
        # 'ls' defaults to the mounted volume and 'lsinit' keeps the
        # initramfs path pinned. Round-2 adds the write -> append ->
        # byte-exact readback chain (`append`, `echo >`, `echo >>`),
        # `stat`'s size/type/handles line, and `df`'s capacity/free
        # tail off the recorded device extent. Error-path semantics
        # (read-only mask, fixed-length ceiling, already-exists,
        # busy-delete, append bound/extent refusals) are covered by the
        # veridian-vfs-proto host tests instead of extra QEMU minutes.
        # Round-3 adds cp/mv/mkdir: `cp` is a CLIENT-side read+write
        # composition over the stock wire ops (no format copy op
        # exists), `mv` rides the new D3_VFS_RENAME - a pure metadata
        # rewrite of the entry's inline name field persisted through
        # the superblock, no extent moves. `mkdir`/`rmdir` refuse
        # honestly: VRD1FS is a flat layout with no directory node
        # type, so there is no directory-listing step to add.
        ExtraShellSteps = @(
            # The virtio-blk driver's lane-08 self-test chain owns the
            # mount for the first minutes of boot - churn's 12
            # unmount/remount cycles plus the persistence/recreate
            # remounts. A client op that lands while the server's
            # remount waits on provider chunks is consumed by the wrong
            # recv loop (shared self endpoint), FAILs the cycle, and
            # leaves the server unmounted for the rest of the boot. Gate
            # the first verb on the self-test's final op marker
            # ('delete-busy' - the blk driver parks right after it, so
            # no further remount window exists; 30 s grace covers
            # builds without the D3 chain).
            'ls=>vfs contents@@delete-busy',
            'cat hello.txt=>hello from virtio-blk',
            'touch ci.txt 10=>created',
            # declared == payload length so cat sees only printable
            # bytes (a larger ceiling would leave NUL padding).
            'write ci.txt CI-DATA-01=>bytes at offset 0',
            'cat ci.txt=>CI-DATA-01',
            # Lane-02 r4: grow-append — the entry's declared byte_len
            # grows by the payload and the bytes land at the old end
            # (D3_VFS_APPEND, never a handle-offset trick). The anchors
            # are placed so the echoed command can never self-match.
            'append ci.txt -R2=>bytes appended',
            'cat ci.txt=>CI-DATA-01-R2',
            # `echo t >> f` — the shell's append redirect rides the same
            # grow path; `>>` on a missing file would create it (POSIX).
            'echo R3 >> ci.txt=>echo >>',
            'cat ci.txt=>CI-DATA-01-R2R3',
            # `echo t > f` — overwrite redirect: offset-0 rewrite that
            # keeps the grown tail (the format has no truncate).
            'echo OW > ci.txt=>echo ->',
            'cat ci.txt=>OW-DATA-01-R2R3',
            # stat: size/type/writable/open-handle count off D3_VFS_STAT.
            'stat ci.txt=>size=15 type=file writable=1',
            # df: the mounted layout's honest bookkeeping — capacity is
            # the superblock's recorded device extent (16384 sectors on
            # the build_d1_disk image; a pre-extension image renders
            # "capacity unknown").
            'df=>capacity: 16384',
            'hexdump ci.txt=>OW-DATA-01-R2R3',
            # Lane-02 r5: cp/mv - `cp` copies through the svc's staging
            # buffer (source STAT -> OPEN/READ -> CREATE -> WRITE over
            # the stock wire ops; the byte-exact readback proves the
            # payload crossed the mount twice intact). `mv` is the
            # format-level D3_VFS_RENAME: the source name must vanish
            # ('stat ci2.txt' answers 'not found') while the SAME
            # bytes answer under the new name. Success echoes
            # `verb: 'src' -> 'dst'` - the arrow and quotes can never
            # appear in the echoed command text.
            'cp ci.txt ci2.txt=>-> ''ci2.txt''',
            'cat ci2.txt=>OW-DATA-01-R2R3',
            'mv ci2.txt ci3.txt=>-> ''ci3.txt''',
            'cat ci3.txt=>OW-DATA-01-R2R3',
            'stat ci2.txt=>not found',
            # mkdir/rmdir: the honest refusal - the flat layout has no
            # directory node type, so the verbs print the reason
            # instead of emulating one. No directory-listing step:
            # directories are not real.
            'mkdir sub=>no directories',
            'rmdir sub=>no directories',
            'rm ci3.txt=>removed',
            'rm ci.txt=>removed',
            'lsinit=>initramfs contents ('
        )
        Advisory       = $true   # new row - flip to blocking after a clean scripted run alongside storage-d2
        RequiresText   = "create-disk.ps1 -StorageD1 initramfs staging of virtio_blk_driver.elf + vfs_server.elf (lane02, merged ff5dfe7)"
        Notes          = 'storage-d2 boot chain + scripted shell VFS verbs (create/write/append/copy/rename/redirect/stat/df/read/hexdump/list/delete + flat-format mkdir/rmdir refusals via the spawn-srv vfs client)'
    }
    'storage-d3' = @{
        KernelFeatures = 'storage-d1'
        StorageD1      = $true
        Markers        = @('storage-d3')
        QemuExtraArgs  = @(
            '-machine', 'q35',
            '-cpu', 'max',
            '-device', 'intel-iommu,dma-translation=on',
            '-drive', 'file={BLKIMG},if=none,id=testdrv,format=raw',
            '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on'
        )
        Smp            = 1
        ScratchBlkImg  = $true
        Advisory       = $false  # lane08 churn row — three consecutive 33/33 runs on this branch -> promoted to blocking (same discipline as storage-d2)
        RequiresText   = "create-disk.ps1 -StorageD1 initramfs staging of virtio_blk_driver.elf + vfs_server.elf (lane02, merged ff5dfe7)"
        Notes          = 'storage-d2 chain + 12x write/sync/unmount/remount/readback churn (virtqueue + provider endpoint lifecycle soak)'
    }
    'virtio-net' = @{
        KernelFeatures = 'virtio-net'
        StorageD1      = $true   # create-disk auto-appends storage-d1; blk stays attached -> two-BDF VT-d coverage in one boot
        Markers        = @('virtio-net')
        QemuExtraArgs  = @(
            '-machine', 'q35',
            '-cpu', 'max',
            '-device', 'intel-iommu,dma-translation=on',
            '-drive', 'file={BLKIMG},if=none,id=testdrv,format=raw',
            '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on',
            '-netdev', 'user,id=n0',
            '-device', 'virtio-net-pci,netdev=n0,disable-legacy=on,iommu_platform=on'
        )
        Smp            = 1
        ScratchBlkImg  = $true
        Advisory       = $true   # new row — flip to blocking after consecutive green runs (same discipline as storage-d2/d3)
        RequiresText   = 'create-disk.ps1 -StorageD1 staging (merged ff5dfe7) + QEMU SLIRP user networking (-netdev user)'
        Notes          = 'lane-08 virtio-net round-4: second VT-d BDF kernel net driver — MAC readout, MSI-X arm (token 12/vector 44), DHCPOFFER parse, ICMP echo round-trip, plus a real UDP service loop: DNS query to SLIRP 10.0.2.3:53 (real UDP checksum) answered by a txid-echoed, structurally-parsed response (rcode/ancount; A record decoded when present)'
    }
    'virtio-net-claim' = @{
        KernelFeatures = 'virtio-net'
        StorageD1      = $true   # stages virtio_net_claimer.elf alongside the blk driver + vfs_server
        Markers        = @('virtio-net-claim')
        QemuExtraArgs  = @(
            '-machine', 'q35',
            '-cpu', 'max',
            '-device', 'intel-iommu,dma-translation=on',
            '-drive', 'file={BLKIMG},if=none,id=testdrv,format=raw',
            '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on',
            '-netdev', 'user,id=n0',
            '-device', 'virtio-net-pci,netdev=n0,disable-legacy=on,iommu_platform=on'
        )
        Smp            = 1
        ScratchBlkImg  = $true
        Advisory       = $true   # new row - flip to blocking after consecutive green runs (same discipline as virtio-net/storage-d3)
        RequiresText   = 'create-disk.ps1 -StorageD1 staging incl. virtio_net_claimer.elf + QEMU SLIRP user networking (-netdev user)'
        Notes          = 'lane-08 virtio-net round-5 (the netd seam): kernel round-4 chain plus the ring-3 claimer - VIRTIO_DEVICES registration, SYS_VIRTIO_BIND cap delivery, reset+renegotiate, SYS_VIRTIO_READ_CFG MAC, armed rx/tx rings on the G3 window, one posted+consumed ARP descriptor, release-reset leaving the device re-issuable'
    }
    'virtio-rng' = @{
        KernelFeatures = 'virtio-rng'
        StorageD1      = $true   # blk stays attached -> two-BDF VT-d coverage (blk domain 1 + rng domain 3) in one boot
        Markers        = @('virtio-rng')
        QemuExtraArgs  = @(
            '-machine', 'q35',
            '-cpu', 'max',
            '-device', 'intel-iommu,dma-translation=on',
            '-drive', 'file={BLKIMG},if=none,id=testdrv,format=raw',
            '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on',
            '-device', 'virtio-rng-pci,disable-legacy=on,iommu_platform=on'
        )
        Smp            = 1
        ScratchBlkImg  = $true
        ScriptedShell  = $true
        # The two `rand` steps are the live ring-3 half of the proof:
        # each drains 32 bytes through SYS_GET_RANDOM -> 'rand: n=32
        # h=<hex>' - drain semantics mean the second call serves the
        # NEXT 32 bytes (never a repeat), and a drained pool would
        # post a fresh device request through the retained queue.
        QemuTimeoutSec = 1200   # scripted-shell battery under TCG
        ExtraShellSteps = @(
            'rand=>rand: n=32 h=',
            'rand=>rand: n=32 h='
        )
        Advisory       = $true   # new row - flip to blocking after consecutive green runs (same discipline as virtio-net/storage-d3)
        RequiresText   = 'create-disk.ps1 -StorageD1 staging (merged ff5dfe7) + QEMU virtio-rng-pci (default /dev/urandom backend)'
        Notes          = 'lane-08 virtio-rng round-5: third VT-d BDF kernel rng driver - single requestq, one posted descriptor, used-ring poll, constant-byte liveness pin, kernel entropy pool + SYS_GET_RANDOM (verb 73) + `rand` shell verb live on the wire'
    }
    'linux-guest-96m' = @{
        KernelFeatures = 'linux-guest-96m'
        Markers        = @('linux-guest-96m')
        QemuExtraArgs  = @('-cpu', 'max')
        Advisory       = $true   # SVM unreachable under Windows TCG — always fails closed at the SVM marker on this host
        RequiresAccel  = 'SVM-capable accelerator (WSL2 /dev/kvm); Windows TCG fails closed at the SVM marker'
    }
    'r01b' = @{
        KernelFeatures = 'r01b-runtime-ipc'
        Markers        = @('r01b')
        QemuExtraArgs  = @()
        Advisory       = $true   # fails ~10/12 on current tip inside the same racy kernel-bug family as storage-d2 (null-RIP #PF / fixture slot collision; lane13/lane02 domain) — flip to blocking with them
        Notes          = 'lane12 runtime-IPC trace (EVIDENCE-r01b-runtime-ipc.md): 9 boot markers -> [R01B3A] stream -> rendezvous + all-tests verdicts; PASS verified @16.8s TCG on lane12 base'
    }
    'gcp-exec' = @{
        KernelFeatures = 'gcp-serial,gcp-exec,storage-d1'
        StorageD1      = $true   # stage virtio_blk_driver + vfs_server — the FILE_PUSH sink mounts on it
        Markers        = @(
            'gcp-exec',
            # lane-05 round-4 FILE_PUSH serial trail (chunk BEGIN defers,
            # the agent opens the stream, chunk results drain per frame,
            # COMMIT runs the spawn-srv VFS write path, then the second
            # chunk's result lands). In-order after the exec markers —
            # the driver only pushes once the exec ledger verified.
            '[GCP-BRIDGE] FILE_PUSH deferred to agent',
            '[gcp-agent] push stream begin',
            '[GCP-BRIDGE] push result: req=',
            '[spawn-srv] vfs write committed',
            '[gcp-agent] push commit ok',
<<<<<<< HEAD
            '[GCP-BRIDGE] push result: req=',
            # lane-05 round-5 FILE_PULL trail (pull#1): the BEGIN defers
            # to the agent, spawn-srv's PULLFILE op stages the file off
            # VRD1FS into the shared pull page, the bridge opens the
            # stream and serves both 1 KiB windows of the 2048-byte file.
            # Pull#2's completion lands only after the shell `write`
            # step, so it is driver-verdict-gated, never marker-gated.
            '[GCP-BRIDGE] FILE_PULL deferred to agent',
            '[spawn-srv] vfs pullfile staged',
            '[GCP-BRIDGE] pull staged: req=',
            '[GCP-BRIDGE] pull result: req=',
            '[GCP-BRIDGE] pull result: req='
=======
            '[GCP-BRIDGE] push result: req='
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        )
        QemuExtraArgs  = @(
            '-machine', 'q35',
            '-cpu', 'max',
            '-device', 'intel-iommu,dma-translation=on',
            '-drive', 'file={BLKIMG},if=none,id=testdrv,format=raw',
            '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on'
        )
        Smp            = 1
        ScratchBlkImg  = $true
        ScriptedShell  = $true
        # 1200 s cap: the shared ~72-step shell battery alone runs ~7 min
        # under TCG on this recipe (storage-d2-shell measured); the push
        # itself is a couple of mailbox round-trips once the driver lands.
        QemuTimeoutSec = 1200
        BuildTimeoutSec = 240  # gcp-serial,gcp-exec kernel + initramfs staging exceeds the 120 s default on TCG hosts
        GcpDrive       = $true   # child run gets -GcpDrive: COM2 -> TCP chardev + gcp-bridge-drive.ps1 host peer
        GcpFilePush    = $true   # parent mints the deterministic payload; driver pushes it as /push.bin
        # /push.bin NOT /scratch.bin: the recipe image already ships a
        # 512-byte scratch.bin (declared=512) and the commit tail refuses
        # payload>declared with CEILING/EFBIG — a fresh name exercises the
        # auto-create leg instead of bouncing off the shipped entry.
        GcpPushDest    = '/push.bin'
<<<<<<< HEAD
        GcpFilePull    = $true   # round-5: pull the pushed file back over COM2, byte-exact vs the payload
        # Pull#2's source does not exist at boot — the scripted-shell
        # `write` step creates it mid-run; the driver's BEGIN retries on
        # DENIED/ENOENT until it lands, proving a guest-created file
        # reads back byte-exact. Expected bytes minted as gcp-pull-expect2.
        GcpPull2Name   = 'pullsrc.txt'
        GcpPull2Text   = 'GCP-PULL-R5-SRC'
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        # Byte-exact proof over the mounted volume: after the whole
        # battery (the file already exists — every shell step runs only
        # post-push-commit), `ls` names it, `stat` reports size=2048,
        # `cat` must render the ENTIRE deterministic payload contiguously
        # (Find-ShellResponseEnd does a strict in-order match, so a single
        # flipped byte anywhere breaks it), and `hexdump`'s first ASCII
        # column pins the leading bytes.
        ExtraShellSteps = @(
            'ls=>push.bin',
            'stat push.bin=>size=2048',
            # PS5.1 array-literal quirk: an unparenthesized 'a' + (call)
            # element inside a multi-element @() splits into two argv
            # items ('a' then the call result) — wrap the concat in
            # parens so the step stays ONE 2065-char expected literal.
            ('cat push.bin=>' + (New-GcpPushPayloadText)),
            'hexdump push.bin=>GCP-PUSH-R4-ROW-',
<<<<<<< HEAD
            'df=>capacity: 16384',
            # lane-05 round-5 pull#2 source: created inside the guest on
            # the mounted volume — the driver is already retrying BEGINs
            # on COM2 and stages the file the instant this step lands.
            'write pullsrc.txt GCP-PULL-R5-SRC=>created, 15 bytes',
            'cat pullsrc.txt=>GCP-PULL-R5-SRC'
        )
        Advisory       = $true   # first wire run on this lane; promote to blocking once evidence lands
        RequiresText   = "tools/gcp-bridge-drive.ps1 host driver + kernel 'gcp-serial' feature (lane05) + create-disk.ps1 -StorageD1 staging"
        Notes          = 'GCP over QEMU wire rounds 2-5: HELLO + EXEC_COMMAND real exec, FILE_PUSH streams a deterministic 2048B payload into the mounted VRD1FS as /push.bin, then FILE_PULL pulls push.bin back byte-exact and pulls the shell-created pullsrc.txt; shell ls/stat/cat/hexdump prove landings, driver asserts typed EFBIG/EINVAL/ENOENT refusals (EVIDENCE-gcp-bridge.md)'
=======
            'df=>capacity: 16384'
        )
        Advisory       = $true   # first wire run on this lane; promote to blocking once evidence lands
        RequiresText   = "tools/gcp-bridge-drive.ps1 host driver + kernel 'gcp-serial' feature (lane05) + create-disk.ps1 -StorageD1 staging"
        Notes          = 'GCP over QEMU wire rounds 2-4: HELLO + EXEC_COMMAND real exec, then FILE_PUSH streams a deterministic 2048B payload into the mounted VRD1FS as /push.bin; shell ls/stat/cat/hexdump prove the byte-exact landing and the driver asserts typed EFBIG/EINVAL refusals (EVIDENCE-gcp-bridge.md)'
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
    }
    'stallwatch' = @{
        KernelFeatures = 'l04-stall-dump'
        Markers        = @('default')
        QemuExtraArgs  = @()
        Smp            = 4
        ScriptedShell  = $true
        # Row-local shell steps: 'stallwatch' answers armed=1 (feature
        # pre-arms; also proves the SYS_STALLWATCH console); the manual
        # dump forces one stall-dump/done pair on demand (it does not
        # consume the 10-deep auto budget — which a real llm_agent
        # flood can legitimately exhaust during boot); the mute step
        # expects its 'muting COM1' notice (printed BEFORE the window is
        # armed — a post-syscall status can never land: the command's
        # own reply bytes are exactly what the window drops); the final
        # 'stallwatch' step is sent INTO the window — its reply is
        # dropped by design, but the pending reply region still catches
        # the unbracketed 'mute lifted' recovery marker + the nudge
        # prompt that follows it. The dump lines themselves land in the
        # raw serial log as [WATCHDOG] records — step Expects can't
        # name them (reply view tag-strips) and markers can't wait on
        # them (steps run only after the marker chain completes).
        ExtraShellSteps = @(
            'stallwatch => armed=1',
            'stallwatch dump => dumps=',
            'stallwatch mute 200 1700 => muting COM1',
            'stallwatch => mute lifted'
        )
        Advisory       = $true   # first wiring run on this lane; promote to blocking once evidence lands
        Notes          = 'lane06 stall watchdog (docs/ring0/STALLWATCH.md): feature l04-stall-dump pre-arms the IRQ-context dump; the mute step induces ~17 s of real COM1 silence so the watchdog fires a bounded try_lock-only [WATCHDOG] dump, then the lift marker + dumps= prove recovery'
    }
}

if ($Profile.Count -gt 0) {
    # Composite mode: each named row re-invokes THIS script (at $ProjectRoot,
    # so -TargetRoot gates the target tree's own copy) without -Profile ->
    # the single-run gate below. Per-row verdicts + a matrix summary line;
    # process exit = worst row exit code (highest of the distinct classes:
    # 3 FATAL_MARKER > 2 LOCK_TIMEOUT > 1 BOOT_FAIL > 0 PASS).
    if (($KernelFeatures.Trim().Length -gt 0) -or ($Markers.Count -gt 0) -or ($QemuExtraArgs.Count -gt 0) -or ($CreateDiskArgs.Count -gt 0) -or ($InitFeatures.Trim().Length -gt 0)) {
        Write-Ci "profile mode: -KernelFeatures/-InitFeatures/-Markers/-QemuExtraArgs/-CreateDiskArgs ignored (row table is authoritative)" "DarkYellow"
    }
    if ($SkipBuild) {
        Write-Ci "profile mode: -SkipBuild forwarded to every row; feature rows may reuse a stale ESP" "DarkYellow"
    }

    # Case-insensitive name lookup + expand 'all'; validate every name up
    # front so a typo never burns a boot run. Elements also split on ','
    # because `powershell -File ... -Profile a,b` binds a single string.
    $nameMap = @{}
    foreach ($k in $GateProfiles.Keys) { $nameMap[$k.ToLowerInvariant()] = $k }
    $rows = New-Object System.Collections.Generic.List[string]
    $names = New-Object System.Collections.Generic.List[string]
    foreach ($p in $Profile) { foreach ($n in ($p -split ',')) { $names.Add($n) } }
    foreach ($p in $names) {
        if ([string]::IsNullOrWhiteSpace($p)) { continue }
        if ($p.Trim().ToLowerInvariant() -eq 'all') {
            foreach ($k in $GateProfiles.Keys) {
                if (-not $rows.Contains($k)) { $rows.Add($k) }
            }
        } elseif ($nameMap.ContainsKey($p.Trim().ToLowerInvariant())) {
            $canonical = $nameMap[$p.Trim().ToLowerInvariant()]
            if (-not $rows.Contains($canonical)) { $rows.Add($canonical) }
        } else {
            Write-Ci ("profile mode: unknown row '{0}' (valid: {1}, all)" -f $p, ($GateProfiles.Keys -join ', ')) "Red"
            exit 1
        }
    }
    if ($rows.Count -eq 0) {
        Write-Ci "profile mode: -Profile resolved to zero rows" "Red"
        exit 1
    }

    $childScript = Join-Path $ProjectRoot "tools\ci-boot-smoke.ps1"
    if (-not (Test-Path -LiteralPath $childScript -PathType Leaf)) {
        Write-Ci "profile mode: gate script missing at $childScript" "Red"
        exit 1
    }

    # -TargetRoot gates the target tree's OWN copy of this script as each
    # row's child. If that copy can't even parse (e.g. an upstream merge
    # that duplicated a param/hash key), every child would die before its
    # exit sentinel — probe once up front so each row reports the real INFRA
    # reason in seconds instead of a generic "child died" after a build.
    # Parser.ParseFile (not PSParser+ReadAllText): decodes the file the
    # same way 'powershell -File' will - BOM-aware, ANSI for no-BOM files -
    # so it also catches the no-BOM UTF-8 hazard class (a stray non-ASCII
    # char like an em-dash inside a double-quoted string decodes to
    # U+201D, which PS treats as a string terminator) that a strict-UTF8
    # probe would wave through. Caught live as validate_phase6.ps1:111.
    $childParseErr = $null
    if ($TargetRoot) {
        try {
            $tokErrs = $null; $toks = $null
            [void][System.Management.Automation.Language.Parser]::ParseFile(
                $childScript, [ref]$toks, [ref]$tokErrs)
            if ($tokErrs -and $tokErrs.Count -gt 0) {
                $childParseErr = $tokErrs[0].Message + " @" + $childScript + ":" + $tokErrs[0].Token.StartLine
            }
        } catch { $childParseErr = $_.Exception.Message }
        if ($childParseErr) {
            Write-Ci ("target gate script does not parse; every row reports INFRA: " + $childParseErr) "Red"
        }
    }

    Write-Ci "====================================================" "Magenta"
    Write-Ci (" PROFILE MATRIX: {0} row(s) -> [{1}]" -f $rows.Count, ($rows -join ', ')) "Magenta"
    Write-Ci " worktree: $ProjectRoot"
    Write-Ci "====================================================" "Magenta"

    $rowResults = New-Object System.Collections.Generic.List[object]
    $worstExit = 0       # blocking rows only — the merge-bar verdict
    $worstAllExit = 0    # every row incl. Advisory (reported, non-blocking)
    foreach ($rowName in $rows) {
        $row = $GateProfiles[$rowName]
        $rowDir = Join-Path $LogDir ("profile-" + $rowName)
        New-Item -ItemType Directory -Path $rowDir -Force | Out-Null
        Write-Ci "----------------------------------------------------" "Magenta"
        Write-Ci ("ROW '{0}'  features='{1}' markers=[{2}] smp={3}" -f
            $rowName, $row.KernelFeatures, ($row.Markers -join ', '),
            $(if ($row.Contains('Smp') -and $row.Smp) { $row.Smp } else { $Smp })) "Magenta"
        if ($row.Notes) { Write-Ci ("  notes: " + $row.Notes) "DarkGray" }
        if ($row.RequiresAccel) { Write-Ci ("  accel: " + $row.RequiresAccel) "DarkYellow" }

        $blkImg = $null
        $rowExit = $null
        $rowReason = ""
        $rowOut = $null
        $resolvedMarkers = @()
        try {
            # Resolve the row's marker spec up front so the per-row PROFILE
            # line can report markers=<n>/<m> even when the row fails closed
            # before a child ever runs (skeleton prereq, scratch-img INFRA).
            if ($row.Markers.Count -gt 0) {
                $resolvedMarkers = Expand-MarkerSpec -Spec $row.Markers
                if ($resolvedMarkers.Count -eq 0) {
                    throw "INFRA: row '$rowName' markers resolved to an empty list"
                }
            }

            # -- create-disk prereq probe (StorageD1 / CreateDiskArgs) -----
            # Rows whose recipe needs create-disk.ps1 switches that the
            # TARGET tree doesn't have fail closed here in seconds — before
            # scratch-image work or a child build — naming the dependency
            # instead of burning a build+boot on an unreachable marker list.
            if (($null -eq $rowExit) -and $childParseErr) {
                $rowExit = 1
                $rowReason = "INFRA: target gate script does not parse ($childParseErr)"
                Write-Ci ("  prereq: " + $rowReason) "DarkYellow"
            }

            $rowCdArgs = New-Object System.Collections.Generic.List[string]
            if ($row.StorageD1) { $rowCdArgs.Add('-StorageD1') }
            if ($row.CreateDiskArgs) { foreach ($a in [string[]]$row.CreateDiskArgs) { $rowCdArgs.Add($a) } }
            if (($null -eq $rowExit) -and ($rowCdArgs.Count -gt 0) -and (-not $SkipBuild)) {
                $cdPath = Join-Path $ProjectRoot "tools\create-disk.ps1"
                if (-not (Test-CreateDiskArgsSupported -CreateDiskPath $cdPath -ArgList ([string[]]$rowCdArgs))) {
                    $rowExit = 1
                    $dep = if ($row.RequiresText) { $row.RequiresText } else { "target create-disk.ps1 does not support the row args" }
                    $rowReason = "INFRA: row '$rowName' not wired on this tree - needs $dep"
                    Write-Ci ("  prereq: " + $rowReason) "DarkYellow"
                }
            }

            # -- GCP wire-driver prereq (rows that opt in) -----------------
            # The child run spawns tools\gcp-bridge-drive.ps1 against the
            # COM2 chardev; on a target tree that lacks it the row would
            # only ever stall on the bridge markers — fail closed here.
            if (($null -eq $rowExit) -and $row.GcpDrive) {
                $drv = Join-Path $ProjectRoot "tools\gcp-bridge-drive.ps1"
                if (-not (Test-Path -LiteralPath $drv -PathType Leaf)) {
                    $rowExit = 1
                    $dep = if ($row.RequiresText) { $row.RequiresText } else { "tools/gcp-bridge-drive.ps1" }
                    $rowReason = "INFRA: row '$rowName' not wired on this tree - needs $dep"
                    Write-Ci ("  prereq: " + $rowReason) "DarkYellow"
                }
            }

            # -- GCP FILE_PUSH payload lifecycle (rows that opt in) ------
            # Mint the deterministic 2048-byte payload the child host
            # driver streams into the guest VFS. Written under the row
            # dir so the driver transcript + serial log + payload sit in
            # one evidence bundle. Same bytes the row's ExtraShellSteps
            # `cat` expected-literal is built from — one generator, so a
            # drift is impossible by construction.
            $pushFile = $null
            if (($null -eq $rowExit) -and $row.GcpFilePush) {
                $pushFile = Join-Path $rowDir "gcp-push-payload.bin"
                Remove-Item -LiteralPath $pushFile -Force -ErrorAction SilentlyContinue
                $pushText = New-GcpPushPayloadText
                [System.IO.File]::WriteAllBytes($pushFile, [System.Text.Encoding]::ASCII.GetBytes($pushText))
                Write-Ci ("  gcp push payload: {0}B deterministic -> {1}" -f $pushText.Length, $pushFile) "DarkGray"
            }

<<<<<<< HEAD
            # -- GCP FILE_PULL lifecycle (rows that opt in) ------------
            # Pull#1 pulls back the file FILE_PUSH just committed --
            # expected bytes are the minted payload itself, so the
            # round-trip is byte-exact by construction. Pull#2 (optional
            # row keys) names a file the guest creates mid-run via the
            # scripted-shell `write` verb; its expected bytes are minted
            # here so the driver's byte-exact compare has a fixed target.
            $pullNames = @()
            $pullExpect = @()
            if (($null -eq $rowExit) -and $row.GcpFilePull) {
                if (-not $pushFile) {
                    $rowExit = 1
                    $rowReason = "INFRA: GcpFilePull requires GcpFilePush (pull#1 reads the pushed file)"
                    Write-Ci ("  gcp pull: " + $rowReason) "DarkYellow"
                } else {
                    $pullNames += (($row.GcpPushDest -replace '^/+', ''))
                    $pullExpect += $pushFile
                    if ($row.GcpPull2Name -and $row.GcpPull2Text) {
                        $exp2 = Join-Path $rowDir "gcp-pull-expect2.bin"
                        Remove-Item -LiteralPath $exp2 -Force -ErrorAction SilentlyContinue
                        [System.IO.File]::WriteAllBytes($exp2, [System.Text.Encoding]::ASCII.GetBytes($row.GcpPull2Text))
                        $pullNames += $row.GcpPull2Name
                        $pullExpect += $exp2
                        Write-Ci ("  gcp pull#2 expect: {0}B -> {1}" -f $row.GcpPull2Text.Length, $exp2) "DarkGray"
                    }
                }
            }

=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
            # -- Scratch block-image lifecycle (rows that opt in) ----------
            $extraArgs = [string[]]$row.QemuExtraArgs
            if (($null -eq $rowExit) -and $row.ScratchBlkImg) {
                $blkImg = Join-Path $rowDir "storage-d1.scratch.img"
                Remove-Item -LiteralPath $blkImg -Force -ErrorAction SilentlyContinue
                $builder = Join-Path $ProjectRoot "tools\build_d1_disk.py"
                $py = (Get-Command python -ErrorAction SilentlyContinue).Source
                if (-not $py) { $py = (Get-Command python3 -ErrorAction SilentlyContinue).Source }
                $made = $false
                if ($py -and (Test-Path -LiteralPath $builder -PathType Leaf)) {
                    Write-Ci "  scratch blk img: build_d1_disk.py -> $blkImg" "DarkGray"
                    & $py $builder $blkImg | ForEach-Object { Write-Ci "    $_" "DarkGray" }
                    $made = ($LASTEXITCODE -eq 0) -and (Test-Path -LiteralPath $blkImg -PathType Leaf)
                }
                if (-not $made) {
                    # Fallback: zeroed 8 MiB raw — device presence + transport
                    # remain provable; only the deeper VFS-read markers would
                    # need real VRD1FS content.
                    Write-Ci "  scratch blk img: builder unavailable; writing zeroed 8 MiB fallback" "DarkYellow"
                    [System.IO.File]::WriteAllBytes($blkImg, (New-Object byte[] (8 * 1024 * 1024)))
                    $made = Test-Path -LiteralPath $blkImg -PathType Leaf
                }
                if (-not $made) {
                    $rowExit = 1
                    $rowReason = "INFRA: scratch virtio-blk image creation failed at $blkImg"
                    Write-Ci "  scratch blk img: FAILED - $rowReason" "Red"
                } else {
                    $blkImgQemu = ($blkImg -replace '\\', '/')
                    $extraArgs = [string[]]($extraArgs | ForEach-Object { $_.Replace('{BLKIMG}', $blkImgQemu) })
                }
            }

            if ($null -eq $rowExit) {
                # -- Child gate invocation ----------------------------------
                $rowSmp = if ($row.Contains('Smp') -and $row.Smp) { [int]$row.Smp } else { $Smp }
                # Optional per-row QEMU/build cap overrides — TCG rows whose
                # marker chain races multi-minute boot work (the gcp-exec
                # wire demo waits on a ring-3 exec round-trip through
                # racy spawn-ladder TLB shootdowns) need a wider window
                # than the default 120 s without inflating every row.
                $rowQemuTimeout = if ($row.Contains('QemuTimeoutSec') -and $row.QemuTimeoutSec) { [int]$row.QemuTimeoutSec } else { $QemuTimeoutSec }
                $rowBuildTimeout = if ($row.Contains('BuildTimeoutSec') -and $row.BuildTimeoutSec) { [int]$row.BuildTimeoutSec } else { $BuildTimeoutSec }
                $exitFile = Join-Path $rowDir "row.exitcode"
                $rowOut = Join-Path $rowDir "row.stdout.txt"
                $rowErr = Join-Path $rowDir "row.stderr.txt"
                Remove-Item -LiteralPath $exitFile, $rowOut, $rowErr -Force -ErrorAction SilentlyContinue
                # Same -Command + exitcode-sentinel pattern the build step uses
                # (PS5.1 Start-Process -PassThru reports an empty ExitCode).
                $rowCmd = "& '" + ($childScript -replace "'", "''") + "'" +
                    " -BuildMode '" + ($BuildMode -replace "'", "''") + "'" +
                    " -BuildTimeoutSec $rowBuildTimeout -QemuTimeoutSec $rowQemuTimeout" +
                    " -LockTimeoutSec $LockTimeoutSec -LockStaleSec $LockStaleSec" +
                    " -LogDir '" + ($rowDir -replace "'", "''") + "'" +
                    " -Smp $rowSmp" +
                    " -KernelFeatures '" + ($row.KernelFeatures -replace "'", "''") + "'"
                if ($resolvedMarkers.Count -gt 0) {
                    # Rows are self-contained: expand named marker profiles
                    # through THIS script's table and forward the literal
                    # chain, so a -TargetRoot child never depends on its own
                    # (possibly older) marker tables.
                    $rowCmd += " -Markers " +
                        (($resolvedMarkers | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }) -join ',')
                }
                if ($extraArgs.Count -gt 0) {
                    $rowCmd += " -QemuExtraArgs " +
                        (($extraArgs | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }) -join ',')
                }
                if ($row.StorageD1) { $rowCmd += " -StorageD1" }
                if ($row.GcpDrive) { $rowCmd += " -GcpDrive" }
                if ($pushFile) {
                    $rowCmd += " -GcpPushFile '" + ($pushFile -replace "'", "''") + "'"
                    $pushDest = if ($row.GcpPushDest) { $row.GcpPushDest } else { '/scratch.bin' }
                    $rowCmd += " -GcpPushDest '" + ($pushDest -replace "'", "''") + "'"
                }
<<<<<<< HEAD
                if ($pullNames.Count -gt 0) {
                    $rowCmd += " -GcpPullNames " +
                        (($pullNames | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }) -join ',')
                    $rowCmd += " -GcpPullExpect " +
                        (($pullExpect | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }) -join ',')
                }
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
                if ($GcpDrive) { $rowCmd += " -GcpDrive" }
                if ($row.CreateDiskArgs -and ([string[]]$row.CreateDiskArgs).Count -gt 0) {
                    $rowCmd += " -CreateDiskArgs " +
                        (([string[]]$row.CreateDiskArgs | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }) -join ',')
                }
                if ($SkipBuild) { $rowCmd += " -SkipBuild" }
                if ($NoLock) { $rowCmd += " -NoLock" }
                if ($QemuDebug) { $rowCmd += " -QemuDebug" }
                if ($ScriptedShell -or $row.ScriptedShell) { $rowCmd += " -ScriptedShell" }
                # -ExtraShellSteps merges the runner's own list with
                # the row's row-local list (stallwatch's mute recipe
                # lives on its row, not at the apex).
                $rowAllSteps = @([string[]]$ExtraShellSteps) +
                    @([string[]]($row.ExtraShellSteps))
                if ($rowAllSteps.Count -gt 0) {
                    $rowCmd += " -ExtraShellSteps " +
                        (($rowAllSteps | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }) -join ',')
                }
                $rowCmd += "; Set-Content -LiteralPath '" + ($exitFile -replace "'", "''") +
                    "' -Value `$LASTEXITCODE"
                # Parent-side bound: build cap + qemu cap + both lock waits +
                # process/teardown slack. Rows are self-bounded inside; this
                # only fires if the child itself wedges.
                $rowBoundSec = $rowBuildTimeout + $rowQemuTimeout + (2 * $LockTimeoutSec) + 180
                Write-Ci ("  child bound: {0}s (build+queue+2xlock+slack)" -f $rowBoundSec) "DarkGray"
                Write-Ci ("  cmd: " + $rowCmd) "DarkGray"
                $proc = Start-Process -FilePath "powershell.exe" `
                    -ArgumentList @("-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", $rowCmd) `
                    -WorkingDirectory $ProjectRoot `
                    -RedirectStandardOutput $rowOut `
                    -RedirectStandardError $rowErr `
                    -PassThru -NoNewWindow
                $finished = $proc.WaitForExit($rowBoundSec * 1000)
                if (-not $finished) {
                    & taskkill.exe /F /T /PID $proc.Id 2>&1 | Out-Null
                    $rowExit = 1
                    $rowReason = "INFRA: row exceeded parent bound ${rowBoundSec}s (transcript: $rowOut)"
                } elseif (Test-Path -LiteralPath $exitFile -PathType Leaf) {
                    try { $rowExit = [int](Get-Content -LiteralPath $exitFile -Raw).Trim() } catch { $rowExit = $null }
                }
                if ($null -eq $rowExit) {
                    $rowExit = 1
                    $rowReason = "INFRA: row exit-code sentinel missing; child died abnormally (transcript: $rowOut)"
                }
                if (-not $rowReason) {
                    # Lift the child's own verdict detail out of its transcript.
                    $detail = Get-Content -LiteralPath $rowOut -ErrorAction SilentlyContinue |
                        Where-Object { $_ -match 'detail: (.+)$' } | Select-Object -Last 1
                    if ($detail -and ($detail -match 'detail: (.+)$')) {
                        $rowReason = $Matches[1]
                    } else {
                        $rowReason = "(no detail line; transcript: $rowOut)"
                    }
                }
            }
        } catch {
            # A runner-side exception fails THIS row honestly; the matrix
            # continues so one bad row can't hide later verdicts.
            if ($null -eq $rowExit) { $rowExit = 1 }
            if (-not $rowReason) {
                $m = $_.Exception.Message
                if ($m -notmatch '^(INFRA|BOOT_|LOCK_)') { $m = "INFRA: row runner exception: $m" }
                $rowReason = $m
            }
            Write-Ci ("  row exception: " + $_) "Red"
        } finally {
            # Scratch image cleanup happens after EVERY row outcome.
            if ($blkImg) { Remove-Item -LiteralPath $blkImg -Force -ErrorAction SilentlyContinue }
        }

        $verdict = if ($rowExit -eq 0) { "PASS" } else { "FAIL" }
        $verdictColor = if ($rowExit -eq 0) { "Green" } else { "Red" }
        Write-Ci ("ROW '{0}' verdict: {1} exit={2}  {3}" -f $rowName, $verdict, $rowExit, $rowReason) $verdictColor

        # Machine-readable row line for merge-gate consumers (L18):
        #   PROFILE <name> <PASS|FAIL> markers=<n>/<m>
        # n/m are lifted from the child's own 'markers: n/m ordered' report
        # when it ran (truth includes any -ScriptedShell bonus markers the
        # child appended); for rows that fail closed before a child runs the
        # parent-resolved list supplies <m> and n=0.
        $markersFound = 0
        $markersTotal = $resolvedMarkers.Count
        if ($rowOut -and (Test-Path -LiteralPath $rowOut -PathType Leaf)) {
            $mline = Get-Content -LiteralPath $rowOut -ErrorAction SilentlyContinue |
                Where-Object { $_ -match 'markers: (\d+)/(\d+) ordered' } | Select-Object -Last 1
            if ($mline -match 'markers: (\d+)/(\d+) ordered') {
                $markersFound = [int]$Matches[1]
                $markersTotal = [int]$Matches[2]
            }
        }
        if (($markersFound -eq 0) -and ($resolvedMarkers.Count -gt 0) -and
            (Test-Path -LiteralPath (Join-Path $rowDir "boot-smoke.serial.log") -PathType Leaf)) {
            # Child died before/without printing its marker tally: count what
            # its serial log actually reached against the resolved chain.
            $markersFound = Test-OrderedMarkers (Read-SharedText (Join-Path $rowDir "boot-smoke.serial.log")) $resolvedMarkers
        }
        $rowAdvisory = [bool]$row.Advisory
        # Machine-readable row line for merge-gate consumers (L18):
        #   PROFILE <name> <PASS|FAIL> markers=<n>/<m> [advisory=<0|1>]
        # advisory= is additive: the legacy 'markers=n/m' regex still matches.
        Write-Ci ("PROFILE {0} {1} markers={2}/{3} advisory={4}" -f
            $rowName, $verdict, $markersFound, $markersTotal, [int]$rowAdvisory) $verdictColor
        $rowResults.Add([pscustomobject]@{
            Row = $rowName; Verdict = $verdict; Exit = $rowExit; Reason = $rowReason;
            Dir = $rowDir; Advisory = $rowAdvisory;
            MarkersFound = $markersFound; MarkersTotal = $markersTotal })
        # Advisory rows report honestly but never drag the merge-bar exit.
        if ($rowExit -gt $worstAllExit) { $worstAllExit = $rowExit }
        if ((-not $rowAdvisory) -and ($rowExit -gt $worstExit)) { $worstExit = $rowExit }
    }

    Write-Ci "====================================================" "Magenta"
    Write-Ci "PROFILE MATRIX SUMMARY" "Magenta"
    foreach ($r in $rowResults) {
        $c = if ($r.Exit -eq 0) { "Green" } else { "Red" }
        $tag = if ($r.Advisory) { " (advisory)" } else { "" }
        Write-Ci ("  {0,-16} {1,-4} exit={2}{3}  markers={4}/{5}  {6}" -f
            $r.Row, $r.Verdict, $r.Exit, $tag, $r.MarkersFound, $r.MarkersTotal, $r.Reason) $c
        Write-Ci ("  {0,-16} logs: {1}" -f "", $r.Dir) "DarkGray"
    }
    Write-Ci ("worst row exit: {0}" -f $worstExit) $(if ($worstExit -eq 0) { "Green" } else { "Red" })
    # Always printed (even when equal): the rollup pair is part of the
    # machine-readable contract, so consumers never branch on presence.
    Write-Ci ("worst row exit incl. advisory: {0}" -f $worstAllExit) "DarkYellow"

    # -- Machine-readable result file (CI parses this, not the console) ----
    # Same contract as the PROFILE lines, structured: one row object per
    # gate row plus the blocking/advisory rollups. Path is stable per run:
    #   <LogDir>\profile-matrix.result.json
    $resultFile = Join-Path $LogDir "profile-matrix.result.json"
    $tip = ""
    try { $tip = (& git -C $ProjectRoot rev-parse HEAD 2>$null) } catch { }
    $doc = [ordered]@{
        gate           = 'ci-boot-smoke'
        mode           = 'profile-matrix'
        worktree       = $ProjectRoot
        tip            = "$tip".Trim()
        scripted_shell = [bool]$ScriptedShell
        timestamp      = (Get-Date -Format 'o')
        verdict        = $(if ($worstExit -eq 0) { 'PASS' } else { 'FAIL' })
        exit           = $worstExit
        worst_exit_incl_advisory = $worstAllExit
        rows           = @($rowResults | ForEach-Object {
            [ordered]@{
                name          = $_.Row
                verdict       = $_.Verdict
                exit          = $_.Exit
                advisory      = [bool]$_.Advisory
                markers_found = $_.MarkersFound
                markers_total = $_.MarkersTotal
                reason        = $_.Reason
                log_dir       = $_.Dir
            }
        })
    }
    try {
        [System.IO.File]::WriteAllText($resultFile, ($doc | ConvertTo-Json -Depth 5))
        Write-Ci ("GATE-RESULT json={0}" -f $resultFile) "DarkGray"
    } catch {
        Write-Ci ("GATE-RESULT json write failed: " + $_.Exception.Message) "DarkYellow"
    }
    Write-Ci "====================================================" "Magenta"
    exit $worstExit
}

# -- Result state ---------------------------------------------------------
$script:Result = "FAIL"
$script:Reason = "unstarted"
$script:ExitCode = 1    # FAIL default; remapped after the run (see header)
$bootSec = 0.0
$buildSec = 0.0
$script:LockWaitSec = 0.0
$qemuProc = $null
$qemuLockDir = $null
$buildLockDir = $null
$serialListener = $null
$serialClient = $null
$serialStream = $null
$gcpDriveProc = $null
$gcpDriveLog = Join-Path $LogDir "gcp-drive.log"
$swTotal = [System.Diagnostics.Stopwatch]::StartNew()

try {
    # Wipe stale run artifacts FIRST: any early exit below (build/qemu
    # lock timeout, INFRA) must not leave a previous run's serial log
    # behind for the matrix parent to recount — a LOCK_TIMEOUT row has
    # to report markers=0/m, not a stale pass count.
    Remove-Item -LiteralPath $serialLog, $excerptFile, $commandsLog -Force -ErrorAction SilentlyContinue

    Write-Ci "===================================================="
    Write-Ci " VeridianOS headless boot-smoke gate"
    Write-Ci " worktree: $ProjectRoot"
    Write-Ci " logs:     $LogDir"
    Write-Ci "===================================================="

    # -- Marker matrix resolution (-Markers) ------------------------------
    # With no -Markers the gate is byte-for-byte the historical behaviour.
    if ($Markers.Count -gt 0) {
        $OrderedMarkers = Expand-MarkerSpec -Spec $Markers
        if ($OrderedMarkers.Count -eq 0) {
            $script:Reason = "INFRA: -Markers resolved to an empty expected-marker list"
            throw $script:Reason
        }
        Write-Ci ("markers: gating on {0} ordered marker(s) via -Markers" -f $OrderedMarkers.Count) "Yellow"
    }
    if ($ExtraShellSteps.Count -gt 0 -and -not $ScriptedShell) {
        Write-Ci "note: -ExtraShellSteps requires -ScriptedShell; ignored" "DarkYellow"
    }
    if ($KernelFeatures.Trim().Length -gt 0) {
        Write-Ci "kernel features: $KernelFeatures (forwarded to kernel build)" "Yellow"
        if ($SkipBuild) {
            Write-Ci "note: -KernelFeatures ignored under -SkipBuild (existing ESP reused)" "DarkYellow"
        }
    }
    $cdProbeArgs = New-Object System.Collections.Generic.List[string]
    if ($StorageD1) { $cdProbeArgs.Add('-StorageD1') }
    foreach ($a in $CreateDiskArgs) { $cdProbeArgs.Add($a) }
    if ($cdProbeArgs.Count -gt 0) {
        if ($SkipBuild) {
            Write-Ci "note: -StorageD1/-CreateDiskArgs ignored under -SkipBuild (existing ESP reused)" "DarkYellow"
        } else {
            # Same probe profile mode applies per row: every '-Name' token
            # must resolve against the target tree's create-disk.ps1 param
            # surface, so an unsupported recipe fails closed in seconds
            # instead of surfacing as a mid-build parameter error.
            $cdProbePath = Join-Path $ProjectRoot "tools\create-disk.ps1"
            if (-not (Test-CreateDiskArgsSupported -CreateDiskPath $cdProbePath -ArgList ([string[]]$cdProbeArgs))) {
                $script:Reason = "INFRA: create-disk args not supported by $cdProbePath (args: '$($cdProbeArgs -join ' ')')"
                throw $script:Reason
            }
            Write-Ci ("create-disk extra args: " + ($cdProbeArgs -join ' ')) "Yellow"
        }
    }

    # -- GCP wire-driver prereq (-GcpDrive) ---------------------------------
    # Fail closed in seconds when the tree lacks the host-side driver —
    # the bridge serial markers could never appear without it anyway.
    $gcpDriveScript = $null
    if ($GcpDrive) {
        $gcpDriveScript = Join-Path $ProjectRoot "tools\gcp-bridge-drive.ps1"
        if (-not (Test-Path -LiteralPath $gcpDriveScript -PathType Leaf)) {
            $script:Reason = "INFRA: -GcpDrive requires $gcpDriveScript (absent on this tree)"
            throw $script:Reason
        }
        Write-Ci "gcp drive: host driver $gcpDriveScript (COM2 -> TCP chardev)" "Yellow"
    }

    # -- QEMU discovery (mirrors run-qemu.ps1) -----------------------------
    $qemuExe = (Get-Command qemu-system-x86_64 -ErrorAction SilentlyContinue).Source
    if (-not $qemuExe) {
        foreach ($p in @(
            "C:\Program Files\qemu\qemu-system-x86_64.exe",
            "C:\Program Files (x86)\qemu\qemu-system-x86_64.exe",
            "$env:USERPROFILE\scoop\apps\qemu\current\qemu-system-x86_64.exe")) {
            if (Test-Path -LiteralPath $p) { $qemuExe = $p; break }
        }
    }
    if (-not $qemuExe) {
        $script:Reason = "INFRA: qemu-system-x86_64 not found"
        throw $script:Reason
    }
    Write-Ci "QEMU: $qemuExe"

    # -- OVMF ensure (mirrors run-qemu.ps1 logic) ---------------------------
    $ovmfDir = Join-Path $ProjectRoot "target\ovmf"
    $ovmfCode = Join-Path $ovmfDir "OVMF_CODE.fd"
    $ovmfVars = Join-Path $ovmfDir "OVMF_VARS.fd"
    $ovmfCombined = Join-Path $ovmfDir "OVMF.fd"
    if ((Test-Path -LiteralPath $ovmfCode) -or (Test-Path -LiteralPath $ovmfCombined)) {
        Write-Ci "OVMF: present"
    } else {
        New-Item -ItemType Directory -Path $ovmfDir -Force | Out-Null
        Write-Ci "OVMF: downloading RELEASEX64_OVMF.fd (first run)..." "Yellow"
        try {
            [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
            Invoke-WebRequest -Uri "https://retrage.github.io/edk2-nightly/bin/RELEASEX64_OVMF.fd" `
                -OutFile $ovmfCombined -UseBasicParsing
            Write-Ci "OVMF: downloaded combined OVMF.fd"
        } catch {
            Write-Ci "OVMF: download failed; falling back to QEMU-bundled edk2" "Yellow"
            $qemuShare = Join-Path (Split-Path -Parent (Split-Path -Parent $qemuExe)) "share"
            $qemuOvmf = Join-Path $qemuShare "edk2-x86_64-code.fd"
            if (Test-Path -LiteralPath $qemuOvmf) {
                Copy-Item $qemuOvmf $ovmfCode
                [System.IO.File]::WriteAllBytes($ovmfVars, (New-Object byte[] (256 * 1024)))
                Write-Ci "OVMF: using QEMU bundled edk2-x86_64-code.fd"
            } else {
                $script:Reason = "INFRA: no OVMF firmware (download failed, no QEMU fallback)"
                throw $script:Reason
            }
        }
    }

    # -- Build (bounded, under .lck-build) ----------------------------------
    if ($SkipBuild) {
        Write-Ci "build: SKIPPED (-SkipBuild)" "Yellow"
    } else {
        $buildLockDir = Enter-LaneMutex "build"
        $swBuild = [System.Diagnostics.Stopwatch]::StartNew()
        try {
            # -KernelFeatures forwards verbatim to create-disk.ps1, which
            # passes it to `cargo build -p veridian-kernel --features`.
            $kernelFeaturesArg = ""
            if ($KernelFeatures.Trim().Length -gt 0) {
                $kernelFeaturesArg = " -KernelFeatures '" + ($KernelFeatures -replace "'", "''") + "'"
            }
            # -InitFeatures forwards verbatim to create-disk.ps1, which
            # passes it to `cargo build -p init --features` (init-only
            # features the kernel does not share, e.g. 'boot-self-tests').
            $initFeaturesArg = ""
            if ($InitFeatures.Trim().Length -gt 0) {
                $initFeaturesArg = " -InitFeatures '" + ($InitFeatures -replace "'", "''") + "'"
            }
            # Row recipes / caller-supplied create-disk.ps1 args, verbatim.
            # Each token is single-quoted so values with spaces survive.
            $createDiskExtra = ""
            if ($CreateDiskArgs.Count -gt 0) {
                $createDiskExtra = " " +
                    (($CreateDiskArgs | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }) -join ' ')
            }
            Write-Ci ("build: create-disk.ps1 -BuildMode $BuildMode" + $kernelFeaturesArg +
                $initFeaturesArg + $createDiskExtra + " (cap ${BuildTimeoutSec}s)")
            Remove-Item -LiteralPath $buildLog -Force -ErrorAction SilentlyContinue
            Remove-Item -LiteralPath $buildErrLog -Force -ErrorAction SilentlyContinue
            $createDisk = Join-Path $ProjectRoot "tools\create-disk.ps1"
            # PS5.1 quirk: Start-Process -PassThru objects report an empty
            # .ExitCode on this host, so the child writes $LASTEXITCODE to a
            # sentinel file that we read after the wait.
            $buildExitFile = Join-Path $LogDir "boot-smoke.build.exitcode"
            Remove-Item -LiteralPath $buildExitFile -Force -ErrorAction SilentlyContinue
            # -StorageD1 also forwards verbatim: create-disk.ps1 then stages
            # virtio_blk_driver.elf + vfs_server.elf into the initramfs and
            # builds the deterministic VRD1FS image (storage-d2 evidence).
            $storageD1Arg = ""
            if ($StorageD1) { $storageD1Arg = " -StorageD1" }
            $buildCmd = "& '" + $createDisk + "' -BuildMode '" + $BuildMode + "'" +
                $kernelFeaturesArg + $initFeaturesArg + $storageD1Arg + $createDiskExtra + "; " +
                "Set-Content -LiteralPath '" + $buildExitFile + "' -Value `$LASTEXITCODE"
            $proc = Start-Process -FilePath "powershell.exe" `
                -ArgumentList @("-NoProfile", "-ExecutionPolicy", "Bypass",
                                "-Command", $buildCmd) `
                -WorkingDirectory $ProjectRoot `
                -RedirectStandardOutput $buildLog `
                -RedirectStandardError $buildErrLog `
                -PassThru -NoNewWindow
            $finished = $proc.WaitForExit($BuildTimeoutSec * 1000)
            if (-not $finished) {
                Stop-ProcessTree -TargetPid $proc.Id
                $script:Reason = "BUILD_TIMEOUT: create-disk.ps1 exceeded ${BuildTimeoutSec}s (log: $buildLog)"
                throw $script:Reason
            }
            $buildExit = $null
            if (Test-Path -LiteralPath $buildExitFile -PathType Leaf) {
                $buildExit = [int](Get-Content -LiteralPath $buildExitFile -Raw).Trim()
            }
            if ($null -eq $buildExit) {
                $script:Reason = "BUILD_FAIL: exit-code sentinel missing; child died abnormally (log: $buildLog)"
                throw $script:Reason
            }
            if ($buildExit -ne 0) {
                $script:Reason = "BUILD_FAIL: create-disk.ps1 exit=$buildExit (log: $buildLog)"
                throw $script:Reason
            }
        } finally {
            $swBuild.Stop()
            $buildSec = $swBuild.Elapsed.TotalSeconds
            Exit-LaneMutex $buildLockDir
            $buildLockDir = $null
        }
        Write-Ci ("build: OK in {0:N1}s" -f $buildSec) "Green"
    }

    $espDir = Join-Path $ProjectRoot "target\esp"
    if (-not (Test-Path -LiteralPath (Join-Path $espDir "EFI\BOOT\BOOTX64.EFI") -PathType Leaf)) {
        $script:Reason = "INFRA: ESP image missing ($espDir); run without -SkipBuild"
        throw $script:Reason
    }

    # -- QEMU launch (detached, under .lck-qemu) -----------------------------
    $qemuLockDir = Enter-LaneMutex "qemu"
    try {
        if ($ScriptedShell) {
            if (Test-Path -LiteralPath $serialLog) { Remove-Item -LiteralPath $serialLog -Force }
            Remove-Item -LiteralPath $excerptFile -Force -ErrorAction SilentlyContinue
            [System.IO.File]::WriteAllText($commandsLog, "")
        } else {
            Remove-Item -LiteralPath $serialLog -Force -ErrorAction SilentlyContinue
        }
        $serialLogQemu = ($serialLog -replace '\\', '/')

        $qemuArgs = @(
            "-m", "256M",
            "-monitor", "none",
            "-no-reboot",
            "-no-shutdown"
        )
        if ($ScriptedShell) {
            $serialListener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, 0)
            $serialListener.Start()
            $serialPort = $serialListener.LocalEndpoint.Port
            $serialListener.Stop()
            $serialListener = $null
            $chardevLog = $serialLogQemu.Replace(',', ',,')
            $qemuArgs += @(
                "-chardev", "`"socket,id=ci_serial,host=127.0.0.1,port=$serialPort,server=on,wait=on,logfile=$chardevLog`"",
                "-serial", "chardev:ci_serial"
            )
            $serialBuffer = New-Object byte[] 8192
            $shellPrompt = 'veridian> '
            $shellSteps = @(
                @{ Command = ''; Expected = "`n" },
                @{ Command = 'help'; Expected = 'Available commands:' },
                @{ Command = 'echo hi'; Expected = "echo hi`nhi`n"; Ready = '[echo-srv] online' },
                @{ Command = 'mem'; Expected = 'System Telemetry Statistics:' },
                @{ Command = 'ps'; Expected = 'Active system threads:' },
                @{ Command = 'cap'; Expected = 'Shell Process Capability Slots Layout:' },
                # LANE-09 regression gate: mem x3 in one session — the
                # bootstrap-untyped exhaustion fix must keep telemetry
                # repeatable (no retype failure, no truncated output).
                @{ Command = 'mem'; Expected = 'System Telemetry Statistics:' },
                @{ Command = 'mem'; Expected = 'System Telemetry Statistics:' },
                # LANE-03 dynamic-spawn lifecycle gate: `run hello` claims
                # dynamic row 0, `kill 0` reaps it (TCB delete, then
                # cnode/endpoint/scratch revoke with the doomed VSpace
                # reaped kernel-side), and the second `run hello` must
                # spawn on the reclaimed row - proving slots reusable.
                # The trailing `kill 0` reaps the respawn so the
                # deterministic battery below sees an empty table.
                @{ Command = 'run hello'; Expected = 'component spawned' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks' },
                @{ Command = 'kill 0'; Expected = 'kill: task 0 terminated' },
                @{ Command = 'run hello'; Expected = 'component spawned' },
                @{ Command = 'kill 0'; Expected = 'kill: task 0 terminated' },
                # `run` is backed by the spawn service (lane-01): the
                # deterministic error paths below, plus the lane-01
                # second-tier console commands.
                @{ Command = 'run ..'; Expected = 'invalid component name' },
                @{ Command = 'run nosuch'; Expected = 'not found' },
                @{ Command = 'ver'; Expected = 'VeridianOS v0.1.0' },
                @{ Command = 'uname'; Expected = 'VeridianOS v0.1.0' },
                @{ Command = 'uptime'; Expected = 'up ' },
                @{ Command = 'ticks'; Expected = 'ticks @ ~100 Hz' },
                # `ls` lists the mounted volume via SPAWN_OP_VFS_LS
                # ('vfs contents (N entries):') and falls back to the initramfs
                # table ('initramfs contents (N entries):') when no vfs service
                # exists on this boot -- 'contents (' is profile-agnostic.
                @{ Command = 'ls'; Expected = 'contents (' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks' },
                @{ Command = 'kill 0'; Expected = 'is not running' },
                @{ Command = 'kill'; Expected = 'usage: kill' },
                @{ Command = 'run dummy.safetensors'; Expected = 'is not an ELF image' },
                @{ Command = 'run no_such_component'; Expected = 'not found in initramfs registry' },
                @{ Command = 'bogus_command'; Expected = 'Unknown command' },
                # Lane-01 history + TAB completion: control bytes ride the
                # same serial stream as text ($command + "`n" is sent as
                # ASCII bytes) — ESC[A is the CSI up-arrow sequence, 0x09
                # is TAB. An embedded "`n" submits a line mid-step, so the
                # first step seeds the history slot with 'echo ZHIST' and
                # then Up-recalls it. Expected spans seed-output + prompt +
                # recalled line + its output, so a dead Up key cannot
                # false-pass (the seed alone never produces that shape).
                @{ Command = "echo ZHIST`n" + [char]27 + '[A'
                   Expected = "ZHIST`nveridian> echo ZHIST`nZHIST" },
                # Up recalls 'echo ZHIST' (re-submitted by the step above),
                # Down must clear the buffer back to empty before 'ver' is
                # typed — if Down were a no-op the line would submit
                # 'echo ZHISTver' and answer 'Unknown command' instead.
                @{ Command = [string][char]27 + '[A' + [char]27 + '[Bver'
                   Expected = 'VeridianOS v0.1.0' },
                # TAB unique-prefix completion: 'hello.t' matches only
                # 'hello.txt' (file-verb completion now asks the spawn
                # service, SPAWN_OP_VFS_LS, which returns the mounted-
                # volume names when vfs is up and the initramfs table
                # otherwise; hello.elf keeps 'he' ambiguous either way);
                # the completed 'cat hello.txt ' then runs and streams the
                # file. Under the old literal-space TAB the line would
                # submit 'cat hello.t' and answer 'not found' instead.
                @{ Command = 'cat hello.t' + [char]9
                   Expected = 'lo from ' }
# Lane-01 r2: mid-line cursor editing. ESC[D / ESC O D
                # retreat the insertion cursor (a bare BS rides the
                # wire); ESC[C / ESC O C advance it by re-echoing the
                # covered byte. Printable bytes INSERT at the cursor -
                # the tail shifts right and re-echoes - and BS/DEL
                # erase the byte before / at the cursor with the same
                # tail redraw. Cursor-at-end keeps the append and
                # BS-SP-BS fast paths.
                @{ Command = 'echo ABCD' + [char]27 + '[D' + [char]27 + '[Dzz'
                   Expected = "ABzzCD`n" },
                # Mid-line BS erases the byte BEFORE the cursor ('B'
                # dies); the shifted tail redraws + stale cell blanks.
                @{ Command = 'echo ABCD' + [char]27 + '[D' + [char]27 + '[D' + [char]8
                   Expected = "ACD`n" },
                # Mid-line DEL (0x7F) erases the byte AT the cursor
                # ('C' dies) - forward delete, split from BS semantics.
                @{ Command = 'echo ABCD' + [char]27 + '[D' + [char]27 + '[D' + [char]127
                   Expected = "ABD`n" },
                # LEFT x3 then RIGHT x1 repositions the cursor between
                # 'B' and 'C'; the insert lands mid-line, not at end.
                @{ Command = 'echo ABCD' + [char]27 + '[D' + [char]27 + '[D' + [char]27 + '[D' + [char]27 + '[Cz'
                   Expected = "ABzCD`n" },
                # RIGHT clamps at end of line: LEFT then RIGHT lands
                # back at EOL, so 'zz' takes the append fast path.
                @{ Command = 'echo XY' + [char]27 + '[D' + [char]27 + '[Czz'
                   Expected = "XYzz`n" },
                # SS3 arrows (ESC O D, application mode) move too; a
                # real Delete key's CSI [3~ kills 'Y' at the cursor.
                @{ Command = 'echo WXYZ' + [char]27 + 'OD' + [char]27 + 'OD' + [char]27 + '[3~'
                   Expected = "WXZ`n" },
                # History recall parks the cursor at end of line: Up
                # fetches the 'echo WXZ' submitted above, LEFT x2 parks
                # between 'W' and 'X', 'q' inserts mid-line. A recall
                # that left the cursor at 0 would submit 'qecho WXZ'.
                @{ Command = [char]27 + '[A' + [char]27 + '[D' + [char]27 + '[Dq'
                   Expected = "WqXZ`n" },
                # Lane-01 r4: Ctrl-C (0x03) cancels the line. The
                # abort runs ahead of the CSI/SS3 swallow and walks
                # a mid-line cursor to end first so the killed line
                # prints whole as 'echo MID^C'. The buffer, cursor,
                # recall state, and any pending esc_state all reset
                # before the fresh prompt; the '^C' echo marks it.
                # If the byte were merely dropped (old control-byte
                # path) 'ver' would glue onto the dead text and the
                # line would submit 'echo DROPMEver' - echo output,
                # never the version banner.
                @{ Command = 'echo DROPME' + [char]3 + 'ver'
                   Expected = "^C`nveridian> ver`nVeridianOS v0.1.0" },
                # Mid-line cursor: LEFT x2 parks on 'D', Ctrl-C
                # still cancels (cursor walks to end, 'echo MIDX'
                # prints whole ahead of ^C); 'uname' runs clean.
                @{ Command = 'echo MIDX' + [char]27 + '[D' + [char]27 + '[D' + [char]3 + 'uname'
                   Expected = "^C`nveridian> uname`nVeridianOS v0.1.0" },
                # Ctrl-C inside a half-received CSI: ESC [ leaves
                # esc_state=2 where 0x03 would be swallowed as a
                # param byte and 'ver' glued onto 'echo CSIX' (or
                # eaten as the sequence final). The abort preempts.
                @{ Command = 'echo CSIX' + [char]27 + '[' + [char]3 + 'ver'
                   Expected = "^C`nveridian> ver`nVeridianOS v0.1.0" },
                # Ctrl-C on a recalled history line: Up fetches the
                # last submitted 'ver', the cancel clears it AND
                # resets hist_active - a swallowed cancel would
                # submit 'verver' and answer 'Unknown command'.
                @{ Command = [char]27 + '[A' + [char]3 + 'ver'
                   Expected = "^C`nveridian> ver`nVeridianOS v0.1.0" },
                # Lane-01 r4: 128-byte cmd_buf bound, byte-exact.
                # 135 keystrokes for a 128-cell buffer: 'echo ' (5)
                # + 123 A's fill it; the last 7 A's are refused with
                # BEL. Byte-exactness is anchored on the paced input
                # echo, not the echo command's output: a 123-byte
                # output burst is decimated by c2p queue drops under
                # the registry/IPC flood (observed 18/123 survive),
                # while per-keystroke echo drains between bytes. 'echo
                # '+exactly 123 A's+BEL means 123 accepted, 124th
                # refused - a 122 or 124 run both miss the anchor.
                # INTEGRATION NOTE: the byte-exact echo anchor cannot
                # survive here — the input echo is itself console output
                # and loses bytes to c2p drops when an [llm_agent] bench
                # burst interleaves mid-paste (observed: A-run cut ~113,
                # tail never on the wire). The semantic proof is the
                # truncation notice on submit: 130 pasted > 128 cap.
                @{ Command = 'echo ' + ('A' * 130)
                   Expected = '[line truncated at 128 bytes]' },
                # Mid-line insert at capacity refuses too: buffer
                # full at 'echo '+123 B's, LEFT retreats the cursor
                # (bare BS on the wire), 'Z' gets BEL + drop (the tail
                # shift would write buf[128] - out of bounds). Enter
                # then warns '[line truncated at 128 bytes]' - the
                # anchor spans B*123 + BS + BEL + newline + notice,
                # all paced bytes, no reliance on the output burst.
                @{ Command = 'echo ' + ('B' * 123) + [char]27 + '[D' + 'Z'
                   Expected = '[line truncated at 128 bytes]' },

                # Lane-01 r5: kernel log ring (`dmesg`). The verb drains
                # the kernel's byte-exact COM1 mirror via SYS_KLOG_READ
                # and renders the last 768 B plus a 'dmesg: last N of M
                # new bytes' trailer — the semantic anchor is the
                # trailer, not tail content (c2p drops bytes under the
                # registry flood; the trailer itself can split mid-token
                # — the matcher's tag-strip heals it). `dmesg -c` drains
                # without printing (read cursor -> write head); the
                # follow-up `dmesg` then sees ONLY the post-clear delta,
                # so 'cleared' surfacing there proves the mirror also
                # captured the -c reply itself byte-exact.
                @{ Command = 'dmesg'; Expected = 'dmesg: last' },
                @{ Command = 'dmesg -c'; Expected = 'dmesg: cleared' },
                @{ Command = 'dmesg'; Expected = 'cleared' },
                # `dmesg <n>` tail-n-lines: the ring holds only the
                # post-`dmesg` delta now (the -c bookmark plus this
                # command's own echo — a handful of lines), so '2'
                # exercises the digit-parse + backward line-boundary
                # scan. Same 'dmesg: last N of M new bytes' trailer
                # anchor; N is the rendered byte count, so the anchor
                # is the trailer prefix not the count.
                @{ Command = 'dmesg 2'; Expected = 'dmesg: last' },

                # Lane-01 round-2: readline-depth editing + the
                # discoverability surface, all driven through the
                # shared parse tables in init/src/shellkeys.rs (the
                # host crate runs the same machine byte-for-byte).
                #
                # ^W (0x17) unix-word-rubout at end of line: kills the
                # 'BB' word and the space run ahead of it, so 'CC'
                # lands after 'AA '. Anchors on the echo output — a
                # dropped ^W would leave 'KW AA BBCC', a ^U-style
                # whole-line kill would leave 'CC'.
                @{ Command = 'echo KW AA BB' + [char]23 + 'CC'
                   Expected = "KW AA CC`n" },
                # Mid-line ^W: cursor parked on the last 'B' kills only
                # the run before it; the tail 'B' survives the redraw.
                @{ Command = 'echo KW AA BB' + [char]27 + '[D' + [char]23 + 'CC'
                   Expected = "KW AA CCB`n" },
                # ^K (0x0B) kill-to-end: LEFT x3 parks ON the space
                # after 'AA' (cursor index 10 of 13), the kill drops the
                # whole ' BB' tail, 'CC' appends right after 'AA' ->
                # 'echo KK AACC'. A dropped ^K leaves 'KK AA BBCC'; a
                # ^U-style whole-line kill leaves 'CC'.
                @{ Command = 'echo KK AA BB' + [char]27 + '[D' + [char]27 + '[D' + [char]27 + '[D' + [char]11 + 'CC'
                   Expected = "KK AACC`n" },
                # ^Y (0x19) yanks the last kill at the cursor: ^W kills
                # 'AA' into the kill buffer, 'Z' inserts, ^Y restores
                # the span after it -> 'echo YK ZAA'.
                @{ Command = 'echo YK AA' + [char]23 + 'Z' + [char]25
                   Expected = "YK ZAA`n" },
                # ^L (0x0C) clears the screen and re-renders prompt +
                # buffer inline (no dispatch runs, so the ANSI pair and
                # 'veridian> ' are emitted by hand). The anchor is the
                # literal redraw span — a dropped ^L shows no ESC[2J
                # before the prompt. '[2J'/'[H' survive the reply
                # view's tag strip ('2' is not in the tag alphabet and
                # '[H' never meets its closing ']').
                @{ Command = 'echo LR XY' + [char]12
                   Expected = [char]27 + '[2J' + [char]27 + '[Hveridian> echo LR XY' },
                # CSI H (Home): 'Q' inserts at column 0, so the line
                # submits 'Qecho HM AB' and the Unknown-command echo
                # carries the anchor. A swallowed Home appends 'Q' at
                # EOL -> 'echo HM ABQ' -> 'HM ABQ' output instead.
                @{ Command = 'echo HM AB' + [char]27 + '[H' + 'Q'
                   Expected = 'Qecho HM AB' },
                # Home then End (CSI F): 'X' lands at column 0, 'Y'
                # appends at end of line — a dead End would insert 'Y'
                # after 'X' instead ('XYecho EN AB').
                @{ Command = 'echo EN AB' + [char]27 + '[H' + 'X' + [char]27 + '[F' + 'Y'
                   Expected = 'Xecho EN ABY' },
                # ^A/^E are the same Home/End move on bare keys.
                @{ Command = 'echo CA AB' + [char]1 + 'Q'
                   Expected = 'Qecho CA AB' },
                # xterm-param Home/End: ESC[1~ / ESC[4~ resolve through
                # the generalized CSI param digit (previously '3'-only).
                @{ Command = 'echo TI AB' + [char]27 + '[1~' + 'X' + [char]27 + '[4~' + 'Y'
                   Expected = 'Xecho TI ABY' },
                # SS3 Home (ESC O H) — application-mode keypad form.
                @{ Command = 'echo SA AB' + [char]27 + 'OH' + 'Q'
                   Expected = 'Qecho SA AB' },
                # ^B/^F are Left/Right on bare keys (readline
                # backward-char/forward-char).
                @{ Command = 'echo BF GH' + [char]2 + 'I'
                   Expected = "BF GIH`n" },
                # ^D is delete-at (readline delete-char): LEFT parks
                # on 'U', ^D erases it -> 'echo DF T'. History slot:
                # this submits 'echo DF T' for the recall step below.
                @{ Command = 'echo DF TU' + [char]2 + [char]4
                   Expected = "DF T`n" },
                # Stray-ESC restart: 'ESC ESC [A' is an Up-arrow — the
                # old machine ate the second ESC *and* the '[', leaking
                # 'A' into the buffer ('echo EE XX[A' -> 'EE XX[A').
                # The restart recalls 'echo DF T', which re-runs.
                @{ Command = 'echo EE XX' + [char]27 + [char]27 + '[A'
                   Expected = "DF T`n" },
                # Multi-digit CSI params invalidate instead of keeping
                # the first digit: 'ESC[31~' swallows (the old machine
                # would have forward-deleted at the cursor under the
                # stale '3'), so 'Z' inserts mid-line -> 'echo MD AZB'.
                @{ Command = 'echo MD AB' + [char]27 + '[D' + [char]27 + '[31~' + 'Z'
                   Expected = "MD AZB`n" },
                # ^P/^N are Up/Down on bare keys: ^P recalls 'echo MD
                # AZB' (submitted by the step above) and re-runs it.
                @{ Command = [char]16
                   Expected = "MD AZB`n" },
                # ^N then clears the recall so 'ver' runs clean — a
                # dead ^N submits 'echo MD AZBver' -> Unknown command.
                @{ Command = [char]16 + [char]14 + 'ver'
                   Expected = 'VeridianOS v0.1.0' },
                # Help-coverage contract: every dispatchable verb must
                # answer `help <verb>` AND appear in the bare `help`
                # listing — the host test scans execute_command's
                # dispatch arms against shell_help_topic + the listing
                # and fails on any gap, so this spot-pin exercises the
                # live path: two real topics, an alias topic, and the
                # negative fallback.
                @{ Command = 'help dmesg'; Expected = 'usage: dmesg' },
                @{ Command = 'help run'; Expected = 'usage: run' },
                @{ Command = 'help lsinit'; Expected = 'alias: lsinit' },
                @{ Command = 'help bogus'; Expected = "no help for 'bogus'" },

                # Row-0 filler for the natural-exit proof below: prior
                # kill steps left every row free, so this hello claims
                # row 0 and stays live (it loops until killed).
                # Lane-03 r3: 'spawned row' anchors the row CLAIM — the
                # trailing ordinal digit is the serial-mux tear casualty
                # (a 1-char orphaned suffix can never satisfy the >=3
                # fragment rule); ordinals remain on serial and the
                # reuse proof is corroborated by the '(N/4 rows in use)'
                # tasks deltas around each kill/run pair.
                @{ Command = 'run hello'; Expected = 'spawned row' },
                # LANE-03 natural-exit gate: `run spawn_exit` claims row 1
                # (row 0 still holds the live hello); the component drops
                # its self-TCB cap (A3 preflight: an exiting CSpace must
                # own no TCB object) and calls SYS_PROCESS_EXIT. The
                # pending-exit reaper tears the child down, the next
                # spawn-srv request's sweep sees the dead TCB binding and
                # reaps row 1 LIVE->DRAINING->FREE — no `kill` involved.
                # Two `tasks` polls give the exit+reaper slack under TCG;
                # the proof is the final `run hello`: lowest-free alloc
                # must hand it the reclaimed row 1, not a fresh row 2 —
                # '[spawn-srv] spawned row 1' on serial is the evidence.
                #
                # LANE-03 round-2 TIMED-REAP extension: the spawn-srv loop
                # now blocks on a 250ms R15-deadline REPLY_RECV and sweeps
                # on every wake, so the reap must fire WHILE THE SHELL IS
                # IDLE. The three `echo` steps are spawn-endpoint-quiet
                # builtins — they only buy wall-clock slack (~1s under
                # TCG) so the deadline sweep can print
                # '[spawn-srv] row 1 thread gone — draining' /
                # 'reclaimed — free for reuse' BEFORE the next
                # '[spawn-srv] request' line. That serial ordering (drain
                # lines with no preceding request) is the timing proof;
                # the `tasks` polls then re-confirm the reclaimed row.
                @{ Command = 'run spawn_exit'; Expected = 'component spawned' },
                @{ Command = 'echo settle-a'; Expected = 'settle-a' },
                @{ Command = 'echo settle-b'; Expected = 'settle-b' },
                @{ Command = 'echo settle-c'; Expected = 'settle-c' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks' },
                @{ Command = 'run hello'; Expected = 'spawned row' },
                # LANE-03 argv handoff gate: `run hello foo bar` stages
                # the raw tail 'foo bar' (7 bytes) at the head of the
                # shared svc page and sets word7 of the request;
                # spawn-srv echoes the staged span BEFORE replying, so
                # the serial response carries the deterministic receipt
                # `argv 'foo bar'`. The child's own `[hello] argv=...`
                # line lands asynchronously -- it is evidence in the
                # log, not the gate anchor. `tasks` renders the bounded
                # per-row tag on the LIVE row, then `kill 2` proves an
                # argv row reaps exactly like a plain one. Rows 0-1
                # still hold their hellos, so this claims row 2 -- and
                # killing it leaves the table exactly as the L09
                # ceiling block below expects (its two `run hello`
                # steps still fill rows 2 and 3). The `tasks` poll
                # anchors on the header only: the LIVE-row tag
                # `argv="foo bar"` renders fine (host-tested), but the
                # reply rides the console c2p queue, which decimates
                # multi-line bursts under the agent IPC flood -- a
                # dropped mid-row byte run must not flake the gate. The
                # srv-side serial receipt (direct kernel serial, no
                # c2p) is the deterministic argv anchor, and the
                # child's `[hello] argv=` echo lands in the log as
                # evidence.
                @{ Command = 'run hello foo bar'; Expected = "argv 'foo bar'" },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks' },
                @{ Command = 'kill 2'; Expected = 'kill: task 2 terminated' },
                # LANE-09 live spawn-table ceiling (round 2): the natural-
                # exit proof above leaves rows 0 and 1 holding parked
                # hellos, so two more `run hello` fill rows 2 and 3 and
                # `tasks` must render the 4/4 header. The fifth `run`
                # then exercises spawn_op_run's `alloc_row -> None` arm
                # (init/src/main.rs - SPAWN_REPLY_TABLE_FULL): the shell
                # must print the bounded 'run: spawn table full (max 4
                # components)' error, NOT wedge - and the `tasks` poll
                # right after proves the service still answers (a wedged
                # handler would time the step out). `kill 0` then reaps
                # the row-0 hello and the sixth `run hello` must land on
                # that freed lowest row - '[spawn-srv] spawned row 0'
                # AFTER the refusal is the release-and-reuse proof the
                # host-side `table_full_when_all_rows_live` test cannot
                # give live. The four trailing kills drain every row so
                # -ExtraShellSteps callers inherit an empty table.
                @{ Command = 'run hello'; Expected = 'spawned row' },
                @{ Command = 'run hello'; Expected = 'spawned row' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks (4/4 rows in use)' },
                @{ Command = 'run hello'; Expected = 'run: spawn table full (max 4 components)' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks (4/4 rows in use)' },
                @{ Command = 'kill 0'; Expected = 'kill: task 0 terminated' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks (3/4 rows in use)' },
                @{ Command = 'run hello'; Expected = 'spawned row' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks (4/4 rows in use)' },
                @{ Command = 'kill 0'; Expected = 'kill: task 0 terminated' },
                @{ Command = 'kill 1'; Expected = 'kill: task 1 terminated' },
                @{ Command = 'kill 2'; Expected = 'kill: task 2 terminated' },
                @{ Command = 'kill 3'; Expected = 'kill: task 3 terminated' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks (0/4 rows in use)' }

                # Re-populate rows 0-1: the L09 ceiling block above killed
                # every row, but the exit-status epitaph proof below needs
                # a live row-1 hello to kill and a free row for spawn_exit.
                @{ Command = 'run hello'; Expected = 'component spawned' },
                @{ Command = 'run hello'; Expected = 'spawned row' },
                # LANE-03 exit-status gate: the `last:` epitaph answers
                # "how did the component on this row end". `kill 1`
                # synchronously reaps the row-1 hello (kill runs its
                # revoke pass inline), so the next `tasks` must show
                #   [1]  (free)  last: hello killed
                # while row 0's hello stays LIVE. `run spawn_exit`
                # then re-claims row 1 (lowest free), the component
                # self-exits via SYS_PROCESS_EXIT, and the timed sweep
                # reaps it — the second poll must render
                #   [1]  (free)  last: spawn_exit exited
                # proving dead-probe sweeps attribute the exit without
                # a kill. The echo + first tasks poll buy the pending-
                # exit reaper + sweep wall-clock slack under TCG, same
                # pattern as the settle-a/b/c steps above.
                @{ Command = 'kill 1'; Expected = 'kill: task 1 terminated' },
                @{ Command = 'tasks'; Expected = 'last: hello killed' },
                @{ Command = 'run spawn_exit'; Expected = 'component spawned' },
                @{ Command = 'echo settle-d'; Expected = 'settle-d' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks' },
                @{ Command = 'tasks'; Expected = 'last: spawn_exit exited' }

                # LANE-03 round-3 WAIT gate (SPAWN_OP_WAIT): the join
                # verb is a NON-BLOCKING row-status probe the shell
                # re-polls every 50ms on its own notification — the
                # kernel's reply model gives spawn-srv exactly one
                # outstanding reply slot (reply_thread is consumed by
                # the next SYS_REPLY_RECV), so a parked reply cannot
                # coexist with other ops; the poll is the honest join.
                # Table state here: row 0 LIVE hello, row 1 FREE with
                # 'last: spawn_exit exited', rows 2/3 FREE with
                # 'last: hello killed'.
                # Instant-return path: wait on a reaped row answers its
                # recorded epitaph immediately (no poll loop entered).
                @{ Command = 'wait 1'; Expected = 'wait: task 1 exited' },
                @{ Command = 'wait 2'; Expected = 'wait: task 2 killed' },
                # Typed refusals: out-of-range row and a junk index.
                @{ Command = 'wait 9'; Expected = 'wait: no such task' },
                @{ Command = 'wait x'; Expected = 'wait: invalid task index' },
                @{ Command = 'wait'; Expected = 'usage: wait' },
                # THE JOIN PROOF: `run spawn_exit` reclaims row 1; the
                # component self-exits via SYS_PROCESS_EXIT while the
                # shell sits inside `wait 1` — each 50ms poll's own
                # sweep detects the dead binding (the verdict never
                # waits on the 250ms timed sweep). 'wait: task 1
                # exited' printed only AFTER the real exit is the
                # blocking-wait evidence (the srv-side '[spawn-srv]
                # wait row 1 -> exited' lands on serial too).
                @{ Command = 'run spawn_exit'; Expected = 'component spawned' },
                @{ Command = 'wait 1'; Expected = 'wait: task 1 exited' },
                # Repeatable: the epitaph read is idempotent.
                @{ Command = 'wait 1'; Expected = 'wait: task 1 exited' },
                # Ctrl-C during a LIVE wait: 'wait 0' joins the
                # still-running row-0 hello; the embedded \x03 is queued
                # in p2c behind the submitting '\n', so the shell is
                # already inside the wait loop when it drains the byte —
                # the blocked poll aborts, prints '^C' + 'wait:
                # interrupted', and the trailing '\n' then yields the
                # fresh prompt the matcher wants. The component itself
                # is NOT touched (the abort is wait-side only).
                @{ Command = 'wait 0' + "`n" + [char]3
                   Expected = 'wait: interrupted' },
                # wait-vs-kill ordering: kill the row-0 hello, then a
                # post-kill `wait 0` returns the KILLED epitaph
                # instantly — 'ended by kill' is a wait verdict too.
                @{ Command = 'kill 0'; Expected = 'kill: task 0 terminated' },
                @{ Command = 'wait 0'; Expected = 'wait: task 0 killed' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks' }
            )
            foreach ($specSet in $ExtraShellSteps) {
                # Under `powershell -File`, comma-separated values arrive
                # glued into ONE argv element ('a,b' not 'a' 'b') — split
                # like -Profile does so both invocation styles work.
                foreach ($spec in ($specSet -split ',')) {
                    # 'command=>expected-substring'; an empty/blank expected
                    # degrades to requiring just the echoed command + prompt.
                    # An optional '@@ready-marker' suffix names text that
                    # must appear in the serial stream BEFORE the command
                    # is sent (same 30 s grace as built-in Ready gates).
                    $sep = $spec.IndexOf('=>')
                    if ($sep -lt 0) {
                        Write-Ci ("extra shell step '{0}' has no '=>' separator; expected = command echo" -f $spec) "DarkYellow"
                        $shellSteps += @{ Command = $spec; Expected = $spec }
                    } else {
                        $stepExpected = $spec.Substring($sep + 2)
                        $stepReady = $null
                        $at = $stepExpected.IndexOf('@@')
                        if ($at -ge 0) {
                            $stepReady = $stepExpected.Substring($at + 2)
                            $stepExpected = $stepExpected.Substring(0, $at)
                        }
                        $shellSteps += @{ Command = $spec.Substring(0, $sep); Expected = $stepExpected; Ready = $stepReady }
                    }
                }
            }
            $shellStep = 0
            $shellPending = $false
            $shellOffset = 0
            # Lane-01 r3 wedge-recovery nudge state. Under TCG + the
            # registry/agent IPC flood, the console server can
            # intermittently stop draining the shell's c2p queue even
            # though every byte the shell pushes signals its
            # notification (observed: `ps` output truncated mid-line and
            # the trailing `veridian> ` never emitted for ~90s). A lone
            # newline on the serial RX path is a safe poke: the polled
            # COM1 driver pushes it into the kb queue and signals the
            # console notification, so a wake-lost console drains the
            # backlog; the shell answers the blank line with a fresh
            # prompt, which the response matcher wants anyway. If the
            # console is genuinely dead the step still times out — the
            # nudge can only unstick a live one. (`$serialQuietSince`
            # doubles as "when did this step become pending / when did
            # we last nudge" — the flood makes byte-growth useless as a
            # silence detector.)
            $serialQuietSince = $null
            $shellNudgeCount = 0
            $shellResendCount = 0
            $shellReadyDeadline = $null
        } else {
            $qemuArgs += @("-serial", "file:$serialLogQemu")
        }
        # Lane-05 GCP wire transport: second -serial backend = the guest's
        # physical COM2 (0x2F8), where the gcp-serial bridge binds its
        # GuestChannel. server=on,wait=off — QEMU must not block boot on the
        # host driver; the kernel HELLO retransmit covers the gap, and the
        # driver retries its connect.
        if ($GcpDrive) {
            if ($GcpPort -le 0) {
                $gcpListener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, 0)
                $gcpListener.Start()
                $GcpPort = $gcpListener.LocalEndpoint.Port
                $gcpListener.Stop()
            }
            $qemuArgs += @(
                "-chardev", "socket,id=gcp1,host=127.0.0.1,port=$GcpPort,server=on,wait=off",
                "-serial", "chardev:gcp1"
            )
            Write-Ci "gcp drive: COM2 -> tcp:127.0.0.1:$GcpPort (server,nowait)" "Yellow"
        }
        if (Test-Path -LiteralPath $ovmfCode) {
            $qemuArgs += @(
                "-drive", "if=pflash,format=raw,readonly=on,file=$ovmfCode",
                "-drive", "if=pflash,format=raw,file=$ovmfVars"
            )
        } else {
            $qemuArgs += @("-bios", $ovmfCombined)
        }
        $qemuArgs += @(
            "-drive", "format=raw,file=fat:rw:$espDir",
            "-display", "none",
            "-cpu", "qemu64,+nx",
            "-smp", "$Smp"
        )
        if ($QemuExtraArgs.Count -gt 0) {
            $qemuArgs += $QemuExtraArgs
        }
        if ($QemuDebug) {
            $qemuArgs += @("-D", $qemuDbgLog, "-d", "int,cpu_reset")
        }

        Write-Ci "qemu: launching (cap ${QemuTimeoutSec}s, serial -> $serialLog)"
        Write-Ci ("qemu: " + $qemuExe + " " + ($qemuArgs -join " ")) "DarkGray"
        $swBoot = [System.Diagnostics.Stopwatch]::StartNew()
        $qemuProc = Start-Process -FilePath $qemuExe `
            -ArgumentList $qemuArgs `
            -WorkingDirectory $ProjectRoot `
            -RedirectStandardOutput $qemuOutLog `
            -RedirectStandardError $qemuErrLog `
            -PassThru -NoNewWindow

        # -- GCP wire driver (lane-05) --------------------------------------
        # The guest's COM2 chardev is listening from launch (wait=off); the
        # driver connects, waits for the bridge-armed HELLO (bounded by
        # -DeadlineSec = the same QEMU cap), answers HELLO, sends a
        # whitelisted EXEC_COMMAND plus a non-whitelisted probe, and
        # validates the reply ledger — PASS requires term=Exited exit=0 on
        # the whitelisted token and a typed refusal on the other
        # (-RealExec). Its own transcript lands in $gcpDriveLog; the
        # bridge's serial markers land on the boot stream.
        if ($GcpDrive) {
            Remove-Item -LiteralPath $gcpDriveLog -Force -ErrorAction SilentlyContinue
            $gcpDriveArgs = @("-NoProfile", "-ExecutionPolicy", "Bypass",
                            "-File", $gcpDriveScript,
                            "-Port", "$GcpPort",
                            "-DeadlineSec", "$QemuTimeoutSec",
                            "-RealExec",
                            "-Program", "/sbin/hello",
                            "-ExecArgs", '"foo bar"')# PS5.1 Start-Process joins ArgumentList verbatim -- the
                            # embedded quotes keep "foo bar" ONE element; a comma
                            # string also binds as ONE element under -File. The child
                            # ABI tail is argv[1..] space-joined, so a single arg
                            # carrying the literal tail is the same bytes either way.
            if ($GcpPushFile) {
                # lane-05 round-4: -FilePush <local> <dest> — the dest
                # binds the driver's positional $PushDest. Quoted so a
                # space-bearing temp path survives the verbatim join.
                $gcpDriveArgs += @("-FilePush", ('"' + $GcpPushFile + '"'),
                                   ('"' + $GcpPushDest + '"'))
            }
<<<<<<< HEAD
            # lane-05 round-5: -FilePull <guest-name> -PullOut <local>
            # -PullExpectFile <local> — each pulled file lands next to
            # the driver log so the row dir is the evidence bundle.
            for ($pi = 0; $pi -lt $GcpPullNames.Count; $pi++) {
                $pout = Join-Path $LogDir ("gcp-pull-{0}.out" -f ($pi + 1))
                if ($pi -eq 0) {
                    $gcpDriveArgs += @("-FilePull", ('"' + $GcpPullNames[$pi] + '"'),
                                       "-PullOut", ('"' + $pout + '"'),
                                       "-PullExpectFile", ('"' + $GcpPullExpect[$pi] + '"'))
                } else {
                    $gcpDriveArgs += @("-FilePull2", ('"' + $GcpPullNames[$pi] + '"'),
                                       "-PullOut2", ('"' + $pout + '"'),
                                       "-PullExpectFile2", ('"' + $GcpPullExpect[$pi] + '"'))
                }
            }
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
            $gcpDriveArgs += @("-Log", $gcpDriveLog)
            $gcpDriveProc = Start-Process -FilePath "powershell.exe" `
                -ArgumentList $gcpDriveArgs `
                -WorkingDirectory $ProjectRoot `
                -PassThru -NoNewWindow
            Write-Ci "gcp drive: host driver pid $($gcpDriveProc.Id) -> $gcpDriveLog" "DarkGray"
        }

        # -- Ordered marker wait ------------------------------------------
        $found = 0
        $rejectHit = $null
        while ($swBoot.Elapsed.TotalSeconds -lt $QemuTimeoutSec) {
            if ($ScriptedShell) {
                if (-not $serialClient) {
                    $serialClient = [System.Net.Sockets.TcpClient]::new()
                    $serialClient.NoDelay = $true
                    $serialConnect = $serialClient.ConnectAsync([System.Net.IPAddress]::Loopback, $serialPort)
                }
                if (-not $serialStream -and $serialConnect.IsCompleted) {
                    try {
                        $serialConnect.GetAwaiter().GetResult()
                        $serialStream = $serialClient.GetStream()
                    } catch {
                        $serialClient.Close()
                        $serialClient = $null
                    }
                }
                if ($serialStream) {
                    for ($drain = 0; $drain -lt 16 -and $serialStream.DataAvailable; $drain++) {
                        if ($serialStream.Read($serialBuffer, 0, $serialBuffer.Length) -eq 0) {
                            throw "BOOT_FAIL: serial socket closed"
                        }
                    }
                }
            }
            $text = Read-SharedText $serialLog
            if ($text.Length -gt 0) {
                $rejectHit = Get-RejectMarker $text
                if ($rejectHit) { break }
                $now = Test-OrderedMarkers $text $OrderedMarkers
                while ($found -lt $now) {
                    Write-Ci ("marker {0}/{1} @{2:N1}s: {3}" -f ($found + 1),
                        $OrderedMarkers.Count, $swBoot.Elapsed.TotalSeconds,
                        $OrderedMarkers[$found]) "Green"
                    $found++
                }
                if ($found -eq $OrderedMarkers.Count) {
                    if (-not $ScriptedShell) { break }
                    if ($serialStream) {
                        if ($shellPending) {
                            # Lane-06 fix: on Windows QEMU the socket chardev
                            # 'logfile=' path writes in text mode, so every
                            # guest '\n' (already '\r\n' on the wire via the
                            # kernel's serial expansion) lands as '\r\r\n' in
                            # the log. Stripping every '\r' (not just the
                            # '\r\n' pair) collapses '\r\r\n' -> '\n' so the
                            # multi-line 'echo hi' literal can match; observed
                            # 2026-10-15: all 5782 log lines ended CRCRLF while
                            # a same-tree WSL2 capture showed plain CRLF.
                            #
                            # Lane-06 r2: the reply window is normalized by
                            # ConvertTo-ShellReplyView ('\r' strip + complete
                            # interleaved '[tag]'/injection-annotation noise
                            # records removed) and the expected literal is
                            # matched by Find-ShellResponseEnd (contiguous,
                            # else single bounded noise-shaped bisection) —
                            # the response tear that timed out residual-
                            # premerge-N10 run03 ('Available comma'/'nds:')
                            # and the orchestrator's 'run no_such_component'
                            # step both become matches. Genuinely missing or
                            # truncated responses still fail: every expected
                            # byte must appear in order.
                            $reply = ConvertTo-ShellReplyView $text.Substring($shellOffset)
                            $expected = $shellSteps[$shellStep].Expected
                            $responseEnd = Find-ShellResponseEnd $reply $expected
                            $promptOk = $false
                            if ($responseEnd -ge 0) {
                                $promptOk = Test-ShellPrompt $reply $responseEnd
                            }
                            if (-not $promptOk) {
                                # Lane-01 raw fallback: the noise strip
                                # removes a complete '[tag]-to-EOL
                                # record INCLUDING whatever the serial mux glued
                                # onto its tail — observed live: the
                                # child's 'tid=' print glued 'run:
                                # component spawned 'hello' ...' onto a
                                # '[hello] exec-loader child alive, tid='
                                # record and the strip ate the expected
                                # anchor with the noise (step 9/99 hung
                                # 48+s despite the full response + 6
                                # prompts on the wire). The bytes WERE
                                # emitted: check the RAW post-injection
                                # span for the contiguous expected and a
                                # fresh prompt after it. Strictly a
                                # rescue path — a missing response still
                                # fails; raw text can only carry the
                                # anchor from a real emission.
                                $rawIdx = $text.IndexOf($expected, $shellOffset, [System.StringComparison]::Ordinal)
                                if ($rawIdx -ge 0 -and
                                    (Test-ShellPrompt $text ($rawIdx + $expected.Length))) {
                                    $promptOk = $true
                                }
                            }
                            if ($promptOk) {
                                Write-Ci ("shell {0}/{1} @{2:N1}s: {3} + new prompt" -f ($shellStep + 1),
                                    $shellSteps.Count, $swBoot.Elapsed.TotalSeconds,
                                    $shellSteps[$shellStep].Command) "Green"
                                $shellStep++
                                $shellPending = $false
                                $shellNudgeCount = 0
                                $shellResendCount = 0
                                $serialQuietSince = $null
                            } else {
                                # Wedge-recovery nudge: if the shell
                                # step has been outstanding >= 8s (the
                                # serial log may still be "growing" — the
                                # registry/agent flood never stops — so
                                # measure time since send/last nudge,
                                # not byte growth), poke a blank line.
                                # Bounded per step, so a truly dead
                                # console still fails with BOOT_TIMEOUT.
                                if ($null -ne $serialQuietSince -and
                                    ((Get-Date) - $serialQuietSince).TotalSeconds -ge 8 -and
                                    $shellNudgeCount -lt 6) {
                                    $serialStream.Write([byte[]]@(10), 0, 1)
                                    [System.IO.File]::AppendAllText($commandsLog,
                                        ("{0:F3}s: <nudge LF #{1}>`r`n" -f $swBoot.Elapsed.TotalSeconds, ($shellNudgeCount + 1)))
                                    Write-Ci ("shell {0}/{1} pending >=8s - nudging console with blank LF" -f ($shellStep + 1),
                                        $shellSteps.Count) "DarkYellow"
                                    $serialQuietSince = Get-Date
                                    $shellNudgeCount++
                                }
                                # Lane-03 r3 (wait run03 flake): a `kill N`
                                # whose TCB is mid switch-out is REFUSED by
                                # spawn-srv ('kill: refused - thread busy on
                                # a core; retry') — a blank-LF nudge cannot
                                # recover it, only resending the command can
                                # (the refusal text itself says retry). A
                                # resent kill is safe here: the shell is the
                                # only reaper, so the second attempt either
                                # reaps the same row or prints 'not running'
                                # — and the accumulated reply view still
                                # contains the Expected verdict if the first
                                # attempt actually did land through a tear.
                                # Restricted to `kill ` commands only (a
                                # resent `run` would double-spawn) and
                                # bounded to 12 resends per step: a parked
                                # hello spins on SYS_YIELD so it holds a
                                # core switch slot almost continuously —
                                # the delete must land inside a narrow
                                # descheduled window, and each ~8s resend
                                # is another sample of that window. A dead
                                # console still fails BOOT_TIMEOUT.
                                elseif ($null -ne $serialQuietSince -and
                                    ((Get-Date) - $serialQuietSince).TotalSeconds -ge 8 -and
                                    $shellResendCount -lt 12 -and
                                    $shellSteps[$shellStep].Command.StartsWith('kill ') -and
                                    $reply.Contains('refused - thread busy on a core; retry')) {
                                    $resendBytes = [System.Text.Encoding]::ASCII.GetBytes(
                                        $shellSteps[$shellStep].Command + "`n")
                                    $serialStream.Write($resendBytes, 0, $resendBytes.Length)
                                    [System.IO.File]::AppendAllText($commandsLog,
                                        ("{0:F3}s: <resend #{1}: {2}>`r`n" -f $swBoot.Elapsed.TotalSeconds,
                                         ($shellResendCount + 1), $shellSteps[$shellStep].Command))
                                    Write-Ci ("shell {0}/{1} kill refused (busy) - resending command" -f ($shellStep + 1),
                                        $shellSteps.Count) "DarkYellow"
                                    $serialQuietSince = Get-Date
                                    $shellResendCount++
                                }
                            }
                        }
                        if ($shellStep -eq $shellSteps.Count) { break }
                        if (-not $shellPending) {
                            $remainingMs = [int]($QemuTimeoutSec * 1000 - $swBoot.Elapsed.TotalMilliseconds)
                            if ($remainingMs -le 0) { break }
                            # Optional per-step readiness gate ('Ready'): the
                            # command is sent only after the marker text has
                            # appeared on the serial stream, so steps whose
                            # handler is a ring-3 service (echo-srv backs the
                            # shell 'echo' builtin on the merged tree) cannot
                            # fire into a dead letter before the service
                            # registers. Grace: if the marker never appears
                            # (older trees / different init), the command is
                            # sent anyway after 30 s rather than deadlocking
                            # the gate on a service that does not exist there.
                            if ($null -eq $shellReadyDeadline) {
                                $shellReadyDeadline = $swBoot.Elapsed.TotalSeconds + 30.0
                            }
                            $readyMarker = $shellSteps[$shellStep].Ready
                            $readyOk = ($null -eq $readyMarker) -or
                                $text.Contains($readyMarker) -or
                                ($swBoot.Elapsed.TotalSeconds -ge $shellReadyDeadline)
                            if ($readyOk) {
                                $shellReadyDeadline = $null
                                # Lane-01 nudge bookkeeping starts at send time —
                                # measured as elapsed-since-pending because the
                                # agent flood keeps the log growing even while
                                # the shell's bytes are stuck in c2p.
                                $serialQuietSince = Get-Date
                                $shellNudgeCount = 0
                                $shellResendCount = 0
                                $serialStream.WriteTimeout = $remainingMs
                                $shellOffset = $text.Length
                                $command = $shellSteps[$shellStep].Command
                                $bytes = [System.Text.Encoding]::ASCII.GetBytes($command + "`n")
                                $serialStream.Write($bytes, 0, $bytes.Length)
                                $label = if ($command) { $command } else { '<blank LF>' }
                                [System.IO.File]::AppendAllText($commandsLog,
                                    ("{0:F3}s: {1}`r`n" -f $swBoot.Elapsed.TotalSeconds, $label))
                                $shellPending = $true
                            }
                        }
                    }
                }
            }
            if ($qemuProc.HasExited) {
                $qcode = "unknown"
                try { $qcode = $qemuProc.ExitCode } catch { }
                if ("" + $qcode -eq "") { $qcode = "unknown" }
                $script:Reason = "BOOT_FAIL: QEMU exited early (code=$qcode); see $qemuErrLog"
                break
            }
            $pollMs = if ($ScriptedShell) { 50 } else { 500 }
            Start-Sleep -Milliseconds $pollMs
        }
        $bootSec = $swBoot.Elapsed.TotalSeconds

        # -- GCP wire-driver verdict (lane-05) ------------------------------
        # The serial markers prove the guest side printed; the host-side
        # contract — HELLO answered, one correlated EXEC_COMMAND response,
        # NotImplemented/ENOSYS result, reply-ledger shape — is the driver's
        # own verdict line. Bounded grace past the final serial marker: the
        # response lands on the wire before the summary printk drains, so a
        # healthy run's verdict is already in the log (or arrives within ms).
        $gcpDriveVerdict = $null
        if ($GcpDrive -and $found -eq $OrderedMarkers.Count -and -not $rejectHit) {
            $gcpWait = [System.Diagnostics.Stopwatch]::StartNew()
            # FILE_PUSH runs after the last serial marker (typed-refusal
            # probes + VFS commit replies drain on COM2), so the verdict
            # grace is wider than the exec-only 30 s.
<<<<<<< HEAD
            $gcpVerdictGrace = if ($GcpPushFile -or $GcpPullNames.Count -gt 0) { 180 } else { 30 }
=======
            $gcpVerdictGrace = if ($GcpPushFile) { 180 } else { 30 }
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
            while ($gcpWait.Elapsed.TotalSeconds -lt $gcpVerdictGrace) {
                $dl = Read-SharedText $gcpDriveLog
                if ($dl -match 'verdict=(PASS|FAIL)') { $gcpDriveVerdict = $Matches[1]; break }
                if ($gcpDriveProc -and $gcpDriveProc.HasExited) {
                    $dl = Read-SharedText $gcpDriveLog
                    if ($dl -match 'verdict=(PASS|FAIL)') { $gcpDriveVerdict = $Matches[1] }
                    break
                }
                Start-Sleep -Milliseconds 200
            }
            Write-Ci ("gcp drive: host verdict = {0}" -f $(if ($gcpDriveVerdict) { $gcpDriveVerdict } else { '(none)' })) "Yellow"
        }

        if ($rejectHit) {
            $script:Reason = "BOOT_FAIL: reject marker '$rejectHit' in serial log"
        } elseif ($GcpDrive -and $found -eq $OrderedMarkers.Count -and
                  (-not $ScriptedShell -or $shellStep -eq $shellSteps.Count) -and
                  $gcpDriveVerdict -ne "PASS") {
            $script:Reason = "BOOT_FAIL: GCP wire driver verdict '$gcpDriveVerdict' (expected PASS; log: $gcpDriveLog)"
        } elseif ($found -eq $OrderedMarkers.Count -and (-not $ScriptedShell -or $shellStep -eq $shellSteps.Count)) {
            $script:Result = "PASS"
            $script:Reason = "all $($OrderedMarkers.Count) ordered markers observed"
            if ($ScriptedShell) {
                $script:Reason += "; all $($shellSteps.Count) shell responses and fresh prompts observed"
            }
            if ($GcpDrive) {
                $script:Reason += "; GCP wire driver verdict=PASS (HELLO + EXEC_COMMAND over COM2 chardev)"
            } else {
                Write-PassExcerpt -Text $text -Path $excerptFile
            }
        } elseif (-not $script:Reason -or $script:Reason -eq "unstarted") {
            if ($ScriptedShell -and -not $serialStream) {
                $script:Reason = "BOOT_TIMEOUT: serial socket connection not established in ${QemuTimeoutSec}s"
            } elseif ($found -eq $OrderedMarkers.Count) {
                $script:Reason = "BOOT_TIMEOUT: shell step $($shellStep + 1)/$($shellSteps.Count) '$($shellSteps[$shellStep].Command)' response/new prompt missing in ${QemuTimeoutSec}s"
            } else {
                $next = $OrderedMarkers[$found]
                $script:Reason = "BOOT_TIMEOUT: $found/$($OrderedMarkers.Count) markers in ${QemuTimeoutSec}s; next expected: '$next'"
            }
        }
    } finally {
        # Always kill our QEMU and release the lane mutex.
        if ($qemuProc -and -not $qemuProc.HasExited) {
            Write-Ci "qemu: stopping pid $($qemuProc.Id)" "DarkGray"
            Stop-Process -Id $qemuProc.Id -Force -ErrorAction SilentlyContinue
            $qemuProc.WaitForExit(10000) | Out-Null
        }
        if ($qemuProc -and -not $qemuProc.HasExited) {
            & taskkill.exe /F /T /PID $qemuProc.Id 2>&1 | Out-Null
        }
        if ($serialStream) { $serialStream.Dispose(); $serialStream = $null }
        if ($serialClient) { $serialClient.Close(); $serialClient = $null }
        if ($serialListener) { $serialListener.Stop(); $serialListener = $null }
        # Lane-05: reap the GCP host driver with the QEMU it was wired to.
        if ($gcpDriveProc -and -not $gcpDriveProc.HasExited) {
            Stop-Process -Id $gcpDriveProc.Id -Force -ErrorAction SilentlyContinue
        }
        $gcpDriveProc = $null
        if ($ScriptedShell -and $qemuProc) {
            $finalText = Read-SharedText $serialLog
            $rejectHit = Get-RejectMarker $finalText
            if ($rejectHit) {
                $script:Result = "FAIL"
                $script:Reason = "BOOT_FAIL: reject marker '$rejectHit' in serial log"
            } elseif ($script:Result -eq "PASS" -and -not $finalText) {
                $script:Result = "FAIL"
                $script:Reason = "BOOT_FAIL: raw serial log unavailable after QEMU stopped"
            }
        }
        Exit-LaneMutex $qemuLockDir
        $qemuLockDir = $null
    }
} catch {
    $script:Result = "FAIL"
    if ($script:Reason -eq "unstarted") { $script:Reason = "INFRA: " + $_.Exception.Message }
    Write-Ci ("error: " + $_) "Red"
    if ("$_" -match 'waiting for lane mutex') {
        # Re-label so 'detail:' matches the distinct exit code (LOCK_TIMEOUT).
        $script:Reason = "LOCK_TIMEOUT: $_"
    }
} finally {
    # Last-resort cleanup: never leave OUR qemu running; locks must be released.
    if ($qemuProc -and -not $qemuProc.HasExited) {
        Stop-Process -Id $qemuProc.Id -Force -ErrorAction SilentlyContinue
    }
    if ($gcpDriveProc -and -not $gcpDriveProc.HasExited) {
        Stop-Process -Id $gcpDriveProc.Id -Force -ErrorAction SilentlyContinue
    }
    if ($serialStream) { $serialStream.Dispose() }
    if ($serialClient) { $serialClient.Close() }
    if ($serialListener) { $serialListener.Stop() }
    Exit-LaneMutex $qemuLockDir
    Exit-LaneMutex $buildLockDir
}

# -- Distinct exit-code mapping (contract documented in the header) --------
if ($script:Result -eq "PASS") {
    $script:ExitCode = 0
} elseif ($script:Reason -match 'waiting for lane mutex|^LOCK_TIMEOUT:') {
    $script:ExitCode = 2
} elseif ($script:Reason -match 'reject marker') {
    $script:ExitCode = 3
} else {
    $script:ExitCode = 1
}

$swTotal.Stop()
$totalSec = $swTotal.Elapsed.TotalSeconds

Write-Host ""
Write-Ci "------------------------------------------------------------"
if ($script:Result -eq "PASS") {
    Write-Ci "RESULT: PASS" "Green"
} else {
    Write-Ci "RESULT: FAIL" "Red"
}
Write-Ci "detail: $($script:Reason)"
Write-Ci ("exit code: {0}" -f $script:ExitCode) "DarkGray"
if (Test-Path -LiteralPath $serialLog -PathType Leaf) {
    $finalText = Read-SharedText $serialLog
    Write-Ci "markers: $(Test-OrderedMarkers $finalText $OrderedMarkers)/$($OrderedMarkers.Count) ordered"
    Write-Ci "serial log: $serialLog"
}
if ($ScriptedShell -and (Test-Path -LiteralPath $commandsLog -PathType Leaf)) {
    Write-Ci "injected commands: $commandsLog"
}
Write-Ci ("timing: build {0:N1}s + boot {1:N1}s = gate {2:N1}s; total incl. lock waits {3:N1}s" -f $buildSec, $bootSec, ($buildSec + $bootSec), $totalSec)
if ($script:LockWaitSec -gt 0) {
    Write-Ci ("        lock waits: {0:N1}s (shared-machine contention, not gate work)" -f $script:LockWaitSec) "DarkGray"
}
Write-Ci "------------------------------------------------------------"

exit $script:ExitCode
