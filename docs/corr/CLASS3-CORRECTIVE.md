# CLASS3-CORRECTIVE — `corr/class-3`

Corrective for `docs/audit-class-3.md` (`audit/class-3` @ `a3dd467f`, verdict **0c/0M/1m/5n**). This lane merged the post-class-2 base (`11f7f9ac`, containing `merge corr/class-2-r2` 24e1a38b) into the branch before touching production, so every edit was evaluated against the loader **as it lands**, not the audit-cut shape. Production edits are marked `class3-corr`; the audit pin's re-derived cells are marked `Re-aim (class3-corr)`.

## F-C3C-1 (minor) — loader phdr arithmetic — CLOSED

Per-site re-evaluation at merged truth (`init/src/loader.rs` post-`corr/class-2-r2`):

| Audit site | class-2 status at merge | residual closed here |
|---|---|---|
| :791 `agent_staged_pages` | `phdr_table_in_bounds` gate added (now :790) | unchecked `e_phoff + i*size` + `phdr_offset + size > len` → `checked_add(i.checked_mul(..))` + `checked_add(size_of)` pair |
| :1158 `spawn_agent` staging | **fully closed by class-2**: gate (:1019), checked per-entry math (:1292), `frame_band_limit` on all staging loops (:1355/:1441/:1497/:1550), `p_filesz > p_memsz` validator (:1323), `agent_unwind` on every failure edge | none needed |
| :1696 `elf_load_pages` | gate added (now :1915) | `phoff + i * size` → checked pair (:1922 area) |
| :2925 `spawn_driver_domain` | gate + checked arithmetic (now :3152/:3163) | none needed |
| virtio twin `spawn_virtio_driver` | had per-entry checked math only | **now gates through the same `phdr_table_in_bounds`** (:289) — the single shared bound helper covers all five ELF consumers |

Post-state census (pinned): `phdr_table_in_bounds(ehdr` = 6 (5 call sites + def), `checked_add(i.checked_mul(size_of::<Elf64_Phdr>())` = 5, unchecked `phoff + i * size` / `phdr_offset + size` forms = **0**.

## F-C3B-1 (note) — `reap_exited_thread` pending-exit record — CLOSED

`kernel/src/sched/scheduler.rs`: the record is consumed only when `destroy_vspace` **fully settled** — `Ok`, or a terminal-complete refusal (`vspace already destroyed`, `incarnation superseded`, `incarnation unknown`, `invalid VSpace root`, `incarnation required`), where the recorded incarnation is provably done. Every other `Err` — today only the huge-leaf mid-walk arm whose tombstone is committed but whose tail leaked — now **retains** the record: the still-owned tail stays pinned in the bounded 8-slot `PENDING_EXIT_VSPACES` table (bounded by construction; the leak stays visible to the A3 conservation assert instead of the record dropping silently). Ordering preserved: `delete_thread_reaping` still precedes consume, consume now additionally gated on `resolved`. The foreign pin binding `Consume the record` still lands (phrase kept verbatim).

## F-C3C-2 (note) — vfs_server `count * 512` — CLOSED

`vfs_server/src/main.rs` `domain_read_range`: `count` is wire-supplied; its byte extent now goes through `(count as usize).checked_mul(512)` **before** the retry loop — a wrapping count refuses `VfsError::IoError` instead of truncating the pull and desyncing the provider cursor.

## F-C3C-3 (note) — llm_agent tensor-dim panic lever — CLOSED

`llm_agent/src/microtensor.rs`: `QuantizedTensor::from_int4_parts` now returns `Option<Self>` — bad rank, element-count overflow, byte-length mismatch, zero `group_size`, and scale-layout overflow all refuse `None` (4+ `return None` arms, zero panic/expect/assert in the body). `checked_num_elements` is `Option`-returning; both call sites in `main.rs` that feed it staged `k`,`n` job-descriptor values propagate the refusal (`?`-style `Some`-unwrap with a refusal print in the selftests). The surviving `.expect`s on `zeros`/`new` are unreachable on staged-derived shapes — `from_safetensors_window` already proved `num_elements` fits before any Tensor exists.

## F-C3D-1 (note) — vestigial timer arm — CLOSED

`kernel/src/arch/x86_64/timer.rs`: the every-100-tick `try_lock` arm removed entirely (both legs were commented prints feeding `let _ = q;`). kernel try_lock census is now 43 sites in 8 files; timer.rs contributes zero.

## F-C3B-2 (note) — tmpfs DELETE arena remanence — CLOSED

`tmpfs/src/main.rs`: the DELETE arm erases the file's resident arena span (`arena[f][..len].fill(0)`) before clearing `used/len/name_len`. Bounded: the fill is `len`-sized (≤ TMPFS_FILE_CAP = 8 KiB) on a rare control op — cheap, and the write path's posture (no zero-on-write) is unchanged; only the freed tail is scrubbed so a reused slot can't surface stale bytes.

## Re-aims

- `r_class_audit3` cells converted to closure pins (equal-or-stronger), marked `Re-aim (class3-corr)`: try_lock census 44→43 (9→8 files), unchecked-ELF census → zero-unchecked + 5-gate/5-checked asserts, vfs needle → `checked_mul`, lossy-consume pin → retained/settled pins, timer dead-arm pin → absence asserts, recount → (246, 149_011, 574, 138) post-merge+post-corrective truth.
- `successor_admits` MODS/ROWS: sorted inserts for `r_class3_corr` / `| class3-corr |` (after `r_class2_r2_corr` / `| class2-r2-corr |` respectively — '3'<'_', 'c'<'n').
- lib.rs END decl appended with `Re-aim (class3-corr)` hatch.

## Frozen surface

`kernel/src` + userland crates drifted → §13 amendment row + gated manifest regen (see sidecar for `check-abi-freeze.sh` output).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel` (default + `--features virtio` + `--features bringup-self-tests`)
- `cargo check -p veridian-shared -p shell -p userland_rt -p assistant` + `-p init` + `-p registry`
- verbatim tails in `kernel/logs/solo-integration/class3-corr.cmd.txt`
