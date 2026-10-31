# a-init-corr — the audit-init-1 corrective

- **Lane:** `a-init-corr` on branch `corr/init-1` (cut from `hoplite/parion-f1e092d0` @ `90913f01`).
- **Subject:** `docs/audit-init-1.md` — the thirty-first external adversarial audit cycle (wave 2), userland bootstrap + syscall-bridge cluster. Verdict `findings-filed` — **0c/1M/2m/4n**, findings F-INIT-1-1..7.
- **Disposition:** all seven findings **CLOSED** on the architect's sanctioned shapes. **Zero wire changes**: no new `SYS_*` door, no new mint, no new wire word or op alphabet member.
- **Pins:** `kernel/tests/r01a-host/src/r_init_corr1.rs`, mounted `pub mod r_init_corr1;` at lib.rs END.
- **Sidecar:** `kernel/logs/solo-integration/a-init-corr.cmd.txt` (verbatim gate tails).

## F-INIT-1-1 (major) — FIXED: shared helper, refuse posture, six sites

The four-site `cptrs = [0u64; 3]` + `Option` decode — a `cap_transfer[i] = None`
under a declared `extra_caps > i` window leaving `cptrs[i] = 0` =
`BOOTSTRAP_ROOT_SELF_SLOT` (the sender's own root-CNode `CapRights::ALL`
incl. GRANT, deposited verbatim on the send leg) — is closed by one shared
helper in `libveridian/src/syscalls.rs:86`:

```rust
pub fn decode_cap_transfer_window(msg: &MessageRegisters, cptrs: &mut [u64; 3]) -> bool {
    for i in 0..msg.info.extra_caps.min(3) {
        match msg.cap_transfer[i] {
            Some(ref cap) => cptrs[i] = cap.object_ref,
            None => return false,
        }
    }
    true
}
```

**Posture: refuse** `None` strictly inside the declared window (a hole
followed by a later `Some` means the caller lied, not just miscounted —
refuse rather than strip, per the sanctioned shape). Every encoder calls
it; the `cptrs` buffer is only reachable by the syscall marshal when the
window decoded clean.

**Encode-site census — six sites, all riding the helper** (grep over
`cptrs`/`extra_caps`/`cap_transfer` marshal sites in every door-calling
crate; no fifth/escape encoder exists):

| site | file | refuse surface |
| --- | --- | --- |
| `ipc_send` | `libveridian/src/syscalls.rs:116` | `return u64::MAX` |
| `ipc_call` | `libveridian/src/syscalls.rs:196` | `out.badge = 0; out.sender_tid = 0; out.words[0] = u64::MAX; out.extra_caps_count = 0; return;` |
| `ipc_reply_recv` | `libveridian/src/syscalls.rs:296` | `return u64::MAX` |
| `call_deadline_us` | `userland_rt/src/lib.rs:290` | `return CALL_ERROR` |
| `call_deadline` | `vfs_server/src/main.rs:1067` | `return u64::MAX` |
| `call_deadline` (storage-d1) | `crates/virtio-blk-driver/src/main.rs:2547` | `return u64::MAX` |

Honest-call semantics unchanged: a trailing-short window beyond
`extra_caps` never entered the decode loop before and still doesn't —
only a `None` *strictly inside* the declared window refuses.

## F-INIT-1-2 (minor) — FIXED: both stashes fail-loud

- `PendingReservedSink::push` (bootloader/src/main.rs) — after the
  24-slot sweep, `panic!("[BOOT] pending-reserved stash capacity exceeded
  — refusing to boot (F-INIT-1-2 fail-closed)")`.
- `PT_FRAMES` stash (bootloader/src/paging.rs) — the `else` arm of the
  `if *count < (*frames).len()` clip now `panic!("[BOOT] PT_FRAMES stash
  capacity exceeded — refusing to boot (F-INIT-1-2 fail-closed)")`.

The file's own C-7 posture — refuse to boot rather than truncate; the
drains' `assert!(boot_info.add_reserved(...))` fail-closed shape is
untouched.

## F-INIT-1-3 (nit) — FIXED: checked adds + fb.size is_valid arm

- `kernel/src/mm/mod.rs` — `let page_count = (fb_size + 4095) / 4096;` →
  `fb_size.checked_add(4095).expect("[MM] framebuffer size overflow —
  refusing to boot (F-INIT-1-3 fail-closed)") / 4096`.
- `kernel/src/mm/pmm.rs` — all four in-scope `region.start + region.size`
  sites (`init-overlap` end, `collect_reservations` end, serial-print arg,
  `region_end` let) → `checked_add(...).expect("[PMM] region end overflow
  — refusing to boot (F-INIT-1-3 fail-closed)")`.
- `shared/src/boot_info.rs` `is_valid` framebuffer arm — now requires
  `fb.size != 0`, `fb.address.checked_add(fb.size)` clamped to the
  canonical low-half (`<= 1<<47`), and `stride*height*bytes_per_pixel <=
  fb.size` — the existing `panic!("Invalid BootInfo from bootloader")`
  leg fires on violation. Line-count-neutral in kernel/src (recount
  cell 246/147_824 holds).

Residual (documented, out of the audit's named scope): the two
`start + size` block-size arithmetic sites at pmm.rs :545/:555 bound by
the honest clip — `size <= 2^47 + 4MiB` — cannot wrap.

## F-INIT-1-4 (minor) — FIXED: the gated check (pm-designated class)

Preferred disposition landed — **no doc restate needed, zero wire
changes**:

- `init/src/spawn_door.rs` — `static mut BOOT_DOMAIN_TIDS: [(u64,
  &'static str); 16]` + `pub fn record_boot_domain(tid, name)` (fail-
  closed marker print on overflow) + `fn domain_name_of(tid)` +
  `const PM_SPAWN_CLIENTS: &[&str] = &["shell"]` + `fn
  is_pm_spawn_client(bound_name)`.
- `init/src/main.rs` — the DRIVER_DOMAINS loop records
  `record_boot_domain(boot_tid, spec.service.name or spec.elf_name)`
  immediately after each spawn — **write-before-publish**: the table is
  populated before `arm_spawn_door` and read-only after.
- The RUN|KILL|BUDGET arm now refuses `pool.tid_is_spawned(sender) ||
  !is_pm_spawn_client(bound_name)` — spawn authority is the
  pm-designated shell class only, recorded on HELLO/bind, cleared on
  reclaim/CLOSE.

## F-INIT-1-5 (nit) — documented residual (verified, nothing added)

Every pull consumer carries the `PullDrain::Ambiguous` arm verbatim:
`userland_rt/src/lib.rs` ×2, `shell/src/main.rs` ×12,
`userland_rt/src/toolcall.rs` ×13. `spawn_reply_split` readers
destructure the typed `(class, …)` — the sentinel-alias class is
surfaced typed on every leg. Disposition: documented residual — in-band
structurally.

## F-INIT-1-6 (nit) — FIXED: marker emit + typed refusals

- `init/src/main.rs` `#[panic_handler]` — emits `[init] PANIC
  <file>:<line>:<col> <payload>` on SYS_PRINT (allocation-free), then
  halts on `recovery_spin()` (yield-spin — halt semantics kept, the
  CPU-burn killed).
- `init/src/loader.rs` — `u32::try_from(generation)` and
  `resolved[i].unwrap()` are typed refusals now:
  `print("[loader] claim generation exceeds the DDENV u32 field; spawn
  denied\n")` / `print("[loader] claim resolve slot empty — internal
  mismatch; spawn denied\n")` + `spawn_unwind(spec, stage, claimed + 1,
  true)` + `return false`.

## F-INIT-1-7 (nit) — FIXED: bound-once at the mint edge

`user/ask/src/main.rs` — the provider-supplied `sid` is bounded once
after HELLO: `let sid32: u32 = match u32::try_from(sid) { … Err(_) =>
print("[ASK] sid-overflow\n"); print("[ASK] exit\n"); process_exit(); }`.
All 48 `sid as u32` narrowing sites now pass `sid32`; zero `as` casts
remain.

## Re-aim wave (equal-or-greater, `Re-aim (a-init-corr)` markers)

- 14 `SUCCESSORS` unions +1 member `pub mod r_init_corr1;`
  (r_g17→41, r_iommu_r1_corr→60, r_lo_rev1→53, r_pci_rev1→51,
  r_pci_rev1_corr→48, r_plat_rev1→47, r_plat_wire2→39,
  r_plat_wire2_rev→38, r_plat_wire_r1_corr→43, r_plat_wire_rev1→44,
  r_u22→42, r_u23→37, r_urt_r1_corr→54, r_urt_rev1→56) +
  `LAST_OK`→37 (r_llm_audit1).
- ~33 last-mod disjunctions admit `pub mod r_init_corr1;`; 17 last-row
  disjunctions + r_contrib4 admit `| a-init-corr |`.
- `r_plat_wire2_rev` nine-file SUCCESSORS size census re-derived to
  `[60,53,51,48,47,44,54,56,43]` + `r_init_corr1` member needle;
  15 mirror files' literal sequences re-derived (numeric + string forms).
- `r_shell_rev1` (a)/(d) size tables + own last-mod/last-row
  disjunctions.
- `r_init_audit1` finding pins re-derived to the fixed shapes
  (helper census, fail-loud markers, checked adds, panic marker, sid
  bounded-once).
- `r_v1_corr`/`r_v_audit1`/`r_ulib_audit1` cptrs-marshal census
  re-aimed ≥3→≥1 (the marshal lives in the helper).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar.
- `tools/check-abi-freeze.sh` — PASS.
- `cargo check` clean: veridian-kernel, libveridian, userland_rt, init,
  veridian-bootloader, veridian-shared, vfs_server, virtio-blk-driver
  (+ storage-d1), ask.
- **TCG honest bound:** the corrective is marshal/validation shape —
  the shared helper, the stash refusals, the checked adds, the gate, the
  marker emit are all host-pinned verbatim. No TCG-exercisable path is
  claimed; the host pins carry the shapes end-to-end.
