[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$LogPath,
    [switch]$TerminalFailure
)

$ErrorActionPreference = 'Stop'
$log = Get-Content -LiteralPath (Resolve-Path -LiteralPath $LogPath) -Raw
if ($TerminalFailure) {
    $required = @('[R02BI2]', 'KERNEL PANIC')
} else {
    $required = @(
        '[R02BI2] bootstrap payload validated',
        '[R02BI2] integral CR3 validated',
        '[R02BI2] AP identity and epoch validated',
        '[R02BI2] scheduler-ready published',
        '[R02BI2] AP online acknowledged',
        '[R02BI2] bootstrap slot protocol passed'
    )
}
$missing = @($required | Where-Object { -not $log.Contains($_) })
if ($missing.Count) { Write-Error ('missing markers: ' + ($missing -join '; ')); exit 1 }
if (-not $TerminalFailure -and $log.Contains('KERNEL PANIC')) { Write-Error 'unexpected kernel panic'; exit 1 }
Write-Output "[R02BI2 verifier] PASS $LogPath"
