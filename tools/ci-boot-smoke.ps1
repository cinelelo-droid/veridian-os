<#
.SYNOPSIS
    ci-boot-smoke.ps1 — Windows-native native-end-to-end boot gate (Lane 9).

.DESCRIPTION
    ONE reproducible entry point that a human or CI job can run on this host
    to get a defensible PASS/FAIL for the native end-to-end workflow:

        boot -> service domains alive -> shell prompt -> one command executed

    This is NOT a parallel harness. The authoritative ordered marker chain
    is READ AT RUNTIME out of tools/check-boot-smoke.sh (the proven Linux
    TCG gate) -- SMOKE_SPINE, SMOKE_SPINE_EXT, SMOKE_PRESENCE, PM_CHAIN,
    UART_MARKERS, PROBE_LS_MARKERS, PROBE_PS_MARKER, PROBE_PS_ROWS,
    PROBE_RUN_SPAWN_MARKER, PROBE_BOGUS_LINE, FORBIDDEN_PATTERNS. There is
    one marker list; this script and check-boot-smoke.sh cannot drift.
    If extraction yields an empty chain the run fails closed as
    HARNESS-FAIL (3), never a silent pass.

    Modes
      Boot             build -> assemble image -> boot headless QEMU with
                       COM1 on a localhost TCP chardev (bidirectional:
                       serial drains to a log file, commands inject back)
                       -> assert the ordered chain. (default)
      Assert           assert against an already-captured log. No build,
                       no QEMU, no network. This is the offline mode used
                       to prove the PASS and FAIL paths of the engine.
      Image            build -> assemble image -> print per-artifact and
                       combined sha256. No boot.
      Reproducibility  assemble the image twice and compare hashes.

    Phases asserted, in order (each leg keeps check-boot-smoke.sh's exact
    matching shape -- fragment-aware for `|`-joined markers, anchored
    sole-line regexes for console answers):

      P1 boot             SMOKE_SPINE[ PCI bdf, initramfs loaded ]
      P2 services         SMOKE_SPINE[ registry, vblk, vfs, console spawns ]
                          (+ SPINE_EXT / PM_CHAIN when unclaimed)
      P3 prompt           U3WIRE + `veridian> `, line-after P2
      P4 command          `ls` namespace header lines + `ps` door LIST
                          (claimed mode), line-after P3

    Exit codes (same as tools/check-boot-smoke.sh):
      0  PASS          all mode-appropriate markers, no forbidden line
      2  BOOT-FAIL     a marker missing / out of order / forbidden line /
                       QEMU died early / probes unanswered
      3  HARNESS-FAIL  build, tooling or environment error before evidence

.PARAMETER Mode
    Boot | Assert | Image | Reproducibility. Default Boot.

.PARAMETER Log
    Assert mode: the captured serial log to scan (required).
    Boot mode: where the serial log lands (default <run-dir>/serial.log).

.PARAMETER SkipBuild
    Boot/Image mode: reuse existing artifacts in target/. Records
    TREE/SKIP_BUILD in the sidecar so a dirty or skipped run cannot
    overclaim what actually ran.

.PARAMETER Qemu
    Path to qemu-system-x86_64.exe. Default: PATH, then
    C:\Program Files\qemu\. Never downloaded.

.PARAMETER OvmfCode / OvmfVars
    pflash pair. Default: the QEMU-bundled
    share\edk2-x86_64-code.fd / share\edk2-i386-vars.fd next to the QEMU
    binary. Never downloaded -- a missing pair is HARNESS-FAIL, not a
    network fetch.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\ci-boot-smoke.ps1 -Mode Assert -Log kernel\logs\g8\timeout-bound\serial.log

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\ci-boot-smoke.ps1 -Mode Boot -TimeoutSec 1500

.NOTES
    TCG only. No KVM, no hardware claims. Requires the pinned toolchain
    from rust-toolchain.toml; acquire the shared cargo/QEMU locks this
    script manages (see -NoLock to opt out for Assert mode only).
#>
[CmdletBinding()]
param(
    [ValidateSet('Boot', 'Assert', 'Image', 'Reproducibility')]
    [string]$Mode = 'Boot',

    [string]$Log = '',

    [switch]$SkipBuild,
    [switch]$AllowStale,
    [bool]$RequireSec02Signature = $true,
    [switch]$SkipSec02Signature,
    [switch]$WithAssistant,
    [switch]$Keep,
    [switch]$ShowCommand,

    [string]$RunRoot = '',
    [string]$RepoRoot = '',
    [string]$MarkerSource = '',
    [string]$Qemu = '',
    [string]$OvmfCode = '',
    [string]$OvmfVars = '',
    [string]$Echo = '',

    [int]$Memory = 256,
    [int]$TimeoutSec = 900,
    [int]$ProbeTimeoutSec = 300,
    [int]$SilenceTimeoutSec = 120,

    [string]$KernelFeatures = 'r02b-i1-logical-topology,pci-program,iommu-program-confirm',
    [string]$InitFeatures = '',

    [switch]$NoLock
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0

# SEC-02 is required by default for the canonical profile: the observation
# exists, so it is a gate rather than a manual classification. Opt out with
# -SkipSec02Signature (CLI) or -RequireSec02Signature $false (programmatic).
$Script:RequireSec02 = $RequireSec02Signature -and -not $SkipSec02Signature

$EXIT_PASS = 0
$EXIT_BOOT_FAIL = 2
$EXIT_HARNESS_FAIL = 3

$ScriptDir = Split-Path -Parent $PSCommandPath

# -RepoRoot retargets every build, stage and marker read at ANOTHER
# worktree: "boot my tree with your gate" is how a lane gets unblocked
# without copying this harness into its branch. Default is the tree this
# script lives in.
if ($RepoRoot) {
    if (-not (Test-Path -LiteralPath $RepoRoot)) {
        Write-Host "[ci-boot-smoke] HARNESS-FAIL: -RepoRoot not found: $RepoRoot"
        exit $EXIT_HARNESS_FAIL
    }
    $ProjectRoot = (Resolve-Path -LiteralPath $RepoRoot).Path
} else {
    $ProjectRoot = Split-Path -Parent $ScriptDir
}

# The marker chain comes from the TARGET tree by default, so a lane is
# judged against the expectations its own branch declares. When reviewing
# somebody else's tree, pin -MarkerSource at a known-good spec so their
# edit to check-boot-smoke.sh cannot weaken the review.
$MarkerSource = if ($MarkerSource) {
    if (-not (Test-Path -LiteralPath $MarkerSource)) {
        Write-Host "[ci-boot-smoke] HARNESS-FAIL: -MarkerSource not found: $MarkerSource"
        exit $EXIT_HARNESS_FAIL
    }
    (Resolve-Path -LiteralPath $MarkerSource).Path
} else {
    Join-Path $ProjectRoot 'tools/check-boot-smoke.sh'
}

# Shared-resource locks (12 vCPU / 16 GB over 9 lanes). Same protocol as
# the shell lanes: mkdir is atomic, poll every 15 s, always release.
$LockBuild = '/c/Users/leo1l/Haze/repos/veridian-wt/.lck-build'
$LockQemu = '/c/Users/leo1l/Haze/repos/veridian-wt/.lck-qemu'
$Script:AcquiredLocks = New-Object System.Collections.ArrayList
$Script:Sidecar = ''

function Say([string]$msg) { Write-Host "[ci-boot-smoke] $msg" }

function Exit-Harness([string]$msg) {
    Say "HARNESS-FAIL: $msg"
    if ($Script:Sidecar) {
        Add-Content -LiteralPath $Script:Sidecar -Value "harness_fail=$msg"
        Add-Content -LiteralPath $Script:Sidecar -Value 'VERDICT: HARNESS-FAIL'
    }
    Release-AllLocks
    exit $EXIT_HARNESS_FAIL
}

function ConvertTo-BashPath([string]$p) {
    # C:\foo\bar -> /c/foo/bar for the MSYS mkdir/rmdir helpers
    if ($p -match '^([A-Za-z]):(.*)$') {
        $drive = $Matches[1].ToLowerInvariant()
        $rest = $Matches[2] -replace '\\', '/'
        return "/$drive$rest"
    }
    return $p
}

function Enter-SharedLock([string]$lockPath, [string]$what) {
    if ($NoLock) { Say "lock skipped (-NoLock) for $what"; return }
    $bashPath = ConvertTo-BashPath $lockPath
    $waited = 0
    while ($true) {
        & bash -c "mkdir '$bashPath' 2>/dev/null"
        if ($LASTEXITCODE -eq 0) {
            [void]$Script:AcquiredLocks.Add($bashPath)
            Say "acquired $what lock ($bashPath) after ${waited}s"
            return
        }
        if ($waited % 60 -eq 0) { Say "waiting for $what lock ($bashPath) ... ${waited}s" }
        Start-Sleep -Seconds 15
        $waited += 15
        if ($waited -gt 3600) { Exit-Harness "timed out waiting for $what lock $bashPath" }
    }
}

function Release-AllLocks {
    foreach ($l in $Script:AcquiredLocks) {
        & bash -c "rmdir '$l' 2>/dev/null" | Out-Null
    }
    $Script:AcquiredLocks.Clear()
}

function Resolve-Qemu([string]$explicit) {
    if ($explicit) {
        if (-not (Test-Path -LiteralPath $explicit)) { Exit-Harness "qemu binary not found: $explicit" }
        return (Resolve-Path -LiteralPath $explicit).Path
    }
    $cmd = Get-Command qemu-system-x86_64.exe -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $cmd = Get-Command qemu-system-x86_64 -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    foreach ($cand in @(
            'C:\Program Files\qemu\qemu-system-x86_64.exe',
            'C:\Program Files (x86)\qemu\qemu-system-x86_64.exe')) {
        if (Test-Path -LiteralPath $cand) { return $cand }
    }
    Exit-Harness 'qemu-system-x86_64.exe not found (pass -Qemu <path>; nothing is downloaded)'
}

function Resolve-Objcopy {
    $cmd = Get-Command llvm-objcopy -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $cmd = Get-Command rust-objcopy -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    # rustup llvm-tools-preview ships llvm-objcopy next to rust-lld
    $roots = @()
    if ($env:RUSTUP_HOME) { $roots += $env:RUSTUP_HOME }
    if ($env:USERPROFILE) { $roots += (Join-Path $env:USERPROFILE '.rustup') }
    foreach ($root in $roots) {
        $tc = Join-Path $root 'toolchains'
        if (-not (Test-Path -LiteralPath $tc)) { continue }
        $hit = Get-ChildItem -LiteralPath $tc -Directory |
            ForEach-Object { Join-Path $_.FullName 'lib/rustlib/x86_64-pc-windows-msvc/bin/llvm-objcopy.exe' } |
            Where-Object { Test-Path -LiteralPath $_ } |
            Select-Object -First 1
        if ($hit) { return $hit }
    }
    Exit-Harness 'llvm-objcopy/objcopy not found (rustup component llvm-tools-preview provides it)'
}

function Resolve-Ovmf([string]$qemuExe, [string]$code, [string]$vars) {
    if (-not $code) {
        $share = Join-Path (Split-Path -Parent $qemuExe) 'share'
        foreach ($name in @('edk2-x86_64-code.fd', 'OVMF_CODE.fd', 'edk2-i386-code.fd')) {
            $p = Join-Path $share $name
            if (Test-Path -LiteralPath $p) { $code = $p; break }
        }
    }
    if (-not $vars) {
        $share = Join-Path (Split-Path -Parent $qemuExe) 'share'
        foreach ($name in @('edk2-i386-vars.fd', 'OVMF_VARS.fd')) {
            $p = Join-Path $share $name
            if (Test-Path -LiteralPath $p) { $vars = $p; break }
        }
    }
    if (-not $code -or -not (Test-Path -LiteralPath $code)) {
        Exit-Harness "OVMF code fd not found (looked next to $qemuExe; pass -OvmfCode; nothing is downloaded)"
    }
    if (-not $vars -or -not (Test-Path -LiteralPath $vars)) {
        Exit-Harness "OVMF vars fd not found (pass -OvmfVars; nothing is downloaded)"
    }
    return @{ Code = (Resolve-Path -LiteralPath $code).Path; Vars = (Resolve-Path -LiteralPath $vars).Path }
}

# ---------------------------------------------------------------------
# Marker extraction: tools/check-boot-smoke.sh is the single source of
# truth. Parse the bash arrays/scalars out of it -- never re-type a
# marker here, so the two gates cannot drift.
# ---------------------------------------------------------------------

function Get-BashArray([string]$text, [string]$name) {
    $n = [regex]::Escape($name)
    # Two legal bash forms in check-boot-smoke.sh:
    #   PROBE_LS_MARKERS=("vfs:" "tmpfs:")        <- all on one line
    #   SMOKE_SPINE=(                             <- one item per line
    #       "a"
    #       "b"
    #   )
    # The one-line form MUST be tried first: the multi-line regex would
    # otherwise run past it and capture the NEXT array's closing paren,
    # silently aliasing PROBE_LS_MARKERS to PROBE_PS_ROWS.
    $m = [regex]::Match($text, "(?m)^$n=\((?<body>[^)
]*)\)\s*$")
    if (-not $m.Success) {
        $m = [regex]::Match($text, "(?m)^$n=\((?<body>[\s\S]*?)^\)\s*$")
    }
    if (-not $m.Success) { return @() }
    $items = New-Object System.Collections.ArrayList
    foreach ($raw in ($m.Groups['body'].Value -split "`n")) {
        $line = $raw.Trim()
        if (-not $line) { continue }
        if ($line.StartsWith('#')) { continue }
        foreach ($q in [regex]::Matches($line, '"([^"]*)"')) {
            [void]$items.Add($q.Groups[1].Value)
        }
    }
    return $items.ToArray()
}

function Get-BashScalar([string]$text, [string]$name) {
    $m = [regex]::Match($text, "(?m)^$([regex]::Escape($name))=`"([^`"]*)`"")
    if ($m.Success) { return $m.Groups[1].Value }
    return ''
}

function Get-MarkerSpec([string]$path) {
    if (-not (Test-Path -LiteralPath $path)) {
        Exit-Harness "marker source missing: $path"
    }
    $text = Get-Content -LiteralPath $path -Raw
    $spec = [ordered]@{
        Spine        = Get-BashArray $text 'SMOKE_SPINE'
        SpineExt     = Get-BashArray $text 'SMOKE_SPINE_EXT'
        PmChain      = Get-BashArray $text 'PM_CHAIN'
        Presence     = Get-BashArray $text 'SMOKE_PRESENCE'
        UartMarkers  = Get-BashArray $text 'UART_MARKERS'
        LsMarkers    = Get-BashArray $text 'PROBE_LS_MARKERS'
        PsRows       = Get-BashArray $text 'PROBE_PS_ROWS'
        Forbidden    = Get-BashArray $text 'FORBIDDEN_PATTERNS'
        PsDoorMarker = Get-BashScalar $text 'PROBE_PS_MARKER'
        RunSpawn     = Get-BashScalar $text 'PROBE_RUN_SPAWN_MARKER'
        BogusLine    = Get-BashScalar $text 'PROBE_BOGUS_LINE'
        # Probe command bytes: the Boot mode injects exactly what the
        # shell gate injects, so the legs assert the same verbs.
        RunCmd       = Get-BashScalar $text 'PROBE_RUN_CMD'
        BogusCmd     = Get-BashScalar $text 'PROBE_BOGUS_CMD'
    }
    # Fail closed: an empty chain means the parser broke, not that the
    # boot passed vacuously.
    foreach ($k in @('Spine', 'UartMarkers', 'LsMarkers', 'PsRows', 'Forbidden', 'Presence', 'PmChain')) {
        if (-not $spec[$k] -or $spec[$k].Count -eq 0) {
            Exit-Harness "marker extraction produced an empty '$k' from $path (refusing to gate on nothing)"
        }
    }
    foreach ($k in @('PsDoorMarker', 'RunSpawn', 'BogusLine')) {
        if (-not $spec[$k]) {
            Exit-Harness "marker extraction produced an empty '$k' from $path"
        }
    }
    return $spec
}

# ---------------------------------------------------------------------
# KNOWN-RED: defects this gate EXPECTS to observe on the current tree.
#
# A known-red entry CLASSIFIES a failure. It never tolerates one: the
# verdict stays BOOT-FAIL and the exit code stays 2. The point is that a
# reviewer can tell "tracked defect, still red" apart from "the harness or
# the tree broke in a new way" -- a red you can triage beats a red you
# have to re-diagnose every run.
#
# Matching is deliberately narrow. The forbidden line must match AND every
# RequiresLines fragment must appear together on one line. A different
# forbidden line, or the same line without its diagnostic companion, is
# NOT known-red: it stays an unclassified failure. Retire an entry by
# deleting it once the owning lane lands the fix -- do not widen it.
# ---------------------------------------------------------------------
$KnownRedTable = @(
    @{
        Id            = 'REG-REPLY-FAILURE'
        Owner         = 'registry'
        ForbiddenLine = '[REG] reply-failure tolerated: FAIL'
        RequiresLines = @('[REG] diag probe=1 start=0 timed_out=0', 'spins=2000001', 'post=1')
        Expected      = '[REG] reply-failure tolerated: PASS (SMOKE_PRESENCE)'
        Observed      = 'intermittent: FAIL in 5 of 7 prompt-reaching captures (runs 180906, 182808, 183743, 102935, 20261204-180834); PASS in 082916 and 095325'
        Why           = 'The registry reply-failure tolerance self-check reports FAIL, and registry lookups then answer "Returning error status! Words: UNKNOWN". Service registration still completes, so P1-P4 can all pass behind it.'
        Added         = '2026-12-03'
    }
)

function Find-KnownRedById([string]$id) {
    foreach ($kr in $KnownRedTable) {
        if ($kr.Id -eq $id) { return $kr }
    }
    return $null
}

# A value-cell failure earns its known-red classification only when the
# entry's diagnostic companions are ALSO on the wire. Without this, the
# value class would become a blanket excuse for any S10=FAIL line -- the
# exact widening the narrow matching exists to prevent. The orphan case
# (S10 FAIL without its diag line) therefore still fails unclassified.
function Find-KnownRedByIdWithCompanion($lines, [string]$id) {
    $kr = Find-KnownRedById $id
    if (-not $kr) { return $null }
    foreach ($l in $lines) {
        $all = $true
        foreach ($frag in $kr.RequiresLines) {
            if ($l.IndexOf($frag, [StringComparison]::Ordinal) -lt 0) { $all = $false; break }
        }
        if ($all) { return $kr }
    }
    return $null
}

function Find-KnownRed($lines, $hit) {
    foreach ($kr in $KnownRedTable) {
        if ($hit.Text.IndexOf($kr.ForbiddenLine, [StringComparison]::Ordinal) -lt 0) { continue }
        $companion = $false
        foreach ($l in $lines) {
            $all = $true
            foreach ($frag in $kr.RequiresLines) {
                if ($l.IndexOf($frag, [StringComparison]::Ordinal) -lt 0) { $all = $false; break }
            }
            if ($all) { $companion = $true; break }
        }
        if ($companion) { return $kr }
    }
    return $null
}

# ---------------------------------------------------------------------
# Assertion engine
# ---------------------------------------------------------------------

function Read-SerialLog([string]$path) {
    if (-not (Test-Path -LiteralPath $path)) { Exit-Harness "log not found: $path" }
    $bytes = [System.IO.File]::ReadAllBytes($path)
    # Latin-1: 1 byte -> 1 char, nothing dropped or substituted. The
    # wire is ASCII with CR; this keeps it byte-honest.
    $text = [System.Text.Encoding]::GetEncoding(28591).GetString($bytes)
    $lines = $text -split "`n"
    for ($i = 0; $i -lt $lines.Length; $i++) { $lines[$i] = $lines[$i].TrimEnd("`r") }
    return @{ Bytes = $bytes.Length; Lines = $lines; Text = $text }
}

# Fragment-aware span: each `|`-joined fragment is one atomic print()
# call; require non-decreasing line numbers (1-based), exactly like
# check-boot-smoke.sh's marker_span.
function Find-MarkerSpan($lines, [string]$marker, [int]$minLine) {
    $frags = $marker.Split('|')
    $prev = $minLine
    $first = 0
    $last = 0
    foreach ($frag in $frags) {
        $found = 0
        for ($i = $prev - 1; $i -lt $lines.Count; $i++) {
            if ($lines[$i].IndexOf($frag, [StringComparison]::Ordinal) -ge 0) { $found = $i + 1; break }
        }
        if ($found -eq 0) { return $null }
        if ($first -eq 0) { $first = $found }
        $last = $found
        $prev = $found
    }
    return @{ First = $first; Last = $last }
}

function Get-ExceptionHit($lines, $spec) {
    $bp = 0
    $hit = $null
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i].IndexOf('[EXCEPTION]', [StringComparison]::Ordinal) -ge 0) {
            if ($lines[$i].IndexOf('[EXCEPTION] #BP', [StringComparison]::Ordinal) -ge 0) {
                $bp++
                if ($bp -gt 1 -and -not $hit) { $hit = @{ Line = $i + 1; Text = $lines[$i] } }
            } elseif (-not $hit) {
                $hit = @{ Line = $i + 1; Text = $lines[$i] }
            }
        }
    }
    return $hit
}

$SeverityTokens = @('FAIL')

# Diagnostics the gate expects to see carrying an enumerated VALUE. The
# presence list in check-boot-smoke.sh spells S10 as the literal healthy
# form ("...: PASS"); here it is upgraded to a value class so a FAIL value
# is judged explicitly instead of tripping the forbidden scan.
$ValueCells = @(
    @{
        Id             = 'S10-REG-REPLY-FAILURE-TOLERANCE'
        Owner          = 'registry'
        PresenceMatch  = '^\[REG\] reply-failure tolerated:'
        LineMatch      = '^\[REG\] reply-failure tolerated: (?<value>PASS|FAIL|SKIP)\s*$'
        Shape          = '[REG] reply-failure tolerated: (PASS|FAIL|SKIP)'
        HealthyValues  = @('PASS')
        KnownRedOnFail = 'REG-REPLY-FAILURE'
        Why            = 'The registry self-check reports whether a failed reply is tolerated. FAIL is the tracked regression; SKIP means the probe did not run.'
    }
)

# Members the manifest declares optional. A loader denial naming one of
# these is tolerated on the canonical profile (the member is meant to be
# absent) and forbidden when the profile asks for it. Populated in
# Invoke-Main from manifest/userland.toml; the fallback keeps Assert mode
# usable without a manifest.
$OptionalMembers = @('assistant')

function Get-OptionalMemberNames([string]$manifestPath) {
    $names = New-Object System.Collections.ArrayList
    if (-not (Test-Path -LiteralPath $manifestPath)) { return , @('assistant') }
    $text = Get-Content -LiteralPath $manifestPath -Raw
    foreach ($block in [regex]::Matches($text, '(?ms)^\[\[member\]\](.*?)(?=^\[\[|\z)')) {
        $b = $block.Groups[1].Value
        if ($b -notmatch '(?m)^\s*optional\s*=\s*"yes"') { continue }
        $m = [regex]::Match($b, '(?m)^\s*name\s*=\s*"([^"]+)"')
        if ($m.Success) { [void]$names.Add($m.Groups[1].Value) }
    }
    if ($names.Count -eq 0) { return , @('assistant') }
    return , $names.ToArray()
}

function Find-ValueCellForLine([string]$line) {
    foreach ($vc in $ValueCells) {
        if ($line -match $vc.LineMatch) { return $vc }
    }
    return $null
}

function Test-ValueCell($lines, $vc) {
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $m = [regex]::Match($lines[$i], $vc.LineMatch)
        if ($m.Success) {
            $val = $m.Groups['value'].Value
            return @{
                Found   = $true
                Line    = $i + 1
                Value   = $val
                Healthy = ($vc.HealthyValues -contains $val)
                Detail  = "value=$val at line $($i + 1)"
            }
        }
    }
    return @{ Found = $false; Line = 0; Value = ''; Healthy = $false; Detail = "no line matching $($vc.Shape)" }
}

function Get-ForbiddenHit($lines, $spec) {
    $denialTokens = @('spawn denied', 'spawn deferred')
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $l = $lines[$i]

        # 1. Optional-member denials: profile-scoped and subject-scoped.
        $isDenial = $false
        foreach ($d in $denialTokens) {
            if ($l.IndexOf($d, [StringComparison]::Ordinal) -ge 0) { $isDenial = $true }
        }
        if ($isDenial) {
            $namesOptional = $false
            foreach ($om in $OptionalMembers) {
                if ($l.IndexOf($om, [StringComparison]::Ordinal) -ge 0) { $namesOptional = $true }
            }
            if ($namesOptional -and -not $WithAssistant) { continue }
            $why = if ($namesOptional) { 'spawn denied (optional member requested but denied)' } else { 'spawn denied' }
            return @{ Line = $i + 1; Text = $l; Pattern = $why }
        }

        # 2. Hard wedge tokens.
        foreach ($pat in $spec.Forbidden) {
            if ($SeverityTokens -contains $pat) { continue }
            if ($denialTokens -contains $pat) { continue }
            if ($l.IndexOf($pat, [StringComparison]::Ordinal) -ge 0) {
                return @{ Line = $i + 1; Text = $l; Pattern = $pat }
            }
        }

        # 3. Severity tokens: a failure unless a declared value cell owns
        #    the line. An UNDECLARED FAIL line stays a hard failure, which
        #    is what keeps "[D3] FAIL reason=..." refused.
        foreach ($tok in $SeverityTokens) {
            if ($l.IndexOf($tok, [StringComparison]::Ordinal) -lt 0) { continue }
            if (Find-ValueCellForLine $l) { continue }
            return @{ Line = $i + 1; Text = $l; Pattern = "$tok (undeclared severity line)" }
        }
    }
    return Get-ExceptionHit $lines $spec
}

function Test-LsHeaders($lines, $spec) {
    $spans = @{}
    foreach ($m in $spec.LsMarkers) {
        $re = '^' + [regex]::Escape($m) + '\s*$'
        $found = 0
        for ($i = 0; $i -lt $lines.Count; $i++) {
            if ($lines[$i] -match $re) { $found = $i + 1; break }
        }
        $spans[$m] = $found
    }
    return $spans
}

function Test-PsRows($lines, $spec) {
    $spans = @{}
    foreach ($n in $spec.PsRows) {
        $re = '^\s*pid \d+ live ' + [regex]::Escape($n) + '\s*$'
        $found = 0
        for ($i = 0; $i -lt $lines.Count; $i++) {
            if ($lines[$i] -match $re) { $found = $i + 1; break }
        }
        $spans[$n] = $found
    }
    return $spans
}

function Get-SpawnedByePids($lines, $spec) {
    # `spawned bye pid=N state=live` — the ACK tail write binds the leg.
    $pids = New-Object System.Collections.ArrayList
    $re = 'spawned bye pid=(\d+) state=live\s*$'
    foreach ($l in $lines) {
        $m = [regex]::Match($l, $re)
        if ($m.Success) { [void]$pids.Add([int]$m.Groups[1].Value) }
    }
    return $pids.ToArray()
}

function Test-RunExit($lines, $spec) {
    $pids = Get-SpawnedByePids $lines $spec
    foreach ($p in $pids) {
        $re = 'wait pid=' + $p + ' exited code=7\s*$'
        for ($i = 0; $i -lt $lines.Count; $i++) {
            if ($lines[$i] -match $re) { return @{ Line = $i + 1; Pid = $p } }
        }
    }
    return $null
}

function Test-BogusLine($lines, $spec) {
    $re = [regex]::Escape($spec.BogusLine) + '\s*$'
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match $re) { return @{ Line = $i + 1 } }
    }
    return $null
}

# ---------------------------------------------------------------------
# SEC-02 signature (F-L7-SEC02-1)
#
# Asserted shape: a `declared-window` checkmark line exists on the wire, and
# the nearest preceding `[SYSCALL] SYS_RETYPE` line carries
# `refusal-gate F-L7-SEC02-1`. The retype must be the one that precedes the
# window marker -- an unrelated later retype cannot satisfy it.
#
# This is PROVISIONAL until a real classifying boot emits the lines: the
# exact field ordering is Lane 8's to land. It is therefore opt-in
# (-RequireSec02Signature) and its state is always reported, so an artifact
# never implies the signature was checked when it was not.
#
# The log is decoded Latin-1 (1 byte -> 1 char), so a UTF-8 checkmark
# arrives as three characters. Both spellings are accepted rather than
# assuming which one Lane 8 writes.
# ---------------------------------------------------------------------
$Sec02Token = 'refusal-gate F-L7-SEC02-1'
$Sec02CheckChars = @(
    ([string][char]0x2713)                                          # U+2713 if it lands decoded
    ([string][char]0xE2 + [string][char]0x9C + [string][char]0x93)  # UTF-8 E2 9C 93 read as Latin-1
)

function Test-FindCheckLine([string]$line) {
    foreach ($c in $Sec02CheckChars) {
        if ($line.IndexOf($c, [StringComparison]::Ordinal) -ge 0) { return $true }
    }
    return $false
}

# Two legs, both required:
#   armed   -- a line carrying the token AND 'armed'
#   refusal -- a [SYSCALL] SYS_RETYPE line carrying the token, immediately
#              preceding a check-mark line (the declared-window verdict)
function Test-Sec02Signature($lines) {
    $armedLine = 0
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $l = $lines[$i]
        if ($l.IndexOf($Sec02Token, [StringComparison]::Ordinal) -lt 0) { continue }
        if ($l.IndexOf('armed', [StringComparison]::Ordinal) -ge 0) { $armedLine = $i + 1; break }
    }

    $refusalLine = 0
    $checkLine = 0
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if (-not (Test-FindCheckLine $lines[$i])) { continue }
        for ($j = $i - 1; $j -ge 0; $j--) {
            if ($lines[$j].IndexOf('[SYSCALL] SYS_RETYPE', [StringComparison]::Ordinal) -lt 0) { continue }
            if ($lines[$j].IndexOf($Sec02Token, [StringComparison]::Ordinal) -ge 0) {
                $refusalLine = $j + 1
                $checkLine = $i + 1
            }
            break
        }
        if ($refusalLine -gt 0) { break }
    }

    $hasToken = $false
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i].IndexOf($Sec02Token, [StringComparison]::Ordinal) -ge 0) { $hasToken = $true; break }
    }

    $missing = New-Object System.Collections.ArrayList
    if ($armedLine -eq 0) { [void]$missing.Add('no "refusal-gate F-L7-SEC02-1 ... armed" line') }
    if ($refusalLine -eq 0) { [void]$missing.Add('no [SYSCALL] SYS_RETYPE carrying the token immediately before a check-mark verdict line') }

    return @{
        State       = if ($missing.Count -eq 0) { 'found' } else { 'missing' }
        ArmedLine   = $armedLine
        RefusalLine = $refusalLine
        CheckLine   = $checkLine
        HasToken    = $hasToken
        Detail      = if ($missing.Count -eq 0) {
            "armed at line $armedLine, refusal at line $refusalLine, verdict at line $checkLine"
        } elseif (-not $hasToken) {
            "token absent from the whole wire (this tree predates the SEC-02 change?)"
        } else {
            ($missing -join '; ')
        }
    }
}

function Test-PsDoorMarker($lines, $spec) {
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i].IndexOf($spec.PsDoorMarker, [StringComparison]::Ordinal) -ge 0) { return @{ Line = $i + 1 } }
    }
    return $null
}

<#
Invoke-Assertion — the whole PASS/FAIL decision for one captured log.
Returns @{ Verdict; Mode; Checks; FirstFailure; LogBytes; LogSha256 }.
#>
function Invoke-Assertion([string]$logPath, $spec) {
    $log = Read-SerialLog $logPath
    $lines = $log.Lines

    $claimed = $false
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i].IndexOf('[uart] claimed by', [StringComparison]::Ordinal) -ge 0) { $claimed = $true; break }
    }
    $modeName = if ($claimed) { 'claimed' } else { 'unclaimed' }

    $checks = New-Object System.Collections.ArrayList
    $prevLine = 0
    $firstFailure = $null

    function Add-Check([string]$phase, [string]$id, [bool]$ok, [int]$line, [string]$detail, [string]$krTag = '') {
        [void]$checks.Add([pscustomobject]@{
                Phase = $phase; Id = $id; Ok = $ok; Line = $line; Detail = $detail; KnownRed = $krTag
            })
        return $ok
    }

    # --- P1/P2: the ordered init/service spine -----------------------
    $spineCount = $spec.Spine.Count
    for ($k = 0; $k -lt $spineCount; $k++) {
        $marker = $spec.Spine[$k]
        $phase = if ($marker.Contains('[PCI]') -or $marker.Contains('[init]')) { 'P1-boot' } else { 'P2-services' }
        $span = Find-MarkerSpan $lines $marker ($prevLine + 1)
        if (-not $span) {
            $outOfOrder = $null
            if ($prevLine -gt 0) { $outOfOrder = Find-MarkerSpan $lines $marker 1 }
            if ($outOfOrder) {
                [void](Add-Check $phase $marker $false $outOfOrder.First "out of order (line $($outOfOrder.First) <= $prevLine)")
            } else {
                [void](Add-Check $phase $marker $false 0 'missing')
            }
            if (-not $firstFailure) { $firstFailure = "P1/P2 spine marker missing or out of order: $($marker.Replace('|',''))" }
        } else {
            [void](Add-Check $phase $marker $true $span.First '')
            $prevLine = $span.First
        }
    }
    $spineLastLine = $prevLine

    if ($claimed) {
        # --- P3: prompt on the UART-direct path -----------------------
        foreach ($m in $spec.UartMarkers) {
            $span = Find-MarkerSpan $lines $m 1
            if (-not $span) {
                [void](Add-Check 'P3-prompt' $m $false 0 'missing')
                if (-not $firstFailure) { $firstFailure = "P3 prompt marker missing: $m" }
            } elseif ($spineLastLine -gt 0 -and $span.First -le $spineLastLine) {
                [void](Add-Check 'P3-prompt' $m $false $span.First "before services (line $($span.First) <= $spineLastLine)")
                if (-not $firstFailure) { $firstFailure = "P3 prompt marker precedes the service spine: $m" }
            } else {
                [void](Add-Check 'P3-prompt' $m $true $span.First '')
            }
        }
        $promptLine = 0
        foreach ($m in $spec.UartMarkers) {
            $span = Find-MarkerSpan $lines $m 1
            if ($span) { $promptLine = $span.First }
        }

        # --- P4: one command executed ---------------------------------
        $lsSpans = Test-LsHeaders $lines $spec
        foreach ($m in $spec.LsMarkers) {
            $l = $lsSpans[$m]
            if ($l -eq 0) {
                [void](Add-Check 'P4-command' "ls header '$m'" $false 0 'missing (anchored sole line)')
                if (-not $firstFailure) { $firstFailure = "P4 command leg 'ls' missing namespace header line: $m" }
            } elseif ($promptLine -gt 0 -and $l -le $promptLine) {
                [void](Add-Check 'P4-command' "ls header '$m'" $false $l 'before the prompt')
                if (-not $firstFailure) { $firstFailure = "P4 'ls' answer precedes the prompt: $m" }
            } else {
                [void](Add-Check 'P4-command' "ls header '$m'" $true $l '')
            }
        }

        $door = Test-PsDoorMarker $lines $spec
        if (-not $door) {
            [void](Add-Check 'P4-command' $spec.PsDoorMarker $false 0 'missing')
            if (-not $firstFailure) { $firstFailure = "P4 command leg 'ps' missing: $($spec.PsDoorMarker)" }
        } else {
            [void](Add-Check 'P4-command' $spec.PsDoorMarker $true $door.Line '')
        }

        $rowSpans = Test-PsRows $lines $spec
        foreach ($n in $spec.PsRows) {
            $l = $rowSpans[$n]
            if ($l -eq 0) {
                [void](Add-Check 'P4-command' "ps row '$n'" $false 0 'missing')
                if (-not $firstFailure) { $firstFailure = "P4 'ps' live proc row missing: $n" }
            } else {
                [void](Add-Check 'P4-command' "ps row '$n'" $true $l '')
            }
        }

        $spawnSpan = Find-MarkerSpan $lines $spec.RunSpawn 1
        if (-not $spawnSpan) {
            [void](Add-Check 'P4-command' "run spawn ACK ($($spec.RunSpawn.Replace('|','')))" $false 0 'missing')
            if (-not $firstFailure) { $firstFailure = "P4 'run' spawn ACK missing" }
        } else {
            [void](Add-Check 'P4-command' "run spawn ACK" $true $spawnSpan.First '')
        }

        $exit = Test-RunExit $lines $spec
        if (-not $exit) {
            [void](Add-Check 'P4-command' 'run exit verdict (wait pid=N exited code=7)' $false 0 'missing')
            if (-not $firstFailure) { $firstFailure = "P4 'run' exit verdict missing (wait pid=N exited code=7 bound to a spawned pid)" }
        } else {
            [void](Add-Check 'P4-command' 'run exit verdict' $true $exit.Line "pid=$($exit.Pid)")
        }

        $bogus = Test-BogusLine $lines $spec
        if (-not $bogus) {
            [void](Add-Check 'P4-command' "bogus refusal ($($spec.BogusLine))" $false 0 'missing')
            if (-not $firstFailure) { $firstFailure = "P4 bogus-run typed refusal missing: $($spec.BogusLine)" }
        } else {
            [void](Add-Check 'P4-command' 'bogus refusal' $true $bogus.Line '')
        }
    } else {
        # Unclaimed: the full SYS_PRINT set is on the wire.
        foreach ($setName in @('SpineExt', 'PmChain')) {
            $prevLine = 0
            # Both extension sets are service-domain evidence: the later
            # manifest spawns and the pm delegation pack. Only the base
            # spine's PCI/init lines are "boot".
            $phase = 'P2-services'
            foreach ($m in $spec[$setName]) {
                $span = Find-MarkerSpan $lines $m ($prevLine + 1)
                if (-not $span) {
                    [void](Add-Check $phase $m $false 0 'missing/out of order')
                    if (-not $firstFailure) { $firstFailure = "$setName marker missing: $($m.Replace('|',''))" }
                } else {
                    [void](Add-Check $phase $m $true $span.First '')
                    $prevLine = $span.First
                }
            }
        }
        foreach ($m in $spec.Presence) {
            # Entries whose value is the assertion are handled by $ValueCells
            # for BOTH modes; asserting the literal healthy spelling here as
            # well would fail every image that reports the non-healthy value.
            $ownedByValueCell = $false
            foreach ($vc in $ValueCells) { if ($m -match $vc.PresenceMatch) { $ownedByValueCell = $true } }
            if ($ownedByValueCell) { continue }
            $span = Find-MarkerSpan $lines $m 1
            if (-not $span) {
                [void](Add-Check 'P2-services' $m $false 0 'missing')
                if (-not $firstFailure) { $firstFailure = "presence marker missing: $($m.Replace('|',''))" }
            } else {
                [void](Add-Check 'P2-services' $m $true $span.First '')
            }
        }
        $prompt = Find-MarkerSpan $lines 'veridian> ' 1
        if (-not $prompt) {
            [void](Add-Check 'P3-prompt' 'veridian> ' $false 0 'missing')
            if (-not $firstFailure) { $firstFailure = 'P3 prompt marker missing: veridian> ' }
        } else {
            [void](Add-Check 'P3-prompt' 'veridian> ' $true $prompt.First '')
        }
    }

    # --- declared value-class diagnostics (both modes) ---------------
    # A diagnostic whose severity is a VALUE (S10's PASS|FAIL|SKIP) is
    # judged here, not by the forbidden scan. A non-healthy value fails
    # the run and is classified known-red when one is registered, so the
    # old contradiction (require the line, forbid its token) is gone.
    $valueCellResults = New-Object System.Collections.ArrayList
    $valueKnownRed = $null
    foreach ($vc in $ValueCells) {
        $vr = Test-ValueCell $lines $vc
        $ok = ($vr.Found -and $vr.Healthy)
        # The classification is EARNED: the id is attached only when the
        # entry's diagnostic companion is also on the wire. An S10=FAIL
        # line without its diag line stays an unclassified failure.
        $krId = ''
        $krEntryForCell = $null
        if (-not $ok -and $vr.Found -and $vc.KnownRedOnFail) {
            $krEntryForCell = Find-KnownRedByIdWithCompanion $lines $vc.KnownRedOnFail
            if ($krEntryForCell) { $krId = $krEntryForCell.Id }
        }
        $label = if ($vr.Found) { "$($vc.Id): $($vr.Value)" } else { "$($vc.Id): absent" }
        [void](Add-Check 'P6-diag' $label $ok $vr.Line $vr.Detail $krId)
        [void]$valueCellResults.Add(@{ Cell = $vc; Result = $vr; KnownRedId = $krId })
        if ($krId -and -not $valueKnownRed) { $valueKnownRed = $krEntryForCell }
        if (-not $ok -and -not $firstFailure) {
            if ($krId) {
                $firstFailure = "KNOWN-RED $krId ($($vc.Owner), tracked defect, still failing): $($vc.Shape) reported $($vr.Value)"
            } elseif ($vr.Found -and $vc.KnownRedOnFail) {
                $firstFailure = "value-class diagnostic failed UNCLASSIFIED: $($vc.Shape) reported $($vr.Value) but the '$($vc.KnownRedOnFail)' diagnostic companion is absent, so the known-red entry does not apply"
            } else {
                $firstFailure = "value-class diagnostic failed: $($vc.Shape) -> $($vr.Detail)"
            }
        }
    }

    # --- SEC-02 signature (default ON for the canonical profile) ------
    $sec02 = Test-Sec02Signature $lines
    $sec02Observed = $sec02.State
    $sec02ObservedDetail = $sec02.Detail
    if ($Script:RequireSec02) {
        $ok = ($sec02Observed -eq 'found')
        [void](Add-Check 'P5-sec02' "SEC-02 signature ($Sec02Token)" $ok $sec02.CheckLine $sec02.Detail)
        if (-not $ok -and -not $firstFailure) { $firstFailure = "SEC-02 signature missing: $($sec02.Detail)" }
    } else {
        $sec02.State = 'not-required'
        $sec02.Detail = "not asserted (pass -SkipSec02Signature); observed on this wire: " +
            $(if ($sec02Observed -eq 'found') { "present ($sec02ObservedDetail)" } else { "absent ($sec02ObservedDetail)" })
    }

    # --- forbidden scan (both modes) --------------------------------
    $hit = Get-ForbiddenHit $lines $spec
    $krEntry = $null
    if ($hit) {
        $krEntry = Find-KnownRed $lines $hit
        $krId = ''
        if ($krEntry) { $krId = $krEntry.Id }
        [void](Add-Check 'P0-forbidden' "forbidden '$($hit.Pattern)'" $false $hit.Line $hit.Text.Trim() $krId)
        if (-not $firstFailure) {
            if ($krEntry) {
                $firstFailure = "KNOWN-RED $($krEntry.Id) ($($krEntry.Owner), tracked defect, still failing) at line $($hit.Line): $($hit.Text.Trim())"
            } else {
                $firstFailure = "forbidden line at $($hit.Line): $($hit.Text.Trim())"
            }
        }
    } else {
        [void](Add-Check 'P0-forbidden' 'no forbidden line' $true 0 '')
    }

    $fails = @($checks | Where-Object { -not $_.Ok })
    $sha = (Get-FileHash -LiteralPath $logPath -Algorithm SHA256).Hash.ToLowerInvariant()

    return @{
        Verdict      = if ($fails.Count -eq 0) { 'PASS' } else { 'BOOT-FAIL' }
        Mode         = $modeName
        Checks       = $checks.ToArray()
        FirstFailure = $firstFailure
        KnownRed     = $(if ($krEntry) { $krEntry } else { $valueKnownRed })
        Sec02        = $sec02
        LogBytes     = $log.Bytes
        LogSha256    = $sha
        LogPath      = $logPath
    }
}

function Write-AssertionReport($result, [string]$sidecar) {
    $phases = @('P1-boot', 'P2-services', 'P3-prompt', 'P4-command', 'P6-diag', 'P0-forbidden')
    $titles = @{
        'P1-boot'      = 'P1 boot'
        'P2-services'  = 'P2 service domains alive'
        'P3-prompt'    = 'P3 shell prompt'
        'P4-command'   = 'P4 one command executed'
        'P6-diag'      = 'P6 declared diagnostics'
        'P0-forbidden' = 'P0 forbidden-line scan'
    }
    Write-Host ''
    Write-Host '=== native E2E phase chain ==='
    foreach ($ph in $phases) {
        $set = @($result.Checks | Where-Object { $_.Phase -eq $ph })
        if ($set.Count -eq 0) {
            # Never silently omit: an unasserted phase is not a passed phase.
            Write-Host ("  [{0}] {1,-30} not asserted in mode '{2}'" -f 'SKIP', $titles[$ph], $result.Mode)
            continue
        }
        $bad = @($set | Where-Object { -not $_.Ok })
        $state = if ($bad.Count -eq 0) { 'OK  ' } else { 'FAIL' }
        if ($bad.Count -gt 0 -and @($bad | Where-Object { -not $_.KnownRed }).Count -eq 0) {
            $state = 'KNOWN-RED'
        }
        $extra = if ($bad.Count -eq 0) { '' } else { "  <- first gap: $($bad[0].Id) $(if ($bad[0].Detail) { '(' + $bad[0].Detail + ')' })" }
        Write-Host ("  [{0}] {1,-30} {2}/{3}{4}" -f $state, $titles[$ph], ($set.Count - $bad.Count), $set.Count, $extra)
    }

    Write-Host ''
    if ($result.Sec02) {
        $sec = $result.Sec02
        switch ($sec.State) {
            'found' { Write-Host ("  [{0}] {1,-30} 1/1  {2}" -f 'OK  ', 'P5 SEC-02 signature', $sec.Detail) }
            'missing' { Write-Host ("  [{0}] {1,-30} 0/1  <- {2}" -f 'FAIL', 'P5 SEC-02 signature', $sec.Detail) }
            default { Write-Host ("  [{0}] {1,-30} {2}" -f 'SKIP', 'P5 SEC-02 signature', $sec.Detail) }
        }
    }
    Write-Host '=== marker detail (ordered) ==='
    foreach ($c in $result.Checks) {
        if (-not $c.Ok) {
            $where = if ($c.Line -gt 0) { "line $($c.Line)" } else { 'not on the wire' }
            $tag = if ($c.KnownRed) { 'KNOWN-RED' } else { 'MISSING  ' }
            Write-Host ("  {0} {1,-8} {2}  [{3}] {4}" -f $tag, $c.Phase, $c.Id.Replace('|', ''), $where, $c.Detail)
        }
    }

    if ($result.KnownRed) {
        $kr = $result.KnownRed
        Write-Host ''
        Write-Host '=== KNOWN-RED (tracked defect, still failing the run) ==='
        Write-Host ("  {0}  owner: {1}  since {2}" -f $kr.Id, $kr.Owner, $kr.Added)
        Write-Host ("    observed : {0}" -f $kr.Observed)
        Write-Host ("    expected : {0}" -f $kr.Expected)
        Write-Host ("    why      : {0}" -f $kr.Why)
        Write-Host '    status   : NOT tolerated -- verdict stays BOOT-FAIL (exit 2).'
    }

    $side = @(
        "mode=$($result.Mode)"
        "log=$($result.LogPath)"
        "log_bytes=$($result.LogBytes)"
        "log_sha256=$($result.LogSha256)"
    )
    foreach ($c in $result.Checks) {
        $key = if ($c.Ok) { 'marker_ok' } else { 'marker_missing' }
        $side += "$key=$($c.Phase)|$($c.Id.Replace('|',''))|line=$($c.Line)"
    }
    if ($result.KnownRed) {
        $side += "known_red=$($result.KnownRed.Id)|owner=$($result.KnownRed.Owner)|tolerated=false"
    }
    if ($result.Sec02) {
        $side += "sec02=$($result.Sec02.State)|required=$($Script:RequireSec02)|detail=$($result.Sec02.Detail)"
    }
    if ($result.Verdict -eq 'PASS') {
        $side += 'VERDICT: PASS'
    } else {
        $side += 'VERDICT: BOOT-FAIL'
        if ($result.FirstFailure) { $side += "first_failure=$($result.FirstFailure)" }
    }
    if ($sidecar) {
        $dir = Split-Path -Parent $sidecar
        if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
        # Append: the boot phase already wrote provenance here.
        $side | Add-Content -LiteralPath $sidecar
    }
}

# ---------------------------------------------------------------------
# Toolchain / manifest
# ---------------------------------------------------------------------

function Resolve-Python {
    foreach ($cand in @('python3', 'python', 'py')) {
        $cmd = Get-Command $cand -ErrorAction SilentlyContinue
        if ($cmd) { return $cmd.Source }
    }
    Exit-Harness 'python3/python not found (needed for tools/manifest.py and tools/build_d1_disk.py)'
}

function Get-ManifestMembers([string]$python) {
    $r = Invoke-Native $python @((Join-Path $ProjectRoot 'tools/manifest.py'), 'members')
    if ($r.Code -ne 0) { Exit-Harness ("tools/manifest.py members failed: " + ($r.Output -join ' ')) }
    $out = $r.Output
    $rows = New-Object System.Collections.ArrayList
    foreach ($line in $out) {
        $line = "$line".Trim()
        if (-not $line -or $line.StartsWith('#')) { continue }
        $f = $line -split '\|'
        if ($f.Count -lt 7) { continue }
        [void]$rows.Add([pscustomobject]@{
                Name = $f[0]; Kind = $f[1]; Elf = $f[2]; Package = $f[3]
                Run = $f[4]; Features = $f[5]; Optional = $f[6]
            })
    }
    if ($rows.Count -eq 0) { Exit-Harness 'manifest declared no members' }
    return $rows.ToArray()
}

$AgentRustFlags = '-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'
$InitRustFlags = '-C link-arg=-Tinit/linker.ld -C link-arg=--entry=_start -C link-arg=-z -C link-arg=max-page-size=4096 -C relocation-model=static -C code-model=small -C link-arg=-static -C link-arg=--no-dynamic-linker'

$CargoTarget = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $ProjectRoot 'target' }

# Runs a native program and returns @{ Code; Output }. Every external
# tool call in this script goes through here: under
# $ErrorActionPreference='Stop' (PS 5.1) a native program's stderr is
# surfaced as terminating NativeCommandError records, so cargo's own
# benign warnings would abort the run before any evidence existed.
function Invoke-Native([string]$exe, [string[]]$argv) {
    $oldEap = $ErrorActionPreference
    $out = @()
    $code = 0
    try {
        $ErrorActionPreference = 'Continue'
        $out = @(& $exe @argv 2>&1 | ForEach-Object { "$_" })
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $oldEap
    }
    return @{ Code = $code; Output = $out }
}

# Cargo merges the .cargo/config.toml of EVERY ancestor directory, and it
# CONCATENATES rustflags arrays instead of overriding them. A pinned snapshot
# lives under <worktree>/target/snapshots/<sha>, so cargo sees the snapshot's
# config and the enclosing worktree's identical config, and the kernel then
# links with -Tkernel/linker.ld twice. rust-lld runs SECTIONS twice and lays
# .text, .rodata and .data all down at 0x200000:
#   rust-lld: error: section .rodata load address range overlaps with .data
# The gate therefore pins RUSTFLAGS to the target tree's OWN rustflags, which
# is single-copy again and resolves the linker script inside the tree being
# built -- a snapshot must not link with the worktree's linker.ld.
$script:TreeRustFlagsCache = @{}
function Get-TreeRustFlags([string]$tree, [string]$target) {
    $cacheKey = "$tree|$target"
    if ($script:TreeRustFlagsCache.ContainsKey($cacheKey)) { return $script:TreeRustFlagsCache[$cacheKey] }
    $flags = ''
    $cfg = Join-Path $tree '.cargo/config.toml'
    if (Test-Path -LiteralPath $cfg) {
        $txt = [IO.File]::ReadAllText($cfg)
        $tbl = [regex]::Match($txt, '(?ms)^[ \t]*\[target\.' + [regex]::Escape($target) + '\][ \t]*\r?\n(.*?)(?=^[ \t]*\[|\Z)')
        if ($tbl.Success) {
            $arr = [regex]::Match($tbl.Groups[1].Value, '(?s)rustflags[ \t]*=[ \t]*\[(.*?)\]')
            if ($arr.Success) {
                $items = @([regex]::Matches($arr.Groups[1].Value, '"([^"]*)"') | ForEach-Object { $_.Groups[1].Value })
                $resolved = @()
                foreach ($f in $items) {
                    $mT = [regex]::Match($f, '(?<pre>.*)-T(?<script>[^ ]+)$')
                    if ($mT.Success) {
                        $sc = $mT.Groups['script'].Value
                        if (-not [IO.Path]::IsPathRooted($sc)) { $sc = Join-Path $tree $sc }
                        $sc = [IO.Path]::GetFullPath($sc) -replace '\\', '/'
                        $f = $mT.Groups['pre'].Value + '-T' + $sc
                    }
                    $resolved += $f
                }
                $flags = ($resolved -join ' ')
            }
        }
    }
    $script:TreeRustFlagsCache[$cacheKey] = $flags
    return $flags
}

function Invoke-Cargo([string[]]$cargoArgs, [string]$rustFlags, [string]$buildLog) {
    $env:CARGO_TERM_COLOR = 'never'
    # Resolve the flags BEFORE touching the environment: an explicit argument
    # wins (init/agents carry their own linker script), otherwise the target
    # tree's own config decides.
    $effectiveFlags = $rustFlags
    if (-not $effectiveFlags) {
        $tgt = 'x86_64-unknown-none'
        for ($i = 0; $i -lt ($cargoArgs.Count - 1); $i++) {
            if ($cargoArgs[$i] -eq '--target') { $tgt = $cargoArgs[$i + 1] }
        }
        $effectiveFlags = Get-TreeRustFlags $ProjectRoot $tgt
    }
    # RUSTFLAGS must be REMOVED, never set to ''. Cargo treats a present-
    # but-empty RUSTFLAGS as "set" and then IGNORES .cargo/config.toml
    # rustflags -- which is where the kernel's -Tkernel/linker.ld comes
    # from. An empty value therefore links the kernel with the default
    # layout and fails with ".rodata load address range overlaps with
    # .data". PowerShell 5.1 turns `$env:X = $null` into an empty string,
    # so removal has to be explicit.
    $hadOld = Test-Path Env:RUSTFLAGS
    $old = $env:RUSTFLAGS
    Push-Location $ProjectRoot
    try {
        if ($effectiveFlags) {
            $env:RUSTFLAGS = $effectiveFlags
        } else {
            Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
        }
        $r = Invoke-Native 'cargo' $cargoArgs
    } finally {
        if ($hadOld) { $env:RUSTFLAGS = $old } else { Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue }
        Pop-Location
    }
    $out = $r.Output
    $rc = $r.Code
    if ($buildLog) { $out | Out-File -LiteralPath $buildLog -Append -Encoding utf8 }
    if ($rc -ne 0) {
        $tail = ($out | Select-Object -Last 25) -join "`n"
        Exit-Harness "cargo $($cargoArgs -join ' ') failed (rc=$rc). Tail:`n$tail"
    }
}

function Invoke-Build($members, [string]$buildLog) {
    Say 'building bootloader (uefi) + kernel + init + manifest members (release)'
    Invoke-Cargo @('build', '--release', '-p', 'veridian-bootloader', '--target', 'x86_64-unknown-uefi') '' $buildLog
    Invoke-Cargo @('build', '--release', '-p', 'veridian-kernel', '--target', 'x86_64-unknown-none', '--features', $KernelFeatures) '' $buildLog

    $initFeatures = $InitFeatures
    if (-not $initFeatures) {
        $row = $members | Where-Object { $_.Name -eq 'init' } | Select-Object -First 1
        if ($row) { $initFeatures = $row.Features }
    }
    Invoke-Cargo @('build', '--release', '-p', 'init', '--target', 'x86_64-unknown-none') $InitRustFlags $buildLog

    foreach ($m in $members) {
        if ($m.Name -eq 'init') { continue }
        if ($m.Optional -eq 'yes' -and -not $WithAssistant) {
            Say "  skip optional member: $($m.Name)"
            continue
        }
        $a = @('build', '--release', '-p', $m.Package, '--target', 'x86_64-unknown-none')
        if ($m.Features) { $a += @('--features', $m.Features) }
        Say "  build $($m.Name) ($($m.Package))$(if ($m.Features) { ' features=' + $m.Features })"
        Invoke-Cargo $a $AgentRustFlags $buildLog
    }
    return $initFeatures
}

# ---------------------------------------------------------------------
# Image assembly (deterministic by default)
# ---------------------------------------------------------------------

function Get-FileSha256([string]$p) {
    return (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLowerInvariant()
}

<#
Stage-Image -- assemble the exact boot image from already-built artifacts.
Returns an inventory (relative name -> sha256) plus a combined hash.

Determinism choices (see docs/CI-BOOT-GATE.md):
  * the initramfs tar is written with --format=ustar --mtime=@0 --owner=0
    --group=0 --numeric-owner --sort=name, so member order, mtime and
    ownership are fixed rather than inherited from the build clock and
    the filesystem.
  * the OVMF vars fd is a fresh copy of the read-only template each run.
  * the d1 disk is produced by tools/build_d1_disk.py; its hash is
    REPORTED, not assumed deterministic.
#>
function Stage-Image([string]$destDir, $members, [string]$objcopy, [string]$python) {
    $esp = Join-Path $destDir 'esp'
    $initramfsDir = Join-Path $destDir 'initramfs'
    if (Test-Path -LiteralPath $destDir) { Remove-Item -LiteralPath $destDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path (Join-Path $esp 'EFI/BOOT') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $esp 'EFI/veridian') | Out-Null
    New-Item -ItemType Directory -Force -Path $initramfsDir | Out-Null

    $bootEfi = Join-Path $CargoTarget 'x86_64-unknown-uefi/release/veridian-bootloader.efi'
    $kernelElf = Join-Path $CargoTarget 'x86_64-unknown-none/release/veridian-kernel'
    $initElf = Join-Path $CargoTarget 'x86_64-unknown-none/release/init'
    foreach ($f in @($bootEfi, $kernelElf, $initElf)) {
        if (-not (Test-Path -LiteralPath $f)) {
            Exit-Harness "missing build artifact $f (drop -SkipBuild?)"
        }
    }

    Copy-Item -LiteralPath $bootEfi -Destination (Join-Path $esp 'EFI/BOOT/BOOTX64.EFI') -Force
    $kb = Join-Path $esp 'EFI/veridian/kernel.bin'
    $oc = Invoke-Native $objcopy @('-O', 'binary', $kernelElf, $kb)
    if ($oc.Code -ne 0) { Exit-Harness ("objcopy kernel.bin failed: " + ($oc.Output -join ' ')) }
    Copy-Item -LiteralPath $initElf -Destination (Join-Path $esp 'EFI/veridian/init.elf') -Force

    $tarEntries = New-Object System.Collections.ArrayList
    foreach ($m in $members) {
        if ($m.Kind -eq 'init') { continue }
        if ($m.Optional -eq 'yes' -and -not $WithAssistant) { continue }
        $built = Join-Path $CargoTarget ("x86_64-unknown-none/release/" + $m.Package)
        if (-not (Test-Path -LiteralPath $built)) {
            Exit-Harness "missing member ELF $built (package $($m.Package))"
        }
        $elfBase = Split-Path -Leaf $m.Elf
        Copy-Item -LiteralPath $built -Destination (Join-Path $initramfsDir $elfBase) -Force
        [void]$tarEntries.Add($elfBase)
    }
    if ($tarEntries.Count -eq 0) { Exit-Harness 'manifest staged no initramfs members' }

    $tarOut = Join-Path $esp 'EFI/veridian/initramfs.tar'
    $tarOutBash = ConvertTo-BashPath $tarOut
    $dirBash = ConvertTo-BashPath $initramfsDir
    $quoted = "'$tarOutBash'"
    foreach ($e in $tarEntries) { $quoted += " '$e'" }
    $tarNorm = Invoke-Native 'bash' @('-c', "cd '$dirBash' && tar --format=ustar --mtime=@0 --owner=0 --group=0 --numeric-owner --sort=name -cf $quoted")
    if ($tarNorm.Code -ne 0) {
        # Fall back to the proven plain ustar form and record it, rather
        # than failing a boot over tar dialect.
        $tarPlain = Invoke-Native 'bash' @('-c', "cd '$dirBash' && tar --format=ustar -cf $quoted")
        if ($tarPlain.Code -ne 0) { Exit-Harness ("initramfs tar failed: " + ($tarPlain.Output -join ' ')) }
        Add-Content -LiteralPath $Script:Sidecar -Value 'initramfs_tar=plain-ustar (deterministic flags unsupported)'
        Say 'initramfs tar: plain ustar (deterministic flags unsupported by this tar)'
    } else {
        Add-Content -LiteralPath $Script:Sidecar -Value 'initramfs_tar=ustar-normalized(mtime=0,owner=0,sort=name)'
        Say "staged $($tarEntries.Count) initramfs members (normalized ustar)"
    }

    $disk = Join-Path $destDir 'd1.img'
    $d1 = Invoke-Native $python @((Join-Path $ProjectRoot 'tools/build_d1_disk.py'), $disk)
    if ($d1.Code -ne 0) { Exit-Harness ("tools/build_d1_disk.py failed: " + ($d1.Output -join ' ')) }

    $inv = [ordered]@{}
    $inv['EFI/BOOT/BOOTX64.EFI'] = Get-FileSha256 (Join-Path $esp 'EFI/BOOT/BOOTX64.EFI')
    $inv['EFI/veridian/kernel.bin'] = Get-FileSha256 $kb
    $inv['EFI/veridian/init.elf'] = Get-FileSha256 (Join-Path $esp 'EFI/veridian/init.elf')
    $inv['EFI/veridian/initramfs.tar'] = Get-FileSha256 $tarOut
    $inv['d1.img'] = Get-FileSha256 $disk
    foreach ($e in $tarEntries) {
        $inv["initramfs/$e"] = Get-FileSha256 (Join-Path $initramfsDir $e)
    }

    $sb = New-Object System.Text.StringBuilder
    foreach ($k in ($inv.Keys | Sort-Object)) { [void]$sb.Append("$k=$($inv[$k])`n") }
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $combined = $sha.ComputeHash([System.Text.Encoding]::UTF8.GetBytes($sb.ToString()))
    $combinedHex = -join ($combined | ForEach-Object { $_.ToString('x2') })

    return @{ Esp = $esp; Disk = $disk; Inventory = $inv; Combined = $combinedHex }
}

function Write-Inventory($img, [string]$label) {
    Say "image inventory ($label):"
    foreach ($k in ($img.Inventory.Keys | Sort-Object)) {
        Write-Host ("    {0}  {1}" -f $img.Inventory[$k], $k)
    }
    Say "combined image hash ($label): $($img.Combined)"
}
# ---------------------------------------------------------------------
# Artifact freshness: FRESH / STALE / UNKNOWN
#
# -SkipBuild reuses target/ verbatim, so without this check a verdict can
# describe binaries that no longer correspond to the tree. Two independent
# signals, because each alone is weak:
#
#   * mtime ordering -- every artifact must be newer than the newest build
#     input (.rs/.toml/.ld/.lock outside target/ and .git). Cheap, works on
#     a tree that has never run this gate, but a clock or a checkout can
#     mislead it.
#   * build fingerprint -- target/ci-build-fingerprint.json, written only
#     by a real build, records each artifact's sha256 plus the build time.
#     A hash mismatch is proof of staleness that no timestamp can fake.
#
# Decision:
#   STALE   = any artifact hash differs from the fingerprint, OR an input
#             is newer than the oldest artifact, OR an input is newer than
#             the recorded build time.
#   FRESH   = fingerprint exists, every hash matches, and no input is newer
#             than the recorded build.
#   UNKNOWN = no fingerprint (never built by this gate) and the mtimes do
#             not prove staleness either. Never reported as FRESH.
# ---------------------------------------------------------------------
$InputExtensions = @('.rs', '.toml', '.ld', '.lock')

function Get-NewestBuildInput([string]$root) {
    $newest = $null
    $newestPath = ''
    $files = Get-ChildItem -LiteralPath $root -Recurse -File -ErrorAction SilentlyContinue |
        Where-Object {
            $InputExtensions -contains $_.Extension -and
            $_.FullName -notmatch '[\\/]target[\\/]' -and
            $_.FullName -notmatch '[\\/]\.git[\\/]'
        }
    foreach ($f in $files) {
        if (-not $newest -or $f.LastWriteTimeUtc -gt $newest) {
            $newest = $f.LastWriteTimeUtc
            $newestPath = $f.FullName
        }
    }
    return @{ Time = $newest; Path = $newestPath }
}

function Get-ArtifactPaths($members) {
    $list = [ordered]@{
        'veridian-bootloader.efi' = Join-Path $CargoTarget 'x86_64-unknown-uefi/release/veridian-bootloader.efi'
        'veridian-kernel' = Join-Path $CargoTarget 'x86_64-unknown-none/release/veridian-kernel'
        'init' = Join-Path $CargoTarget 'x86_64-unknown-none/release/init'
    }
    foreach ($m in $members) {
        if ($m.Name -eq 'init') { continue }
        if ($m.Optional -eq 'yes' -and -not $WithAssistant) { continue }
        $list[$m.Package] = Join-Path $CargoTarget ("x86_64-unknown-none/release/" + $m.Package)
    }
    return $list
}

function Get-BuildFingerprintPath { return (Join-Path $CargoTarget 'ci-build-fingerprint.json') }

function Read-BuildFingerprint {
    $fpPath = Get-BuildFingerprintPath
    if (-not (Test-Path -LiteralPath $fpPath)) { return $null }
    try { return (Get-Content -LiteralPath $fpPath -Raw | ConvertFrom-Json) } catch { return $null }
}

function Get-BuildFreshness($members) {
    $artifacts = Get-ArtifactPaths $members
    $present = [ordered]@{}
    $missing = New-Object System.Collections.ArrayList
    foreach ($k in $artifacts.Keys) {
        if (Test-Path -LiteralPath $artifacts[$k]) { $present[$k] = $artifacts[$k] } else { [void]$missing.Add($k) }
    }
    if ($missing.Count -gt 0) {
        return @{ Class = 'MISSING'; Reason = "missing artifacts: " + ($missing -join ', '); Artifacts = $present }
    }

    $newestInput = Get-NewestBuildInput $ProjectRoot
    $oldestArtifact = $null
    $oldestName = ''
    foreach ($k in $present.Keys) {
        $t = (Get-Item -LiteralPath $present[$k]).LastWriteTimeUtc
        if (-not $oldestArtifact -or $t -lt $oldestArtifact) { $oldestArtifact = $t; $oldestName = $k }
    }

    $fp = Read-BuildFingerprint
    $curHashes = @{}
    foreach ($k in $present.Keys) { $curHashes[$k] = Get-FileSha256 $present[$k] }

    $reasons = New-Object System.Collections.ArrayList
    $fpMismatch = @()
    $fpBuildUtc = $null
    $fpMatch = $false

    if ($fp) {
        $fpBuildUtc = [datetime]::Parse($fp.BuildUtcUtc, [System.Globalization.CultureInfo]::InvariantCulture, [System.Globalization.DateTimeStyles]::RoundtripKind)
        $recorded = @{}
        foreach ($prop in $fp.Artifacts.PSObject.Properties) { $recorded[$prop.Name] = $prop.Value }
        foreach ($k in $curHashes.Keys) {
            if (-not $recorded.ContainsKey($k)) { $fpMismatch += "$k (not in fingerprint)"; continue }
            if ($recorded[$k] -ne $curHashes[$k]) { $fpMismatch += "$k (hash differs)" }
        }
        foreach ($k in $recorded.Keys) {
            if (-not $curHashes.ContainsKey($k)) { $fpMismatch += "$k (recorded, now absent)" }
        }
        if ($fpMismatch.Count -eq 0) { $fpMatch = $true }
    }

    $inputNewerThanBuild = ($newestInput.Time -and $fpBuildUtc -and $newestInput.Time -gt $fpBuildUtc)
    # Compare inputs against the OLDEST ARTIFACT only when there is no
    # fingerprint to trust. After a build that legitimately did not relink
    # an unchanged crate, that artifact is older than a touched input, and
    # the crude rule would report STALE for a set the build just declared
    # current. Hash agreement plus "no input newer than the build" is the
    # stronger statement.
    $inputNewerThanArtifact = (-not $fp) -and $newestInput.Time -and $oldestArtifact -and ($newestInput.Time -gt $oldestArtifact)

    if ($fpMismatch.Count -gt 0) {
        [void]$reasons.Add("artifact hash differs from the build fingerprint: " + ($fpMismatch -join '; '))
    }
    if ($inputNewerThanBuild) {
        [void]$reasons.Add(("newest input {0:o} ({1}) is newer than the recorded build {2:o}" -f $newestInput.Time, $newestInput.Path, $fpBuildUtc))
    }
    if ($inputNewerThanArtifact) {
        [void]$reasons.Add(("no build fingerprint, and the newest input {0:o} ({1}) is newer than the oldest artifact {2:o} ({3})" -f $newestInput.Time, $newestInput.Path, $oldestArtifact, $oldestName))
    }

    $class = 'UNKNOWN'
    if ($reasons.Count -gt 0) {
        $class = 'STALE'
    } elseif ($fpMatch) {
        $class = 'FRESH'
    }

    return @{
        Class             = $class
        Reason            = ($reasons -join ' | ')
        FingerprintMatch  = $fpMatch
        FingerprintFound  = [bool]$fp
        BuildUtcUtc       = $fpBuildUtc
        NewestInputUtc    = $newestInput.Time
        NewestInputPath   = $newestInput.Path
        OldestArtifactUtc = $oldestArtifact
        OldestArtifact    = $oldestName
        Artifacts         = $present
        Hashes            = $curHashes
    }
}

function Write-BuildFingerprint($members, [string]$imageCombined) {
    $artifacts = Get-ArtifactPaths $members
    $hashes = [ordered]@{}
    foreach ($k in $artifacts.Keys) {
        if (Test-Path -LiteralPath $artifacts[$k]) { $hashes[$k] = Get-FileSha256 $artifacts[$k] }
    }
    $newest = Get-NewestBuildInput $ProjectRoot
    $doc = [ordered]@{
        BuildUtcUtc      = (Get-Date).ToUniversalTime().ToString('o')
        ImageCombined    = $imageCombined
        NewestInputUtc   = $(if ($newest.Time) { $newest.Time.ToString('o') } else { $null })
        NewestInputPath  = $newest.Path
        Artifacts        = $hashes
    }
    $doc | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Get-BuildFingerprintPath)
    Say "build fingerprint written: $(Get-BuildFingerprintPath)"
}

function Write-Freshness($fresh, [string]$sidecar) {
    Say "artifact freshness: $($fresh.Class)"
    if ($fresh.ContainsKey('Reason') -and $fresh.Reason) { Say "  $($fresh.Reason)" }
    if (-not $sidecar) { return }
    Add-Content -LiteralPath $sidecar -Value "freshness=$($fresh.Class)"
    if ($fresh.ContainsKey('Reason') -and $fresh.Reason) {
        Add-Content -LiteralPath $sidecar -Value "freshness_reason=$($fresh.Reason)"
    }
    if ($fresh.ContainsKey('FingerprintMatch')) {
        $fpState = if ($null -eq $fresh.FingerprintMatch) { 'n/a (rebuilt)' } else { "$($fresh.FingerprintMatch)" }
        Add-Content -LiteralPath $sidecar -Value "freshness_fingerprint=$fpState"
    }
    if ($fresh.ContainsKey('NewestInputUtc') -and $fresh.NewestInputUtc) {
        Add-Content -LiteralPath $sidecar -Value ("freshness_newest_input_utc=" + $fresh.NewestInputUtc.ToString('o'))
    }
    if ($fresh.ContainsKey('BuildUtcUtc') -and $fresh.BuildUtcUtc) {
        Add-Content -LiteralPath $sidecar -Value ("freshness_recorded_build_utc=" + $fresh.BuildUtcUtc.ToString('o'))
    }
}

# ---------------------------------------------------------------------
# Boot + capture
#
# COM1 rides a localhost TCP chardev instead of check-boot-smoke.sh's
# `-chardev pipe` + mkfifo pair. Reason: a native Windows qemu.exe
# cannot open MSYS FIFOs, and `-serial file:` is output-only (no probe
# injection, so no P4 leg). A socket chardev is bidirectional, drains
# byte-exactly into the log file, and accepts injected command bytes --
# the same evidence shape, portable to this host.
# ---------------------------------------------------------------------

function Get-FreePort {
    $l = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, 0)
    $l.Start()
    $port = ([System.Net.IPEndPoint]$l.LocalEndpoint).Port
    $l.Stop()
    return $port
}

function Quote-Arg([string]$a) {
    if ($a -match '[\s"]') { return '"' + ($a -replace '"', '\"') + '"' }
    return $a
}

function Save-AsyncText($task, [string]$path) {
    if (-not $task) { return }
    try { [void]$task.Wait(5000) } catch { }
    try {
        if ($task.IsCompleted -and -not $task.IsFaulted) {
            Set-Content -LiteralPath $path -Value ($task.Result) -ErrorAction SilentlyContinue
        }
    } catch { }
}

function Get-PsExe {
    try { return (Get-Process -Id $PID).Path } catch { return 'powershell.exe' }
}

# Distinguish a dead guest from a dead transport. Boots OVMF alone on the
# same chardev mechanism and reports whether bytes arrive at all. Called
# with -NoLock because the caller already holds .lck-qemu -- taking it
# again would deadlock the gate against itself.
function Test-TransportAlive([int]$durationSec) {
    $probe = Join-Path $ScriptDir 'ci-boot-transport-probe.ps1'
    if (-not (Test-Path -LiteralPath $probe)) {
        return @{ Ok = $null; Detail = "transport probe not found at $probe" }
    }
    $pargs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $probe, '-NoLock', '-DurationSec', "$durationSec")
    if ($Qemu) { $pargs += @('-Qemu', $Qemu) }
    $r = Invoke-Native (Get-PsExe) $pargs
    if ($r.Code -eq 0) {
        return @{ Ok = $true; Detail = 'OVMF-only transport self-check delivered bytes, so the transport works and the guest was silent' }
    }
    $tail = ($r.Output | Select-Object -Last 4) -join ' '
    return @{ Ok = $false; Detail = "OVMF-only transport self-check delivered NO bytes: $tail" }
}

function Invoke-Boot($spec, [string]$runDir, [string]$qemuExe, $ovmf, $img) {
    $logPath = if ($Log) { $Log } else { Join-Path $runDir 'serial.log' }
    $logDir = Split-Path -Parent $logPath
    if ($logDir -and -not (Test-Path -LiteralPath $logDir)) { New-Item -ItemType Directory -Force -Path $logDir | Out-Null }

    $qemuOutLog = Join-Path $runDir 'qemu.stdout.log'
    $qemuErrLog = Join-Path $runDir 'qemu.stderr.log'

    # ARTIFACT FIRST. serial.log is created and flushed to disk BEFORE QEMU
    # exists. A run that delivers nothing then leaves an inspectable (empty)
    # file plus the QEMU stderr, instead of no evidence at all -- which is
    # what made the 33988f921 hang undiagnosable.
    $fs = New-Object System.IO.FileStream($logPath, [System.IO.FileMode]::Create, [System.IO.FileAccess]::Write, [System.IO.FileShare]::ReadWrite)
    $fs.Flush($true)
    Add-Content -LiteralPath $Script:Sidecar -Value "log=$logPath"
    Add-Content -LiteralPath $Script:Sidecar -Value 'serial_file=created(0 bytes)'

    $varsCopy = Join-Path $runDir 'OVMF_VARS.fd'
    Copy-Item -LiteralPath $ovmf.Vars -Destination $varsCopy -Force

    $iommuProps = 'intremap=on,caching-mode=on'
    $probeOut = (Invoke-Native $qemuExe @('-device', 'intel-iommu,help')).Output -join "`n"
    if ($probeOut -match 'dma-translation') { $iommuProps = "dma-translation=on,$iommuProps" }
    Add-Content -LiteralPath $Script:Sidecar -Value "iommu_props=$iommuProps"

    $port = Get-FreePort
    $qemuArgs = @(
        '-accel', 'tcg', '-cpu', 'max', '-machine', 'q35', '-m', "${Memory}M", '-smp', '1'
        '-no-reboot', '-no-shutdown'
        '-device', "intel-iommu,$iommuProps"
        '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on'
        '-drive', "if=none,id=testdrv,format=raw,file=$($img.Disk)"
        '-drive', "format=raw,file=fat:rw:$($img.Esp)"
        '-chardev', "socket,id=com1,host=127.0.0.1,port=$port,server=on,wait=on"
        '-serial', 'chardev:com1'
        '-display', 'none'
        '-drive', "if=pflash,format=raw,unit=0,file=$($ovmf.Code),readonly=on"
        '-drive', "if=pflash,format=raw,unit=1,file=$varsCopy"
    )

    $cmdLine = ($qemuArgs | ForEach-Object { Quote-Arg $_ }) -join ' '
    Add-Content -LiteralPath $Script:Sidecar -Value "COMMAND: $qemuExe $cmdLine"
    Add-Content -LiteralPath $Script:Sidecar -Value "serial_backend=-chardev socket,host=127.0.0.1,port=$port,server=on,wait=on (-serial chardev:com1)"
    Add-Content -LiteralPath $Script:Sidecar -Value "esp=$($img.Esp) disk=$($img.Disk)"
    if ($ShowCommand) { Say "COMMAND: $qemuExe $cmdLine" }

    $proc = $null
    $client = $null
    $stream = $null
    $outTask = $null
    $errTask = $null
    $bytesTotal = 0
    $stopReason = 'timeout'
    $result = $null

    try {
        $psi = New-Object System.Diagnostics.ProcessStartInfo
        $psi.FileName = $qemuExe
        $psi.Arguments = $cmdLine
        $psi.UseShellExecute = $false
        $psi.RedirectStandardError = $true
        $psi.RedirectStandardOutput = $true
        $proc = [System.Diagnostics.Process]::Start($psi)
        # Drain BOTH pipes from the first instant, asynchronously. A
        # synchronous ReadToEnd() on a live process, or no reader at all,
        # fills the 4 KiB pipe buffer and blocks QEMU inside write() --
        # the process stays alive, the locks stay held, and the gate sits
        # at TimeoutSec looking exactly like a silent guest.
        $outTask = $proc.StandardOutput.ReadToEndAsync()
        $errTask = $proc.StandardError.ReadToEndAsync()
        Add-Content -LiteralPath $Script:Sidecar -Value "QEMU_PID: $($proc.Id)"
        Say "QEMU started (pid $($proc.Id)); serial socket 127.0.0.1:$port"

        for ($try = 0; $try -lt 80; $try++) {
            if ($proc.HasExited) { break }
            try {
                $client = New-Object System.Net.Sockets.TcpClient
                $client.Connect('127.0.0.1', $port)
                break
            } catch {
                Start-Sleep -Milliseconds 250
            }
        }

        if (-not $client -or -not $client.Connected) {
            $exited = if ($proc.HasExited) { "QEMU exited (code $($proc.ExitCode)) before the socket accepted" } else { 'QEMU is alive but the socket never accepted' }
            $result = @{
                LogPath    = $logPath
                Class      = 'TRANSPORT-FAIL'
                Reason     = "the serial chardev on 127.0.0.1:$port never accepted a connection within 20s; $exited"
                FirstBytes = ''
            }
            return $result
        }

        Say 'TCP serial connect OK'
        Add-Content -LiteralPath $Script:Sidecar -Value 'transport=connected'
        $stream = $client.GetStream()
        $stream.ReadTimeout = 250

        $silenceStart = Get-Date
        $deadline = (Get-Date).AddSeconds($TimeoutSec)
        $buf = New-Object byte[] 16384
        $claimed = $false
        $lfSent = $false
        $probesSent = $false
        $forbiddenSeen = $false
        $probeDeadline = [datetime]::MaxValue
        $nextRetry = [datetime]::MaxValue
        $retries = 0
        $lastCheck = [datetime]::MinValue
        $text = New-Object System.Text.StringBuilder

        function Send-Bytes([string]$m) {
            $b = [System.Text.Encoding]::ASCII.GetBytes($m)
            try { $stream.Write($b, 0, $b.Length); $stream.Flush() } catch { }
        }

        while ((Get-Date) -lt $deadline) {
            $n = 0
            try { $n = $stream.Read($buf, 0, $buf.Length) } catch { $n = 0 }
            if ($n -gt 0) {
                $fs.Write($buf, 0, $n)
                $fs.Flush($true)
                $bytesTotal += $n
                [void]$text.Append([System.Text.Encoding]::GetEncoding(28591).GetString($buf, 0, $n))
            } elseif ($proc.HasExited) {
                $stopReason = 'qemu-exited'
                break
            }

            $now = Get-Date
            # Bounded silence: connected, but nothing has ever arrived.
            if ($bytesTotal -eq 0 -and ($now - $silenceStart).TotalSeconds -ge $SilenceTimeoutSec) {
                $stopReason = 'silent'
                break
            }

            if (((Get-Date) - $lastCheck).TotalMilliseconds -lt 500) { continue }
            $lastCheck = Get-Date
            $snapshot = $text.ToString()
            $lines = $snapshot -split "`n"

            $forbidden = Get-ForbiddenHit $lines $spec
            if ($forbidden -and -not $forbiddenSeen) {
                $forbiddenSeen = $true
                Say "forbidden line at $($forbidden.Line) -- verdict is already BOOT-FAIL; continuing to collect command-leg evidence for ${ProbeTimeoutSec}s"
                Add-Content -LiteralPath $Script:Sidecar -Value "forbidden=$($forbidden.Text.Trim())"
                $bounded = (Get-Date).AddSeconds($ProbeTimeoutSec)
                if ($bounded -lt $deadline) { $deadline = $bounded }
            }

            if (-not $claimed -and $snapshot.Contains('[uart] claimed by')) {
                $claimed = $true
                Say 'UART claimed by the console domain -- post-claim markers ride its own UART writes'
                Add-Content -LiteralPath $Script:Sidecar -Value 'mode=claimed'
            }

            if (-not $lfSent -and $snapshot.Contains('U3WIRE')) {
                Send-Bytes "`n"
                $lfSent = $true
                Say 'fed LF (closes the console evidence client READ-poll epoch)'
                Add-Content -LiteralPath $Script:Sidecar -Value 'lf_injected=1'
            }

            if (-not $probesSent -and $snapshot.Contains('veridian> ')) {
                Start-Sleep -Milliseconds 800
                Send-Bytes "ls`n"
                Start-Sleep -Milliseconds 400
                Send-Bytes "ps`n"
                Start-Sleep -Milliseconds 400
                Send-Bytes "$($spec.RunCmd)`n"
                Start-Sleep -Milliseconds 400
                Send-Bytes "$($spec.BogusCmd)`n"
                $probesSent = $true
                $probeDeadline = $now.AddSeconds($ProbeTimeoutSec)
                $nextRetry = $now.AddSeconds(30)
                Say "probes injected: ls, ps, $($spec.RunCmd), $($spec.BogusCmd)"
                Add-Content -LiteralPath $Script:Sidecar -Value "probes_injected=ls,ps,$($spec.RunCmd),$($spec.BogusCmd)"
            } elseif ($probesSent -and $now -ge $nextRetry -and $now -lt $probeDeadline) {
                $nextRetry = $now.AddSeconds(30)
                $retries++
                $cur = $text.ToString() -split "`n"
                $lsSpans = Test-LsHeaders $cur $spec
                $lsOk = $true
                foreach ($k in $lsSpans.Keys) { if ($lsSpans[$k] -eq 0) { $lsOk = $false } }
                if (-not $lsOk) { Send-Bytes "ls`n" }
                if (-not (Test-PsDoorMarker $cur $spec)) { Send-Bytes "ps`n" }
                if (-not (Find-MarkerSpan $cur $spec.RunSpawn 1)) { Send-Bytes "$($spec.RunCmd)`n" }
                if (-not (Test-RunExit $cur $spec)) { Send-Bytes "$($spec.RunCmd)`n" }
                if (-not (Test-BogusLine $cur $spec)) { Send-Bytes "$($spec.BogusCmd)`n" }
                Add-Content -LiteralPath $Script:Sidecar -Value "probe_retry=$retries"
            }

            if ($probesSent -and $now -ge $probeDeadline) {
                $stopReason = 'probes-window-lapsed'
                break
            }
        }
    } finally {
        try { if ($stream) { $stream.Close() } } catch { }
        try { if ($client) { $client.Close() } } catch { }
        try { $fs.Flush($true); $fs.Close() } catch { }
        if ($proc -and -not $proc.HasExited) {
            try { $proc.Kill() } catch { }
            try { $proc.WaitForExit(10000) | Out-Null } catch { }
        }
        Save-AsyncText $outTask $qemuOutLog
        Save-AsyncText $errTask $qemuErrLog
        Add-Content -LiteralPath $Script:Sidecar -Value "qemu_stdout=$(if (Test-Path -LiteralPath $qemuOutLog) { $qemuOutLog } else { 'none' })"
        Add-Content -LiteralPath $Script:Sidecar -Value "qemu_stderr=$(if (Test-Path -LiteralPath $qemuErrLog) { $qemuErrLog } else { 'none' })"
    }

    $firstBytes = ''
    if ($bytesTotal -gt 0) {
        try {
            $raw = [System.IO.File]::ReadAllBytes($logPath)
            $take = [Math]::Min(120, $raw.Length)
            $firstBytes = [System.Text.Encoding]::GetEncoding(28591).GetString($raw, 0, $take)
        } catch { }
    }

    Say "QEMU stop reason: $stopReason ($bytesTotal bytes)"
    Add-Content -LiteralPath $Script:Sidecar -Value "stop_reason=$stopReason"
    Add-Content -LiteralPath $Script:Sidecar -Value "serial_bytes=$bytesTotal"

    if ($stopReason -eq 'silent') {
        Say "no serial bytes in ${SilenceTimeoutSec}s with QEMU alive -- distinguishing a silent guest from a broken transport"
        Add-Content -LiteralPath $Script:Sidecar -Value ("silence_window_s=" + $SilenceTimeoutSec)
        $t = Test-TransportAlive 12
        Add-Content -LiteralPath $Script:Sidecar -Value "transport_selfcheck=$($t.Ok)"
        Add-Content -LiteralPath $Script:Sidecar -Value "transport_selfcheck_detail=$($t.Detail)"
        if ($t.Ok -eq $true) {
            return @{ LogPath = $logPath; Class = 'GUEST-SILENT'; Reason = "connected and QEMU alive, but no byte arrived in ${SilenceTimeoutSec}s; $($t.Detail)"; FirstBytes = '' }
        }
        if ($t.Ok -eq $false) {
            return @{ LogPath = $logPath; Class = 'TRANSPORT-SILENT'; Reason = "no byte arrived in ${SilenceTimeoutSec}s and the transport itself is dead: $($t.Detail)"; FirstBytes = '' }
        }
        return @{ LogPath = $logPath; Class = 'SILENT-UNCLASSIFIED'; Reason = "no byte arrived in ${SilenceTimeoutSec}s and the transport could not be self-checked: $($t.Detail)"; FirstBytes = '' }
    }

    if ($stopReason -eq 'qemu-exited' -and $bytesTotal -eq 0) {
        $errText = ''
        try { if (Test-Path -LiteralPath $qemuErrLog) { $errText = (Get-Content -LiteralPath $qemuErrLog -Raw) } } catch { }
        if ($errText.Length -gt 400) { $errText = $errText.Substring(0, 400) }
        return @{ LogPath = $logPath; Class = 'QEMU-EARLY-EXIT'; Reason = "QEMU exited before emitting a single serial byte. stderr: $errText"; FirstBytes = '' }
    }

    return @{ LogPath = $logPath; Class = 'OK'; Reason = "stop_reason=$stopReason, $bytesTotal bytes"; FirstBytes = $firstBytes }
}

# ---------------------------------------------------------------------
# Dispatch
# ---------------------------------------------------------------------

function Invoke-Main {
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    $runDir = if ($RunRoot) { Join-Path $RunRoot $stamp } else { Join-Path $ProjectRoot "target/runs/ci-boot-$stamp" }
    New-Item -ItemType Directory -Force -Path $runDir | Out-Null
    $Script:Sidecar = Join-Path $runDir 'boot-gate.cmd.txt'

    Set-Content -LiteralPath $Script:Sidecar -Value @(
        "TIMESTAMP: $((Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ'))"
        "MODE: $Mode"
        "HOST: $([System.Environment]::OSVersion.VersionString)"
    )
    Push-Location $ProjectRoot
    try {
        # Invoke-Native captures a native tool's stderr, so an unchecked
        # invocation writes git's own error text into the provenance. With
        # -RepoRoot the target may not be a git tree at all, and a BRANCH
        # line reading "fatal: not a git repository" is exactly the kind of
        # overclaim this sidecar exists to prevent. Unknown is honest.
        $gBranch = Invoke-Native 'git' @('rev-parse', '--abbrev-ref', 'HEAD')
        $gBase = Invoke-Native 'git' @('rev-parse', 'HEAD')
        $gStatus = Invoke-Native 'git' @('status', '--porcelain')
        $branch = if ($gBranch.Code -eq 0) { ($gBranch.Output -join ' ').Trim() } else { 'unknown' }
        $base = if ($gBase.Code -eq 0) { ($gBase.Output -join ' ').Trim() } else { 'unknown' }
        $treeState = if ($gStatus.Code -ne 0) {
            'unknown'
        } elseif (@($gStatus.Output | Where-Object { "$_".Trim() }).Count -gt 0) {
            'dirty'
        } else {
            'clean'
        }
        Add-Content -LiteralPath $Script:Sidecar -Value "BRANCH: $branch"
        Add-Content -LiteralPath $Script:Sidecar -Value "BASE: $base"
        Add-Content -LiteralPath $Script:Sidecar -Value "TREE: $treeState"
    } finally {
        Pop-Location
    }
    Add-Content -LiteralPath $Script:Sidecar -Value "FLAGS: skip_build=$SkipBuild assistant=$WithAssistant memory=${Memory}M timeout=${TimeoutSec}s probe_timeout=${ProbeTimeoutSec}s silence_timeout=${SilenceTimeoutSec}s"
    Add-Content -LiteralPath $Script:Sidecar -Value "REPO_ROOT: $ProjectRoot"
    Add-Content -LiteralPath $Script:Sidecar -Value "MARKER_SOURCE: $MarkerSource"

    $Script:OptionalMembers = Get-OptionalMemberNames (Join-Path $ProjectRoot 'manifest/userland.toml')
    Say "optional members (absence tolerated on the canonical profile): $($Script:OptionalMembers -join ', ')"
    Add-Content -LiteralPath $Script:Sidecar -Value "optional_members=$($Script:OptionalMembers -join ',')"

    $spec = Get-MarkerSpec $MarkerSource
    Say "target tree: $ProjectRoot"
    Say "marker chain source: $MarkerSource (spine=$($spec.Spine.Count) ext=$($spec.SpineExt.Count) pm=$($spec.PmChain.Count) presence=$($spec.Presence.Count) forbidden=$($spec.Forbidden.Count))"
    Add-Content -LiteralPath $Script:Sidecar -Value "marker_counts spine=$($spec.Spine.Count) ext=$($spec.SpineExt.Count) pm=$($spec.PmChain.Count) presence=$($spec.Presence.Count) forbidden=$($spec.Forbidden.Count) ls=$($spec.LsMarkers.Count) psrows=$($spec.PsRows.Count)"

    # ---- Assert: offline, no build, no QEMU, no network --------------
    if ($Mode -eq 'Assert') {
        if (-not $Log) { Exit-Harness '-Mode Assert requires -Log <captured serial log>' }
        Say "assert-only mode against $Log"
        $res = Invoke-Assertion $Log $spec
        Write-AssertionReport $res $Script:Sidecar
        Say "log: $Log ($($res.LogBytes) bytes, sha256 $($res.LogSha256))"
        if ($res.Verdict -eq 'PASS') {
            Say 'PASS -- ordered chain verified (boot -> services -> prompt -> command), no forbidden line'
            Say "sidecar: $($Script:Sidecar)"
            return $EXIT_PASS
        }
        Say 'BOOT-FAIL -- expected markers vs observed wire:'
        if ($res.KnownRed) { Say "  classified KNOWN-RED $($res.KnownRed.Id) (owner: $($res.KnownRed.Owner)) -- tracked defect, NOT tolerated" }
        if ($res.FirstFailure) { Say "  first failing marker: $($res.FirstFailure)" }
        Say "  sidecar: $($Script:Sidecar)"
        return $EXIT_BOOT_FAIL
    }

    # ---- Build/stage paths need the toolchain ------------------------
    $python = Resolve-Python
    $objcopy = Resolve-Objcopy
    $members = Get-ManifestMembers $python
    Say "manifest members: $($members.Count) ($(($members | Where-Object { $_.Kind -eq 'service' }).Count) services, $(($members | Where-Object { $_.Kind -eq 'program' }).Count) programs)"

    if (-not $SkipBuild) {
        Enter-SharedLock $LockBuild 'cargo build'
        try {
            $buildLog = Join-Path $runDir 'build.log'
            $initFeat = Invoke-Build $members $buildLog
            Say "init features: $initFeat"
            Add-Content -LiteralPath $Script:Sidecar -Value "init_features=$initFeat"
        } finally {
            Release-AllLocks
        }
    } else {
        Say 'skipping build (-SkipBuild) -- artifacts reused from target/'
        Add-Content -LiteralPath $Script:Sidecar -Value 'skip_build=1'
    }

    # Freshness gate. -SkipBuild on a stale target/ would let a verdict
    # describe sources that no longer exist, so a STALE set is a HARNESS
    # condition (3), not a boot verdict (2): the gate cannot attest the
    # tree. -AllowStale downgrades it to a recorded warning for forensics,
    # and says so in the sidecar.
    if ($SkipBuild) {
        $fresh = Get-BuildFreshness $members
    } else {
        # Reused-artifact question only. Anything built in this run is by
        # definition current; the fingerprint is rewritten after staging.
        $fresh = @{ Class = 'FRESH'; Reason = 'artifacts rebuilt by this run (staleness not applicable)'; FingerprintMatch = $null; Artifacts = @{} }
    }
    Write-Freshness $fresh $Script:Sidecar
    if ($fresh.Class -eq 'STALE') {
        if ($AllowStale) {
            Say 'STALE artifacts tolerated by -AllowStale: this verdict does NOT describe the current sources'
            Add-Content -LiteralPath $Script:Sidecar -Value 'stale_allowed=true'
        } elseif ($Mode -eq 'Boot') {
            Add-Content -LiteralPath $Script:Sidecar -Value 'VERDICT: HARNESS-FAIL'
            Exit-Harness ("refusing to boot a STALE artifact set: $($fresh.Reason). Rebuild (drop -SkipBuild) or pass -AllowStale to record the staleness and proceed anyway.")
        } else {
            Say 'WARNING: stale artifact set (image/assertion only; no boot verdict claimed)'
        }
    }

    $img = Stage-Image (Join-Path $runDir 'image') $members $objcopy $python
    Write-Inventory $img 'image'
    Add-Content -LiteralPath $Script:Sidecar -Value "image_combined_sha256=$($img.Combined)"
    foreach ($k in ($img.Inventory.Keys | Sort-Object)) {
        Add-Content -LiteralPath $Script:Sidecar -Value "image_sha256:$k=$($img.Inventory[$k])"
    }
    # Only a real build may (re)write the fingerprint: a -SkipBuild run must
    # never be able to launder a stale set into FRESH for the next run.
    if (-not $SkipBuild) {
        Write-BuildFingerprint $members $img.Combined
    } else {
        Add-Content -LiteralPath $Script:Sidecar -Value 'fingerprint_written=false (skip_build)'
    }

    if ($Mode -eq 'Image') {
        Say 'image assembled (no boot requested)'
        Say "combined image hash: $($img.Combined)"
        Say "esp: $($img.Esp)"
        Say "sidecar: $($Script:Sidecar)"
        return $EXIT_PASS
    }

    if ($Mode -eq 'Reproducibility') {
        Say 're-staging the same inputs into image-b for a hash comparison'
        $imgB = Stage-Image (Join-Path $runDir 'image-b') $members $objcopy $python
        Write-Inventory $imgB 'image-b'
        $diff = @()
        foreach ($k in ($img.Inventory.Keys | Sort-Object)) {
            $a = $img.Inventory[$k]
            $b = if ($imgB.Inventory.Contains($k)) { $imgB.Inventory[$k] } else { '<absent>' }
            if ($a -ne $b) { $diff += "$k : $a != $b" }
        }
        foreach ($k in $imgB.Inventory.Keys) {
            if (-not $img.Inventory.Contains($k)) { $diff += "$k : <absent> != $($imgB.Inventory[$k])" }
        }
        Say "combined image hash A: $($img.Combined)"
        Say "combined image hash B: $($imgB.Combined)"
        Add-Content -LiteralPath $Script:Sidecar -Value "repro_combined_a=$($img.Combined)"
        Add-Content -LiteralPath $Script:Sidecar -Value "repro_combined_b=$($imgB.Combined)"
        if ($img.Combined -eq $imgB.Combined -and $diff.Count -eq 0) {
            Say 'REPRODUCIBLE -- identical inputs produced an identical image hash across two assemblies'
            Add-Content -LiteralPath $Script:Sidecar -Value 'reproducibility=identical'
            return $EXIT_PASS
        }
        Say 'NOT REPRODUCIBLE -- the two assemblies differ:'
        foreach ($d in $diff) { Say "  $d" }
        Add-Content -LiteralPath $Script:Sidecar -Value 'reproducibility=differing'
        foreach ($d in $diff) { Add-Content -LiteralPath $Script:Sidecar -Value "repro_diff=$d" }
        return $EXIT_BOOT_FAIL
    }

    # ---- Boot --------------------------------------------------------
    $qemuExe = Resolve-Qemu $Qemu
    $ovmf = Resolve-Ovmf $qemuExe $OvmfCode $OvmfVars
    Say "qemu: $qemuExe"
    Say "ovmf code: $($ovmf.Code)"
    Say "ovmf vars: $($ovmf.Vars)"
    Add-Content -LiteralPath $Script:Sidecar -Value "qemu=$qemuExe"
    Add-Content -LiteralPath $Script:Sidecar -Value "ovmf_code=$($ovmf.Code)"
    Add-Content -LiteralPath $Script:Sidecar -Value "ovmf_vars=$($ovmf.Vars)"

    Enter-SharedLock $LockQemu 'qemu'
    $boot = $null
    try {
        $boot = Invoke-Boot $spec $runDir $qemuExe $ovmf $img
    } finally {
        Release-AllLocks
    }
    $logPath = $boot.LogPath
    Add-Content -LiteralPath $Script:Sidecar -Value "verdict_class=$($boot.Class)"
    Add-Content -LiteralPath $Script:Sidecar -Value "verdict_class_reason=$($boot.Reason)"
    Say "verdict class: $($boot.Class)"
    if ($boot.Class -ne 'OK') { Say "  $($boot.Reason)" }
    if ($boot.FirstBytes) {
        $shown = ($boot.FirstBytes -replace "[`r`n]", ' ')
        Say "  first serial bytes: $shown"
        Add-Content -LiteralPath $Script:Sidecar -Value "first_serial_bytes=$shown"
    }

    # A transport that never delivered anything tells us nothing about the
    # tree, so it must not be dressed up as a boot failure. A silent guest
    # or an early QEMU exit is exactly what a boot regression looks like.
    if ($boot.Class -in @('TRANSPORT-FAIL', 'TRANSPORT-SILENT', 'SILENT-UNCLASSIFIED')) {
        Add-Content -LiteralPath $Script:Sidecar -Value "VERDICT: HARNESS-FAIL ($($boot.Class))"
        Exit-Harness "$($boot.Class): $($boot.Reason)"
    }

    $res = Invoke-Assertion $logPath $spec
    Write-AssertionReport $res $Script:Sidecar
    if ($res.Verdict -eq 'PASS') {
        Say 'PASS -- ordered chain verified (boot -> services -> prompt -> command), no forbidden line'
        Say "log: $logPath"
        Say "sidecar: $($Script:Sidecar)"
        return $EXIT_PASS
    }
    Say 'BOOT-FAIL -- expected markers vs observed wire:'
    if ($res.KnownRed) { Say "  classified KNOWN-RED $($res.KnownRed.Id) (owner: $($res.KnownRed.Owner)) -- tracked defect, NOT tolerated" }
    if ($res.FirstFailure) { Say "  first failing marker: $($res.FirstFailure)" }
    Say '  last 12 lines on the wire:'
    $tail = @(Get-Content -LiteralPath $logPath -Tail 12 -ErrorAction SilentlyContinue)
    foreach ($t in $tail) { Write-Host ("    | $t") }
    Say "  log: $logPath"
    Say "  sidecar: $($Script:Sidecar)"
    return $EXIT_BOOT_FAIL
}

# ---------------------------------------------------------------------
try {
    $code = Invoke-Main
} catch {
    Say "HARNESS-FAIL: unhandled error: $($_.Exception.Message)"
    if ($Script:Sidecar) {
        Add-Content -LiteralPath $Script:Sidecar -Value "harness_fail=unhandled: $($_.Exception.Message)"
        Add-Content -LiteralPath $Script:Sidecar -Value 'VERDICT: HARNESS-FAIL'
    }
    Release-AllLocks
    exit $EXIT_HARNESS_FAIL
}
Release-AllLocks
exit $code
