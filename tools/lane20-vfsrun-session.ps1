# Lane-20 minimal scripted session: boots the storage-d2-shell QEMU recipe
# and drives ONLY the `run`-from-VFS evidence steps over the socket serial.
#
# Why a standalone session: the shared battery crashes later in its own
# echo-truncation steps (pre-existing, rip=shell_syscall+0x4, independent
# of lane-20 -- see the lane report), so the gate row cannot reach the
# appended vfs-run steps today. This driver is the lane-04-style scripted
# session evidence: same lock discipline, same recipe, honest serial log.
#
# Usage: powershell -File tools\lane20-vfsrun-session.ps1 [-TimeoutSec 900]
param(
    [int]$TimeoutSec = 900,
    [int]$LockTimeoutSec = 1800
)
$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$LaneRoot = Split-Path -Parent $ProjectRoot
$LogDir = Join-Path $ProjectRoot 'target\ci\lane20-vfsrun-session'
New-Item -ItemType Directory -Path $LogDir -Force | Out-Null
$serialLog = Join-Path $LogDir 'session.serial.log'
$commandsLog = Join-Path $LogDir 'session.commands.txt'

# -- lane mutex (.lck-qemu), mkdir discipline -----------------------------
$lockDir = Join-Path $LaneRoot '.lck-qemu'
$deadline = (Get-Date).AddSeconds($LockTimeoutSec)
while ($true) {
    try {
        New-Item -ItemType Directory -Path $lockDir -ErrorAction Stop | Out-Null
        Set-Content -LiteralPath (Join-Path $lockDir 'holder.txt') `
            -Value ("pid=$PID tool=lane20-vfsrun-session ts=" + (Get-Date -Format 'o'))
        break
    } catch {
        if ((Get-Date) -ge $deadline) { throw "timed out waiting for .lck-qemu" }
        Start-Sleep -Milliseconds 300
    }
}
try {
    # -- scratch disk (the deterministic 5-entry image) -------------------
    $blkImg = Join-Path $LogDir 'storage-d1.scratch.img'
    $py = (Get-Command python -ErrorAction SilentlyContinue).Source
    & $py (Join-Path $ProjectRoot 'tools\build_d1_disk.py') $blkImg | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'scratch image build failed' }

    # -- QEMU launch (storage-d2-shell recipe, socket serial) -------------
    Remove-Item -LiteralPath $serialLog -Force -ErrorAction SilentlyContinue
    Set-Content -LiteralPath $commandsLog -Value ''
    $listener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, 0)
    $listener.Start()
    $port = $listener.LocalEndpoint.Port
    $listener.Stop()
    $ovmfCode = Join-Path $ProjectRoot 'target\ovmf\OVMF_CODE.fd'
    $ovmfVars = Join-Path $ProjectRoot 'target\ovmf\OVMF_VARS.fd'
    $ovmfCombined = Join-Path $ProjectRoot 'target\ovmf\OVMF.fd'
    $runtimeVars = Join-Path $LogDir 'OVMF_VARS.fd'
    Copy-Item $ovmfVars $runtimeVars -Force
    $qargs = @(
        '-accel', 'tcg', '-cpu', 'max', '-machine', 'q35', '-m', '256M', '-smp', '1',
        '-display', 'none', '-monitor', 'none', '-no-reboot', '-no-shutdown',
        '-drive', "format=raw,file=fat:rw:" + (Join-Path $ProjectRoot 'target\esp'),
        '-drive', "if=pflash,format=raw,readonly=on,file=$ovmfCode",
        '-drive', "if=pflash,format=raw,file=$runtimeVars",
        '-drive', "file=$blkImg,if=none,id=testdrv,format=raw",
        '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on',
        '-chardev', "socket,id=ci_serial,host=127.0.0.1,port=$port,server=on,wait=on",
        '-serial', 'chardev:ci_serial'
    )
    $qemuExe = 'C:\Program Files\qemu\qemu-system-x86_64.exe'
    $proc = Start-Process -FilePath $qemuExe -ArgumentList $qargs -PassThru -NoNewWindow `
        -RedirectStandardOutput (Join-Path $LogDir 'qemu-out.log') `
        -RedirectStandardError (Join-Path $LogDir 'qemu-err.log')

    # -- connect to the serial socket -------------------------------------
    $conn = $null
    $sessionStart = Get-Date
    $connectDeadline = (Get-Date).AddSeconds(120)
    while ((Get-Date) -lt $connectDeadline) {
        if ($proc.HasExited) { throw "QEMU exited early (code=$($proc.ExitCode))" }
        try { $conn = [System.Net.Sockets.TcpClient]::new('127.0.0.1', $port); break }
        catch { Start-Sleep -Milliseconds 200 }
    }
    if (-not $conn) { throw 'serial socket connect failed' }
    $stream = $conn.GetStream()
    $stream.ReadTimeout = 50
    $buf = New-Object byte[] 8192
    $text = New-Object System.Text.StringBuilder

    function Read-More {
        try {
            $n = $script:stream.Read($script:buf, 0, $script:buf.Length)
            if ($n -gt 0) {
                $s = [System.Text.Encoding]::UTF8.GetString($script:buf, 0, $n)
                $script:text.Append($s) | Out-Null
                [System.IO.File]::AppendAllText($script:serialLog, $s)
                return $true
            }
        } catch {}
        return $false
    }
    function Wait-For {
        param([string]$Needle, [int]$FromOffset, [int]$Seconds)
        $end = [datetime]::UtcNow.AddSeconds($Seconds)
        while ([datetime]::UtcNow -lt $end) {
            if ($script:proc.HasExited) { throw 'QEMU exited mid-step' }
            $hay = ($script:text.ToString() -replace "`r", '')
            $idx = $hay.IndexOf($Needle, [System.StringComparison]::Ordinal)
            if ($idx -ge $FromOffset) { return $idx + $needle.Length }
            Read-More | Out-Null
        }
        return -1
    }
    function Send-Line {
        param([string]$Cmd)
        $bytes = [System.Text.Encoding]::ASCII.GetBytes($Cmd + "`n")
        $script:stream.Write($bytes, 0, $bytes.Length)
        $script:stream.Flush()
        [System.IO.File]::AppendAllText($script:commandsLog,
            ("{0:0.0}s: {1}`r`n" -f ((Get-Date) - $script:sessionStart).TotalSeconds, $Cmd))
    }

    # -- boot: wait for the shell prompt ----------------------------------
    $bootDeadline = (Get-Date).AddSeconds([Math]::Min(420, $TimeoutSec))
    $promptAt = -1
    while ((Get-Date) -lt $bootDeadline) {
        if ($proc.HasExited) { throw 'QEMU exited during boot' }
        Read-More | Out-Null
        $hay = ($text.ToString() -replace "`r", '')
        $promptAt = $hay.LastIndexOf('veridian> ')
        if ($promptAt -ge 0 -and $hay.Contains('[spawn-srv] online')) { break }
    }
    if ($promptAt -lt 0) { throw 'shell prompt never appeared' }
    Write-Host 'shell online; running vfs-run steps'
    $offset = $promptAt
    $steps = @(
        @{ Cmd = 'run vfs:hellovfs';      Expected = 'vfs-run: staged' },
        @{ Cmd = 'tasks';                 Expected = 'vfs:hellovfs' },
        @{ Cmd = 'run vfs:hellovfs a b';  Expected = 'argv: a b' },
        @{ Cmd = 'kill 0';                Expected = 'kill: task 0 terminated' },
        @{ Cmd = 'kill 1';                Expected = 'kill: task 1 terminated' },
        @{ Cmd = 'run vfs:no_such_file';  Expected = 'not found on mounted volume' },
        @{ Cmd = 'run vfs:hello.txt';     Expected = 'is not an ELF image' },
        @{ Cmd = 'tasks';                 Expected = '(none' }
    )
    $i = 0
    $fail = $null
    foreach ($step in $steps) {
        $i++
        Send-Line $step.Cmd
        $end = Wait-For $step.Expected $offset ([Math]::Min(240, $TimeoutSec))
        if ($end -lt 0) { $fail = "step $i/$($steps.Count) '$($step.Cmd)' expected '$($step.Expected)'"; break }
        # consume through the next fresh prompt
        $pEnd = Wait-For 'veridian> ' $end 240
        if ($pEnd -lt 0) { $fail = "step $i/$($steps.Count) '$($step.Cmd)' prompt missing"; break }
        $offset = $pEnd
        Write-Host ("step {0}/{1} ok: {2}" -f $i, $steps.Count, $step.Cmd)
    }
    if ($proc.HasExited -eq $false) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
    if ($fail) { Write-Host "SESSION FAIL: $fail"; exit 1 }
    Write-Host 'SESSION PASS: vfs-run evidence complete'
    exit 0
} finally {
    # Kill ONLY this session's QEMU (never sweep by image name -- other
    # lanes share the host).
    if ($proc -and -not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    Remove-Item $lockDir -Recurse -Force -ErrorAction SilentlyContinue
}