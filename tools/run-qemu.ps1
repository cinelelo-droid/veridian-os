# VeridianOS - QEMU launcher (Windows host)
#
# One command: build the manifest image (tools/build-image-win.sh), then boot
# it headless under QEMU-TCG with the serial stream captured verbatim, and
# write the ordered stage table next to the log.
#
# Why this is a thin wrapper: the previous revision assembled its own firmware
# and command line, and both were wrong for this host —
#   * it copied QEMU's edk2-x86_64-code.fd (0x37C000 bytes) into
#     target\ovmf\OVMF_CODE.fd and paired it with a freshly zero-filled
#     256 KiB VARS file. A pflash pair must be one consistent flash window;
#     QEMU's edk2 split is code 0x37C000 + vars 0x84000 = exactly 4 MiB
#     (share\firmware\60-edk2-x86_64.json). The mismatched pair never reaches
#     the boot manager.
#   * it passed POSIX/MSYS paths to a native Windows qemu-system-x86_64.exe,
#     which cannot open them ("-serial file:/tmp/x.log: open ... failed").
#   * it built a roster (llm_agent / vision_agent / registry + a 64 MiB
#     unformatted image) that no longer matches manifest/userland.toml, and
#     never staged init.elf / initramfs.tar or the virtio-blk disk, so the
#     guest had no userland to reach.
# The working path is tools/run-userland-win.sh (build + boot + analysis).
param(
    [string]$BuildMode = "release",
    [switch]$Release,
    [switch]$Debug,          # build kernel/init in debug mode
    [switch]$NoGraphic,      # accepted for compatibility: the runner is always headless
    [switch]$EnableMultiProcess,
    [switch]$DisableMultiProcess,
    [switch]$Avx2,
    [switch]$HypervisorProbe,
    [switch]$PciProbe,
    [switch]$GpuDiscovery,
    [switch]$IommuSmoke,
    [switch]$IommuProgram,
    [switch]$ConfirmIommuProgram,
    [switch]$IntelIommu,     # always on: the image's boot path programs VT-d
    [switch]$MachineQ35,     # always on: the image's virtio-blk/immu topology
    [ValidateSet("Auto", "VMX", "SVM")]
    [string]$HypervisorBackend = "Auto",
    [switch]$CpuHost,
    [switch]$Kvm,
    [switch]$Whpx,
    [switch]$WhpxBaseCpu,
    [int]$Memory = 256,
    [string]$Log = "kernel\logs\lane06\run-qemu.log",
    [string]$Out = "target\win-image",
    [switch]$NoAssistant,
    [switch]$SkipBuild,
    [int]$Timeout = 240
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $ProjectRoot

# Acceleration: TCG is the pinned fixture. KVM/WHPX are Linux/hypervisor
# paths and are refused rather than silently downgraded.
if ($Kvm -or $Whpx) {
    Write-Host "[ERROR] KVM/WHPX are not the pinned fixture for this image (TCG only)." -ForegroundColor Red
    Write-Host "        Run the host-accel harnesses instead (tools/run-*-kvm.sh)." -ForegroundColor Yellow
    exit 2
}
if ($HypervisorProbe -or $Avx2 -or $PciProbe -or $GpuDiscovery -or $IommuSmoke -or $IommuProgram) {
    Write-Host "[ERROR] Probe modes (-HypervisorProbe/-Avx2/-PciProbe/-GpuDiscovery/-IommuSmoke/-IommuProgram)" -ForegroundColor Red
    Write-Host "        need their own kernel feature set; drive them with" -ForegroundColor Yellow
    Write-Host "        tools\\run-userland-win.sh --features <set> --skip-build instead." -ForegroundColor Yellow
    exit 2
}

$qemuExe = $null
foreach ($candidate in @(
    "C:\Program Files\qemu\qemu-system-x86_64.exe",
    "C:\Program Files (x86)\qemu\qemu-system-x86_64.exe",
    "$env:USERPROFILE\scoop\apps\qemu\current\qemu-system-x86_64.exe"
)) {
    if (Test-Path $candidate) { $qemuExe = $candidate; break }
}
if (-not $qemuExe) {
    $cmd = Get-Command qemu-system-x86_64 -ErrorAction SilentlyContinue
    if ($cmd) { $qemuExe = $cmd.Source }
}
if (-not $qemuExe) {
    Write-Host "[ERROR] qemu-system-x86_64.exe not found" -ForegroundColor Red
    exit 1
}
Write-Host "[QEMU] Found: $qemuExe" -ForegroundColor Green

$bash = $null
foreach ($candidate in @(
    "C:\Program Files\Git\bin\bash.exe",
    "C:\Program Files\Git\usr\bin\bash.exe",
    "C:\msys64\usr\bin\bash.exe"
)) {
    if (Test-Path $candidate) { $bash = $candidate; break }
}
if (-not $bash) {
    $cmd = Get-Command bash -ErrorAction SilentlyContinue
    if ($cmd) { $bash = $cmd.Source }
}
if (-not $bash) {
    Write-Host "[ERROR] MSYS bash not found (Git for Windows provides it)" -ForegroundColor Red
    exit 1
}

# POSIX form of the paths for the bash launcher (C:\a\b -> /c/a/b).
function ToPosix([string]$p) {
    if ($p -match '^([A-Za-z]):(.*)$') {
        return "/" + $Matches[1].ToLower() + ($Matches[2] -replace '\\', '/')
    }
    return ($p -replace '\\', '/')
}

$script = "tools/run-userland-win.sh --log '$(ToPosix $Log)' --out '$(ToPosix $Out)' --memory $Memory --timeout $Timeout"
if ($Release -or $BuildMode -eq "release") { }              # release is the default
if ($Debug) { $script += " --debug" }
if ($NoAssistant) { $script += " --no-assistant" }
if ($SkipBuild) { $script += " --skip-build" }

Write-Host "[QEMU] RAM: ${Memory} MiB | mode: $BuildMode | headless serial capture" -ForegroundColor Cyan
Write-Host "[QEMU] $script" -ForegroundColor DarkGray

& $bash -lc $script
exit $LASTEXITCODE
