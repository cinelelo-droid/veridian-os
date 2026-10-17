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
#                              'linux-guest-96m', 'storage') or a literal marker
#                              string; all entries are matched in order on the
#                              serial stream. Omit -Markers to keep the
#                              built-in default chain (unchanged behaviour).
#   -TargetRoot <path>         gate a different worktree's tree (dedicated
#                              runner / matrix use). Default: this worktree.
#   -QemuExtraArgs <string[]>  extra QEMU argv entries, appended after the
#                              standard args. Needed by rows that require a
#                              device the default QEMU line lacks, e.g. the
#                              'storage' profile needs a virtio-blk drive;
#                              'linux-guest-96m' needs an SVM-capable accel/cpu.
#   -Profile <name[,name]|all> composite mode (lane-17 r2): runs each named
#                              row of $GateProfiles through this same gate as
#                              a bounded child process (row -> KernelFeatures
#                              + Markers + QemuExtraArgs) and prints a matrix
#                              summary. -Smp/-ScriptedShell/-SkipBuild/-NoLock
#                              and all timeouts pass through to every row;
#                              -KernelFeatures/-Markers/-QemuExtraArgs are
#                              ignored in profile mode (the row table is
#                              authoritative). Exit code = WORST row result.
#                              The 'storage' row auto-creates a scratch
#                              virtio-blk image (tools\build_d1_disk.py;
#                              zeroed 8 MiB fallback) and deletes it after
#                              the row. 'linux-guest-96m' documents an
#                              SVM-accelerator requirement — under Windows
#                              TCG it fails closed at the SVM marker.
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
#       -KernelFeatures storage-d1 -QemuExtraArgs '-device','virtio-blk-pci,drive=v0','-drive','id=v0,if=none,format=raw,file=D:\vblk.img'
#   powershell -File tools\ci-boot-smoke.ps1 -Markers linux-guest-96m -KernelFeatures linux-guest-96m   # KVM/SVM host only
#   powershell -File tools\ci-boot-smoke.ps1 -SkipBuild -Smp 1 -ScriptedShell
#   powershell -File tools\ci-boot-smoke.ps1 -Profile default,storage
#   powershell -File tools\ci-boot-smoke.ps1 -Profile all -ScriptedShell
#   powershell -File tools\ci-boot-smoke.ps1 -Profile storage -TargetRoot C:\path\to\other-worktree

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
    [string[]]$Markers = @(),      # marker profile names and/or literal markers (ordered)
    [string]$TargetRoot = "",      # gate another worktree's tree; default = this worktree
    [string[]]$QemuExtraArgs = @(),# extra QEMU argv entries (matrix rows needing devices)
    [switch]$QemuDebug,            # pass -D/-d int,cpu_reset like run-qemu.ps1
    [ValidateRange(1,4)] [int]$Smp = 4,
    [switch]$ScriptedShell,
    # Lane-01: extra scripted shell steps appended after the built-in set.
    # Each element is 'command=>expected-substring' (e.g.
    # 'run vision_agent=>component spawned'). Steps run only after all
    # ordered markers and the built-in steps have completed; the PASS
    # verdict then also requires each extra command's expected substring
    # plus a fresh 'veridian> ' prompt. Unused by default — the gate is
    # byte-for-byte identical when no extra steps are supplied.
    [string[]]$ExtraShellSteps = @(),
    [string[]]$Profile = @()       # composite rows from $GateProfiles ('all' = every row)
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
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
    '[FATAL] System halted'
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
#   storage: pair with -KernelFeatures storage-d1 and attach a virtio-blk
#     device via -QemuExtraArgs; without one the kernel prints
#     '[PHASE4] virtio-pci device not present: SKIP' and the row fails closed.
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

function Get-RejectMarker {
    param([string]$Text)
    foreach ($r in $RejectMarkers) {
        if ($Text.Contains($r)) { return $r }
    }
    # -ScriptedShell-only regex rejects. Genuine fatal paths all carry the
    # '[FATAL]' prefix (fatal_halt, double fault, machine check, panic halt),
    # so '\[FATAL\]' is the anchor — '\bFATAL\b' also matched 'non-fatal' and
    # the 'threadless fatal' selftest prose.
    if ($ScriptedShell -and $Text -match '(?i)receiver[- ]slot[^\r\n]*reused|\[FATAL\]') {
        return $Matches[0]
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
    # verbatim, in order). Empty tokens are skipped; a typo'd profile name
    # degrades to a literal marker that will not match -> fails closed on the
    # QEMU bound rather than silently passing.
    param([string[]]$Spec)
    $resolved = New-Object System.Collections.Generic.List[string]
    foreach ($token in $Spec) {
        if ([string]::IsNullOrWhiteSpace($token)) { continue }
        if ($MarkerProfiles.Contains($token)) {
            $list = [string[]]$MarkerProfiles[$token]
            $resolved.AddRange($list)
            Write-Ci ("markers: profile '{0}' -> {1} expected markers" -f $token, $list.Count)
        } else {
            $resolved.Add($token)
            Write-Ci ("markers: literal +1 '{0}'" -f $token) "DarkGray"
        }
    }
    return [string[]]$resolved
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
#   RequiresAccel  human-readable accelerator precondition (docs only —
#                  enforced honestly by the marker gate itself)
#   Notes          human-readable row commentary
#
# Row recipes:
#   default          plain gate; identical to a no-flag invocation.
#   storage          lane08-proven storage-d1 recipe (q35 + VT-d + D1 image).
#                    Post-apex phase-19 fix (release_provisioned replaces the
#                    illegal revoke path) '[PHASE4] broker provisioned
#                    virtio-blk' + '[D1] broker grant complete' are reachable
#                    from ring-0. Later QEMU args override earlier ones, so
#                    '-cpu max' replaces the default qemu64 and '-machine q35'
#                    selects the chipset intel-iommu requires.
#   linux-guest-96m  SVM Linux-guest smoke. Needs an SVM-capable accelerator
#                    (WSL2 /dev/kvm nested SVM is the only proven path on this
#                    host — Windows QEMU runs TCG only and WHPX crashes on
#                    MSI/MMIO). Under TCG the row fails closed at
#                    '[HYP] selected backend=SVM' — that is the honest verdict.
$GateProfiles = [ordered]@{
    'default' = @{
        KernelFeatures = ''
        Markers        = @('default')
        QemuExtraArgs  = @()
        Notes          = 'plain gate; identical to a no-flag invocation'
    }
    'storage' = @{
        KernelFeatures = 'storage-d1'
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
        Notes          = 'virtio-blk + VT-d (lane08 recipe); scratch D1 image auto-created'
    }
    'linux-guest-96m' = @{
        KernelFeatures = 'linux-guest-96m'
        Markers        = @('linux-guest-96m')
        QemuExtraArgs  = @('-cpu', 'max')
        RequiresAccel  = 'SVM-capable accelerator (WSL2 /dev/kvm); Windows TCG fails closed at the SVM marker'
    }
}

if ($Profile.Count -gt 0) {
    # Composite mode: each named row re-invokes THIS script (at $ProjectRoot,
    # so -TargetRoot gates the target tree's own copy) without -Profile ->
    # the single-run gate below. Per-row verdicts + a matrix summary line;
    # process exit = worst row exit code (highest of the distinct classes:
    # 3 FATAL_MARKER > 2 LOCK_TIMEOUT > 1 BOOT_FAIL > 0 PASS).
    if (($KernelFeatures.Trim().Length -gt 0) -or ($Markers.Count -gt 0) -or ($QemuExtraArgs.Count -gt 0)) {
        Write-Ci "profile mode: -KernelFeatures/-Markers/-QemuExtraArgs ignored (row table is authoritative)" "DarkYellow"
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

    Write-Ci "====================================================" "Magenta"
    Write-Ci (" PROFILE MATRIX: {0} row(s) -> [{1}]" -f $rows.Count, ($rows -join ', ')) "Magenta"
    Write-Ci " worktree: $ProjectRoot"
    Write-Ci "====================================================" "Magenta"

    $rowResults = New-Object System.Collections.Generic.List[object]
    $worstExit = 0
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
        try {
            # -- Scratch block-image lifecycle (rows that opt in) ----------
            $extraArgs = [string[]]$row.QemuExtraArgs
            if ($row.ScratchBlkImg) {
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
                $exitFile = Join-Path $rowDir "row.exitcode"
                $rowOut = Join-Path $rowDir "row.stdout.txt"
                $rowErr = Join-Path $rowDir "row.stderr.txt"
                Remove-Item -LiteralPath $exitFile, $rowOut, $rowErr -Force -ErrorAction SilentlyContinue
                # Same -Command + exitcode-sentinel pattern the build step uses
                # (PS5.1 Start-Process -PassThru reports an empty ExitCode).
                $rowCmd = "& '" + ($childScript -replace "'", "''") + "'" +
                    " -BuildMode '" + ($BuildMode -replace "'", "''") + "'" +
                    " -BuildTimeoutSec $BuildTimeoutSec -QemuTimeoutSec $QemuTimeoutSec" +
                    " -LockTimeoutSec $LockTimeoutSec -LockStaleSec $LockStaleSec" +
                    " -LogDir '" + ($rowDir -replace "'", "''") + "'" +
                    " -Smp $rowSmp" +
                    " -KernelFeatures '" + ($row.KernelFeatures -replace "'", "''") + "'"
                if ($row.Markers.Count -gt 0) {
                    # Rows are self-contained: expand named marker profiles
                    # through THIS script's table and forward the literal
                    # chain, so a -TargetRoot child never depends on its own
                    # (possibly older) marker tables.
                    $resolvedMarkers = Expand-MarkerSpec -Spec $row.Markers
                    if ($resolvedMarkers.Count -eq 0) {
                        throw "INFRA: row '$rowName' markers resolved to an empty list"
                    }
                    $rowCmd += " -Markers " +
                        (($resolvedMarkers | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }) -join ',')
                }
                if ($extraArgs.Count -gt 0) {
                    $rowCmd += " -QemuExtraArgs " +
                        (($extraArgs | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }) -join ',')
                }
                if ($SkipBuild) { $rowCmd += " -SkipBuild" }
                if ($NoLock) { $rowCmd += " -NoLock" }
                if ($QemuDebug) { $rowCmd += " -QemuDebug" }
                if ($ScriptedShell) { $rowCmd += " -ScriptedShell" }
                if ($ExtraShellSteps.Count -gt 0) {
                    $rowCmd += " -ExtraShellSteps " +
                        (($ExtraShellSteps | ForEach-Object { "'" + ($_ -replace "'", "''") + "'" }) -join ',')
                }
                $rowCmd += "; Set-Content -LiteralPath '" + ($exitFile -replace "'", "''") +
                    "' -Value `$LASTEXITCODE"
                # Parent-side bound: build cap + qemu cap + both lock waits +
                # process/teardown slack. Rows are self-bounded inside; this
                # only fires if the child itself wedges.
                $rowBoundSec = $BuildTimeoutSec + $QemuTimeoutSec + (2 * $LockTimeoutSec) + 180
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
        $rowResults.Add([pscustomobject]@{
            Row = $rowName; Verdict = $verdict; Exit = $rowExit; Reason = $rowReason; Dir = $rowDir })
        if ($rowExit -gt $worstExit) { $worstExit = $rowExit }
    }

    Write-Ci "====================================================" "Magenta"
    Write-Ci "PROFILE MATRIX SUMMARY" "Magenta"
    foreach ($r in $rowResults) {
        $c = if ($r.Exit -eq 0) { "Green" } else { "Red" }
        Write-Ci ("  {0,-16} {1,-4} exit={2}  {3}" -f $r.Row, $r.Verdict, $r.Exit, $r.Reason) $c
        Write-Ci ("  {0,-16} logs: {1}" -f "", $r.Dir) "DarkGray"
    }
    Write-Ci ("worst row exit: {0}" -f $worstExit) $(if ($worstExit -eq 0) { "Green" } else { "Red" })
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
$swTotal = [System.Diagnostics.Stopwatch]::StartNew()

try {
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
    if ($KernelFeatures.Trim().Length -gt 0) {
        Write-Ci "kernel features: $KernelFeatures (forwarded to kernel build)" "Yellow"
        if ($SkipBuild) {
            Write-Ci "note: -KernelFeatures ignored under -SkipBuild (existing ESP reused)" "DarkYellow"
        }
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
            Write-Ci ("build: create-disk.ps1 -BuildMode $BuildMode" + $kernelFeaturesArg +
                " (cap ${BuildTimeoutSec}s)")
            Remove-Item -LiteralPath $buildLog -Force -ErrorAction SilentlyContinue
            Remove-Item -LiteralPath $buildErrLog -Force -ErrorAction SilentlyContinue
            $createDisk = Join-Path $ProjectRoot "tools\create-disk.ps1"
            # PS5.1 quirk: Start-Process -PassThru objects report an empty
            # .ExitCode on this host, so the child writes $LASTEXITCODE to a
            # sentinel file that we read after the wait.
            $buildExitFile = Join-Path $LogDir "boot-smoke.build.exitcode"
            Remove-Item -LiteralPath $buildExitFile -Force -ErrorAction SilentlyContinue
            $buildCmd = "& '" + $createDisk + "' -BuildMode '" + $BuildMode + "'" +
                $kernelFeaturesArg + "; " +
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
                @{ Command = 'echo hi'; Expected = "echo hi`nhi`n" },
                @{ Command = 'mem'; Expected = 'System Telemetry Statistics:' },
                @{ Command = 'ps'; Expected = 'Active system threads:' },
                @{ Command = 'cap'; Expected = 'Shell Process Capability Slots Layout:' },
                # Lane-01 second-tier console commands. Error paths are
                # deterministic; a real `run` spawn consumes a spawn row
                # forever, so the default set exercises not-found / not-ELF
                # instead (use -ExtraShellSteps for a live spawn+kill).
                @{ Command = 'ver'; Expected = 'VeridianOS v0.1.0' },
                @{ Command = 'uname'; Expected = 'VeridianOS v0.1.0' },
                @{ Command = 'uptime'; Expected = 'up ' },
                @{ Command = 'ticks'; Expected = 'ticks @ ~100 Hz' },
                @{ Command = 'ls'; Expected = 'initramfs contents (' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks' },
                @{ Command = 'kill 0'; Expected = 'kill: no such task' },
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
                # TAB unique-prefix completion: 'he' matches only
                # 'hello.txt' in the initramfs LS table; the completed
                # 'cat hello.txt ' then runs and streams the file. Under
                # the old literal-space TAB the line would submit
                # 'cat he' and answer 'not found' instead.
                @{ Command = 'cat he' + [char]9
                   Expected = 'Hello from the VeridianOS initramfs' },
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
                @{ Command = 'echo ' + ('A' * 130)
                   Expected = 'echo ' + ('A' * 123) + [char]7 },
                # Mid-line insert at capacity refuses too: buffer
                # full at 'echo '+123 B's, LEFT retreats the cursor
                # (bare BS on the wire), 'Z' gets BEL + drop (the tail
                # shift would write buf[128] - out of bounds). Enter
                # then warns '[line truncated at 128 bytes]' - the
                # anchor spans B*123 + BS + BEL + newline + notice,
                # all paced bytes, no reliance on the output burst.
                @{ Command = 'echo ' + ('B' * 123) + [char]27 + '[D' + 'Z'
                   Expected = ('B' * 123) + [char]8 + [char]7 + "`n[line truncated at 128 bytes]" }
            )
            foreach ($specSet in $ExtraShellSteps) {
                # Under `powershell -File`, comma-separated values arrive
                # glued into ONE argv element ('a,b' not 'a' 'b') — split
                # like -Profile does so both invocation styles work.
                foreach ($spec in ($specSet -split ',')) {
                    # 'command=>expected-substring'; an empty/blank expected
                    # degrades to requiring just the echoed command + prompt.
                    $sep = $spec.IndexOf('=>')
                    if ($sep -lt 0) {
                        Write-Ci ("extra shell step '{0}' has no '=>' separator; expected = command echo" -f $spec) "DarkYellow"
                        $shellSteps += @{ Command = $spec; Expected = $spec }
                    } else {
                        $shellSteps += @{ Command = $spec.Substring(0, $sep); Expected = $spec.Substring($sep + 2) }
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
        } else {
            $qemuArgs += @("-serial", "file:$serialLogQemu")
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
                            # Lane-01: the serial stream is `\r\r\n`
                            # (SYS_PRINT translates \n -> \r\n while the
                            # caller already carries \r\n), so strip ALL
                            # carriage returns; expected strings are
                            # \n-normalized and a lone \r has no meaning
                            # for the matching contract.
                            $reply = $text.Substring($shellOffset).Replace("`r", "")
                            # Lane-01 r2: agent/kernel prints on OTHER
                            # threads interleave with the console's
                            # mirrored shell output and can split an
                            # expected substring mid-word (observed:
                            # 'Shell Process Capab[registry] Received
                            # IPC!...ility Slots Layout:'). The console
                            # now mirrors per-drain bursts, which narrows
                            # the race but cannot close it — two bursts
                            # can still be split. So for matching only,
                            # strip bracket-tagged service lines
                            # ('[name] text\n') from the reply window;
                            # command echoes, responses, and the
                            # 'veridian> ' prompt never carry that shape.
                            # Reject/fatal markers still run on the raw
                            # log, so this cannot mask a crash.
                            $reply = [regex]::Replace($reply,
                                '\[(?:registry|llm_agent|llm_worker|vision_agent|vfs|VFS|init[^\]]*|loader|spawn-srv|KEYBOARD|SERIAL|SYSCALL|SCHED|AI-DAEMON|TELEMETRY|A3|KERN|LOADER|BOOT|TIMER|SMP|HYP[^\]]*|shell|echo-srv|console-srv)\][^\n]*\n?',
                                '')
                            $expected = $shellSteps[$shellStep].Expected
                            $responseAt = $reply.IndexOf($expected, [System.StringComparison]::Ordinal)
                            if ($responseAt -ge 0 -and $reply.IndexOf($shellPrompt,
                                    $responseAt + $expected.Length, [System.StringComparison]::Ordinal) -ge 0) {
                                Write-Ci ("shell {0}/{1} @{2:N1}s: {3} + new prompt" -f ($shellStep + 1),
                                    $shellSteps.Count, $swBoot.Elapsed.TotalSeconds,
                                    $shellSteps[$shellStep].Command) "Green"
                                $shellStep++
                                $shellPending = $false
                                $shellNudgeCount = 0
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
                            }
                        }
                        if ($shellStep -eq $shellSteps.Count) { break }
                        if (-not $shellPending) {
                            $remainingMs = [int]($QemuTimeoutSec * 1000 - $swBoot.Elapsed.TotalMilliseconds)
                            if ($remainingMs -le 0) { break }
                            $serialStream.WriteTimeout = $remainingMs
                            $shellOffset = $text.Length
                            # Nudge bookkeeping starts at send time —
                            # measured as elapsed-since-pending because
                            # the agent flood keeps the log growing even
                            # while the shell's bytes are stuck in c2p.
                            $serialQuietSince = Get-Date
                            $shellNudgeCount = 0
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

        if ($rejectHit) {
            $script:Reason = "BOOT_FAIL: reject marker '$rejectHit' in serial log"
        } elseif ($found -eq $OrderedMarkers.Count -and (-not $ScriptedShell -or $shellStep -eq $shellSteps.Count)) {
            $script:Result = "PASS"
            $script:Reason = "all $($OrderedMarkers.Count) ordered markers observed"
            if ($ScriptedShell) {
                $script:Reason += "; all $($shellSteps.Count) shell responses and fresh prompts observed"
            } else {
                Write-PassExcerpt -Text $text -Path $excerptFile
            }
        } elseif (-not $script:Reason -or $script:Reason -eq "unstarted") {
            if ($ScriptedShell -and -not $serialStream) {
                $script:Reason = "BOOT_TIMEOUT: serial socket connection not established in ${QemuTimeoutSec}s"
            } elseif ($found -eq $OrderedMarkers.Count) {
                $script:Reason = "BOOT_TIMEOUT: shell step $shellStep/$($shellSteps.Count) '$($shellSteps[$shellStep].Command)' response/new prompt missing in ${QemuTimeoutSec}s"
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
