# LANE 6 — why `[ASSIST] serving door=` (S13) never appears

Root cause: **the assistant's 96 MiB weight-grant pre-provisioning cannot be
satisfied at 256 MiB of guest RAM.** The domain is attempted, refused by the
loader's memory path, and never starts. It is not a fixture problem and not an
ordering problem.

## 1. Evidence at the shipped default (256 MiB), tip e88530d1d

From `kernel/logs/lane06/dist-tip/run1.log` (all five distribution runs show the
same single occurrence):

```
2003: [loader] Spawning driver domain 'assistant.elf'...
2177: [loader] agent-memory untypeds exhausted at grant page 15360
2202: [loader] memory grant provisioning failed; spawn denied
2217: [init] domain 'assistant.elf' spawn refused (see [loader] reason)
```

`[ASSIST]` line count in that log: **0** — the domain never executes.

The refusal strings are `init/src/loader.rs:758` and `init/src/loader.rs:4595`;
the attempted spawn is the `assistant.elf` `DriverDomainSpec`
(`init/src/loader.rs:3342`).

## 2. The arithmetic

- The loader pre-provisions the assistant's weight band eagerly, zeroed and
  mapped: `ASSISTANT_WEIGHT_BYTES = 96 MiB` (`shared/src/syscall_abi.rs:1572`),
  at `ASSISTANT_WEIGHT_BASE = 0x6000_0000_0000`.
- The source pool is `AGENT_MEM_UNTYPED_SLOTS` — **72 slots × 4 MiB = 288 MiB**
  (`shared/src/syscall_abi.rs:1536,1546,1550`). The pool is not the binding
  constraint here; physical RAM is.
- Exhaustion at `grant page 15360` = 15 360 × 4 KiB = **60 MiB placed**, i.e. a
  **36 MiB shortfall** against the 96 MiB request.
- Guest memory at `-m 256M`: `[KERN] Total usable RAM: 79 MiB`,
  `[KERN] PMM: 20159 frames available (78 MiB usable)`. The bootloader reserves
  a ~108 MiB kernel window (`0x1800000..0x8400000`), so only ~31 % of configured
  RAM is usable. After the other services, ~60 MiB remains — exactly what the
  loader managed to place before refusing.

## 3. The fixture is not the problem

- `manifest/userland.toml` declares the assistant `optional = "yes"` with
  `note = "needs model.gguf staged on the D1 disk"`.
- The image's D1 disk `disks/u7_d1.img` **contains** `model.gguf` (byte search
  over the image: found), alongside `hello.txt` and `multisector.bin`.
- At 512 MiB the assistant opens it for real:
  `[ASSIST] WGT_OPEN name=model.gguf fd=0`, then
  `[ASSIST] ASSIST_MODEL name=tinyllamas-stories-260k vocab=512 ... grant_used=3948544`.

## 4. At 512 MiB the service runs

`-m 512`, same image, `--boot-wait` to keep draining after the prompt:

```
[KERN] Total usable RAM: 335 MiB
[loader] Spawning driver domain 'assistant.elf'...     (no refusal)
[ASSIST] alive
[ASSIST] WGT_GRANT base=0000600000000000 bytes=100663296    (96 MiB granted)
[ASSIST] WGT_OPEN name=model.gguf fd=0
[ASSIST] provider thread started
[ASSIST] ASSIST_MODEL ... grant_used=3948544
[ASSIST] T0 prehello-bad-sid ok
[ASSIST] T1 version-reject ok
[ASSIST] session open sid=1 owner=ffffffffffffffff ver=1
```

And with a longer drain the marker itself lands — the full table:

```
S12 YES  [VFS] serving
S13 YES  [ASSIST] serving door=
S14 YES  [CONSOLE] uart ioport enabled
S15 YES  [CONSOLE] irq4 fired
S16 YES  veridian>
wall_clock_s=742.5  prompts=5   (first_missing: none)
```

At 424.5 s of drain the same image stops at `S13 no` mid-evidence-session, so the
marker is a **time** gate above and beyond the memory gate. The S13 marker itself
sits behind the startup evidence session
(`assistant/src/main.rs:1898-1918`: provider thread → `evidence_session()` →
`register_assistant()` → handoff → `print("[ASSIST] serving door=97")`), and the
model staging alone is ~2 315 vfs reads of 512 B each
(`VFS_READ_WINDOW = 512`, file 1 185 344 B) through the blk door on TCG.

## 5. Memory threshold

Measured: **256 MiB fails, 512 MiB succeeds.** Configured RAM maps to usable RAM
as `usable ≈ configured − 177 MiB` (79 MiB at 256, 335 MiB at 512). The grant
needs 96 MiB plus ~19 MiB of other services, i.e. ≈ 115 MiB usable, i.e. **≈ 292
MiB configured** — so 512 MiB is comfortably above the line and 384 MiB would
very likely work. 384 MiB is *computed, not measured* here.

## 6. Recommendation

Treat the assistant as **optional for the milestone**, which is what the manifest
already declares (`optional = "yes"`); the milestone's S16/4-prompt shell result
is unaffected by its absence at 256 MiB. If S13 is in scope instead, the boot
must run at **≥ 512 MiB** (measured) and drain **~8 minutes after the prompt** so
the evidence session and handoff complete. No manifest change is proposed here.
