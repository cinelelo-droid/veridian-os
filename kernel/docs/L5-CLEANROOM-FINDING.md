# L5 — clean-room reproduction: PASS on the documented path (two cold runs)

**Verdict: REPRODUCED on Linux/WSL from `alpha/integration` tip `f5ae861b4`,
twice, from cold target dirs, with the documented runner.** Images are
byte-identical between the two builds except the UEFI bootloader (see §4) — so
"reproducible" is true for kernel/init/initramfs/D1 and **false** for
`BOOTX64.EFI`. Evidence: `kernel/logs/l5-cleanroom/` (`clean-summary.txt`,
`clean-waits.log`, `clean{1,2}.cmd.txt`, `clean{1,2}.log`, `clean-chain-{1,2}.txt`).

## 1. PASS/FAIL per step

| Step | Verdict | Evidence |
|---|---|---|
| fresh worktree at `f5ae861b4`, no `target/` | **PASS** | `git worktree add --detach …/n5-cleanroom f5ae861b4`; `git status` clean; `ls target` → absent |
| cold build 1 (documented runner) | **PASS** | `build_s=137`, `cold_before_build=yes`, `[BUILD] esp staged: … (19 members)` |
| boot 1 + session | **PASS** | `rc=0`, `prompts=31`, `prompt_up=1`, chain of 30 `[SHELL] cmd=` entries |
| wipe target, cold build 2 | **PASS** | `build_s=136`, `cold_before_build=yes`, target `/tmp/clean-target-2` |
| boot 2 + session | **PASS** | `rc=0`, `prompts=31`, `prompt_up=1`, chain identical (diff empty) |
| image hashes across the two builds | **PASS 4/5, FAIL 1/5** | kernel `04d675ee…`, init `84f31004…`, initramfs `c24d3f06…`, D1 `f2be37a4…` identical; **`BOOTX64.EFI` `2746830b…` vs `05d71df2…`** |

Wall times (WSL Ubuntu 24.04, repo on `/mnt/c`, QEMU 10.2.1 TCG,
`--no-assistant`, `CARGO_TARGET_DIR` cold, `-smp 1`):

```
run=1 rc=0 wall_s=1639 build_s=137 boot_s=1502 cold_target=/tmp/clean-target-1
run=2 rc=0 wall_s=1638 build_s=136 boot_s=1502 cold_target=/tmp/clean-target-2
```
`boot_s` is the runner's designed 1500 s window (`timeout-124` is success); the
interactive part of the session finishes well inside it, and the runner then
holds the prompt until the window closes. Build ≈ 2 min 17 s; a full
build+boot cycle ≈ 27 min.

## 2. My own ordered assertion (not the runner's)

`[SHELL] cmd=` sequence extracted from the serial log, run 1 and run 2:

```
ps help ls cat run run run ask ps write cat write run run cat run run run ps kill ps run run run run run ask ask run run
```
`diff` of the two extractions is empty (`CHAIN_IDENTICAL`). The leading `ps` is
the console evidence client's warm-up probe, then `help`, `ls`, `cat
hello.txt`, `ps`, the `run`/`exit` legs, `write`+`cat` on tmpfs, the kill/`ps`
pair, the e2e repeat legs — every commanded line in the session, in order, in
both runs.

## 3. Gaps in the documented procedure that had to be closed

1. **Host contract (already fixed in `docs/QUICKSTART.md`).** The document
   listed the tools but never said POSIX/WSL. On Git Bash the documented
   command dies at `[ERROR] qemu-system-x86_64 not found`, then at a Windows
   cargo build (exit 101) before staging.
2. **FIFO base on drvfs (fixed here, doc + runner note).** With the repo on
   `/mnt/c`, the documented `--log kernel/logs/…` fails:
   `mkfifo: cannot create fifo 'kernel/logs/clean1.com1.in': Operation not
   supported` — the runner derives its COM1 FIFO pair from `--log`, and drvfs
   cannot create FIFOs. Working form: keep `--log` on the Linux filesystem
   (`--log /tmp/clean1.log`) and copy the artifacts back. Cost when hit: the
   first attempt, `rc=1`, 142 s wasted after a completed build.
3. **Bootloader not reproducible.** `BOOTX64.EFI` is 48 128 B in both builds
   with identical size and a zero PE `TimeDateStamp`, but 12 bytes differ:
   offsets 0x80–0x81, 0xB3C8–0xB3C9 and 0xB3E4–0xB3EB (1-based 129/130,
   46025/46026, 46053–46060). That is a hashed/embedded identity, not a
   timestamp: reproducible-build work on the UEFI crate is outstanding. Until
   it is fixed, an image-hash comparison of the ESP is **not** a reproducibility
   check for this tree — compare `kernel.bin`/`init.elf`/`initramfs.tar`/D1.

## 4. Blunt answer

* **On Windows (Git Bash): no.** Two independent failures before any boot.
* **On Linux/WSL: yes, with two documented corrections** (POSIX host; `--log`
  on a FIFO-capable filesystem). This lane executed it twice from cold targets
  and got identical chains, identical serial evidence shape (31 prompts, one
  `[SHELL] prompt up`), and identical kernel/init/initramfs/D1 hashes.
* **Reproducible build: partially.** The kernel and userland images are
  byte-identical across cold builds; `BOOTX64.EFI` is not.

## 5. Method note

The runs took the shared mutexes in the documented order (`.lck-qemu` then
`.lck-build`) with a trap that releases both; bounded waits (max 240 × 10 s) and
every wait logged (`clean-waits.log`): run 1 waited 13 minutes for `.lck-qemu`
(attempts up to 115) and 38 waits for `.lck-build` at 17:50; run 2 got both
immediately. Queue ownership, not queue avoidance.
