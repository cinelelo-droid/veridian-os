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
    [double]$ConnectRetrySec = 25,
    # lane-05 round-4: local file to stream into the guest's mounted
    # VRD1FS as FILE_PUSH chunks. The guest-side destination binds
    # positionally: '-FilePush local.bin /scratch.bin'.
    [string]$FilePush = "",
    [Parameter(Position = 0)]
<<<<<<< HEAD
    [string]$PushDest = "/scratch.bin",
    # lane-05 round-5: guest VRD1FS file to pull back over COM2 as
    # FILE_PULL responses (the symmetric direction). -PullOut names the
    # local output; -PullExpectFile a local file the pulled bytes must
    # equal exactly -- PASS requires the byte-exact compare.
    [string]$FilePull = "",
    [string]$PullOut = "",
    [string]$PullExpectFile = "",
    # Second pull -- a file the guest creates mid-run via its shell
    # 'write' verb; ENOENT retries ride until it exists.
    [string]$FilePull2 = "",
    [string]$PullOut2 = "",
    [string]$PullExpectFile2 = ""
=======
    [string]$PushDest = "/scratch.bin"
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
)

# RealExec defaults the program to the whitelisted initramfs payload
# unless the caller overrode -Program explicitly.
if ($RealExec -and $Program -eq "/sbin/vgcp-nop") { $Program = "/sbin/spawn_exit" }
# -FilePush rides the same real-exec session (the push runs only after
# the whitelisted exec ledger verified); a bare -FilePush implies it.
if ($FilePush -and -not $RealExec) {
    $RealExec = $true
    if ($Program -eq "/sbin/vgcp-nop") { $Program = "/sbin/spawn_exit" }
}
<<<<<<< HEAD
if (($FilePull -or $FilePull2) -and -not $RealExec) {
    $RealExec = $true
    if ($Program -eq "/sbin/vgcp-nop") { $Program = "/sbin/spawn_exit" }
}
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)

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
$MSG_FILE_PUSH = 0x8002
<<<<<<< HEAD
$MSG_FILE_PULL = 0x8003
$FEAT_BIDIRECTIONAL_REQUESTS = [uint64]0x1
$FEAT_GUEST_EXEC = ([uint64]1 -shl 32)
$FEAT_GUEST_FILE_PUSH = ([uint64]1 -shl 33)
$FEAT_GUEST_FILE_PULL = ([uint64]1 -shl 34)
=======
$FEAT_BIDIRECTIONAL_REQUESTS = [uint64]0x1
$FEAT_GUEST_EXEC = ([uint64]1 -shl 32)
$FEAT_GUEST_FILE_PUSH = ([uint64]1 -shl 33)
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
$STATUS_OK = 0
$STATUS_INVALID_STATE = 2
# lane-05 round-4 FILE_PUSH schema (shared/src/gcp_exec.rs):
# request  = token(8) flags(4) seq(4) file_off(4) total_len(4)
#            name_len(4) chunk_len(4) name[32] chunk[..]
# response = token(8) written(8) status(4) errno(4) — one per chunk.
$PUSH_PREFIX_LEN = 64
$PUSH_RESULT_LEN = 24
$PUSH_CHUNK_MAX = 1024
$PUSH_NAME_MAX = 32
$PUSH_TOTAL_MAX = 2048   # one VFS stage window — the guest refuses larger
$PUSH_FLAG_BEGIN = 0x1
$PUSH_FLAG_COMMIT = 0x2
$PUSH_ST_ACKED = 0
$PUSH_ST_COMMITTED = 1
$PUSH_ST_DENIED = 2
<<<<<<< HEAD
# lane-05 round-5 FILE_PULL schema (shared/src/gcp_exec.rs):
# request  = token(8) flags(4) seq(4) file_off(4) want_len(4)
#            name_len(4) rsvd(4) name[32]                    -- fixed 64 B
# response = token(8) flags(4) seq(4) file_off(4) total_len(4)
#            chunk_len(4) status(4) errno(4) chunk_sum(4) chunk[..]
$PULL_REQ_LEN = 64
$PULL_RESP_PREFIX = 40
$PULL_CHUNK_MAX = 1024
$PULL_NAME_MAX = 32
$PULL_TOTAL_MAX = 2048   # the pull stage is one VFS window -- the guest refuses larger
$PULL_FLAG_BEGIN = 0x1
$PULL_ST_DATA = 0
$PULL_ST_DONE = 1
$PULL_ST_DENIED = 2
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)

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

# -- FILE_PUSH chunk encoder (lane-05 round-4, 64 B prefix + chunk) --
# $Name is the ASCII destination (non-empty only on BEGIN); $Chunk is
# this seq's bytes (may be empty only when COMMIT is set). One chunk =
# one request frame; the peer answers each with a 24 B FilePushResult.
function New-FilePushFrame([uint64]$reqId, [uint64]$epoch, [uint64]$token,
                           [uint32]$flags, [uint32]$seq, [uint32]$off,
                           [uint32]$total, [AllowNull()][byte[]]$name, [byte[]]$chunk) {
    # $name may be $null (non-BEGIN chunks): PS5.1 unrolls an empty
    # [byte[]] back to $null through `if` expressions, so guard here —
    # name_len=0 then, and no [Array]::Copy ever sees a null source.
    $nameLen = 0
    if ($null -ne $name) { $nameLen = $name.Length }
    $plen = $PUSH_PREFIX_LEN + $chunk.Length
    $frame = New-Object byte[] ($BASE_HEADER_LEN + $plen)
    $frame[0] = 0x56; $frame[1] = 0x47; $frame[2] = 0x43; $frame[3] = 0x50
    Wr16 $frame 4 1
    Wr16 $frame 6 1            # negotiated minor
    Wr16 $frame 8 $BASE_HEADER_LEN
    Wr16 $frame 10 $FLAG_EXTENSION
    Wr32 $frame 12 ($BASE_HEADER_LEN + $plen)
    Wr16 $frame 16 $MSG_FILE_PUSH
    Wr64 $frame 20 $reqId
    Wr64 $frame 28 $epoch
    Wr32 $frame 48 $BASE_HEADER_LEN
    Wr32 $frame 52 $plen
    $p = $BASE_HEADER_LEN
    Wr64 $frame $p $token
    Wr32 $frame ($p + 8) $flags
    Wr32 $frame ($p + 12) $seq
    Wr32 $frame ($p + 16) $off
    Wr32 $frame ($p + 20) $total
    Wr32 $frame ($p + 24) $nameLen
    Wr32 $frame ($p + 28) $chunk.Length
    if ($nameLen -gt 0) { [Array]::Copy($name, 0, $frame, $p + 32, $nameLen) }
    if ($chunk.Length -gt 0) {
        [Array]::Copy($chunk, 0, $frame, $p + $PUSH_PREFIX_LEN, $chunk.Length)
    }
    return , $frame
}

<<<<<<< HEAD
# -- FILE_PULL request encoder (lane-05 round-5, fixed 64 B payload) ----
# The pull request never carries file bytes: BEGIN opens (or re-arms)
# the stream with the source name; later windows ask for seq/off with a
# want_len. The peer answers each with a 40 B FilePullResp prefix + one
# chunk. $Name is non-empty only on BEGIN (schema forbids it elsewhere).
function New-FilePullFrame([uint64]$reqId, [uint64]$epoch, [uint64]$token,
                           [uint32]$flags, [uint32]$seq, [uint32]$off,
                           [uint32]$want, [AllowNull()][byte[]]$name) {
    $nameLen = 0
    if ($null -ne $name) { $nameLen = $name.Length }
    $frame = New-Object byte[] ($BASE_HEADER_LEN + $PULL_REQ_LEN)
    $frame[0] = 0x56; $frame[1] = 0x47; $frame[2] = 0x43; $frame[3] = 0x50
    Wr16 $frame 4 1
    Wr16 $frame 6 1            # negotiated minor
    Wr16 $frame 8 $BASE_HEADER_LEN
    Wr16 $frame 10 $FLAG_EXTENSION
    Wr32 $frame 12 ($BASE_HEADER_LEN + $PULL_REQ_LEN)
    Wr16 $frame 16 $MSG_FILE_PULL
    Wr64 $frame 20 $reqId
    Wr64 $frame 28 $epoch
    Wr32 $frame 48 $BASE_HEADER_LEN
    Wr32 $frame 52 $PULL_REQ_LEN
    $p = $BASE_HEADER_LEN
    Wr64 $frame $p $token
    Wr32 $frame ($p + 8) $flags
    Wr32 $frame ($p + 12) $seq
    Wr32 $frame ($p + 16) $off
    Wr32 $frame ($p + 20) $want
    Wr32 $frame ($p + 24) $nameLen
    # word 28 stays zero (reserved) -- the zeroed frame already pins it.
    if ($nameLen -gt 0) { [Array]::Copy($name, 0, $frame, $p + 32, $nameLen) }
    return , $frame
}

# FNV-1a-32 over a pulled chunk -- the FilePullResp.chunk_sum word
# (shared::pull_chunk_sum). Detection, not a MAC: a torn stage or wire
# splice is caught here before a byte reaches the output file.
function Get-PullSum([byte[]]$chunk) {
    # PS5.1 arithmetic note: uint32*int32 promotes before -band and the
    # widening conversion throws on overflow; a uint64 -band a negative
    # hex literal is likewise broken. [long] operands keep FNV-1a honest —
    # int64 -band int64 masks correctly — with [uint32] only on the way out.
    [long]$h = 2166136261
    foreach ($b in $chunk) { $h = (($h -bxor [long]$b) * 16777619) -band 0xFFFFFFFFL }
    return [uint32]$h
}

=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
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
if ($FilePush) { $features = $features -bor $FEAT_GUEST_FILE_PUSH }
<<<<<<< HEAD
if ($FilePull -or $FilePull2) { $features = $features -bor $FEAT_GUEST_FILE_PULL }
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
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

# -- FILE_PUSH result waiter (lane-05 round-4) ------------------------
# Same ledger contract as Wait-ExecResponse: exactly one FILE_PUSH
# response per chunk, correlated on (request_id, push_token); the
# transport-level INVALID_STATE refusal (empty payload) surfaces as
# $res.transport so the caller can name it.
function Wait-PushResponse([uint64]$wantReq, [uint64]$wantTok) {
    while ((Get-Date) -lt $overallDeadline) {
        $f = Read-Frame $stream
        if ($null -eq $f) { Start-Sleep -Milliseconds 40; continue }
        $mtype = Rd16 $f 16
        $flags = Rd16 $f 10
        $rid = Rd64 $f 20
        $status = Rd32 $f 44
        $poff = Rd32 $f 48
        $plen = Rd32 $f 52
        if ($mtype -eq $MSG_HELLO) { continue }
        if ($mtype -ne $MSG_FILE_PUSH) {
            Write-Drive ("push wait: unrelated frame skipped type=0x{0:x} flags=0x{1:x}" -f $mtype, $flags)
            continue
        }
        Write-Drive ("push response: flags=0x{0:x} req=0x{1:x} status={2} plen={3}" -f
            $flags, $rid, $status, $plen)
        if (($flags -band ($FLAG_RESPONSE -bor $FLAG_ACK -bor $FLAG_EXTENSION)) -ne
            ($FLAG_RESPONSE -bor $FLAG_ACK -bor $FLAG_EXTENSION)) {
            Fail ("push response missing EXTENSION|RESPONSE|ACK shape flags=0x{0:x}" -f $flags)
        }
        if ($rid -ne $wantReq) { Fail ("push request_id mismatch: sent 0x{0:x} got 0x{1:x}" -f $wantReq, $rid) }
        if ($status -eq $STATUS_INVALID_STATE -and $plen -eq 0) {
            return @{ transport = $true }
        }
        if ($status -ne $STATUS_OK) { Fail "push transport status=$status" }
        if ($plen -ne $PUSH_RESULT_LEN) { Fail "push OK response without 24B FilePushResult (plen=$plen)" }
        $r = $f[$poff..($f.Length - 1)]
        $rTok = Rd64 $r 0
        $rWritten = Rd64 $r 8
        $rStatus = Rd32 $r 16
        $rErrno = Rd32 $r 20
        Write-Drive ("push result: token=0x{0:x} written={1} status={2} errno={3}" -f
            $rTok, $rWritten, $rStatus, $rErrno)
        if ($rTok -ne $wantTok) { Fail ("push_token mismatch: sent 0x{0:x} got 0x{1:x}" -f $wantTok, $rTok) }
        return @{
            transport = $false
            written   = $rWritten
            status    = $rStatus
            errno     = $rErrno
        }
    }
    Fail "no push response frame for req=0x{0:x} (timeout)" -f $wantReq
}

<<<<<<< HEAD
# -- FILE_PULL response waiter (lane-05 round-5) ------------------------
# Same ledger contract as Wait-PushResponse -- one response per request,
# correlated on (request_id, pull_token) -- except the payload now
# carries the data: 40 B FilePullResp prefix + one chunk, integrity-
# checked against chunk_sum (FNV-1a-32) before the caller sees a byte.
function Wait-PullResponse([uint64]$wantReq, [uint64]$wantTok) {
    while ((Get-Date) -lt $overallDeadline) {
        $f = Read-Frame $stream
        if ($null -eq $f) { Start-Sleep -Milliseconds 40; continue }
        $mtype = Rd16 $f 16
        $flags = Rd16 $f 10
        $rid = Rd64 $f 20
        $status = Rd32 $f 44
        $poff = Rd32 $f 48
        $plen = Rd32 $f 52
        if ($mtype -eq $MSG_HELLO) { continue }
        if ($mtype -ne $MSG_FILE_PULL) {
            Write-Drive ("pull wait: unrelated frame skipped type=0x{0:x} flags=0x{1:x}" -f $mtype, $flags)
            continue
        }
        Write-Drive ("pull response: flags=0x{0:x} req=0x{1:x} status={2} plen={3}" -f
            $flags, $rid, $status, $plen)
        if (($flags -band ($FLAG_RESPONSE -bor $FLAG_ACK -bor $FLAG_EXTENSION)) -ne
            ($FLAG_RESPONSE -bor $FLAG_ACK -bor $FLAG_EXTENSION)) {
            Fail ("pull response missing EXTENSION|RESPONSE|ACK shape flags=0x{0:x}" -f $flags)
        }
        if ($rid -ne $wantReq) { Fail ("pull request_id mismatch: sent 0x{0:x} got 0x{1:x}" -f $wantReq, $rid) }
        if ($status -eq $STATUS_INVALID_STATE -and $plen -eq 0) {
            return @{ transport = $true }
        }
        if ($status -ne $STATUS_OK) { Fail "pull transport status=$status" }
        if ($plen -lt $PULL_RESP_PREFIX) { Fail "pull OK response under the 40B prefix (plen=$plen)" }
        $r = $f[$poff..($f.Length - 1)]
        $rTok = Rd64 $r 0
        $rFlags = Rd32 $r 8
        $rSeq = Rd32 $r 12
        $rOff = Rd32 $r 16
        $rTotal = Rd32 $r 20
        $rClen = Rd32 $r 24
        $rStatus = Rd32 $r 28
        $rErrno = Rd32 $r 32
        $rSum = Rd32 $r 36
        if ($plen -ne ($PULL_RESP_PREFIX + $rClen)) {
            Fail "pull response length incoherent: plen=$plen prefix+chunk=$($PULL_RESP_PREFIX + $rClen)"
        }
        $chunk = [byte[]]@()
        if ($rClen -gt 0) { $chunk = [byte[]]$r[$PULL_RESP_PREFIX..($r.Length - 1)] }
        Write-Drive ("pull result: token=0x{0:x} flags=0x{1:x} seq={2} off={3} total={4} clen={5} status={6} errno={7} sum=0x{8:x}" -f
            $rTok, $rFlags, $rSeq, $rOff, $rTotal, $rClen, $rStatus, $rErrno, $rSum)
        if ($rTok -ne $wantTok) { Fail ("pull_token mismatch: sent 0x{0:x} got 0x{1:x}" -f $wantTok, $rTok) }
        if ($rClen -gt 0 -and (Get-PullSum $chunk) -ne $rSum) {
            Fail ("pull chunk_sum mismatch: wire=0x{0:x} computed=0x{1:x} seq={2}" -f $rSum, (Get-PullSum $chunk), $rSeq)
        }
        return @{
            transport = $false
            denied    = ($rStatus -eq $PULL_ST_DENIED)
            flags     = $rFlags
            seq       = $rSeq
            off       = $rOff
            total     = $rTotal
            clen      = $rClen
            status    = $rStatus
            errno     = $rErrno
            chunk     = $chunk
        }
    }
    Fail "no pull response frame for req=0x{0:x} (timeout)" -f $wantReq
}

=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
# Streams $FilePush into the guest VFS as $PushDest via FILE_PUSH
# chunks, then runs the typed-refusal probes (oversize -> EFBIG, bad
# name -> EINVAL). Called only after the exec ledger verified.
function Invoke-FilePush {
    if (($peerFeatures -band $FEAT_GUEST_FILE_PUSH) -eq 0) {
        Fail ("FILE_PUSH not negotiated (peer features=0x{0:x} lack bit33) - kernel lacks gcp-exec?" -f $peerFeatures)
    }
    if (-not (Test-Path -LiteralPath $FilePush -PathType Leaf)) {
        Fail "FilePush source '$FilePush' not found"
    }
    $bytes = [System.IO.File]::ReadAllBytes($FilePush)
    $total = $bytes.Length
    if ($total -lt 1) { Fail "FilePush source is empty" }
    if ($total -gt $PUSH_TOTAL_MAX) {
        Fail "FilePush source $total bytes exceeds the $PUSH_TOTAL_MAX-byte transfer bound"
    }
    $dest = $PushDest.TrimStart('/')
    if ($dest.Length -eq 0 -or $dest.Length -gt $PUSH_NAME_MAX) {
        Fail "push dest '$PushDest' -> '$dest' outside the 1..$PUSH_NAME_MAX name bound"
    }
    foreach ($c in $dest.ToCharArray()) {
        if (-not ([char]::IsLetterOrDigit($c) -or $c -eq '_' -or $c -eq '.' -or $c -eq '-')) {
            Fail "push dest '$dest' carries an illegal name byte '$c'"
        }
    }
    $nameBytes = [System.Text.Encoding]::ASCII.GetBytes($dest)
    $ptok = $Token + 100
    $nchunks = [int][math]::Ceiling($total / $PUSH_CHUNK_MAX)
    Write-Drive ("FILE_PUSH begin: src='{0}' dest='/{1}' bytes={2} chunks={3} token=0x{4:x}" -f
        $FilePush, $dest, $total, $nchunks, $ptok)
    # VFS bring-up can lag the exec agent — a DENIED/ENODEV answer means
    # the guest file sink is absent yet, so the whole stream retries on a
    # bounded budget (a persistent failure still FAILs the run).
    $done = $false; $attempt = 0
    while (-not $done -and $attempt -lt 12 -and (Get-Date) -lt $overallDeadline) {
        $attempt++
        $retry = $false
        for ($i = 0; $i -lt $nchunks -and -not $retry; $i++) {
            $off = $i * $PUSH_CHUNK_MAX
            $clen = [math]::Min($PUSH_CHUNK_MAX, $total - $off)
            $chunk = New-Object byte[] $clen
            [Array]::Copy($bytes, $off, $chunk, 0, $clen)
            $fl = [uint32]0
            if ($i -eq 0) { $fl = $fl -bor $PUSH_FLAG_BEGIN }
            if ($i -eq $nchunks - 1) { $fl = $fl -bor $PUSH_FLAG_COMMIT }
            $nm = if ($i -eq 0) { $nameBytes } else { [byte[]]@() }
            $req = $ReqId + 200 + ($attempt * 16) + $i
            $frame = New-FilePushFrame -reqId $req -epoch $peerEpoch -token $ptok `
                -flags $fl -seq $i -off $off -total $total -name $nm -chunk $chunk
            $stream.Write($frame, 0, $frame.Length)
            Write-Drive ("FILE_PUSH chunk: req=0x{0:x} seq={1} off={2} len={3} flags=0x{4:x}" -f
                $req, $i, $off, $clen, $fl)
            $r = Wait-PushResponse -wantReq $req -wantTok $ptok
            if ($r.transport) {
                Fail "push chunk refused at transport (INVALID_STATE) - feature negotiated but not admitted?"
            }
            if ($r.status -eq $PUSH_ST_DENIED) {
                if ($r.errno -eq 19) {
                    Write-Drive ("push attempt {0} seq {1}: DENIED/ENODEV (vfs not up yet) - restarting stream" -f $attempt, $i)
                    $retry = $true
                    break
                }
                Fail ("push denied: seq={0} errno={1} (expected ACKED/COMMITTED)" -f $i, $r.errno)
            }
            if ($i -lt $nchunks - 1) {
                if ($r.status -ne $PUSH_ST_ACKED) { Fail "midstream chunk seq=$i status=$($r.status) - expected ACKED" }
                if ($r.written -ne ($off + $clen)) { Fail "midstream written=$($r.written) - expected $($off + $clen)" }
            } else {
                if ($r.status -ne $PUSH_ST_COMMITTED) { Fail "final chunk status=$($r.status) - expected COMMITTED" }
                if ($r.written -ne $total) { Fail "committed written=$($r.written) - expected $total" }
            }
        }
        if ($retry) { Start-Sleep -Seconds 3 } else { $done = $true }
    }
    if (-not $done) { Fail "FILE_PUSH never committed after $attempt attempt(s) (ENODEV persists)" }
    Write-Drive ("push committed: dest='/{0}' bytes={1} chunks={2} attempts={3}" -f
        $dest, $total, $nchunks, $attempt)

    # Probe 1 — oversize stream: BEGIN declares total_len > the 2048-byte
    # VFS stage ceiling. Schema-legal (chunk extent stays inside the
    # declared total) so the refusal must be the typed DENIED/EFBIG(27)
    # the bridge emits on policy, not a transport drop.
    $probeReq = $ReqId + 900
    $big = New-Object byte[] 16
    $frame = New-FilePushFrame -reqId $probeReq -epoch $peerEpoch -token ($ptok + 1) `
        -flags $PUSH_FLAG_BEGIN -seq 0 -off 0 -total ($PUSH_TOTAL_MAX + 1) -name $nameBytes -chunk $big
    $stream.Write($frame, 0, $frame.Length)
    $pr = Wait-PushResponse -wantReq $probeReq -wantTok ($ptok + 1)
    if ($pr.transport -or $pr.status -ne $PUSH_ST_DENIED -or $pr.errno -ne 27) {
        Fail "oversize probe: expected DENIED/EFBIG(27), got status=$($pr.status) errno=$($pr.errno)"
    }
    Write-Drive "oversize stream refused typed: DENIED/EFBIG (total > 2048B stage bound)"

    # Probe 2 — illegal destination name: '../evil' fails the VFS name
    # policy (leading '.', '/' inside) — typed DENIED/EINVAL(22).
    $probeReq++
    $badName = [System.Text.Encoding]::ASCII.GetBytes("../evil")
    $tiny = New-Object byte[] 8
    $frame = New-FilePushFrame -reqId $probeReq -epoch $peerEpoch -token ($ptok + 2) `
        -flags ($PUSH_FLAG_BEGIN -bor $PUSH_FLAG_COMMIT) -seq 0 -off 0 -total 8 -name $badName -chunk $tiny
    $stream.Write($frame, 0, $frame.Length)
    $pr = Wait-PushResponse -wantReq $probeReq -wantTok ($ptok + 2)
    if ($pr.transport -or $pr.status -ne $PUSH_ST_DENIED -or $pr.errno -ne 22) {
        Fail "bad-name probe: expected DENIED/EINVAL(22), got status=$($pr.status) errno=$($pr.errno)"
    }
    Write-Drive "illegal-name stream refused typed: DENIED/EINVAL ('../evil')"
}

<<<<<<< HEAD
# Pulls $guestName from the guest's mounted VFS via FILE_PULL windows --
# the symmetric direction of Invoke-FilePush: a BEGIN request makes the
# agent stage the file (STAT/OPEN/READ into the shared pull page), then
# stop-and-wait window requests walk the staged bytes home. DENIED/
# ENOENT(2) and ENODEV(19) retry on a bounded budget -- the source may
# not exist yet (pull#2's file is written by a shell step that lands
# mid-battery); every other refusal FAILs. The byte-exact compare
# against -PullExpectFile is the proof bar. -RunProbes then asserts the
# typed refusals (missing file -> ENOENT, illegal name -> EINVAL, an
# unbound stream token -> EINVAL) stay fail-closed.
function Invoke-FilePull([string]$guestName, [string]$outPath, [string]$expectFile,
                         [uint64]$tokBase, [uint64]$reqBase, [bool]$RunProbes) {
    if (($peerFeatures -band $FEAT_GUEST_FILE_PULL) -eq 0) {
        Fail ("FILE_PULL not negotiated (peer features=0x{0:x} lack bit34) - kernel lacks gcp-exec?" -f $peerFeatures)
    }
    $src = $guestName.TrimStart('/')
    if ($src.Length -eq 0 -or $src.Length -gt $PULL_NAME_MAX) {
        Fail "pull source '$guestName' -> '$src' outside the 1..$PULL_NAME_MAX name bound"
    }
    if ($src[0] -eq '.') { Fail "pull source '$src' leads with '.' - the VFS name policy refuses it" }
    foreach ($c in $src.ToCharArray()) {
        if (-not ([char]::IsLetterOrDigit($c) -or $c -eq '_' -or $c -eq '.' -or $c -eq '-')) {
            Fail "pull source '$src' carries an illegal name byte '$c'"
        }
    }
    $nameBytes = [System.Text.Encoding]::ASCII.GetBytes($src)
    $expect = $null
    if ($expectFile) {
        if (-not (Test-Path -LiteralPath $expectFile -PathType Leaf)) {
            Fail "PullExpectFile '$expectFile' not found"
        }
        $expect = [System.IO.File]::ReadAllBytes($expectFile)
    }
    $ptok = $tokBase
    Write-Drive ("FILE_PULL begin: src='/{0}' out='{1}' token=0x{2:x}" -f $src, $outPath, $ptok)

    $done = $false; $attempt = 0
    while (-not $done -and (Get-Date) -lt $overallDeadline) {
        $attempt++
        $req = $reqBase + ($attempt * 64)
        $frame = New-FilePullFrame -reqId $req -epoch $peerEpoch -token $ptok `
            -flags $PULL_FLAG_BEGIN -seq 0 -off 0 -want $PULL_CHUNK_MAX -name $nameBytes
        $stream.Write($frame, 0, $frame.Length)
        Write-Drive ("FILE_PULL request: req=0x{0:x} BEGIN seq=0 off=0 want={1} name='{2}'" -f
            $req, $PULL_CHUNK_MAX, $src)
        $r = Wait-PullResponse -wantReq $req -wantTok $ptok
        if ($r.transport) {
            Fail "pull BEGIN refused at transport (INVALID_STATE) - feature negotiated but not admitted?"
        }
        if ($r.denied) {
            if ($r.errno -eq 2 -or $r.errno -eq 19) {
                Write-Drive ("pull attempt {0}: DENIED/errno={1} (source not staged yet) - retrying" -f $attempt, $r.errno)
                Start-Sleep -Seconds 3
                continue
            }
            Fail ("pull BEGIN denied: errno={0} (expected DATA/DONE)" -f $r.errno)
        }
        # First window -- the BEGIN answer opens the stream: seq 0,
        # off 0, BEGIN flag set, authoritative total_len.
        if (($r.flags -band $PULL_FLAG_BEGIN) -eq 0) { Fail "pull seq-0 response missing BEGIN flag" }
        if ($r.seq -ne 0 -or $r.off -ne 0) {
            Fail "pull seq-0 response seq=$($r.seq) off=$($r.off) - expected 0/0"
        }
        $total = $r.total
        if ($total -lt 1 -or $total -gt $PULL_TOTAL_MAX) {
            Fail "pull total=$total outside the 1..$PULL_TOTAL_MAX stage bound"
        }
        if ($r.clen -lt 1 -or $r.clen -gt $PULL_CHUNK_MAX -or $r.clen -gt $total) {
            Fail "pull first chunk len=$($r.clen) incoherent (total=$total)"
        }
        $all = New-Object System.Collections.Generic.List[byte]
        $all.AddRange([byte[]]$r.chunk)
        $served = $r.clen
        $seq = 1
        while ($r.status -ne $PULL_ST_DONE) {
            $want = [math]::Min($PULL_CHUNK_MAX, $total - $served)
            $req2 = $reqBase + ($attempt * 64) + $seq
            $frame = New-FilePullFrame -reqId $req2 -epoch $peerEpoch -token $ptok `
                -flags 0 -seq $seq -off $served -want $want -name ([byte[]]@())
            $stream.Write($frame, 0, $frame.Length)
            Write-Drive ("FILE_PULL request: req=0x{0:x} seq={1} off={2} want={3}" -f $req2, $seq, $served, $want)
            $r = Wait-PullResponse -wantReq $req2 -wantTok $ptok
            if ($r.transport) { Fail "pull data request refused at transport (INVALID_STATE)" }
            if ($r.denied) {
                Fail ("pull window denied: seq={0} errno={1} - expected DATA/DONE" -f $seq, $r.errno)
            }
            if ($r.seq -ne $seq -or $r.off -ne $served) {
                Fail "pull window echo mismatch: got seq=$($r.seq) off=$($r.off), expected $seq/$served"
            }
            if ($r.total -ne $total) {
                Fail "pull total changed mid-stream: was $total now $($r.total)"
            }
            if ($r.clen -lt 1 -or $r.clen -gt $want -or ($served + $r.clen) -gt $total) {
                Fail "pull window len=$($r.clen) incoherent (want=$want served=$served total=$total)"
            }
            $all.AddRange([byte[]]$r.chunk)
            $served += $r.clen
            $seq++
        }
        if ($served -ne $total) { Fail "pull served=$served short of total=$total" }
        $pulled = $all.ToArray()
        if ($null -ne $expect) {
            if ($pulled.Length -ne $expect.Length) {
                Fail "pull byte-compare: got $($pulled.Length)B, expected $($expect.Length)B"
            }
            for ($i = 0; $i -lt $expect.Length; $i++) {
                if ($pulled[$i] -ne $expect[$i]) {
                    Fail ("pull byte-compare: first diff at off {0} (got 0x{1:x} expected 0x{2:x})" -f $i, $pulled[$i], $expect[$i])
                }
            }
        }
        if ($outPath) {
            [System.IO.File]::WriteAllBytes($outPath, $pulled)
        }
        Write-Drive ("FILE_PULL complete: src='/{0}' bytes={1} windows={2} attempts={3} out='{4}'" -f
            $src, $pulled.Length, $seq, $attempt, $outPath)
        $done = $true
    }
    if (-not $done) { Fail "FILE_PULL never completed after $attempt attempt(s)" }

    if ($RunProbes) {
        # Probe 1 -- guaranteed-missing name: the agent's STAT misses on
        # the mounted volume, so the typed DENIED/ENOENT(2) comes back
        # off the pull ring (not a transport drop, not a hang).
        $probeReq = $reqBase + 960
        $noName = [System.Text.Encoding]::ASCII.GetBytes("no_such_pull_probe")
        $frame = New-FilePullFrame -reqId $probeReq -epoch $peerEpoch -token ($ptok + 1) `
            -flags $PULL_FLAG_BEGIN -seq 0 -off 0 -want 64 -name $noName
        $stream.Write($frame, 0, $frame.Length)
        $pr = Wait-PullResponse -wantReq $probeReq -wantTok ($ptok + 1)
        if ($pr.transport -or -not $pr.denied -or $pr.errno -ne 2) {
            Fail "missing-file probe: expected DENIED/ENOENT(2), got denied=$($pr.denied) errno=$($pr.errno)"
        }
        Write-Drive "missing-file pull refused typed: DENIED/ENOENT ('no_such_pull_probe')"

        # Probe 2 -- illegal source name: '../evil' trips the bridge-side
        # VFS name policy before the agent sees it -> DENIED/EINVAL(22).
        $probeReq++
        $badName = [System.Text.Encoding]::ASCII.GetBytes("../evil")
        $frame = New-FilePullFrame -reqId $probeReq -epoch $peerEpoch -token ($ptok + 2) `
            -flags $PULL_FLAG_BEGIN -seq 0 -off 0 -want 64 -name $badName
        $stream.Write($frame, 0, $frame.Length)
        $pr = Wait-PullResponse -wantReq $probeReq -wantTok ($ptok + 2)
        if ($pr.transport -or -not $pr.denied -or $pr.errno -ne 22) {
            Fail "bad-name pull probe: expected DENIED/EINVAL(22), got denied=$($pr.denied) errno=$($pr.errno)"
        }
        Write-Drive "illegal-name pull refused typed: DENIED/EINVAL ('../evil')"

        # Probe 3 -- data request on a token with no open stream: the
        # bridge's stream ledger rejects it -> DENIED/EINVAL(22).
        $probeReq++
        $frame = New-FilePullFrame -reqId $probeReq -epoch $peerEpoch -token ($ptok + 3) `
            -flags 0 -seq 1 -off 0 -want 64 -name ([byte[]]@())
        $stream.Write($frame, 0, $frame.Length)
        $pr = Wait-PullResponse -wantReq $probeReq -wantTok ($ptok + 3)
        if ($pr.transport -or -not $pr.denied -or $pr.errno -ne 22) {
            Fail "unbound-stream pull probe: expected DENIED/EINVAL(22), got denied=$($pr.denied) errno=$($pr.errno)"
        }
        Write-Drive "unbound-stream pull refused typed: DENIED/EINVAL (no open stream for token)"
    }
}

=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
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

<<<<<<< HEAD
    if ($FilePush -or $FilePull -or $FilePull2) {
        # Push first when both run -- pull#1 reads the file the push
        # just committed (the symmetric round-trip proof).
        if ($FilePush) { Invoke-FilePush }
        $pulls = 0
        if ($FilePull) {
            Invoke-FilePull -guestName $FilePull -outPath $PullOut -expectFile $PullExpectFile `
                -tokBase ($Token + 200) -reqBase ($reqId + 400) -RunProbes $true
            $pulls++
        }
        if ($FilePull2) {
            Invoke-FilePull -guestName $FilePull2 -outPath $PullOut2 -expectFile $PullExpectFile2 `
                -tokBase ($Token + 300) -reqBase ($reqId + 1600) -RunProbes $false
            $pulls++
        }
        $client.Close()
        $mode = "realexec"
        $tags = @()
        if ($FilePush) { $mode += "+filepush"; $tags += "push=COMMITTED" }
        if ($pulls -gt 0) { $mode += ("+filepull" * $pulls); $tags += "pulls=$pulls" }
        $probeList = "EFBIG,EINVAL"
        if ($FilePull) { $probeList += ",ENOENT,EINVALx2" }
        Write-Drive ("verdict=PASS mode={0} req=0x{1:x} exit=0 term=Exited refusal=EACCES oversize=E2BIG {2} probes={3} execAttempts={4} responses=4" -f
            $mode, $reqId, ($tags -join ' '), $probeList, $execAttempt)
=======
    if ($FilePush) {
        Invoke-FilePush
        $client.Close()
        Write-Drive ("verdict=PASS mode=realexec+filepush req=0x{0:x} exit=0 term=Exited refusal=EACCES oversize=E2BIG push=COMMITTED probes=EFBIG,EINVAL attempts=$execAttempt responses=4" -f $reqId)
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
        exit 0
    }

    $client.Close()
    Write-Drive ("verdict=PASS mode=realexec req=0x{0:x} exit=0 term=Exited refusal=EACCES oversize=E2BIG execAttempts=$execAttempt responses=3" -f $reqId)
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
