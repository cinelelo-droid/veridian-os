param(
    [Parameter(Mandatory = $true)]
    [string]$LogPath
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $LogPath)) {
    throw "R0.1C.2 QEMU log not found: $LogPath"
}

$required = @(
    '[R01C2] legitimate wakeup passed',
    '[R01C2] duplicate wakeup contained',
    '[R01C2] BSP to AP3 migration passed',
    '[R01C2] AP3 to BSP migration passed',
    '[R01C2] bidirectional contention passed',
    '[R01C2] timeout rollback passed',
    '[R01C2] all SMP ownership tests passed'
)

$missing = @(
    $required | Where-Object {
        -not (Select-String -LiteralPath $LogPath -SimpleMatch -Quiet -Pattern $_)
    }
)
if ($missing.Count -ne 0) {
    throw "R0.1C.2 missing mandatory marker(s): $($missing -join '; ')"
}

$faults = Select-String -LiteralPath $LogPath -Pattern '#PF|#UD|panic'
if ($faults) {
    throw "R0.1C.2 runtime fault: $($faults[0].Line)"
}

Write-Output '[R01C2] log verification passed'
