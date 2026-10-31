[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$LogPath,
    [switch]$TerminalFailure,
    [ValidateRange(0, 3)]
    [int]$ExpectedAttempts = 3
)

$ErrorActionPreference = 'Stop'
$log = Get-Content -LiteralPath (Resolve-Path -LiteralPath $LogPath) -Raw
if ($TerminalFailure) {
    $required = @('[R02BI2]', 'KERNEL PANIC')
} else {
    $required = @('[R02BI2] bootstrap slot protocol passed')
    if ($ExpectedAttempts -gt 0) {
        $required += @(
            '[R02BI2] bootstrap payload validated',
            '[R02BI2] AP attempt published',
            '[R02BI2] integral CR3 validated',
            '[R02BI2] AP identity and epoch validated',
            '[R02BI2] scheduler-ready published',
            '[R02BI2] AP online acknowledged'
        )
    }
}
$missing = @($required | Where-Object { -not $log.Contains($_) })
if ($missing.Count) { Write-Error ('missing markers: ' + ($missing -join '; ')); exit 1 }
if (-not $TerminalFailure -and $log.Contains('KERNEL PANIC')) { Write-Error 'unexpected kernel panic'; exit 1 }
if (-not $TerminalFailure) {
    $published = [regex]::Matches($log, [regex]::Escape('[R02BI2] bootstrap payload validated')).Count
    $online = [regex]::Matches($log, [regex]::Escape('[R02BI2] AP online acknowledged')).Count
    if ($published -ne $ExpectedAttempts -or $online -ne $ExpectedAttempts) {
        Write-Error "expected $ExpectedAttempts serial attempts; observed published=$published online=$online"
        exit 1
    }
} else {
    if ($log.Contains('[R02BI2] AP online acknowledged')) { Write-Error 'terminal fault reached Online'; exit 1 }
}
Write-Output "[R02BI2 verifier] PASS $LogPath"
