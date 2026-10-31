[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$LogPath,

    [Parameter(Mandatory = $true)]
    [UInt64]$ExpectedMask,

    [Parameter(Mandatory = $true)]
    [ValidateSet('Match', 'CompatibleDifference')]
    [string]$ExpectedClassification
)

$ErrorActionPreference = 'Stop'
$resolved = (Resolve-Path -LiteralPath $LogPath -ErrorAction Stop).Path
$log = Get-Content -LiteralPath $resolved -Raw -ErrorAction Stop
$mask = ('0x{0:x}' -f $ExpectedMask)

$required = @(
    '[R02A1] OBSERVE_BEFORE_SMP pre-SMP topology observed',
    '[R02A1] AP startup stages captured',
    '[R02A1] AP startup barrier completed',
    '[R02A1] logical/APIC mapping validated=true',
    '[R02A1] stable online topology compared',
    '[R02A1] topology reconciliation passed',
    "selected_mask=$mask",
    "online_mask=$mask",
    "ready_mask=$mask",
    "classification=$ExpectedClassification"
)
$rejected = @(
    '#PF', '#UD', 'KERNEL PANIC', 'panic',
    '[R02A1] unexpected timeout',
    'classification=UnsafeMismatch',
    'classification=PendingBringup',
    'BSP unresolved', 'duplicate APIC ID'
)

$missing = @($required | Where-Object { -not $log.Contains($_) })
$bad = @($rejected | Where-Object { $log.Contains($_) })
if ($missing.Count -ne 0 -or $bad.Count -ne 0) {
    if ($missing.Count -ne 0) { Write-Error ('missing markers: ' + ($missing -join '; ')) }
    if ($bad.Count -ne 0) { Write-Error ('rejected markers: ' + ($bad -join '; ')) }
    exit 1
}

Write-Output "[R02A1 verifier] PASS $resolved"
