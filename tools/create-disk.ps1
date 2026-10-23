# VeridianOS - UEFI Disk Image Builder
#
# Creates a FAT32 ESP (EFI System Partition) image containing:
#   \EFI\BOOT\BOOTX64.EFI  - Our UEFI bootloader
#   \EFI\veridian\kernel.bin - The kernel binary
#
# This image can be booted by QEMU with OVMF firmware.

param(
    [string]$BuildMode = "debug",
    [string]$OutputImage = "disk.img",
    [string]$KernelFeatures = "",
    [switch]$EnableMultiProcess,
    [switch]$DisableMultiProcess,
    [switch]$StorageD1,  # Stage the virtio-blk driver + vfs_server and build the D1 image
    # Generic init-crate --features passthrough (comma-separated), for
    # lane gates that need an init feature the kernel does not share —
    # e.g. 'boot-self-tests' enables the init-tx validation gauntlet
    # (post-987dc9931 it is feature-gated off the interactive profile).
    [string]$InitFeatures = "",
    # Canonical source-path prefix for cross-path reproducibility. When set,
    # every cargo invocation gets
    #   --remap-path-prefix=<checkout root>=<RemapPathPrefix>
    # plus machine-local prefix remaps discovered at build time:
    #   --remap-path-prefix=<rustc --print sysroot>=sysroot
    #   --remap-path-prefix=<CARGO_HOME (default ~\.cargo)>=cargo
    # Each prefix is mapped in both \ and / spellings and in its
    # reparse-point-resolved (junction-target) form, so DWARF comp_dir,
    # panic location strings, and registry/sysroot dep paths are identical
    # no matter where the tree is checked out AND which machine/user home
    # the toolchain lives under. Verified 2026-10-15 (lane18, post-apex
    # merge 400c42a): all 8 measured artifacts bit-identical across the
    # lane18 and l18x-repro checkout paths
    # (tools/ci-evidence/l18-crosspath-400c42a.txt); the .efi and flat
    # kernel.bin are already path-independent via existing normalization.
    # Leave unset to keep native absolute paths in debug info.
    [string]$RemapPathPrefix = ""
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)

if ($StorageD1 -and $DisableMultiProcess) {
    Write-Host "[ERROR] -StorageD1 requires the multiprocess profile (registry + agents)." -ForegroundColor Red
    exit 1
}
if ($StorageD1) {
    # The storage profile needs the kernel's pci-program/iommu-program chain;
    # extend rather than require the caller to spell it (run-phase4-virtio.sh
    # line 78 parity).
    $hasStorageFeature = $KernelFeatures -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ -eq "storage-d1" }
    if (-not $hasStorageFeature) {
        $KernelFeatures = (@($KernelFeatures) + "storage-d1" | Where-Object { $_ }) -join ","
        Write-Host "[BUILD] Kernel features extended for storage profile: $KernelFeatures" -ForegroundColor Cyan
    }
}

# Append --remap-path-prefix pairs for one real directory to a flags string.
# Emits the literal path AND its reparse-target-resolved spelling (each in
# both \ and / form): rustc canonicalizes embedded file paths, so a path
# spelled through a junction on the command line still lands in DWARF as the
# resolved target - both spellings must be covered for the remap to fire.
function Add-RemapPrefix {
    param([string]$From, [string]$To, [ref]$Buf)
    if (-not $From) { return }
    $variants = New-Object System.Collections.Generic.List[string]
    if (-not $variants.Contains($From)) { $variants.Add($From) }
    try {
        $item = Get-Item -LiteralPath $From -Force -ErrorAction Stop
        if ($item.Target -and -not $variants.Contains([string]$item.Target)) {
            $variants.Add([string]$item.Target)
        }
    } catch { }
    foreach ($v in $variants) {
        $vf = $v -replace '\\', '/'
        $Buf.Value += " --remap-path-prefix=$v=$To --remap-path-prefix=$vf=$To"
    }
}


# Suffix appended to each RUSTFLAGS assignment when -RemapPathPrefix is set.
# Both separator spellings are mapped because rustc emits absolute paths
# verbatim on Windows and tooling may feed either form.
$remapFlags = ""
if ($RemapPathPrefix -ne "") {
    Add-RemapPrefix -From $ProjectRoot -To $RemapPathPrefix -Buf ([ref]$remapFlags)
    # Machine-local roots, discovered dynamically (per-machine/user spelling):
    #  - rustup sysroot: build-std compiles core/alloc/compiler_builtins from
    #    <sysroot>\lib\rustlib\src\rust\library\... - those absolute paths leak
    #    into DWARF and into panic-location strings in .rodata (verified: they
    #    even reach the flat kernel.bin). rustc 1.100 does NOT auto-remap the
    #    sysroot for -Zbuild-std; no /rustc/<hash> virtual paths observed.
    #  - CARGO_HOME: registry dep sources (sha2, heapless, ...) embed as
    #    <CARGO_HOME>\registry\src\<index>\<crate>-<ver>\...
    # rustc resolves the toolchain from the caller's cwd via rustup; anchor
    # to $ProjectRoot so the pinned nightly's sysroot (rust-toolchain.toml)
    # is what gets remapped regardless of where the script was invoked.
    Push-Location $ProjectRoot
    try { $sysrootRemap = (& rustc --print sysroot 2>$null) } finally { Pop-Location }
    if ($sysrootRemap) { Add-RemapPrefix -From $sysrootRemap.Trim() -To "sysroot" -Buf ([ref]$remapFlags) }
    $cargoHomeRemap = $env:CARGO_HOME
    if (-not $cargoHomeRemap) { $cargoHomeRemap = Join-Path $env:USERPROFILE ".cargo" }
    if ($cargoHomeRemap -and (Test-Path -LiteralPath $cargoHomeRemap)) {
        Add-RemapPrefix -From $cargoHomeRemap -To "cargo" -Buf ([ref]$remapFlags)
    }
}

Write-Host "==================================================" -ForegroundColor Cyan
Write-Host "=       VeridianOS Disk Image Builder            =" -ForegroundColor Cyan
Write-Host "==================================================" -ForegroundColor Cyan
Write-Host ""

# -- Step 1: Build the bootloader ----------------------------------------
Write-Host "[BUILD] Building bootloader (target: x86_64-unknown-uefi, mode: $BuildMode)..." -ForegroundColor Yellow

$buildArgs = @("build", "-p", "veridian-bootloader", "--target", "x86_64-unknown-uefi")
if ($BuildMode -eq "release") {
    $buildArgs += "--release"
}
# /Brepro makes the PE/COFF output reproducible: lld-link derives the
# TimeDateStamp and the RSDS PDB GUID from content hashes instead of the
# wall clock, so veridian-bootloader.efi is byte-identical across rebuilds.
$oldRustflagsBoot = $env:RUSTFLAGS
$env:RUSTFLAGS = "-C link-arg=/Brepro$remapFlags"
& cargo $buildArgs
$env:RUSTFLAGS = $oldRustflagsBoot
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Bootloader build failed!" -ForegroundColor Red
    exit 1
}

$bootloaderBin = Join-Path $ProjectRoot "target\x86_64-unknown-uefi\$BuildMode\veridian-bootloader.efi"
if (-not (Test-Path $bootloaderBin)) {
    Write-Host "[ERROR] Bootloader binary not found at: $bootloaderBin" -ForegroundColor Red
    exit 1
}
Write-Host "[BUILD] Bootloader: $bootloaderBin" -ForegroundColor Green

# -- Determinism: normalize linker-emitted build metadata -------------------
# lld-link stamps the PE with a TimeDateStamp and an RSDS debug record whose
# GUID hashes the (per-invocation named) PDB sidecar. Those fields are the
# only non-reproducible bytes in the image (verified by tools/repro-check.ps1).
# Zero them so BOOTX64.EFI is byte-identical across clean rebuilds.
function Set-PeBuildMetadataZeroed {
    param([string]$Path)
    $bytes = [System.IO.File]::ReadAllBytes($Path)
    $peOff = [BitConverter]::ToInt32($bytes, 0x3C)
    if ($peOff -le 0 -or $peOff -gt ($bytes.Length - 24)) { return $false }
    if ($bytes[$peOff] -ne 0x50 -or $bytes[$peOff + 1] -ne 0x45) { return $false }  # "PE"
    # COFF header TimeDateStamp at e_lfanew + 8
    [BitConverter]::GetBytes([uint32]0).CopyTo($bytes, $peOff + 8)
    $numSections = [BitConverter]::ToUInt16($bytes, $peOff + 6)
    $optSize = [BitConverter]::ToUInt16($bytes, $peOff + 20)
    $optOff = $peOff + 24
    $magic = [BitConverter]::ToUInt16($bytes, $optOff)
    $dataDirOff = if ($magic -eq 0x20B) { $optOff + 112 } elseif ($magic -eq 0x10B) { $optOff + 96 } else { return $false }
    # DataDirectory[6] = IMAGE_DIRECTORY_ENTRY_DEBUG
    $debugRva = [BitConverter]::ToUInt32($bytes, $dataDirOff + 8 * 6)
    $debugSize = [BitConverter]::ToUInt32($bytes, $dataDirOff + 8 * 6 + 4)
    if ($debugRva -ne 0 -and $debugSize -ge 28) {
        # RVA -> file offset via section headers
        $secOff = $optOff + $optSize
        $dbgFileOff = -1
        for ($i = 0; $i -lt $numSections; $i++) {
            $s = $secOff + $i * 40
            $vSize = [BitConverter]::ToUInt32($bytes, $s + 8)
            $vAddr = [BitConverter]::ToUInt32($bytes, $s + 12)
            $rSize = [BitConverter]::ToUInt32($bytes, $s + 16)
            $rPtr = [BitConverter]::ToUInt32($bytes, $s + 20)
            $span = [Math]::Max($vSize, $rSize)
            if ($debugRva -ge $vAddr -and $debugRva -lt ($vAddr + $span)) {
                $dbgFileOff = $rPtr + ($debugRva - $vAddr)
                break
            }
        }
        if ($dbgFileOff -ge 0) {
            for ($d = 0; $d -lt [int]($debugSize / 28); $d++) {
                $rec = $dbgFileOff + $d * 28
                # IMAGE_DEBUG_DIRECTORY: +0 Characteristics, +4 TimeDateStamp
                [BitConverter]::GetBytes([uint32]0).CopyTo($bytes, $rec + 4)
                $type = [BitConverter]::ToUInt32($bytes, $rec + 12)
                $sizeOfData = [BitConverter]::ToUInt32($bytes, $rec + 16)
                $rawPtr = [BitConverter]::ToUInt32($bytes, $rec + 24)
                if ($type -eq 2 -and $sizeOfData -ge 24 -and $rawPtr -gt 0 -and ($rawPtr + 24) -lt $bytes.Length) {
                    # CodeView RSDS: zero 16-byte signature GUID and 4-byte age
                    if ($bytes[$rawPtr] -eq 0x52 -and $bytes[$rawPtr + 1] -eq 0x53 -and
                        $bytes[$rawPtr + 2] -eq 0x44 -and $bytes[$rawPtr + 3] -eq 0x53) {
                        for ($k = 0; $k -lt 20; $k++) { $bytes[$rawPtr + 4 + $k] = 0 }
                    }
                }
            }
        }
    }
    [System.IO.File]::WriteAllBytes($Path, $bytes)
    return $true
}
if (Set-PeBuildMetadataZeroed -Path $bootloaderBin) {
    Write-Host "[REPRO] Normalized PE build metadata (TimeDateStamp, RSDS GUID) in BOOTX64.EFI" -ForegroundColor DarkCyan
} else {
    Write-Host "[REPRO] WARNING: could not parse PE headers - bootloader image left unnormalized" -ForegroundColor Yellow
}

# -- Step 2: Build the kernel -------------------------------------------
Write-Host "[BUILD] Building kernel (target: x86_64-unknown-none, mode: $BuildMode)..." -ForegroundColor Yellow

$buildArgs = @("build", "-p", "veridian-kernel", "--target", "x86_64-unknown-none")
if ($BuildMode -eq "release") {
    $buildArgs += "--release"
}
if ($KernelFeatures.Trim().Length -gt 0) {
    Write-Host "[BUILD] Kernel features: $KernelFeatures" -ForegroundColor Cyan
    $buildArgs += @("--features", $KernelFeatures)
}
# Kernel flags normally come from .cargo/config.toml target.rustflags. When
# remapping we must set RUSTFLAGS, which REPLACES the config-supplied flags
# (env wins over config in cargo), so the three config flags are re-supplied
# verbatim. Keep this list in sync with .cargo/config.toml.
if ($RemapPathPrefix -ne "") {
    Write-Host "[BUILD] Remapping kernel source paths: $ProjectRoot -> $RemapPathPrefix" -ForegroundColor DarkCyan
    $oldRustflagsKern = $env:RUSTFLAGS
    $env:RUSTFLAGS = "-C link-arg=-Tkernel/linker.ld -C code-model=kernel -C relocation-model=static$remapFlags"
    & cargo $buildArgs
    $env:RUSTFLAGS = $oldRustflagsKern
} else {
    & cargo $buildArgs
}
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Kernel build failed!" -ForegroundColor Red
    exit 1
}

$kernelElf = Join-Path $ProjectRoot "target\x86_64-unknown-none\$BuildMode\veridian-kernel"
if (-not (Test-Path $kernelElf)) {
    Write-Host "[ERROR] Kernel binary not found at: $kernelElf" -ForegroundColor Red
    exit 1
}
Write-Host "[BUILD] Kernel ELF: $kernelElf" -ForegroundColor Green

# -- Step 2.5: Build the Init Process -----------------------------------
Write-Host "[BUILD] Building init process (target: x86_64-unknown-none, mode: $BuildMode)..." -ForegroundColor Yellow

$buildArgsInit = @("build", "-p", "init", "--target", "x86_64-unknown-none")
if ($BuildMode -eq "release") {
    $buildArgsInit += "--release"
}
if ($DisableMultiProcess) {
    Write-Host "[BUILD] Init multiprocess feature: disabled (explicit override)" -ForegroundColor DarkCyan
    $buildArgsInit += "--no-default-features"
} elseif ($EnableMultiProcess) {
    Write-Host "[BUILD] Init multiprocess feature: enabled (explicit)" -ForegroundColor Cyan
    $buildArgsInit += @("--features", "experimental-multiprocess")
} else {
    Write-Host "[BUILD] Init multiprocess feature: enabled (default)" -ForegroundColor Cyan
}
if ($InitFeatures.Trim().Length -gt 0) {
    Write-Host "[BUILD] Init features: $InitFeatures" -ForegroundColor Cyan
    $buildArgsInit += @("--features", $InitFeatures)
}
if ($KernelFeatures -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ -eq "r01c2-smp-migration" }) {
    Write-Host "[BUILD] Init R0.1C.2 runtime: enabled" -ForegroundColor Cyan
    $buildArgsInit += @("--features", "r01c2-runtime")
}
if ($KernelFeatures -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ -eq "lane09-spawn-rollback-probe" }) {
    # LANE-09 live rollback evidence: the kernel feature of the same name
    # (records-live serial prints) arrives through the normal kernel
    # --features passthrough; here the init side opts in so the scripted
    # failed-spawn probe runs at the end of init's spawn sequence.
    Write-Host "[BUILD] Init spawn-rollback probe: enabled" -ForegroundColor Cyan
    $buildArgsInit += @("--features", "lane09-spawn-rollback-probe")
}
if ($KernelFeatures -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ -eq "lane09-untyped-drain-probe" }) {
    # LANE-09 frame-untyped drain evidence: init-side feature — the
    # scripted spawn/reap loop that drives the real spawn_component
    # until the slot-23 frame untyped refuses. The kernel accepts the
    # same token as a no-op passthrough (kernel/Cargo.toml).
    Write-Host "[BUILD] Init untyped-drain probe: enabled" -ForegroundColor Cyan
    $buildArgsInit += @("--features", "lane09-untyped-drain-probe")
}
$oldRustflags = $env:RUSTFLAGS
$env:RUSTFLAGS = "-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker$remapFlags"
& cargo $buildArgsInit
$env:RUSTFLAGS = $oldRustflags
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Init process build failed!" -ForegroundColor Red
    exit 1
}

$initElf = Join-Path $ProjectRoot "target\x86_64-unknown-none\$BuildMode\init"
if (-not (Test-Path $initElf)) {
    Write-Host "[ERROR] Init binary not found at: $initElf" -ForegroundColor Red
    exit 1
}
Write-Host "[BUILD] Init ELF: $initElf" -ForegroundColor Green

# -- Step 2.6: Build the Registry Process -------------------------------
Write-Host "[BUILD] Building registry process (target: x86_64-unknown-none, mode: $BuildMode)..." -ForegroundColor Yellow

$buildArgsRegistry = @("build", "-p", "registry", "--target", "x86_64-unknown-none")
if ($BuildMode -eq "release") {
    $buildArgsRegistry += "--release"
}
$oldRustflags = $env:RUSTFLAGS
$env:RUSTFLAGS = "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker$remapFlags"
& cargo $buildArgsRegistry
$env:RUSTFLAGS = $oldRustflags
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Registry process build failed!" -ForegroundColor Red
    exit 1
}

$registryElf = Join-Path $ProjectRoot "target\x86_64-unknown-none\$BuildMode\registry"
if (-not (Test-Path $registryElf)) {
    Write-Host "[ERROR] Registry binary not found at: $registryElf" -ForegroundColor Red
    exit 1
}
Write-Host "[BUILD] Registry ELF: $registryElf" -ForegroundColor Green

$CargoFlags = if ($BuildMode -eq "release") { "--release" } else { "" }
$Mode = $BuildMode
$oldRustflags = $env:RUSTFLAGS
$env:RUSTFLAGS = "-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker$remapFlags"

# LANE-09 userspace heap-OOM probe: task-side feature forwarded the same
# way the init-side lane09-spawn-rollback-probe is — a same-named empty
# kernel feature keeps the shared -KernelFeatures token valid there.
$llmAgentFeatureArgs = @()
if ($KernelFeatures -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ -eq "lane09-heap-oom-probe" }) {
    Write-Host "[BUILD] llm_agent heap-oom probe: enabled" -ForegroundColor Cyan
    $llmAgentFeatureArgs += @("--features", "lane09-heap-oom-probe")
}
Write-Host "[BUILD] Building llm_agent process (target: x86_64-unknown-none, mode: $Mode)..." -ForegroundColor Cyan
cargo build --bin "llm_agent" --manifest-path "llm_agent\Cargo.toml" --target "x86_64-unknown-none" $CargoFlags @llmAgentFeatureArgs
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] LLM Agent process build failed!" -ForegroundColor Red
    $env:RUSTFLAGS = $oldRustflags
    exit 1
}
$LlmAgentElf = "target\x86_64-unknown-none\$Mode\llm_agent"
Write-Host "[BUILD] LLM Agent ELF: $LlmAgentElf" -ForegroundColor Green

Write-Host "[BUILD] Building vision_agent process (target: x86_64-unknown-none, mode: $Mode)..." -ForegroundColor Cyan
cargo build --bin "vision_agent" --manifest-path "vision_agent\Cargo.toml" --target "x86_64-unknown-none" $CargoFlags
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Vision Agent process build failed!" -ForegroundColor Red
    $env:RUSTFLAGS = $oldRustflags
    exit 1
}
$VisionAgentElf = "target\x86_64-unknown-none\$Mode\vision_agent"
Write-Host "[BUILD] Vision Agent ELF: $VisionAgentElf" -ForegroundColor Green

# Storage profile (run-phase4-virtio.sh --storage-d1 parity): the ring-3
# virtio-blk driver and the separate vfs_server agent. Both build in
# RELEASE regardless of $BuildMode - init's loader retypes one 4 KiB frame
# per ELF page from its bootstrap Untyped pool, and the dev-profile ELFs
# exceed the headroom the other initramfs agents leave.
$VirtioDriverElf = $null
$VfsServerElf = $null
$VirtioNetClaimerElf = $null
if ($StorageD1) {
    Write-Host "[BUILD] Building virtio-blk driver (feature storage-d1, release)..." -ForegroundColor Cyan
    cargo build --bin virtio-blk-driver --manifest-path "crates\virtio-blk-driver\Cargo.toml" --target "x86_64-unknown-none" --release --features storage-d1
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[ERROR] virtio-blk driver build failed!" -ForegroundColor Red
        $env:RUSTFLAGS = $oldRustflags
        exit 1
    }
    $VirtioDriverElf = "target\x86_64-unknown-none\release\virtio-blk-driver"
    Write-Host "[BUILD] virtio-blk driver ELF: $VirtioDriverElf" -ForegroundColor Green

    Write-Host "[BUILD] Building vfs_server (release)..." -ForegroundColor Cyan
    cargo build -p vfs_server --target "x86_64-unknown-none" --release
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[ERROR] vfs_server build failed!" -ForegroundColor Red
        $env:RUSTFLAGS = $oldRustflags
        exit 1
    }
    $VfsServerElf = "target\x86_64-unknown-none\release\vfs_server"
    Write-Host "[BUILD] vfs_server ELF: $VfsServerElf" -ForegroundColor Green

    # Lane-08 round-5: the ring-3 virtio-net claimer — the `netd` seam
    # proof. Staged with the storage profile because every net gate row
    # already carries -StorageD1 (blk stays attached for two-BDF VT-d
    # coverage); init logs a SKIP, never a FAIL, when no net device was
    # registered for it to claim.
    Write-Host "[BUILD] Building virtio-net claimer (release)..." -ForegroundColor Cyan
    cargo build --bin virtio-net-claimer --manifest-path "crates\virtio-net-claimer\Cargo.toml" --target "x86_64-unknown-none" --release
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[ERROR] virtio-net claimer build failed!" -ForegroundColor Red
        $env:RUSTFLAGS = $oldRustflags
        exit 1
    }
    $VirtioNetClaimerElf = "target\x86_64-unknown-none\release\virtio-net-claimer"
    Write-Host "[BUILD] virtio-net claimer ELF: $VirtioNetClaimerElf" -ForegroundColor Green
}

# Lane-11 exec loader: the `run hello` payload — a tiny agent-ABI ELF
# staged into every profile's initramfs so the exec service always has
# at least one spawnable program. Always built --release even on debug
# runs: a debug hello is ~1 MiB (core-lib bloat), which overflows the
# exec loader's 16-page per-child frame window (EXEC_CHILD_FRAME_SLOTS)
# — the release build is ~9 KiB / 2 PT_LOAD pages.
Write-Host "[BUILD] Building hello process (target: x86_64-unknown-none, mode: release)..." -ForegroundColor Cyan
cargo build --release --bin "hello" --manifest-path "hello\Cargo.toml" --target "x86_64-unknown-none"
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] hello process build failed!" -ForegroundColor Red
    $env:RUSTFLAGS = $oldRustflags
    exit 1
}
$HelloElf = "target\x86_64-unknown-none\release\hello"
Write-Host "[BUILD] hello ELF: $HelloElf" -ForegroundColor Green

# Lane-03 natural-exit evidence payload: `run spawn_exit` spawns the
# component, which revokes its own self-TCB cap (the A3 exit gate
# refuses a CSpace still owning a TCB object) and calls
# SYS_PROCESS_EXIT — the spawn row must then be reclaimed without a
# `kill`. Same agent.ld ABI and release-mode discipline as hello.
Write-Host "[BUILD] Building spawn_exit process (target: x86_64-unknown-none, mode: release)..." -ForegroundColor Cyan
cargo build --release --bin "spawn_exit" --manifest-path "spawn_exit\Cargo.toml" --target "x86_64-unknown-none"
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] spawn_exit process build failed!" -ForegroundColor Red
    $env:RUSTFLAGS = $oldRustflags
    exit 1
}
$SpawnExitElf = "target\x86_64-unknown-none\release\spawn_exit"
Write-Host "[BUILD] spawn_exit ELF: $SpawnExitElf" -ForegroundColor Green
# Lane-09 `mem` / #PF-decode evidence payload: `run fault_probe <mode>`
# triggers a real ring-3 page fault (unmapped write / write-to-RO /
# exec-NX / unmapped fetch / below-stack guard) with no fault handler
# configured, so the kernel park path prints the decoded reason line.
# Same agent.ld ABI and release-mode discipline as hello/spawn_exit.
Write-Host "[BUILD] Building fault_probe process (target: x86_64-unknown-none, mode: release)..." -ForegroundColor Cyan
cargo build --release --bin "fault_probe" --manifest-path "fault_probe\Cargo.toml" --target "x86_64-unknown-none"
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] fault_probe process build failed!" -ForegroundColor Red
    $env:RUSTFLAGS = $oldRustflags
    exit 1
}
$FaultProbeElf = "target\x86_64-unknown-none\release\fault_probe"
Write-Host "[BUILD] fault_probe ELF: $FaultProbeElf" -ForegroundColor Green

# Lane-09 r6 per-row quota evidence payload: `run memhog` asks the
# spawn service to admit a component whose whole mapped footprint
# (its 2 MiB .bss data segment + stack + heap) exceeds the 256-page
# per-row quota — refused AT SPAWN with the [MM] quota marker before
# the first carve. Same agent.ld ABI and release-mode discipline.
Write-Host "[BUILD] Building memhog process (target: x86_64-unknown-none, mode: release)..." -ForegroundColor Cyan
cargo build --release --bin "memhog" --manifest-path "memhog\Cargo.toml" --target "x86_64-unknown-none"
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] memhog process build failed!" -ForegroundColor Red
    $env:RUSTFLAGS = $oldRustflags
    exit 1
}
$MemhogElf = "target\x86_64-unknown-none\release\memhog"
Write-Host "[BUILD] memhog ELF: $MemhogElf" -ForegroundColor Green

# Lane-09 r7 post-spawn growth-quota evidence payload: `run memhog2`
# spawns a SMALL image whose _start then calls SYS_VSPACE_MAP_ANON one
# page at a time. Under the default profile the first call returns the
# feature-disabled refusal; under --features vspace-map-anon pages map
# until the arm's map-site leaf-budget gate prints
# [MM] map-anon quota refused. Same agent.ld ABI and release discipline.
Write-Host "[BUILD] Building memhog2 process (target: x86_64-unknown-none, mode: release)..." -ForegroundColor Cyan
cargo build --release --bin "memhog2" --manifest-path "memhog2\Cargo.toml" --target "x86_64-unknown-none"
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] memhog2 process build failed!" -ForegroundColor Red
    $env:RUSTFLAGS = $oldRustflags
    exit 1
}
$Memhog2Elf = "target\x86_64-unknown-none\release\memhog2"
Write-Host "[BUILD] memhog2 ELF: $Memhog2Elf" -ForegroundColor Green

# Lane-09 user-stack-underflow evidence payload: `run deeprec` spawns a
# component that recurses without bound until the 4-page (16 KiB)
# `run`-child stack underflows into the unmapped band below its floor,
# so the kernel park path prints the decoded stack-underflow reason.
# Same agent.ld ABI and release-mode discipline as the other probes.
Write-Host "[BUILD] Building deeprec process (target: x86_64-unknown-none, mode: release)..." -ForegroundColor Cyan
cargo build --release --bin "deeprec" --manifest-path "deeprec\Cargo.toml" --target "x86_64-unknown-none"
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] deeprec process build failed!" -ForegroundColor Red
    $env:RUSTFLAGS = $oldRustflags
    exit 1
}
$DeeprecElf = "target\x86_64-unknown-none\release\deeprec"
Write-Host "[BUILD] deeprec ELF: $DeeprecElf" -ForegroundColor Green

$env:RUSTFLAGS = $oldRustflags

# -----------------------------------------------------------------------------
# Create initramfs with Registry, LLM Agent and Vision Agent
# -----------------------------------------------------------------------------
$pythonCmd = Get-Command python -ErrorAction SilentlyContinue
if (-not $pythonCmd) {
    $pythonCmd = Get-Command python3 -ErrorAction SilentlyContinue
}
if ($pythonCmd) {
    Write-Host "[BUILD] Generating aligned dummy.safetensors..." -ForegroundColor Cyan
    & $pythonCmd.Source (Join-Path $ProjectRoot "tools\generate_dummy.py")
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[ERROR] Failed to generate dummy.safetensors!" -ForegroundColor Red
        exit 1
    }
} else {
    Write-Host "[ERROR] Python not available to generate dummy.safetensors!" -ForegroundColor Red
    exit 1
}

# First, collect all userland ELF files
Copy-Item $LlmAgentElf -Destination "target\llm_agent.elf"
Copy-Item $HelloElf -Destination "target\hello.elf"
Copy-Item $SpawnExitElf -Destination "target\spawn_exit.elf"
Copy-Item $FaultProbeElf -Destination "target\fault_probe.elf"
Copy-Item $MemhogElf -Destination "target\memhog.elf"
Copy-Item $Memhog2Elf -Destination "target\memhog2.elf"
Copy-Item $DeeprecElf -Destination "target\deeprec.elf"
if (-not $DisableMultiProcess) {
    Copy-Item $registryElf -Destination "target\registry.elf"
    Copy-Item $VisionAgentElf -Destination "target\vision_agent.elf"
}
if ($StorageD1) {
    Copy-Item $VirtioDriverElf -Destination "target\virtio_blk_driver.elf"
    Copy-Item $VfsServerElf -Destination "target\vfs_server.elf"
    Copy-Item $VirtioNetClaimerElf -Destination "target\virtio_net_claimer.elf"
}

# Create a tar archive with the agents
Set-Location target
# Lane-01 shell `cat` fixture: the stock members are all binary, which
# leaves `cat` with no positive path to exercise. A fixed-content text
# file keeps the deterministic tar byte-identical across rebuilds (the
# flags below pin mtime/owner anyway). Written inside target/ so tar
# picks it up by bare name like the other members.
Set-Content -Path "hello.txt" -Value "Hello from the VeridianOS initramfs!`nThis file is served by 'cat' through the spawn service.`n" -NoNewline -Encoding Ascii
# Note: Windows tar might include paths if not careful, so we run it from inside target/
$initramfsEntries = @("llm_agent.elf", "hello.elf", "spawn_exit.elf", "fault_probe.elf", "deeprec.elf", "memhog.elf", "memhog2.elf", "dummy.safetensors", "hello.txt")
if (-not $DisableMultiProcess) {
    $initramfsEntries = @("registry.elf", "llm_agent.elf", "vision_agent.elf", "hello.elf", "spawn_exit.elf", "fault_probe.elf", "deeprec.elf", "memhog.elf", "memhog2.elf", "dummy.safetensors", "hello.txt")
}
if ($StorageD1) {
    $initramfsEntries += @("virtio_blk_driver.elf", "vfs_server.elf", "virtio_net_claimer.elf")
}
# Deterministic archive metadata: pin ownership and mtime to epoch 0 so
# initramfs.tar is byte-identical across rebuilds and across machines.
# Flag dialects differ between GNU tar and bsdtar (libarchive) - detect first.
$tarVersionLine = (& tar --version 2>$null | Select-Object -First 1)
if ($tarVersionLine -match "GNU tar") {
    $tarDeterminismArgs = @("--sort=name", "--mtime=@0", "--owner=0", "--group=0", "--numeric-owner")
} else {
    $tarDeterminismArgs = @("--uid", "0", "--gid", "0", "--uname", "", "--gname", "", "--mtime", "@0")
}
tar --format=ustar $tarDeterminismArgs -cf initramfs.tar $initramfsEntries
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Failed to create initramfs.tar!" -ForegroundColor Red
    Set-Location ..
    exit 1
}
Set-Location ..
$Initramfs = "target\initramfs.tar"

if ($StorageD1) {
    # The deterministic VRD1FS image (fixed-layout superblock + the
    # writable-masked scratch.bin entry) - attached as a virtio-blk device
    # by run-qemu.ps1 -StorageD1.
    Write-Host "[BUILD] Generating deterministic D1 storage image..." -ForegroundColor Cyan
    $d1Image = Join-Path $ProjectRoot "target\d1\storage-d1.img"
    & $pythonCmd.Source (Join-Path $ProjectRoot "tools\build_d1_disk.py") $d1Image
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[ERROR] Failed to build the D1 storage image!" -ForegroundColor Red
        exit 1
    }
    Write-Host "[BUILD] D1 storage image: $d1Image" -ForegroundColor Green
}
Write-Host "[BUILD] Initramfs created: $Initramfs" -ForegroundColor Green

if ($StorageD1) {
    # The deterministic VRD1FS image (fixed-layout superblock + the
    # writable-masked scratch.bin entry) - attached as a virtio-blk device
    # by run-qemu.ps1 -StorageD1.
    Write-Host "[BUILD] Generating deterministic D1 storage image..." -ForegroundColor Cyan
    $d1Image = Join-Path $ProjectRoot "target\d1\storage-d1.img"
    & $pythonCmd.Source (Join-Path $ProjectRoot "tools\build_d1_disk.py") $d1Image
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[ERROR] Failed to build the D1 storage image!" -ForegroundColor Red
        exit 1
    }
    Write-Host "[BUILD] D1 storage image: $d1Image" -ForegroundColor Green
}

# -- Step 3: Convert kernel ELF to flat binary --------------------------
Write-Host "[BUILD] Converting kernel ELF to flat binary..." -ForegroundColor Yellow

$kernelBin = Join-Path $ProjectRoot "target\x86_64-unknown-none\$BuildMode\veridian-kernel.bin"

# Find llvm-objcopy from the Rust toolchain
$sysroot = & rustc --print sysroot 2>$null
$objcopy = Get-ChildItem -Path "$sysroot\lib\rustlib" -Recurse -Filter "llvm-objcopy*" | Select-Object -First 1 -ExpandProperty FullName
if (-not $objcopy) {
    Write-Host "[ERROR] llvm-objcopy not found! Ensure llvm-tools-preview is installed." -ForegroundColor Red
    Write-Host "        rustup component add llvm-tools-preview --toolchain nightly" -ForegroundColor Yellow
    exit 1
}

& $objcopy -O binary $kernelElf $kernelBin
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Failed to convert kernel to flat binary!" -ForegroundColor Red
    exit 1
}

$elfSize = (Get-Item $kernelElf).Length
$binSize = (Get-Item $kernelBin).Length
Write-Host "[BUILD] Kernel: ELF=$elfSize bytes -> flat binary=$binSize bytes" -ForegroundColor Green

# -- Step 4: Create FAT32 disk image ------------------------------------
Write-Host "[IMAGE] Creating FAT32 disk image..." -ForegroundColor Yellow

$imageSize = 64MB  # 64 MiB should be plenty for bootloader + kernel
$imagePath = Join-Path $ProjectRoot $OutputImage

# Create the staging directory structure
$stagingDir = Join-Path $ProjectRoot "target\esp"
$efiBootDir = Join-Path $stagingDir "EFI\BOOT"
$efiVeridianDir = Join-Path $stagingDir "EFI\veridian"

New-Item -ItemType Directory -Path $efiBootDir -Force | Out-Null
New-Item -ItemType Directory -Path $efiVeridianDir -Force | Out-Null

# Copy bootloader as BOOTX64.EFI (standard UEFI boot path)
Copy-Item -Path $bootloaderBin -Destination (Join-Path $efiBootDir "BOOTX64.EFI") -Force

# OVMF fallback path: some firmware builds never auto-register a fixed-disk
# \EFI\BOOT\BOOTX64.EFI entry and drop into the EFI internal shell. The
# shell auto-runs fs0:\startup.nsh when present - a one-line loader gets the
# same boot either way and is inert wherever the BDS path already works.
Set-Content -LiteralPath (Join-Path $stagingDir "startup.nsh") -Value 'fs0:\EFI\BOOT\BOOTX64.EFI' -Encoding Ascii

# Copy flat kernel binary
Copy-Item -Path $kernelBin -Destination (Join-Path $efiVeridianDir "kernel.bin") -Force

# Copy init process ELF binary
Copy-Item -Path $initElf -Destination (Join-Path $efiVeridianDir "init.elf") -Force

# Copy real initramfs.tar to staging
Copy-Item -Path (Join-Path $ProjectRoot "target\initramfs.tar") -Destination (Join-Path $efiVeridianDir "initramfs.tar") -Force

Write-Host "[IMAGE] Staged files:" -ForegroundColor Cyan
Get-ChildItem -Path $stagingDir -Recurse -File | ForEach-Object {
    $rel = $_.FullName.Substring($stagingDir.Length)
    $size = "{0:N0}" -f $_.Length
    Write-Host "        $rel ($size bytes)"
}

# QEMU can boot directly from a directory using -drive format=raw
# But for proper testing, we need a FAT image.
if ($pythonCmd) {
    # Use Python to create a proper FAT32 image
    $pythonScript = @"
import subprocess, sys, os, struct

staging = sys.argv[1]
output = sys.argv[2]
size_mb = 64

# Create empty image
with open(output, 'wb') as f:
    f.write(b'\x00' * (size_mb * 1024 * 1024))

print(f'[IMAGE] Created {size_mb} MiB raw image')

# We'll rely on QEMU's ability to use a FAT directory instead
# since creating a proper FAT32 image from scratch in pure Python
# is complex. The run-qemu.ps1 script uses -drive fat:rw:directory
print('[IMAGE] Note: Using QEMU fat directory mode for ESP')
"@
    & $pythonCmd.Source -c $pythonScript $stagingDir $imagePath
} else {
    Write-Host "[IMAGE] Python not available - will use QEMU directory mode" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "[DONE] Build complete!" -ForegroundColor Green
Write-Host "       Run '.\tools\run-qemu.ps1' to boot in QEMU" -ForegroundColor Cyan
