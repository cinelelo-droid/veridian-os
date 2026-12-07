# `[D3] FAIL reason=vfs-read-range` — classification and disposition

Lane `alpha/l2-vfs`. Raised by Lane 9's boot gate, which refused to classify
the line and correctly declined to add it to their known-red table: the VFS
surface is this lane's.

## What emits it

One site, in the **driver's scripted evidence client** — not in `vfs_server`'s
read arm and not in the provider's range admission:

```
crates/virtio-blk-driver/src/main.rs:1869   (before this change)
    if received < 768 {
        print("[D3] FAIL reason=vfs-read-range\n");
        park();
    }
```

`vfs_client_leg` (same file, from line 1762) looks up `vfs`, HELLOs it, OPENs
`multisector.bin`, issues **one** `READ` of 768 bytes, pulls the reply stream
word by word (`D3_OP_NEXT`), and then requires that it received all 768 bytes.
It is the `storage-d1` profile's D3 evidence leg (`tools/run-r27-svc-tcg.sh`
builds the driver with `--features storage-d1`, line 219).

## What actually happens

`READ` clamps its length word to the per-session stage, by contract:

```
shared/src/d3_contract.rs:326      pub const D3_VFS_SESS_STAGE: usize = 512;
crates/vfs-server-core/src/lib.rs  let len = core::cmp::min(out[6] as usize, D3_VFS_SESS_STAGE);
crates/vfs-server-core/src/lib.rs  // "len clamps to the band, never a refusal."
```

So a 768-byte request stages 512 bytes, arms a 64-word pull, and the pull ends
with `DONE`. The historical capture shows exactly that, in that order:

```
kernel/logs/r39-8/logs/r28-5-svc-tcg.log:805
[D3] read DONE at received=512
kernel/logs/r39-8/logs/r28-5-svc-tcg.log:806
[D3] FAIL reason=vfs-read-range
```

Same line in `kernel/logs/cap-r1-corr/svc-tcg/logs/r28-5-svc-tcg.log:738` and
`kernel/logs/solo-integration/a-ipc-corr.cmd.txt:136` ("read DONE at
received=512").

## Classification: (c), with a client-side defect

* The **read path is correct**. `READ` clamps; `READ_BULK` raises the window to
  `D3_BULK_MAX` (4096) for callers that want a larger one; the fd cursor
  advances so consecutive `READ`s tile the file. All three are now pinned on
  the host (below).
* The **diagnostic was unsatisfiable**. A single `READ` of 768 bytes can never
  deliver 768 bytes on this wire, so the FAIL branch was reachable on every
  boot of that profile regardless of server behaviour. It was carried for three
  cycles as "pre-existing baseline drift" (`docs/corr/A-IPC-1-CORRECTIVE.md:102`,
  `docs/reviews/REV-ULIB-1.md:36`), which is what a permanently-red line
  becomes when nobody owns it.
* It is **not** a short read, not a lost reply, and not a device error: the
  stream terminated cleanly with `DONE` after a full stage.

## Disposition

1. **Client fixed** (`crates/virtio-blk-driver/src/main.rs`, `vfs_client_leg`):
   it now walks `D3_VFS_SESS_STAGE`-sized windows (`want = min(768 - received,
   D3_VFS_SESS_STAGE)`), re-issuing `READ` and pulling each stage, so the leg
   either passes with 768 bytes or fails for a real reason.
2. **The leftover diagnostic is classifiable**: the tag is now
   `vfs-read-short` and the line states the expected shape and the rule —

   ```
   [D3] FAIL reason=vfs-read-short want=768 got=<n> (READ clamps to D3_VFS_SESS_STAGE; client re-issues per window)
   ```

   — and it also only fires when a window delivered **nothing** (a genuinely
   short stream), not when a window delivered exactly one stage.
3. **Host tests** (`crates/vfs-server-core/src/lib.rs`), three new cases, all
   passing, which pin the rule the old client got wrong:

   * `read_clamps_to_the_session_stage_and_a_windowed_client_gets_everything`
     — 768 bytes = two windows (512 + 256), each window one stage, the
     concatenation byte-identical to the file.
   * `one_read_past_the_stage_delivers_exactly_one_stage` — one `READ` of 768
     delivers exactly 512 and then `DONE`. *This is the assertion the old
     client implicitly denied; with the old expectation
     (`pulled.len() == 768`) it fails.*
   * `bulk_read_delivers_a_768_byte_file_in_one_request` — `READ_BULK` delivers
     the whole file in one request, the op a windowed caller can use instead.

```
cargo test --manifest-path crates/vfs-server-core/Cargo.toml
  test result: ok. 22 passed; 0 failed; 0 ignored
```

## Can the shell's `cat` hit it?

No. `cat` is already window-aware: it requests at most one stage, pulls the
reply, advances `pos += req` and re-issues while bytes remain
(`shell/src/main.rs:1452-1562`, the `bulk_reads` / `chunked_reads` counters).
That is why `cat multisector.bin` worked on every boot while the scripted
client failed: the shell never asserts "one read returns the whole file".

## Runtime validation status

The failing leg is only driven by the `storage-d1` service profile; the
userland boot (`tools/run-userland-tcg.sh`) never runs it —
`target/lane2/boot/serial-l2b/l2c/l2e.log` contain no `[D3] read DONE` line
at all, which is also why this lane never saw the FAIL in its own boots.

**The runtime observation is the integrated gate boot**, not a lane-driven
runner: `tools/run-r27-svc-tcg.sh` drives COM1 over a POSIX FIFO pair that
native Windows QEMU cannot open, so this lane cannot execute that profile
itself (a queue-and-wait attempt on the shared mutex produced no boot).
The gate boots the integrated tip with `features=storage-d1`, i.e. this
fixed client; the decisive lines are

```
[D3] read DONE at received=512
[D3] read DONE at received=768
[D3] client read via server: PASS bytes=768
```

with no `reason=vfs-read-range` anywhere in the capture.

Gate run id: **pending** — to be recorded here from the gate's report
(merged tip `33988f921`). Until that id is filled in, the status of this
fix is: IMPLEMENTED + BUILT (`storage-d1` and default features, the latter
confirmed by the architect on the integrated tree) + host-tested
(`vfs-server-core`, 22 passing) — runtime observation still owed by the
gate, not by this lane.
