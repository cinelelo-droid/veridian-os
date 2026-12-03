# VeridianOS - UEFI disk/image builder (Windows host)
#
# Historically this script built a stale world of its own: it compiled
# llm_agent + vision_agent + registry, generated dummy.safetensors, wrote an
# initramfs.tar from that script-local list, and then "created" a 64 MiB image
# that was never formatted (QEMU was launched from the directory instead).
#
# That roster no longer exists. The image composition is declared once, in
# manifest/userland.toml, and staged by tools/build-image-win.sh — the
# Windows counterpart of the staging half of tools/run-userland-tcg.sh. This
# script now delegates to it, so `tools/create-disk.ps1` and
# `tools/run-userland-tcg.sh` produce the SAME ESP contents.
#
# Outputs (default -Out target\win-image):
#   esp\EFI\BOOT\BOOTX64.EFI          the UEFI bootloader
#   esp\EFI\veridian\kernel.bin       flat kernel image
#   esp\EFI\veridian\init.elf         pm owner
#   esp\EFI\veridian\initramfs.tar    every declared manifest member
#   ovmf\OVMF_CODE.fd + OVMF_VARS.fd  QEMU's edk2 split pflash pair
#   disks\u7_d1.img                   VRD1FS virtio-blk disk
#   image.txt                         sha256 of every staged artifact
param(
    [string]$BuildMode = "release",
    [string]$OutputImage = "disk.img",
    [string]$KernelFeatures = "",
    [string]$Out = "target\win-image",
    [switch]$NoAssistant,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $ProjectRoot

# MSYS bash is where the staging script lives (python3/llvm-objcopy/tar all
# resolve there). Resolve it the same way tools/run-qemu.ps1 does.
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

Write-Host "==================================================" -ForegroundColor Cyan
Write-Host "=       VeridianOS Disk Image Builder            =" -ForegroundColor Cyan
Write-Host "==================================================" -ForegroundColor Cyan
Write-Host "[IMAGE] Delegating to tools/build-image-win.sh (manifest-driven)" -ForegroundColor Yellow

$bashArgs = @("-lc", "tools/build-image-win.sh --out '$($Out.Replace('\','/'))'")
if ($BuildMode -eq "debug") { $bashArgs[1] += " --debug" }
if (-not [string]::IsNullOrWhiteSpace($KernelFeatures)) { $bashArgs[1] += " --features '$KernelFeatures'" }
if ($NoAssistant) { $bashArgs[1] += " --no-assistant" }
if ($SkipBuild) { $bashArgs[1] += " --skip-build" }

& $bash @bashArgs
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Image build failed (exit $LASTEXITCODE)" -ForegroundColor Red
    exit $LASTEXITCODE
}

Write-Host ""
Write-Host "[IMAGE] ESP contents:" -ForegroundColor Cyan
Get-ChildItem -Path (Join-Path $ProjectRoot (Join-Path $Out "esp")) -Recurse -File | ForEach-Object {
    $size = "{0:N0}" -f $_.Length
    Write-Host ("        {0} ({1} bytes)" -f $_.FullName.Substring($ProjectRoot.Length), $size)
}
Write-Host ""
Write-Host "[DONE] Build complete. Boot with: .\tools\run-qemu.ps1" -ForegroundColor Green
if ($OutputImage) {
    Write-Host "[NOTE] $OutputImage is not produced: QEMU boots the ESP directory" -ForegroundColor DarkGray
    Write-Host "       as a FAT drive (-drive file=fat:rw:<esp>), which is what the" -ForegroundColor DarkGray
    Write-Host "       firmware sees as a disk. Kept for CLI compatibility." -ForegroundColor DarkGray
}
