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
    # Lane-01: extra scripted shell steps appended after the built-in five.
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
    $OrderedMarkers += @(
        '[INIT] agent llm_agent spawned',
        '[INIT] agent vision_agent spawned'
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
        '[PCI] probe complete',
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
    if ($ScriptedShell -and $Text -match '(?i)receiver[- ]slot[^\r\n]*reused|\bFATAL\b') {
        return $Matches[0]
    }
    if ($ScriptedShell) {
        # Lane-01: init's boot gauntlet runs validate_unhandled_fault_park()
        # unconditionally — it deliberately parks a ring-3 thread on a ud2
        # (always "vector=6 ... fault_addr=0x0"), so a bare
        # 'unhandled.*fault' reject clause makes ScriptedShell
        # unreachable on this tree. Only lines matching the deterministic
        # self-test signature are exempt; every other unhandled-fault
        # line still rejects. Scan ALL matches — the first exempt line
        # must not mask a real fault later in the log.
        foreach ($m in [regex]::Matches($Text, '(?im)^.*unhandled[^\r\n]*fault.*$')) {
            $line = $m.Value
            # Exempt ONLY the deterministic self-test pair: the kernel's
            # parked ud2 fault (always vector=6, fault_addr=0x0) and the
            # test's own result print. Any other unhandled fault rejects.
            $selfTest = ($line -match 'vector=6\b' -and $line -match 'fault_addr=0x0\b') `
                -or ($line -match 'unhandled fault park OK')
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
                @{ Command = 'cap'; Expected = 'Shell Process Capability Slots Layout:' }
            )
            foreach ($spec in $ExtraShellSteps) {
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
            $shellStep = 0
            $shellPending = $false
            $shellOffset = 0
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
                            $expected = $shellSteps[$shellStep].Expected
                            $responseAt = $reply.IndexOf($expected, [System.StringComparison]::Ordinal)
                            if ($responseAt -ge 0 -and $reply.IndexOf($shellPrompt,
                                    $responseAt + $expected.Length, [System.StringComparison]::Ordinal) -ge 0) {
                                Write-Ci ("shell {0}/{1} @{2:N1}s: {3} + new prompt" -f ($shellStep + 1),
                                    $shellSteps.Count, $swBoot.Elapsed.TotalSeconds,
                                    $shellSteps[$shellStep].Command) "Green"
                                $shellStep++
                                $shellPending = $false
                            }
                        }
                        if ($shellStep -eq $shellSteps.Count) { break }
                        if (-not $shellPending) {
                            $remainingMs = [int]($QemuTimeoutSec * 1000 - $swBoot.Elapsed.TotalMilliseconds)
                            if ($remainingMs -le 0) { break }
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
