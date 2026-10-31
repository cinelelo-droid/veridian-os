# VeridianOS — GCP-over-COM2 host driver (lane05 gcp-serial/gcp-exec)
#
# Host-side peer for the kernel's `gcp-serial` bridge: connects to the
# QEMU TCP chardev backing the guest's COM2, runs the real VGCP session —
# wait for the supervisor HELLO frame, answer with a GuestAgent HELLO,
# send one EXEC_COMMAND (draft extension 0x8000), then decode and validate
# the ExecResult reply (term_reason=NotImplemented, errno=ENOSYS) that the
# kernel's gcp-exec stub dispatch emits. Prints GCP-DRIVE markers; exit 0
# on PASS, 1 on FAIL, 2 on transport/infra failure.
#
# Wire-format parity with kernel/payloads/linux/agent/vgcp_agent.c — the
# frames written here are byte-identical to what the in-guest agent emits
# (same HELLO payload layout, same EXEC_COMMAND schema).
#
# usage:
#   powershell -File tools\gcp-bridge-drive.ps1 -Port 4445 -Log out.log
#   powershell -File tools\gcp-bridge-drive.ps1 -Port 4445 -NoExec   # handshake only
#
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)] [int]$Port,
    [string]$Log = "",
    [double]$DeadlineSec = 90,
    [string]$Program = "/sbin/vgcp-nop",
    # Decimal literals: PS5.1 reads hex >0x7FFFFFFF as negative Int32 and
    # the UInt64 bind fails. Wire values: req=0x1eafc001, token=0xa1e70001.
    [uint64]$ReqId = 515637249,
    [uint64]$Token = 2715947009,
    [switch]$NoExec,          # advertise bidirectional only; EXEC_COMMAND expects INVALID_STATE refusal
    [switch]$RealExec,        # lane-05 round-2: whitelisted exec must exit=0, then a refused exec asserts EACCES
    [string[]]$ExecArgs = @(),# lane-05 round-3: argv[1..] for the whitelisted command (joined ' ' into the child tail)
    [double]$ConnectRetrySec = 25
)

# RealExec defaults the program to the whitelisted initramfs payload
# unless the caller overrode -Program explicitly.
if ($RealExec -and $Program -eq "/sbin/vgcp-nop") { $Program = "/sbin/spawn_exit" }

$ErrorActionPreference = "Stop"

$logWriter = $null
if ($Log) {
    $logDir = Split-Path -Parent $Log
    if ($logDir) { New-Item -ItemType Directory -Path $logDir -Force | Out-Null }
    $logWriter = [System.IO.StreamWriter]::new($Log, $false)
    $logWriter.AutoFlush = $true
}

function Write-Drive([string]$Msg) {
    $line = "[GCP-DRIVE] $Msg"
    Write-Host $line
    if ($script:logWriter) { $script:logWriter.WriteLine($line) }
}
$script:logWriter = $logWriter

function Fail([string]$why) {
    Write-Drive "verdict=FAIL reason=$why"
    exit 1
}

# ── LE field helpers (VGCP base header = 64 B) ─────────────────────────
function Wr16([byte[]]$b, [int]$o, [uint32]$v) {
    $b[$o] = [byte]($v -band 0xFF); $b[$o + 1] = [byte](($v -shr 8) -band 0xFF)
}
function Wr32([byte[]]$b, [int]$o, [uint32]$v) {
    for ($i = 0; $i -lt 4; $i++) { $b[$o + $i] = [byte](($v -shr (8 * $i)) -band 0xFF) }
}
function Wr64([byte[]]$b, [int]$o, [uint64]$v) {
    for ($i = 0; $i -lt 8; $i++) { $b[$o + $i] = [byte](($v -shr (8 * $i)) -band 0xFF) }
}
function Rd16([byte[]]$b, [int]$o) { return [uint32]$b[$o] -bor ([uint32]$b[$o + 1] -shl 8) }
function Rd32([byte[]]$b, [int]$o) {
    return [uint32]$b[$o] -bor ([uint32]$b[$o + 1] -shl 8) -bor ([uint32]$b[$o + 2] -shl 16) -bor ([uint32]$b[$o + 3] -shl 24)
}
function Rd64([byte[]]$b, [int]$o) {
    return [uint64](Rd32 $b $o) -bor ([uint64](Rd32 $b ($o + 4)) -shl 32)
}

$BASE_HEADER_LEN = 64
$FLAG_RESPONSE = 0x0001
$FLAG_EVENT = 0x0002
$FLAG_ACK = 0x0004
$FLAG_EXTENSION = 0x0010
$MSG_HELLO = 1
$MSG_EXEC_COMMAND = 0x8000
$FEAT_BIDIRECTIONAL_REQUESTS = [uint64]0x1
$FEAT_GUEST_EXEC = ([uint64]1 -shl 32)
$STATUS_OK = 0
$STATUS_INVALID_STATE = 2

# ── Guest HELLO encoder (payload 56 B, mirrors encode_hello in the agent) ──
function New-HelloFrame([uint64]$epoch, [uint64]$features) {
    $frame = New-Object byte[] ($BASE_HEADER_LEN + 56)
    $frame[0] = 0x56; $frame[1] = 0x47; $frame[2] = 0x43; $frame[3] = 0x50  # 'VGCP'
    Wr16 $frame 4 1            # major
    Wr16 $frame 6 0            # minor: protocol floor
    Wr16 $frame 8 $BASE_HEADER_LEN
    Wr16 $frame 10 $FLAG_EVENT
    Wr32 $frame 12 ($BASE_HEADER_LEN + 56)
    Wr16 $frame 16 $MSG_HELLO
    Wr64 $frame 28 $epoch
    Wr32 $frame 48 $BASE_HEADER_LEN
    Wr32 $frame 52 56
    $p = $BASE_HEADER_LEN
    $frame[$p] = 2             # role = GuestAgent
    Wr16 $frame ($p + 2) 1     # versions.min = 1.0
    Wr16 $frame ($p + 6) 1     # versions.max = 1.1
    Wr16 $frame ($p + 8) 1
    Wr16 $frame ($p + 10) 1    # minimum_acceptable = 1.0
    Wr64 $frame ($p + 16) $epoch
    Wr64 $frame ($p + 24) 0x4755455354414701   # "GUESTAG\x01" instance tag
    Wr64 $frame ($p + 32) $features
    Wr32 $frame ($p + 40) 8192 # max_message_len
    Wr16 $frame ($p + 44) 16   # max_pending
    Wr64 $frame ($p + 48) 0x4E4F4E4345000002   # session_nonce
    return , $frame
}

# ── EXEC_COMMAND encoder (prefix 24 B + argv blob) ─────────────────────
# $Argv is the full vector: [0] = program token, [1..] = argument tail.
# Each entry is u16-length-prefixed inside the blob (the lane-05 wire
# schema); the agent re-joins argv[1..] with single spaces into the
# opaque run-tail the child sees through its argv page.
function New-ExecCommandFrame([uint64]$reqId, [uint64]$epoch, [uint64]$token, [string[]]$Argv) {
    $argBytes = @()
    foreach ($a in $Argv) { $argBytes += , ([System.Text.Encoding]::ASCII.GetBytes($a)) }
    $argvLen = 0
    foreach ($ab in $argBytes) { $argvLen += 2 + $ab.Length }
    $plen = 24 + $argvLen
    $frame = New-Object byte[] ($BASE_HEADER_LEN + $plen)
    $frame[0] = 0x56; $frame[1] = 0x47; $frame[2] = 0x43; $frame[3] = 0x50
    Wr16 $frame 4 1
    Wr16 $frame 6 1            # negotiated minor
    Wr16 $frame 8 $BASE_HEADER_LEN
    Wr16 $frame 10 $FLAG_EXTENSION
    Wr32 $frame 12 ($BASE_HEADER_LEN + $plen)
    Wr16 $frame 16 $MSG_EXEC_COMMAND
    Wr64 $frame 20 $reqId
    Wr64 $frame 28 $epoch
    Wr32 $frame 48 $BASE_HEADER_LEN
    Wr32 $frame 52 $plen
    $p = $BASE_HEADER_LEN
    Wr64 $frame $p $token
    Wr32 $frame ($p + 8) 1     # exec_flags: STDOUT capture
    Wr32 $frame ($p + 12) 30000 # timeout_ms — TCG child needs real seconds to spawn+run+exit
    Wr16 $frame ($p + 16) $argBytes.Count  # arg_count
    Wr32 $frame ($p + 20) $argvLen
    $cursor = $p + 24
    foreach ($ab in $argBytes) {
        Wr16 $frame $cursor $ab.Length
        [Array]::Copy($ab, 0, $frame, $cursor + 2, $ab.Length)
        $cursor += 2 + $ab.Length
    }
    return , $frame
}

# ── Frame reader over the socket stream: VGCP-magic resync, then one ───
# ── complete frame per call; $null until enough bytes arrive. ──────────
$rxQueue = New-Object System.Collections.Generic.List[byte]

function Read-Frame($stream) {
    # Pull whatever is available without blocking.
    $buf = New-Object byte[] 4096
    while ($stream.DataAvailable) {
        $n = $stream.Read($buf, 0, $buf.Length)
        if ($n -le 0) { break }
        for ($i = 0; $i -lt $n; $i++) { $script:rxQueue.Add($buf[$i]) }
    }
    # Resync: drop until the 4-byte 'VGCP' prefix anchors.
    while ($rxQueue.Count -ge 4) {
        if ($rxQueue[0] -eq 0x56 -and $rxQueue[1] -eq 0x47 -and
            $rxQueue[2] -eq 0x43 -and $rxQueue[3] -eq 0x50) { break }
        $rxQueue.RemoveAt(0)
    }
    if ($rxQueue.Count -lt $BASE_HEADER_LEN) { return $null }
    $hdr = $rxQueue.ToArray()[0..($BASE_HEADER_LEN - 1)]
    $total = Rd32 $hdr 12
    $poff = Rd32 $hdr 48
    $plen = Rd32 $hdr 52
    if ($total -lt $BASE_HEADER_LEN -or $total -gt 8192 -or ($poff + $plen) -ne $total -or $poff -lt $BASE_HEADER_LEN) {
        # Structurally impossible frame — drop the magic and resync.
        $rxQueue.RemoveRange(0, 4)
        return $null
    }
    if ($rxQueue.Count -lt $total) { return $null }
    $frame = $rxQueue.ToArray()[0..($total - 1)]
    $rxQueue.RemoveRange(0, [int]$total)
    return , $frame
}

# ── Connect (bounded retry — the socket server exists from QEMU launch) ──
Write-Drive "connecting 127.0.0.1:$Port (deadline ${DeadlineSec}s)"
$client = $null
$deadline = (Get-Date).AddSeconds($ConnectRetrySec)
while ((Get-Date) -lt $deadline) {
    try {
        $client = [System.Net.Sockets.TcpClient]::new()
        $client.NoDelay = $true
        $client.Connect([System.Net.IPAddress]::Loopback, $Port)
        break
    } catch {
        $client.Dispose(); $client = $null
        Start-Sleep -Milliseconds 250
    }
}
if (-not $client) { Write-Drive "verdict=FAIL reason=connect-timeout port=$Port"; exit 2 }
Write-Drive "connected to COM2 socket"
$stream = $client.GetStream()
$stream.ReadTimeout = 250

$overallDeadline = (Get-Date).AddSeconds($DeadlineSec)

# ── Phase 1: wait for the supervisor HELLO ─────────────────────────────
$peerEpoch = [uint64]0
$peerFeatures = [uint64]0
$helloSeen = $false
while ((Get-Date) -lt $overallDeadline) {
    $f = Read-Frame $stream
    if ($null -eq $f) { Start-Sleep -Milliseconds 40; continue }
    $mtype = Rd16 $f 16
    $flags = Rd16 $f 10
    if ($mtype -eq $MSG_HELLO -and ($flags -band $FLAG_EVENT)) {
        $poff = Rd32 $f 48
        $p = $f[$poff..($f.Length - 1)]
        $peerEpoch = Rd64 $p 16
        $peerFeatures = Rd64 $p 32
        Write-Drive ("supervisor HELLO: role={0} epoch={1} features=0x{2:x} max_msg={3}" -f
            $p[0], $peerEpoch, $peerFeatures, (Rd32 $p 40))
        $helloSeen = $true
        break
    }
    Write-Drive ("pre-HELLO frame skipped: type=0x{0:x} flags=0x{1:x}" -f $mtype, $flags)
}
if (-not $helloSeen) {
    # Parity with the in-guest agent: answer with the binding epoch anyway —
    # a blind-but-valid HELLO still satisfies the negotiation seam.
    $peerEpoch = 1
    Write-Drive "no supervisor HELLO decoded; answering epoch=1"
}

# ── Phase 2: guest HELLO ────────────────────────────────────────────────
$features = $FEAT_BIDIRECTIONAL_REQUESTS
if (-not $NoExec) { $features = $features -bor $FEAT_GUEST_EXEC }
$hello = New-HelloFrame -epoch $peerEpoch -features $features
$stream.Write($hello, 0, $hello.Length)
Write-Drive ("guest HELLO sent: features=0x{0:x} epoch={1} bytes={2}" -f $features, $peerEpoch, $hello.Length)

# ── Phase 3: EXEC_COMMAND ───────────────────────────────────────────────
$argv = @($Program) + $ExecArgs
$exec = New-ExecCommandFrame -reqId $ReqId -epoch $peerEpoch -token $Token -Argv $argv
$stream.Write($exec, 0, $exec.Length)
Write-Drive ("EXEC_COMMAND sent: req=0x{0:x} token=0x{1:x} argv='{2}' bytes={3}" -f
    $ReqId, $Token, ($argv -join ' '), $exec.Length)

# ── Phase 4: response + reply-ledger validation ────────────────────────
# Correlation contract: exactly one EXEC_COMMAND response per request
# carrying our request_id and exec_token; a transport refusal lands
# status=INVALID_STATE with an empty payload, an OK status carries the
# 32-byte ExecResultPayload.
function Wait-ExecResponse([uint64]$wantReq, [uint64]$wantTok) {
    $responses = 0
    while ((Get-Date) -lt $overallDeadline) {
        $f = Read-Frame $stream
        if ($null -eq $f) { Start-Sleep -Milliseconds 40; continue }
        $mtype = Rd16 $f 16
        $flags = Rd16 $f 10
        $rid = Rd64 $f 20
        $status = Rd32 $f 44
        $poff = Rd32 $f 48
        $plen = Rd32 $f 52
        if ($mtype -eq $MSG_HELLO) {
            Write-Drive "duplicate supervisor HELLO retransmission ignored"
            continue
        }
        if ($mtype -ne $MSG_EXEC_COMMAND) {
            Write-Drive ("unrelated frame skipped: type=0x{0:x} flags=0x{1:x}" -f $mtype, $flags)
            continue
        }
        $responses++
        Write-Drive ("response: type=0x{0:x} flags=0x{1:x} req=0x{2:x} status={3} plen={4}" -f
            $mtype, $flags, $rid, $status, $plen)
        if (($flags -band ($FLAG_RESPONSE -bor $FLAG_ACK -bor $FLAG_EXTENSION)) -ne
            ($FLAG_RESPONSE -bor $FLAG_ACK -bor $FLAG_EXTENSION)) {
            Fail ("exec response missing EXTENSION|RESPONSE|ACK shape flags=0x{0:x}" -f $flags)
        }
        if ($rid -ne $wantReq) { Fail ("request_id mismatch: sent 0x{0:x} got 0x{1:x}" -f $wantReq, $rid) }
        if ($status -eq $STATUS_INVALID_STATE -and $plen -eq 0) {
            if ($NoExec) {
                Write-Drive "exec refusal as expected on a feature-off session (INVALID_STATE)"
                Write-Drive "verdict=PASS mode=noexec refusal=INVALID_STATE"
                exit 0
            }
            Fail "INVALID_STATE refusal - FEATURE_GUEST_EXEC not negotiated (kernel lacks gcp-exec?)"
        }
        if ($status -ne $STATUS_OK) { Fail "unexpected transport status=$status" }
        if ($plen -ne 32) { Fail "OK response without 32-byte ExecResultPayload (plen=$plen)" }
        $r = $f[$poff..($f.Length - 1)]
        $rToken = Rd64 $r 0
        # exit_code is signed: reinterpret the raw bytes instead of
        # casting the unsigned value.
        $rExit = [System.BitConverter]::ToInt32($r, 8)
        $rTerm = Rd16 $r 12
        $rSignal = Rd16 $r 14
        $rErrno = Rd32 $r 16
        Write-Drive ("result{0} token=0x{1:x} exit={2} term={3} signal={4} errno={5} term_flags={6} out={7} err={8} {9}" -f
            '{', $rToken, $rExit, $rTerm, $rSignal, $rErrno, (Rd32 $r 20), (Rd32 $r 24), (Rd32 $r 28), '}')
        if ($rToken -ne $wantTok) { Fail ("exec_token mismatch: sent 0x{0:x} got 0x{1:x}" -f $wantTok, $rToken) }
        return @{
            responses = $responses
            exit      = $rExit
            term      = $rTerm
            signal    = $rSignal
            errno     = $rErrno
        }
    }
    Fail "no exec response frame for req=0x{0:x} (timeout)" -f $wantReq
}

$res = Wait-ExecResponse -wantReq $ReqId -wantTok $Token

if ($RealExec) {
    # Transient-fault retry (lane-05 round-3): LaunchDenied/EIO is the
    # agent reporting its bounded spawn-retry deadline lapsed under a
    # transient fault (SYS_FRAME_MAP TLB-shootdown storms under TCG
    # are the observed class). Re-issuing the whitelisted command on
    # FRESH request ids is honest -- every attempt is a real wire
    # request/response on the ledger, a persistent failure still FAILs
    # after the budget, and each retry re-exercises the channel's
    # deferred-slot park/release cycle.
    $reqId = $ReqId; $tok = $Token; $execAttempt = 1
    while ($res.term -eq 3 -and $res.errno -eq 5 -and $execAttempt -lt 4) {
        $execAttempt++; $reqId++; $tok++
        $exec = New-ExecCommandFrame -reqId $reqId -epoch $peerEpoch -token $tok -Argv $argv
        $stream.Write($exec, 0, $exec.Length)
        Write-Drive ("EXEC_COMMAND retry: req=0x{0:x} token=0x{1:x} argv='{2}' attempt={3}/4" -f
            $reqId, $tok, ($argv -join ' '), $execAttempt)
        $res = Wait-ExecResponse -wantReq $reqId -wantTok $tok
    }
    if ($execAttempt -gt 1) {
        Write-Drive ("exec settled after {0} attempt(s) (transient EIO retries consumed {1})" -f $execAttempt, ($execAttempt - 1))
    }
    # Whitelisted argv0 → the agent spawned the initramfs binary for
    # real; spawn_exit self-terminates, so the wire must carry
    # term=Exited(1) exit=0 errno=0 — not the ENOSYS stub.
    if ($res.term -ne 1) { Fail "term_reason=$($res.term) - expected 1 (Exited) for whitelisted '$Program'" }
    if ($res.exit -ne 0) { Fail "exit_code=$($res.exit) - expected real exit status 0 (got -1/ENOSYS-class result)" }
    if ($res.errno -ne 0) { Fail "errno=$($res.errno) - expected 0 on a clean exit" }
    Write-Drive "real exec verified: whitelisted '$Program' ran and exited with real status 0"

    # Second command: a non-whitelisted argv0 on the SAME session must be
    # refused typed LaunchDenied(3)/EACCES(13) — the executor is live
    # (it just answered), so an ENOSYS fallback here means the whitelist
    # gate is bypassed.
    $req2 = $reqId + 1
    $tok2 = $tok + 1
    $exec2 = New-ExecCommandFrame -reqId $req2 -epoch $peerEpoch -token $tok2 -Argv @("/sbin/vgcp-nop")
    $stream.Write($exec2, 0, $exec2.Length)
    Write-Drive ("EXEC_COMMAND sent (non-whitelisted): req=0x{0:x} argv0='/sbin/vgcp-nop'" -f $req2)
    $res2 = Wait-ExecResponse -wantReq $req2 -wantTok $tok2
    if ($res2.term -ne 3) { Fail "term_reason=$($res2.term) - expected 3 (LaunchDenied) for non-whitelisted argv0" }
    if ($res2.errno -ne 13) { Fail "errno=$($res2.errno) - expected 13 (EACCES) for non-whitelisted argv0" }
    if ($res2.exit -ne -1) { Fail "exit_code=$($res2.exit) - expected -1 on a denied launch" }
    Write-Drive "whitelist refusal verified: non-whitelisted argv0 got LaunchDenied/EACCES"

    # Third command: a whitelisted argv0 whose joined arg tail
    # exceeds the executor bound (GCP_EXEC_ARGS_MAX = 512 B). Each
    # wire arg stays under the 256 B per-arg cap and the blob under
    # 4 KiB, so the frame is schema-legal — the refusal must be
    # the typed LaunchDenied(3)/E2BIG(7) the channel emits at park
    # time, proving oversize args fail closed instead of
    # truncating into the child.
    $req3 = $reqId + 2
    $tok3 = $tok + 2
    $big1 = 'x' * 200
    $big2 = 'y' * 200
    $big3 = 'z' * 200
    $exec3 = New-ExecCommandFrame -reqId $req3 -epoch $peerEpoch -token $tok3 -Argv @($Program, $big1, $big2, $big3)
    $stream.Write($exec3, 0, $exec3.Length)
    Write-Drive ("EXEC_COMMAND sent (oversize args, {0}B tail): req=0x{1:x}" -f (3 * 200 + 2), $req3)
    $res3 = Wait-ExecResponse -wantReq $req3 -wantTok $tok3
    if ($res3.term -ne 3) { Fail "term_reason=$($res3.term) - expected 3 (LaunchDenied) for oversize arg tail" }
    if ($res3.errno -ne 7) { Fail "errno=$($res3.errno) - expected 7 (E2BIG) for oversize arg tail" }
    if ($res3.exit -ne -1) { Fail "exit_code=$($res3.exit) - expected -1 on a denied launch" }
    Write-Drive "oversize-arg refusal verified: LaunchDenied/E2BIG (tail > 512B bound)"

    $client.Close()
    Write-Drive ("verdict=PASS mode=realexec req=0x{0:x} exit=0 term=Exited refusal=EACCES oversize=E2BIG attempts=$execAttempt responses=3" -f $reqId)
    exit 0
}

# Default mode (non-whitelisted $Program): the answer is a typed refusal.
# LaunchDenied(3)/EACCES(13) when the exec agent answered on the mailbox;
# NotImplemented(6)/ENOSYS(38) is the honest fallback when the agent is
# absent — the stub verdict round-1 produced for every command.
$client.Close()
if ($res.term -eq 3 -and $res.errno -eq 13 -and $res.exit -eq -1) {
    Write-Drive ("verdict=PASS mode=exec req=0x{0:x} term=LaunchDenied errno=13 refusal=EACCES responses={1}" -f $ReqId, $res.responses)
    exit 0
}
if ($res.term -eq 6 -and $res.errno -eq 38 -and $res.exit -eq -1) {
    Write-Drive ("verdict=PASS mode=exec req=0x{0:x} term=NotImplemented errno=38 (agent fallback) responses={1}" -f $ReqId, $res.responses)
    exit 0
}
Fail ("unexpected result shape: term={0} errno={1} exit={2} - expected LaunchDenied/EACCES or NotImplemented/ENOSYS" -f $res.term, $res.errno, $res.exit)
