[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$LogPath
)

$resolved = (Resolve-Path -LiteralPath $LogPath -ErrorAction Stop).Path
$log = Get-Content -LiteralPath $resolved -Raw -ErrorAction Stop

$required = @(
    '[R01E] TCB mapping validated',
    '[R01E] TCB entered Ring 3',
    '[R01E] TCB payload completed',
    '[R01E] subsequent userland boot passed',
    '[R01E] base boot stabilization passed',
    '[llm_agent] Booting...',
    '[vision_agent] Booting...'
)
$rejected = @('#PF', '#UD', 'panic', 'timeout')

$missing = @($required | Where-Object { -not $log.Contains($_) })
$bad = @($rejected | Where-Object { $log -match [regex]::Escape($_) })
if ($missing.Count -ne 0 -or $bad.Count -ne 0) {
    if ($missing.Count -ne 0) { Write-Error ("missing markers: " + ($missing -join '; ')) }
    if ($bad.Count -ne 0) { Write-Error ("rejected markers: " + ($bad -join '; ')) }
    exit 1
}

Write-Output "[R01E verifier] PASS $resolved"
