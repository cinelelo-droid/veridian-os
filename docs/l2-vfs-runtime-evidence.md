# L2 — VFS/storage end-to-end: observed runtime state at `3ccab05b9`

Lane `alpha/l2-vfs`, worktree `n2-vfs`, cut from `alpha/integration` @
`3ccab05b9`. Scope: file navigation and read/write in the native
userland — `vfs_server` + `tmpfs` over the `virtio-blk` D1 (`VRD1FS`)
read path, fronted by the shell's file verbs.

This note records **observed** state, not a claim: every line quoted
below was read out of the COM1 capture of a boot performed in this
session. The boot is TCG (`-accel tcg -cpu max -smp 1 -m 256M`), Windows
host, QEMU `C:/Program Files/qemu/qemu-system-x86_64.exe`, OVMF
`edk2-x86_64-code.fd` + a per-run copy of `edk2-i386-vars.fd`, q35 +
`intel-iommu,dma-translation=on,intremap=on`, `virtio-blk-pci` on
`tools/build_d1_disk.py`'s 8 MiB image, ESP staged by
`tools/run-userland-tcg.sh`'s build path (20 initramfs members).

## Verdict

The lane's acceptance surface is **already satisfied at runtime** at
`3ccab05b9`. `ls` enumerates both namespaces, `cat hello.txt` streams the
blk payload verbatim, and the `write` → `cat` (`append`, `rm`) round trip
works on tmpfs. No fix was required; the contribution is a host-side
regression guard for the seam that no test covered (below).

## Evidence — session A (acceptance spine)

Capture: `target/lane2/boot/serial-l2.log` (1 698 759 B, raw),
`serial-l2.txt` (NUL-stripped).

`ls` — both providers enumerate (vfs entries are the tool's roster with
the tool's byte lengths; tmpfs is empty):

```
[SHELL] cmd=ls
vfs:
  hello.txt           49 bytes type=1
  about.txt           57 bytes type=1
  multisector.bin     768 bytes type=1
  scratch.bin         513 bytes type=1
  +? more
[SHELL] ls ns=vfs entries=4
tmpfs:
  +? more
[SHELL] ls ns=tmpfs entries=0
```

`cat hello.txt` — the D1 payload verbatim, 56 bytes (49 + the 8-byte word
pad; `chunked_equiv` is `ceil(total/512)`, one bulk read carrying two
512-byte windows' worth):

```
[SHELL] cmd=cat
[SHELL] vfs epoch bound
VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk
[SHELL] cat bulk_reads=1 chunked_equiv=1
[SHELL] cat name=hello.txt approx-bytes=56
```

`write tmp:hello.tmp AABBCCDD` → `cat tmp:hello.tmp` — write path +
verbatim read-back off tmpfs:

```
[SHELL] cmd=write
[SHELL] write name=tmp:hello.tmpwrote 8 bytes to tmp:hello.tmp
 bytes=8
...
[SHELL] tmpfs epoch bound
AABBCCDD[SHELL] cat bulk_reads=1 chunked_equiv=1
[SHELL] cat name=tmp:hello.tmp approx-bytes=8
```

Typed refusal leg — `cat nosuch.txt` (the wire's `open-failed` →
`D3_VFS_ERR_NOT_FOUND`, code 5, no silent hole):

```
[D3] ERR op=0000000000000041 reason=open-failed
cat: err not-found
[SHELL] cat err code=5 tag=not-found
```

## Evidence — session B (wider storage probe)

Capture: `target/lane2/boot/serial-l2b.log` (1 703 058 B).

| Command | Observed |
|---|---|
| `stat hello.txt` | `[SHELL] stat name=hello.txt bytes=49` |
| `cat multisector.bin` | `[SHELL] cat name=multisector.bin approx-bytes=768`, payload byte-identical to the tool's `FILES` entry (`VERIDIAN-D1-FILE-CONTENT-2 ` + `0x00..0xff` ×3, truncated) — the sector-spanning batch read |
| `write tmp:hello.tmp AABBCCDD` | `wrote 8 bytes to tmp:hello.tmp` |
| `append tmp:hello.tmp EFGH` | `appended 4 bytes to tmp:hello.tmp` |
| `cat tmp:hello.tmp` | `AABBCCDDEFGH` — `approx-bytes=16` (SEEK_END/SEEK_SET + bulk read) |
| `tail hello.txt` | `VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk` |
| `rm tmp:hello.tmp` | `deleted tmp:hello.tmp` |
| `cat tmp:hello.tmp` | `cat: err not-found` / `err code=5 tag=not-found` |
| `ls tmp:` | `tmpfs:` + `[SHELL] ls ns=tmpfs entries=0` (the delete is visible) |

## How this boot was produced

`tools/run-userland-tcg.sh` cannot run on this host: it carries COM1 on
`-chardev pipe` and the host FIFOs it creates with `mkfifo` are MSYS-layer
objects a native-Windows QEMU cannot open. The build half of the script
was driven unchanged (its `build_disk` body up to the QEMU section), then
the guest was launched through `tools/run-userland-com1-socket.py`, which
keeps the same image, the same OVMF pair and the same prompt-gated
injection contract with COM1 on `-serial tcp:127.0.0.1:<port>`.

```
# build (kernel + bootloader + every manifest member + ESP staging)
PATH="<toolchain>/lib/rustlib/x86_64-pc-windows-msvc/bin:$PATH" \
  bash <build_disk-only driver> --log target/lane2/boot/l2.log --esp target/lane2/boot/esp
# → BUILD_ONLY_DONE tar_members=20

python3 tools/build_d1_disk.py target/lane2/boot/disks/u7_d1.img
python3 tools/run-userland-com1-socket.py \
  --esp target/lane2/boot/esp --disk target/lane2/boot/disks/u7_d1.img \
  --log target/lane2/boot/serial-l2.log --timeout 700
```

## Host suites (observed this session)

Run from a neutral cwd (the repo-root `.cargo/config.toml` `build-std`
makes an in-tree host build fail with `E0152: duplicate lang item in
crate core: sized`; a `--config 'unstable.build-std=[]'` override does
not help because the stale `target/debug/build/core` artifacts are
reused — a fresh `CARGO_TARGET_DIR` plus a cwd outside the tree is what
works):

```
cd /tmp-neutral && CARGO_TARGET_DIR=<wt>/target/lane2/ht RUST_MIN_STACK=16777216 \
  cargo test --manifest-path <wt>/crates/veridian-vfs-core/Cargo.toml
# unittests src/lib.rs : 1191 passed; 0 failed
# tests/d1_image.rs    :    3 passed; 0 failed   (new, this lane)
# Doc-tests            :    1 passed; 0 failed
```

`crates/virtio-blk-driver`, `tmpfs` and `vfs_server` have **no host test
target at all**: all three are `#![no_main]` bare-metal binaries whose
`#[panic_handler]` collides with the std harness
(`error[E0152]: found duplicate lang item panic_impl`). `grep -c
'#\[cfg(test)\]'` is 0 in each. That is the standing gap this lane could
not close without a provider-logic extraction (see the "next gap" note).

## What this lane added

`crates/veridian-vfs-core/tests/d1_image.rs` — the producer ⇄ consumer
seam for the D1 image. `block_transport`'s 1191 unit tests hand-build
their own sector arrays, and the Python tool is pinned by *source text*
elsewhere; nothing fed the tool's real bytes through the Rust parser, so
an entry-size/offset/mask drift on either side could break `ls`/`cat` on
the TCG leg with every host suite still green. The test runs the real
builder, mounts the produced image through `BlockVfsTransport`, and
asserts the directory rows `ls` prints (names, byte lengths, order, the
ADR-0008 writable mask) and the payload bytes `cat` streams (including
the 1.5-sector `multisector.bin`). It passes on this tree — it is a
guard, not a fail-to-pass fix; the runtime evidence above is what
establishes that the *behaviour* is correct, the test is what stops it
regressing silently.
