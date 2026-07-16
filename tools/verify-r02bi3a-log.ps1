[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)] [string]$LogPath,
    [ValidateSet('Success', 'PreInitFallback', 'TerminalFailure')] [string]$Mode = 'Success',
    [ValidateRange(0, 3)] [int]$ExpectedAttempts = 3
)

$ErrorActionPreference = 'Stop'
$log = Get-Content -LiteralPath (Resolve-Path -LiteralPath $LogPath) -Raw
switch ($Mode) {
    'Success' {
        $required = @(
            '[R02BI3A] bootstrap clock selected',
            '[R02BI3A] clock frequency validated',
            '[R02BI3A] architectural deadline protocol passed'
        )
        if ($ExpectedAttempts -gt 0) {
            $required += @('[R02BI3A] INIT deadline honored', '[R02BI3A] SIPI deadline honored', '[R02BI3A] AP progress deadlines honored')
        }
        if ($log.Contains('KERNEL PANIC')) { throw 'unexpected kernel panic' }
    }
    'PreInitFallback' {
        $required = @('[R02BI3A] bootstrap clock unavailable', 'BSP-only before INIT')
        if ($log.Contains('[R02BI2] AP attempt published') -or $log.Contains('KERNEL PANIC') -or $log.Contains('[R02BI3A] architectural deadline protocol passed')) { throw 'pre-INIT fallback armed an AP, panicked, or reported deadline success' }
    }
    'TerminalFailure' {
        $required = @('[R02BI3A] bootstrap timeout classified', 'KERNEL PANIC')
        if ($log.Contains('[R02BI2] AP online acknowledged')) { throw 'terminal deadline fault reached Online' }
    }
}
$missing = @($required | Where-Object { -not $log.Contains($_) })
if ($missing.Count) { throw ('missing markers: ' + ($missing -join '; ')) }
if ($Mode -eq 'Success') {
    $online = [regex]::Matches($log, [regex]::Escape('[R02BI2] AP online acknowledged')).Count
    if ($online -ne $ExpectedAttempts) { throw "expected $ExpectedAttempts AP acknowledgments, saw $online" }
}
Write-Output "[R02BI3A verifier] PASS $Mode $LogPath"
