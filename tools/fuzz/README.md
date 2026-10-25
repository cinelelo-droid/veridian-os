# tools/fuzz — VRD1FS and ELF loader fuzzing

Coverage-guided fuzzing (libFuzzer + ASan + sancov) of the two surfaces
that parse untrusted input, driving the **production code unmodified**:

| target | production code under test | how it is mounted |
|---|---|---|
| `kernel_elf` | `kernel/src/loader/elf.rs::load_elf` (differential vs `init/src/elfplan.rs`) | `#[path]` over host shims of `crate::mm::{address,vmm,pmm}` (`src/lib.rs`) |
| `vrd1fs` | `crates/veridian-vfs-core` `BlockVfsTransport` (mount, open/read/write/seek/stat/close, create/delete/append/rewrite/rename/rename-over, remount) + `d1_lookup` | path dependency / `#[path]` |
| `d1_lookup` | `crates/virtio-blk-driver/src/d1_lookup.rs` | `#[path]` |

The `mm` shims are not models of the loader — they replace only what the
loader calls: the fake PMM hands out real, page-aligned host pages (the
loader's direct-map `copy_nonoverlapping`/`write_bytes` land in memory ASan
bounds-checks), and the fake `PageTableManager::map_page` enforces the real
contract (the `map_page_no_flush` W^X **panic**, user-half/aligned/non-null
leaf, live frame, no silent frame swap). Allocation and map failures can be
injected at the n-th call (input byte 0) to exercise the OOM arms.

## Oracles

* `kernel_elf`: no panic/ASan report; reject ⇒ nothing allocated or mapped
  (reject-before-map); every allocated frame is freed or mapped (no leak);
  kernel accept ⇒ `elfplan` accepts with the same entry, the mapped page set
  equals the PT_LOAD union, each page's bytes and W/X equal an independent
  model; `elfplan` accept within the kernel-only bounds (512 pages per
  segment / total, W^X) and no injected fault ⇒ the kernel must accept.
  `elfplan` alone: every `file_range_for_page` stays inside the image and the
  page.
* `vrd1fs`: after every op — the on-disk superblock equals the mounted
  table (fail-closed ordering), the persisted image re-mounts and lists the
  same table, live extents never overlap, no op changes the bytes of a file
  it did not target, a failed op leaves the table unchanged (except the
  documented rewrite window), accessor contracts (≤4 sectors per call, whole
  sectors, the superblock written alone and with its magic), handle-count
  bound. Device read/write faults can be injected at the n-th call.
  `d1_lookup` must agree with the mounted directory.

## Running

```
tools/fuzz/run.sh all 1800            # 30 min per target, ONE process
tools/fuzz/run.sh kernel_elf 600
tools/fuzz/run.sh replay              # cargo test: corpus + regressions
tools/fuzz/run.sh vfuzz vrd1fs 200000 1   # deterministic, no coverage
tools/fuzz/run.sh merge vrd1fs /tmp/vfz-work/corpus-vrd1fs
python3 tools/fuzz/seeds/gen_seeds.py # regenerate the hand-made seeds
```

`tools/host-tests.sh vrd1fs-elf-fuzz` runs the replay as part of the host
suite. `corpus/<target>/` is the minimised corpus (seeds + merged coverage);
`regressions/<target>-*.bin` are the crash reproducers of the bugs found,
replayed by `tests/regressions.rs` alongside one named test per bug.
