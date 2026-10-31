# VeridianOS - QEMU Launch Script
#
# Builds the bootloader and kernel, creates an ESP directory,
# and launches QEMU with OVMF firmware.

param(
    [string]$BuildMode = "debug",
    [switch]$Release,
    [switch]$Debug,       # Enable GDB server (-s -S)
    [switch]$NoGraphic,   # Headless mode
    [switch]$EnableMultiProcess,
    [switch]$DisableMultiProcess,
    [switch]$Avx2,        # Expose AVX2/FMA/XSAVE for tensor acceleration benchmarks
    [switch]$HypervisorProbe, # Build kernel with VMX probe only
    [switch]$HypervisorSmoke, # Build and run the VMX/EPT smoke guest
    [switch]$LinuxGuestSmoke, # Build and run the controlled headless Linux guest VM-entry path
    [switch]$LinuxGuestDebug, # Add verbose Linux guest VM-exit logging
    [string]$LinuxKernelPath,  # Explicit bzImage path for LinuxGuestSmoke embedded payload
    [string]$LinuxInitramfsPath, # Explicit initramfs.cpio path for LinuxGuestSmoke embedded payload
    [switch]$LinuxGuestEmbeddedPayload, # Use kernel\payloads\linux\bzImage + initramfs.cpio by default
    [switch]$PciProbe,    # Build kernel with ACPI+PCI ECAM read-only probe
    [switch]$GpuDiscovery,# Build kernel with ACPI+PCI+AMD GPU candidate discovery
    [switch]$IommuSmoke,  # Build kernel with read-only DMAR/IVRS + IOMMU default-deny smoke
    [switch]$IommuProgram,# Build kernel with controlled IOMMU programming path (dry-run by default)
    [switch]$ConfirmIommuProgram, # Explicitly allow IOMMU control writes and TE attempt in QEMU
    [switch]$IntelIommu,  # Add QEMU intel-iommu device; implies q35 machine selection
    [switch]$MachineQ35,  # Use QEMU q35 machine to expose PCIe/MCFG where supported
    [ValidateSet("Auto", "VMX", "SVM")]
    [string]$HypervisorBackend = "Auto", # Backend expectation for hypervisor modes
    [switch]$CpuHost,     # Use QEMU CPU model 'host' for hypervisor modes when acceleration supports it
    [switch]$Kvm,         # Enable Linux KVM acceleration
    [switch]$Whpx,        # Enable Windows Hypervisor Platform acceleration (crucial for nested VMX)
    [switch]$WhpxBaseCpu, # Use QEMU CPU model 'base' with WHPX when 'max' trips OVMF
    [switch]$StorageD1,   # Build + boot the D1 storage profile (virtio-blk + blk provider + vfs server)
<<<<<<< HEAD
    [switch]$GcpSerial,   # Build kernel with gcp-serial,gcp-exec and map COM2 to a TCP chardev for the GCP host driver
    [int]$GcpPort = 4445, # TCP port for the COM2 GCP chardev (server=on,wait=off)
=======
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
    [int]$Memory = 256    # RAM in MiB
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$runningOnWindows = [System.Runtime.InteropServices.RuntimeInformation]::IsOSPlatform([System.Runtime.InteropServices.OSPlatform]::Windows)

function Format-QemuArg {
    param([string]$Arg)
    if ($Arg -match '[\s"]') {
        return '"' + ($Arg -replace '"', '\"') + '"'
    }
    return $Arg
}

function Join-QemuCommand {
    param(
        [string]$Exe,
        [string[]]$Args
    )
    $parts = @((Format-QemuArg $Exe))
    foreach ($arg in $Args) {
        $parts += (Format-QemuArg $arg)
    }
    return ($parts -join " ")
}

function Get-HostCpuVendor {
    try {
        $cpu = Get-CimInstance -ClassName Win32_Processor -ErrorAction Stop | Select-Object -First 1
        $text = "$($cpu.Manufacturer) $($cpu.Name)"
        if ($text -match "AMD|AuthenticAMD") {
            return "AMD"
        }
        if ($text -match "Intel|GenuineIntel") {
            return "Intel"
        }
    } catch {
        # Non-Windows PowerShell or unavailable CIM. Keep the legacy-safe default below.
    }
    if (Test-Path -LiteralPath "/proc/cpuinfo") {
        try {
            $cpuInfo = Get-Content -LiteralPath "/proc/cpuinfo" -Raw -ErrorAction Stop
            if ($cpuInfo -match "AuthenticAMD|AMD") {
                return "AMD"
            }
            if ($cpuInfo -match "GenuineIntel|Intel") {
                return "Intel"
            }
        } catch {
            # Continue to environment fallback below.
        }
    }
    $envText = "$env:PROCESSOR_IDENTIFIER $env:PROCESSOR_ARCHITECTURE"
    if ($envText -match "AMD|AuthenticAMD") {
        return "AMD"
    }
    if ($envText -match "Intel|GenuineIntel") {
        return "Intel"
    }
    return "Unknown"
}

function Get-LinuxCpuFlags {
    if (-not (Test-Path -LiteralPath "/proc/cpuinfo")) {
        return @()
    }
    try {
        $cpuInfo = Get-Content -LiteralPath "/proc/cpuinfo" -Raw -ErrorAction Stop
        $flagLines = [regex]::Matches($cpuInfo, "(?m)^flags\s*:\s*(.+)$")
        $flags = New-Object System.Collections.Generic.HashSet[string]
        foreach ($line in $flagLines) {
            foreach ($flag in ($line.Groups[1].Value -split "\s+")) {
                if ($flag) { [void]$flags.Add($flag) }
            }
        }
        return @($flags)
    } catch {
        return @()
    }
}

function Test-LinuxCpuFlag {
    param(
        [string[]]$Flags,
        [string]$Name
    )
    return $Flags -contains $Name
}

function Write-KvmPreflight {
    param(
        [string]$ResolvedBackend
    )
    if (-not $Kvm) {
        return
    }
    Write-Host "[KVM] /dev/kvm present: $(Test-Path -LiteralPath '/dev/kvm')" -ForegroundColor Cyan
    if (Test-Path -LiteralPath "/proc/modules") {
        try {
            $modules = Get-Content -LiteralPath "/proc/modules" -Raw -ErrorAction Stop
            $hasKvm = $modules -match "(?m)^kvm\s"
            $hasKvmAmd = $modules -match "(?m)^kvm_amd\s"
            $hasKvmIntel = $modules -match "(?m)^kvm_intel\s"
            Write-Host "[KVM] modules: kvm=$hasKvm kvm_amd=$hasKvmAmd kvm_intel=$hasKvmIntel" -ForegroundColor Cyan
        } catch {
            Write-Host "[KVM] modules: unavailable" -ForegroundColor Yellow
        }
    }
    if (Test-Path -LiteralPath "/sys/module/kvm_amd/parameters/nested") {
        $nested = (Get-Content -LiteralPath "/sys/module/kvm_amd/parameters/nested" -ErrorAction SilentlyContinue | Select-Object -First 1)
        Write-Host "[KVM] kvm_amd nested=$nested" -ForegroundColor Cyan
    }
    $flags = Get-LinuxCpuFlags
    if ($flags.Count -gt 0) {
        Write-Host "[KVM] cpu flags: svm=$(Test-LinuxCpuFlag $flags 'svm') npt=$(Test-LinuxCpuFlag $flags 'npt') nrip_save=$(Test-LinuxCpuFlag $flags 'nrip_save') vmx=$(Test-LinuxCpuFlag $flags 'vmx')" -ForegroundColor Cyan
    }
    if ($ResolvedBackend -eq "SVM" -and $LinuxGuestSmoke) {
        if ($flags.Count -gt 0 -and -not (Test-LinuxCpuFlag $flags "nrip_save")) {
            Write-Host "[KVM] WARNING: /proc/cpuinfo does not show nrip_save; kernel must still gate on CPUID 0x8000000A.NRIPS before Linux VMRUN." -ForegroundColor Yellow
        }
    }
}

if ($Release) { $BuildMode = "release" }
$hypervisorModes = @($HypervisorProbe, $HypervisorSmoke, $LinuxGuestSmoke) | Where-Object { $_ }
if ($hypervisorModes.Count -gt 1) {
    Write-Host "[ERROR] Use only one hypervisor mode: -HypervisorProbe, -HypervisorSmoke, or -LinuxGuestSmoke." -ForegroundColor Red
    exit 1
}
if ($Kvm -and $Whpx) {
    Write-Host "[ERROR] Use either -Kvm or -Whpx, not both." -ForegroundColor Red
    exit 1
}
if ($Kvm) {
    if ($runningOnWindows) {
        Write-Host "[ERROR] HostKvmUnavailable: -Kvm requires Linux/KVM; this PowerShell session is running on Windows." -ForegroundColor Red
        exit 1
    }
    if (-not (Test-Path -LiteralPath "/dev/kvm")) {
        Write-Host "[ERROR] HostKvmUnavailable: /dev/kvm was not found." -ForegroundColor Red
        Write-Host "        Re-run on a Linux host with KVM enabled, or boot bare-metal for SVM/NRIPS validation." -ForegroundColor Yellow
        exit 1
    }
}
if ($IommuSmoke -and $IommuProgram) {
    Write-Host "[ERROR] Use either -IommuSmoke or -IommuProgram, not both." -ForegroundColor Red
    exit 1
}
if ($ConfirmIommuProgram -and -not $IommuProgram) {
    Write-Host "[ERROR] -ConfirmIommuProgram requires -IommuProgram." -ForegroundColor Red
    exit 1
}
if ($LinuxGuestDebug -and -not $LinuxGuestSmoke) {
    Write-Host "[ERROR] -LinuxGuestDebug requires -LinuxGuestSmoke." -ForegroundColor Red
    exit 1
}
if ($WhpxBaseCpu -and -not $Whpx) {
    Write-Host "[ERROR] -WhpxBaseCpu requires -Whpx." -ForegroundColor Red
    exit 1
}
if (($LinuxGuestEmbeddedPayload -or $LinuxKernelPath -or $LinuxInitramfsPath) -and -not $LinuxGuestSmoke) {
    Write-Host "[ERROR] Linux payload options require -LinuxGuestSmoke." -ForegroundColor Red
    exit 1
}
if (($LinuxKernelPath -and -not $LinuxInitramfsPath) -or ($LinuxInitramfsPath -and -not $LinuxKernelPath)) {
    Write-Host "[ERROR] Use -LinuxKernelPath and -LinuxInitramfsPath together." -ForegroundColor Red
    exit 1
}

$hostCpuVendor = "Unknown"
$resolvedHypervisorBackend = $HypervisorBackend
if ($HypervisorProbe -or $HypervisorSmoke -or $LinuxGuestSmoke) {
    $hostCpuVendor = Get-HostCpuVendor
    if ($HypervisorBackend -eq "VMX" -and $hostCpuVendor -eq "AMD") {
        Write-Host "[ERROR] VMX backend requested on an AMD host; AMD exposes SVM/AMD-V, not VMX." -ForegroundColor Red
        exit 1
    }
    if ($HypervisorBackend -eq "SVM" -and $hostCpuVendor -eq "Intel") {
        Write-Host "[ERROR] SVM backend requested on an Intel host; Intel exposes VMX, not SVM." -ForegroundColor Red
        exit 1
    }
    if ($HypervisorBackend -eq "Auto") {
        if ($hostCpuVendor -eq "AMD") {
            $resolvedHypervisorBackend = "SVM"
        } elseif ($hostCpuVendor -eq "Intel") {
            $resolvedHypervisorBackend = "VMX"
        } else {
            $resolvedHypervisorBackend = "VMX"
        }
    }
}
if ($Kvm) {
    Write-KvmPreflight -ResolvedBackend $resolvedHypervisorBackend
}
$linuxPayloadRequested = $LinuxGuestEmbeddedPayload -or $LinuxKernelPath -or $LinuxInitramfsPath
if ($LinuxGuestSmoke -and $resolvedHypervisorBackend -eq "SVM" -and $linuxPayloadRequested -and -not $Kvm -and -not $Whpx) {
    Write-Host "[ERROR] LinuxGuestSmoke with SVM requires hardware acceleration exposing nested SVM/NRIPS." -ForegroundColor Red
    Write-Host "        Refusing silent TCG fallback because QEMU TCG does not provide a safe Linux nRIP path." -ForegroundColor Yellow
    Write-Host "        Re-run on AMD/KVM with -Kvm; the script will use -cpu host,+svm,+npt,+nrip-save." -ForegroundColor Yellow
    exit 1
}
if ($LinuxGuestSmoke -and $resolvedHypervisorBackend -eq "SVM" -and $Kvm -and $runningOnWindows) {
    Write-Host "[ERROR] LinuxGuestSmoke with SVM requires AMD KVM exposing nested SVM/NRIPS." -ForegroundColor Red
    Write-Host "        This PowerShell session is running on Windows, where QEMU cannot provide the KVM accelerator." -ForegroundColor Yellow
    Write-Host "        Re-run from Linux/KVM on the AMD host with -Kvm; do not use TCG for the SVM Linux path." -ForegroundColor Yellow
    exit 1
}

$resolvedLinuxKernelPath = $null
$resolvedLinuxInitramfsPath = $null
if ($LinuxGuestEmbeddedPayload -and -not $LinuxKernelPath -and -not $LinuxInitramfsPath) {
    $LinuxKernelPath = Join-Path $ProjectRoot "kernel\payloads\linux\bzImage"
    $LinuxInitramfsPath = Join-Path $ProjectRoot "kernel\payloads\linux\initramfs.cpio"
}
if ($LinuxKernelPath -or $LinuxInitramfsPath) {
    if (-not (Test-Path -LiteralPath $LinuxKernelPath -PathType Leaf)) {
        Write-Host "[ERROR] Linux bzImage not found: $LinuxKernelPath" -ForegroundColor Red
        exit 1
    }
    if (-not (Test-Path -LiteralPath $LinuxInitramfsPath -PathType Leaf)) {
        Write-Host "[ERROR] Linux initramfs not found: $LinuxInitramfsPath" -ForegroundColor Red
        exit 1
    }
    $resolvedLinuxKernelPath = (Resolve-Path -LiteralPath $LinuxKernelPath).Path
    $resolvedLinuxInitramfsPath = (Resolve-Path -LiteralPath $LinuxInitramfsPath).Path
}

Write-Host ""
Write-Host "----------------------------------------------------" -ForegroundColor Cyan
Write-Host "-          VeridianOS QEMU Launcher                -" -ForegroundColor Cyan
Write-Host "----------------------------------------------------" -ForegroundColor Cyan
Write-Host ""

# -- Check for QEMU -----------------------------------------------------
$qemuExe = (Get-Command qemu-system-x86_64 -ErrorAction SilentlyContinue).Source
if (-not $qemuExe) {
    # Try common install paths
    $qemuPaths = @(
        "C:\Program Files\qemu\qemu-system-x86_64.exe",
        "C:\Program Files (x86)\qemu\qemu-system-x86_64.exe",
        "$env:USERPROFILE\scoop\apps\qemu\current\qemu-system-x86_64.exe"
    )
    foreach ($path in $qemuPaths) {
        if (Test-Path $path) {
            $qemuExe = $path
            break
        }
    }
    if (-not $qemuExe) {
        Write-Host "[ERROR] QEMU not found! Install with:" -ForegroundColor Red
        Write-Host "        winget install --id SoftFever.QEMU -e" -ForegroundColor Yellow
        Write-Host "   or:  scoop install qemu" -ForegroundColor Yellow
        exit 1
    }
}
Write-Host "[QEMU] Found: $qemuExe" -ForegroundColor Green

# -- Check for OVMF firmware -------------------------------------------
$ovmfDir = Join-Path $ProjectRoot "target\ovmf"
$ovmfCode = Join-Path $ovmfDir "OVMF_CODE.fd"
$ovmfVars = Join-Path $ovmfDir "OVMF_VARS.fd"

if (-not (Test-Path $ovmfCode)) {
    $ovmfCombined = Join-Path $ovmfDir "OVMF.fd"
    if (Test-Path $ovmfCombined) {
        Write-Host "[OVMF] Using existing combined OVMF.fd" -ForegroundColor Green
    } else {
    Write-Host "[OVMF] Downloading OVMF firmware..." -ForegroundColor Yellow
    New-Item -ItemType Directory -Path $ovmfDir -Force | Out-Null

    # Download OVMF from the RPM package on Fedora's repository
    $ovmfUrl = "https://retrage.github.io/edk2-nightly/bin/RELEASEX64_OVMF.fd"
    try {
        Invoke-WebRequest -Uri $ovmfUrl -OutFile (Join-Path $ovmfDir "OVMF.fd") -UseBasicParsing
        # Use the combined OVMF.fd as BIOS
        $useCombinedOvmf = $true
        Write-Host "[OVMF] Downloaded combined OVMF.fd" -ForegroundColor Green
    } catch {
        Write-Host "[OVMF] Failed to download OVMF. Trying alternate source..." -ForegroundColor Yellow
        # Try alternate: use the OVMF that comes with QEMU
        $qemuDir = Split-Path (Split-Path $qemuExe)
        $qemuOvmf = Join-Path $qemuDir "share\edk2-x86_64-code.fd"
        if (Test-Path $qemuOvmf) {
            Copy-Item $qemuOvmf $ovmfCode
            # Create empty VARS file
            $varsSize = 256 * 1024  # 256 KiB
            [byte[]]$zeros = New-Object byte[] $varsSize
            [System.IO.File]::WriteAllBytes($ovmfVars, $zeros)
            Write-Host "[OVMF] Using QEMU bundled OVMF" -ForegroundColor Green
        } else {
            Write-Host "[ERROR] Cannot find OVMF firmware!" -ForegroundColor Red
            Write-Host "        Download manually from: https://retrage.github.io/edk2-nightly/" -ForegroundColor Yellow
            exit 1
        }
    }
    }
}

# -- Build --------------------------------------------------------------
Write-Host ""
$kernelFeatureList = @()
if ($LinuxGuestSmoke) {
    $kernelFeatureList += "hypervisor-linux-smoke"
    if ($LinuxGuestDebug) {
        $kernelFeatureList += "linux-guest-debug"
    }
    if ($resolvedLinuxKernelPath) {
        $kernelFeatureList += "linux-guest-embedded-payload"
    }
} elseif ($HypervisorSmoke) {
    $kernelFeatureList += "hypervisor-smoke"
} elseif ($HypervisorProbe) {
    $kernelFeatureList += "hypervisor"
}
if ($IommuProgram) {
    $kernelFeatureList += "iommu-program"
    if ($ConfirmIommuProgram) {
        $kernelFeatureList += "iommu-program-confirm"
    }
} elseif ($IommuSmoke) {
    $kernelFeatureList += "iommu-smoke"
} elseif ($GpuDiscovery) {
    $kernelFeatureList += "gpu-discovery"
} elseif ($PciProbe) {
    $kernelFeatureList += "pci"
}
if ($StorageD1) {
    $kernelFeatureList += "storage-d1"
}
<<<<<<< HEAD
if ($GcpSerial) {
    # GCP-over-COM2 bridge: GuestChannel bound to the physical second
    # serial port; gcp-exec arms the draft EXEC_COMMAND dispatch stub.
    $kernelFeatureList += @("gcp-serial", "gcp-exec")
}
=======
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
$kernelFeatures = $kernelFeatureList -join ","
if ($resolvedLinuxKernelPath) {
    $kernelInfo = Get-Item -LiteralPath $resolvedLinuxKernelPath
    $initramfsInfo = Get-Item -LiteralPath $resolvedLinuxInitramfsPath
    Write-Host "[LINUX] Embedding bzImage: $resolvedLinuxKernelPath ($($kernelInfo.Length) bytes)" -ForegroundColor Cyan
    Write-Host "[LINUX] Embedding initramfs: $resolvedLinuxInitramfsPath ($($initramfsInfo.Length) bytes)" -ForegroundColor Cyan
}

$oldLinuxBzImage = $env:VERIDIAN_LINUX_BZIMAGE
$oldLinuxInitramfs = $env:VERIDIAN_LINUX_INITRAMFS
$buildExitCode = 0
try {
    if ($resolvedLinuxKernelPath) {
        $env:VERIDIAN_LINUX_BZIMAGE = $resolvedLinuxKernelPath
        $env:VERIDIAN_LINUX_INITRAMFS = $resolvedLinuxInitramfsPath
    }
    & (Join-Path $ProjectRoot "tools\create-disk.ps1") -BuildMode $BuildMode -KernelFeatures $kernelFeatures -EnableMultiProcess:$EnableMultiProcess -DisableMultiProcess:$DisableMultiProcess -StorageD1:$StorageD1
    $buildExitCode = $LASTEXITCODE
} finally {
    if ($null -eq $oldLinuxBzImage) {
        Remove-Item Env:\VERIDIAN_LINUX_BZIMAGE -ErrorAction SilentlyContinue
    } else {
        $env:VERIDIAN_LINUX_BZIMAGE = $oldLinuxBzImage
    }
    if ($null -eq $oldLinuxInitramfs) {
        Remove-Item Env:\VERIDIAN_LINUX_INITRAMFS -ErrorAction SilentlyContinue
    } else {
        $env:VERIDIAN_LINUX_INITRAMFS = $oldLinuxInitramfs
    }
}
if ($buildExitCode -ne 0) {
    Write-Host "[ERROR] Build pipeline failed. Aborting QEMU launch." -ForegroundColor Red
    exit $buildExitCode
}

# -- Prepare ESP directory ----------------------------------------------
$espDir = Join-Path $ProjectRoot "target\esp"

# -- Launch QEMU --------------------------------------------------------
Write-Host ""
Write-Host "[QEMU] Launching VeridianOS in QEMU..." -ForegroundColor Cyan
Write-Host "[QEMU] RAM: ${Memory} MiB | Build: $BuildMode" -ForegroundColor Cyan
if ($kernelFeatures) {
    Write-Host "[QEMU] Kernel features: $kernelFeatures" -ForegroundColor Cyan
}
if ($resolvedLinuxKernelPath) {
    Write-Host "[QEMU] Linux payload: bzImage=$resolvedLinuxKernelPath" -ForegroundColor Cyan
    Write-Host "[QEMU] Linux payload: initramfs=$resolvedLinuxInitramfsPath" -ForegroundColor Cyan
}
if ($HypervisorProbe -or $HypervisorSmoke -or $LinuxGuestSmoke) {
    Write-Host "[QEMU] Hypervisor backend request: $HypervisorBackend | host CPU: $hostCpuVendor | resolved: $resolvedHypervisorBackend" -ForegroundColor Cyan
}
if ($HypervisorProbe -or $HypervisorSmoke) {
    if ($resolvedHypervisorBackend -eq "SVM") {
        if ($HypervisorSmoke) {
            Write-Host "[QEMU] SVM 11.6E runs a synthetic NPT guest and expects CPUID, IOIO, NPF, HLT exits." -ForegroundColor Cyan
        } else {
            Write-Host "[QEMU] SVM probe is CPUID/capability read-only; EFER/VM_CR/VM_HSAVE_PA are not written." -ForegroundColor Cyan
        }
    } elseif ($HypervisorSmoke) {
        Write-Host "[QEMU] VMX smoke expects VMXON, CPUID, IO, EPT violation, HLT, VMXOFF." -ForegroundColor Cyan
    } else {
        Write-Host "[QEMU] Hypervisor probe checks the selected backend capabilities." -ForegroundColor Cyan
    }
}
if ($LinuxGuestSmoke) {
    if ($resolvedHypervisorBackend -eq "SVM") {
        Write-Host "[QEMU] SVM Linux guest smoke requires CPUID 0x8000000A.NRIPS and hardware acceleration." -ForegroundColor Cyan
        Write-Host "[QEMU] Without NRIPS, the kernel must report MissingCapability('nrips') before VMRUN." -ForegroundColor Cyan
    } else {
        Write-Host "[QEMU] Linux guest smoke targets headless early boot up to /init when a real bzImage/initramfs is linked." -ForegroundColor Cyan
        Write-Host "[QEMU] Without a real Linux payload, it must report PayloadMissing before VM-entry." -ForegroundColor Cyan
    }
    Write-Host "[QEMU] Linux guest smoke does not enable IOMMU, GPU, PCI passthrough, BAR mapping, or bus mastering." -ForegroundColor Cyan
    if ($LinuxGuestDebug) {
        Write-Host "[QEMU] Linux guest debug logs CPUID/MSR/PIO/unknown VM-exits verbosely." -ForegroundColor Cyan
    }
}
if ($StorageD1) {
    # The deterministic VRD1FS image rides a modern virtio-blk-pci device
    # behind an emulated VT-d - the run-phase4-virtio.sh storage matrix
    # (q35 + intel-iommu + iommu_platform=on) carried onto this launcher.
    if (-not $Kvm -and -not $Whpx) {
        Write-Host "[QEMU] NOTE: storage profile runs unaccelerated (TCG) - the D1/D3 markers may take a while." -ForegroundColor Yellow
    }
}
if ($PciProbe -or $GpuDiscovery -or $IommuSmoke -or $IommuProgram) {
    Write-Host "[QEMU] PCI/GPU probe mode is read-only: no PCI command writes; firmware command bits only observed" -ForegroundColor Cyan
}
if ($IommuSmoke) {
    Write-Host "[QEMU] IOMMU smoke is read-only: no TE, no DMA enable, no IOMMU control writes" -ForegroundColor Cyan
}
if ($IommuProgram) {
    Write-Host "[QEMU] IOMMU program mode keeps PCI DMA disabled: no PCI command writes, no bus mastering" -ForegroundColor Yellow
    if ($ConfirmIommuProgram) {
        Write-Host "[QEMU] Confirmed IOMMU programming: IOMMU control writes and TE attempt are allowed" -ForegroundColor Yellow
    } else {
        Write-Host "[QEMU] IOMMU program dry-run: TE will not be enabled without -ConfirmIommuProgram" -ForegroundColor Cyan
    }
}
if ($IntelIommu) {
    Write-Host "[QEMU] Intel IOMMU device requested (q35 implied)" -ForegroundColor Cyan
}
if ($MachineQ35 -or $IntelIommu) {
    Write-Host "[QEMU] Machine: q35" -ForegroundColor Cyan
}
if ($Kvm) {
    Write-Host "[QEMU] KVM acceleration enabled" -ForegroundColor Cyan
}
if ($CpuHost) {
    Write-Host "[QEMU] CPU model override: host" -ForegroundColor Cyan
}
if ($Whpx -and $WhpxBaseCpu) {
    Write-Host "[QEMU] WHPX CPU model override: base" -ForegroundColor Cyan
}
if ($GcpSerial) {
    Write-Host "[QEMU] GCP bridge: COM2 -> tcp:127.0.0.1:$GcpPort (server,nowait); drive with tools\gcp-bridge-drive.ps1 -Port $GcpPort" -ForegroundColor Cyan
}
Write-Host "[QEMU] Serial output below:" -ForegroundColor Cyan
Write-Host "----------------------------------------------------" -ForegroundColor DarkGray

$qemuArgs = @(
    "-m", "${Memory}M",
    "-serial", "stdio",
    "-no-reboot",
    "-no-shutdown"
)
if ($GcpSerial) {
    # Second -serial backend = physical COM2 (0x2F8) — the gcp-serial
    # bridge's wire. server=on,wait=off lets QEMU boot before the host
    # driver connects; the kernel retransmits HELLO while it waits.
    $qemuArgs += @(
        "-chardev", "socket,id=gcp1,host=127.0.0.1,port=$GcpPort,server=on,wait=off",
        "-serial", "chardev:gcp1"
    )
}
if ($MachineQ35 -or $IntelIommu) {
    $qemuArgs += @("-machine", "q35")
}
if ($IntelIommu) {
    $qemuArgs += @("-device", "intel-iommu")
}
if ($StorageD1) {
    # Storage profile: the deterministic VRD1FS image on a modern
    # virtio-blk-pci device behind emulated VT-d (q35 + intel-iommu +
    # iommu_platform=on - run-phase4-virtio.sh parity). Skip the machine
    # and IOMMU args when their switches already emitted them.
    $d1Disk = Join-Path $ProjectRoot "target\d1\storage-d1.img"
    if (-not (Test-Path $d1Disk)) {
        Write-Host "[ERROR] D1 storage image not found: $d1Disk" -ForegroundColor Red
        exit 1
    }
    if (-not $MachineQ35 -and -not $IntelIommu) {
        $qemuArgs += @("-machine", "q35")
    }
    if (-not $IntelIommu) {
        # dma-translation=on is what makes the device's DMA land behind the
        # emulated VT-d (run-phase4-virtio.sh storage matrix parity).
        $qemuArgs += @("-device", "intel-iommu,dma-translation=on")
    }
    $qemuArgs += @("-drive", "file=$d1Disk,if=none,id=testdrv,format=raw")
    $qemuArgs += @("-device", "virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on")
}
if ($IommuSmoke -or $IommuProgram) {
    $qemuArgs += @("-nic", "none")
}

# OVMF firmware - use split CODE+VARS if available, else combined BIOS
$ovmfCombined = Join-Path $ovmfDir "OVMF.fd"
if (Test-Path $ovmfCode) {
    $qemuArgs += @(
        "-drive", "if=pflash,format=raw,readonly=on,file=$ovmfCode",
        "-drive", "if=pflash,format=raw,file=$ovmfVars"
    )
} elseif (Test-Path $ovmfCombined) {
    $qemuArgs += @("-bios", $ovmfCombined)
} else {
    Write-Host "[ERROR] No OVMF firmware found!" -ForegroundColor Red
    exit 1
}

# ESP as FAT directory (QEMU can mount a directory as a FAT drive)
$qemuArgs += @(
    "-drive", "format=raw,file=fat:rw:$espDir"
)

# Display
if ($NoGraphic) {
    $qemuArgs += @("-display", "none")
}

# Debug options
if ($Debug) {
    $qemuArgs += @("-s", "-S")
    Write-Host "[QEMU] GDB server enabled - attach with: target remote :1234" -ForegroundColor Magenta
}

# Hardware Acceleration
if ($Kvm) {
    $qemuArgs += @("-accel", "kvm")
} elseif ($Whpx) {
    $qemuArgs += @("-accel", "whpx,kernel-irqchip=off")
}


# CPU features. Default remains conservative so scalar fallback is always tested.
if ($HypervisorProbe -or $HypervisorSmoke -or $LinuxGuestSmoke) {
    if ($resolvedHypervisorBackend -eq "SVM") {
        if ($CpuHost -or $Kvm) {
            $qemuArgs += @("-cpu", "host,+nx,+xsave,+svm,+npt,+nrip-save")
        } else {
            $qemuArgs += @("-cpu", "max,+nx,+xsave,+svm,+npt,+nrip-save")
        }
    } else {
        $hypervisorCpuModel = "max"
        if ($CpuHost -or $Kvm) {
            $hypervisorCpuModel = "host"
        } elseif ($Whpx -and $WhpxBaseCpu) {
            $hypervisorCpuModel = "base"
        }
        $qemuArgs += @("-cpu", "$hypervisorCpuModel,+nx,+xsave,+vmx,+vmx-true-ctls,+vmx-secondary-ctls,+vmx-ept,+vmx-page-walk-4,+vmx-eptad,+vmx-unrestricted-guest,+vmx-hlt-exit")
    }
} elseif ($Avx2) {
    $qemuArgs += @("-cpu", "max,+nx,+xsave,+avx,+avx2,+fma")
} elseif ($StorageD1) {
    # run-phase4-virtio.sh TCG parity: the validated storage matrix runs -cpu max.
    $qemuArgs += @("-cpu", "max,+nx")
} else {
    $qemuArgs += @("-cpu", "qemu64,+nx")
}
# WHPX choca frequentemente com o OVMF na injeção de interrupções SMP.
# Reduzimos para 1 núcleo se o WHPX estiver ativo para evitar o General Protection Fault.
if ($Whpx) {
    $qemuArgs += @("-smp", "1", "-D", "qemu.log", "-d", "int,cpu_reset")
} elseif ($StorageD1) {
    # The validated storage matrix runs a single vCPU (run-phase4-virtio.sh --smp 1).
    $qemuArgs += @("-smp", "1", "-D", "qemu.log", "-d", "int,cpu_reset")
} else {
    $qemuArgs += @("-smp", "4", "-D", "qemu.log", "-d", "int,cpu_reset")
}

# Run QEMU
Write-Host "[QEMU] Command: $(Join-QemuCommand $qemuExe $qemuArgs)" -ForegroundColor DarkGray
& $qemuExe $qemuArgs
