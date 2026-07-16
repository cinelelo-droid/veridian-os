[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$LogPath,

    [ValidateSet('Any', 'Match', 'CompatibleDifference', 'UnsafeMismatch', 'UnsupportedTopology')]
    [string]$ExpectedClassification = 'Any'
)

$ErrorActionPreference = 'Stop'
$resolved = (Resolve-Path -LiteralPath $LogPath -ErrorAction Stop).Path
$log = Get-Content -LiteralPath $resolved -Raw -ErrorAction Stop

$required = @(
    '[R02A] MADT parsed',
    '[R02A] BSP identified',
    '[R02A] CPU topology normalized',
    '[R02A] interrupt topology normalized',
    '[R02A] shadow comparison completed',
    '[R02A] all MADT topology tests passed'
)
$rejected = @(
    '#PF', '#UD', 'KERNEL PANIC', '[R02A] MADT malformed',
    '[R02A] topology rejected'
)

$missing = @($required | Where-Object { -not $log.Contains($_) })
$bad = @($rejected | Where-Object { $log.Contains($_) })
if ($ExpectedClassification -ne 'Any') {
    $expected = "classification=$ExpectedClassification"
    if (-not $log.Contains($expected)) {
        $missing += $expected
    }
}

if ($missing.Count -ne 0 -or $bad.Count -ne 0) {
    if ($missing.Count -ne 0) { Write-Error ('missing markers: ' + ($missing -join '; ')) }
    if ($bad.Count -ne 0) { Write-Error ('rejected markers: ' + ($bad -join '; ')) }
    exit 1
}

Write-Output "[R02A verifier] PASS $resolved"
