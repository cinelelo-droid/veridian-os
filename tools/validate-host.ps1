#requires -Version 5.1
# Windows entry point for the canonical host/freestanding validation gate.

[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

function Fail {
    param([Parameter(Mandatory = $true)][string]$Message)

    [Console]::Error.WriteLine("validate-host.ps1: $Message")
    exit 1
}

function Find-GitBash {
    $gitCommand = Get-Command git.exe -CommandType Application -ErrorAction SilentlyContinue |
        Select-Object -First 1

    # Support standard and portable Git for Windows installations discoverable
    # through git.exe, without accidentally selecting WSL's bash.exe.
    if ($null -ne $gitCommand) {
        $directory = Split-Path -Parent $gitCommand.Source
        while (-not [string]::IsNullOrEmpty($directory)) {
            foreach ($relativePath in @('bin\bash.exe', 'usr\bin\bash.exe')) {
                $candidate = Join-Path $directory $relativePath
                if (Test-Path -LiteralPath $candidate -PathType Leaf) {
                    return $candidate
                }
            }

            $parent = Split-Path -Parent $directory
            if ($parent -eq $directory) {
                break
            }
            $directory = $parent
        }
    }

    $fallbackPaths = @()
    $installParents = @(
        [Environment]::GetFolderPath('ProgramFiles'),
        [Environment]::GetFolderPath('ProgramFilesX86')
    )
    if ($env:LOCALAPPDATA) {
        $installParents += Join-Path $env:LOCALAPPDATA 'Programs'
    }
    foreach ($installParent in $installParents) {
        if (-not [string]::IsNullOrWhiteSpace($installParent)) {
            $fallbackPaths += Join-Path $installParent 'Git\bin\bash.exe'
            $fallbackPaths += Join-Path $installParent 'Git\usr\bin\bash.exe'
        }
    }
    if ($env:USERPROFILE) {
        $fallbackPaths += Join-Path $env:USERPROFILE 'scoop\apps\git\current\bin\bash.exe'
    }

    foreach ($candidate in $fallbackPaths) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return $candidate
        }
    }

    return $null
}

$repoRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$bashScript = Join-Path $PSScriptRoot 'validate-host.sh'
if (-not (Test-Path -LiteralPath $bashScript -PathType Leaf)) {
    Fail "canonical gate script not found at '$bashScript'."
}
if (-not (Test-Path -LiteralPath (Join-Path $repoRoot 'Cargo.toml') -PathType Leaf)) {
    Fail "repository root could not be verified at '$repoRoot' (Cargo.toml is missing)."
}

$cargoCommand = Get-Command cargo.exe -CommandType Application -ErrorAction SilentlyContinue |
    Select-Object -First 1
if ($null -eq $cargoCommand) {
    Fail "cargo.exe was not found on PATH. Install Rust with rustup from https://rustup.rs/ (or 'winget install Rustlang.Rustup'), open a new PowerShell window, and verify 'cargo --version'."
}

$rustupCommand = Get-Command rustup.exe -CommandType Application -ErrorAction SilentlyContinue |
    Select-Object -First 1
if ($null -eq $rustupCommand) {
    Fail "rustup.exe was not found on PATH. Install or repair Rust with rustup from https://rustup.rs/ (or 'winget install Rustlang.Rustup'), open a new PowerShell window, and verify 'rustup --version'."
}

$gitBash = Find-GitBash
if ($null -eq $gitBash) {
    Fail "Git Bash was not found. Install Git for Windows from https://gitforwindows.org/ (or 'winget install --id Git.Git -e'), ensure git.exe is on PATH, and verify that Git\bin\bash.exe exists."
}

Write-Host "validate-host.ps1: repository root: $repoRoot"
Write-Host "validate-host.ps1: using Git Bash: $gitBash"

# Git Bash accepts forward-slash Windows paths. Pass the script as an argument,
# not interpolated shell text, so spaces and special characters remain literal.
$bashScriptForGit = $bashScript.Replace('\', '/')
Push-Location -LiteralPath $repoRoot
try {
    # Preserve the native gate status even when the caller uses PowerShell's
    # native-command error handling preferences.
    $PSNativeCommandUseErrorActionPreference = $false
    & $gitBash --noprofile --norc $bashScriptForGit
    $gateExitCode = $LASTEXITCODE
} catch {
    Fail "could not start Git Bash at '$gitBash': $($_.Exception.Message)"
} finally {
    Pop-Location
}

exit $gateExitCode
