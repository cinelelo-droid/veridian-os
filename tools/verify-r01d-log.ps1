# VeridianOS R0.1D serial-log verifier.
#
# The normal boot proves successful acknowledged lifecycle paths.  The timeout
# boot is deliberately terminal and proves that a missing ACK does not permit
# reclamation.  Both logs are required for a complete R0.1D runtime result.
param(
    [Parameter(Mandatory = $true)]
    [string]$LogPath,

    [Parameter(Mandatory = $true)]
    [string]$TimeoutLog
)

$ErrorActionPreference = "Stop"

function Get-LogText {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "[R01D] missing serial log: $Path"
    }
    return Get-Content -LiteralPath $Path -Raw
}

function Require-Marker {
    param([string]$Text, [string]$Marker, [string]$Label)
    if (-not $Text.Contains($Marker)) {
        throw "[R01D] $Label is missing marker: $Marker"
    }
}

$normal = Get-LogText $LogPath
$timeout = Get-LogText $TimeoutLog

$normalMarkers = @(
    "[R01D] local shootdown passed",
    "[R01D] two-cpu acknowledged shootdown passed",
    "[R01D] stale translation eliminated",
    "[R01D] duplicate and stale acknowledgments contained",
    "[R01D] fixture reclaim occurred after acknowledged completion",
    "[R01D] concurrent requests serialized safely",
    "[R01D] all TLB acknowledgment tests passed"
)
foreach ($marker in $normalMarkers) {
    Require-Marker $normal $marker "normal boot"
}

if ($normal -match "KERNEL PANIC|#PF DEBUG|#UD|TLB.*failed|TimedOut") {
    throw "[R01D] normal boot contains a fault or unacknowledged shootdown"
}

Require-Marker $timeout "[R01D] timeout prevented unsafe reclamation" "timeout boot"
Require-Marker $timeout "[R01D] controlled timeout leaves reclamation forbidden; halting by contract" "timeout boot"
Require-Marker $timeout "KERNEL PANIC" "timeout boot"

Write-Host "[R01D] verifier passed: normal acknowledged lifecycle plus terminal no-reclaim timeout" -ForegroundColor Green
