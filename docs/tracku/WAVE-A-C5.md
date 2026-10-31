# WAVE-A-C5 — the probe moves out of init

Lane `feat/wave-a-c5` · commits `wave-a-c5: ×N` · base
`hoplite/parion-f1e092d0` tip at lane start (`5ae44535`).

Step 5 of `docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6 (PLAN-TRACKU-NEXT §4
ruling 1 → (c)): the last evidence-bearing legs leave `init/src` —
the inline reg-doomed probe block in `_start`, the parked
multi-process arm it was fused to, and the `init/src/registry_srv.rs`
twin — into bootcheck, marker strings byte-identical. init/src/main.rs
drops **1,040 → 448** lines; `init/src/registry_srv.rs` is gone (384
lines verbatim → `bootcheck/src/payload_registry.rs`).

## What moved

| destination | moved items |
|-------------|-------------|
| `bootcheck/src/gauntlet.rs` | the doomed-probe block verbatim — `REG_DOOMED_TIMED_OUT` (AtomicBool), `REG_DOOMED_TCB_SLOT = 141`, `reg_doomed_client_entry` (no-mangle entry, `CPTR_REGISTRY_ENDPOINT` asm block unchanged), `reg_lookup_call` (bounded reply-wait), and `validate_registry_reply_failure()` — the verbatim if-chain: cap probe → `SKIP (registry unreachable)`, retype/create/priority/configure → `SKIP (doomed spawn failed)`, `tcb_set_priority(201, 60)` → `SKIP (priority control failed)`, else spawn doomed thread at priority 200, spin-bound the reply, restore priority 128, post-lookup → `PASS`/`FAIL` via `fail!` |
| `bootcheck/src/gauntlet.rs` | `validate_multi_process` + `cleanup_multi_process_resources` verbatim (parked arm unparked — see flag decision), plus the shared spine it owns: `INIT_IMAGE_BASE`, `PAGER_TEMP_VADDR`, `copy_page`, `init_image_page_count`, `map_init_image_into_vspace`, `revoke_init_image_frames` (the init-side parked copies were dead duplicates of the c3 copies) |
| `bootcheck/src/payload_registry.rs` (new) | `init/src/registry_srv.rs` verbatim — the `.registry_srv.text` twin: `REGISTRY_SRV_PAYLOAD_START`/`END`, `registry_srv_recv_word`, `registry_server_entry`, the `registry_payload_*`/`registry_server_entry_addr` sym-asm helpers |
| `agent.ld` | `.registry_srv.text` collector after `.echo_srv.text` (same `__registry_srv_start`/`end` markers init/linker.ld carried) — inert for every other agent |
| `init/src/main.rs` | `provision_bootcheck_authority`'s mint list gains two deliveries: `CPTR_REGISTRY_ENDPOINT` → `BOOTCHECK_REGISTRY_ENDPOINT_SLOT` (51) and `AGENT_TCB_SLOT` → `BOOTCHECK_REGISTRY_AGENT_TCB_SLOT` (201). Unconditional like the masters: absent `registry.elf`/`bootcheck.elf` the source slots are empty, the mints no-op silently, and the probe degrades to the same `SKIP (registry unreachable)` marker init printed |

## Dispatch position

`bootcheck::main`'s `rust_entry` calls
`gauntlet::validate_registry_reply_failure()` after
`spawn_role_twins()` and before `run_gauntlet(endpoint_cptr)` — *outside*
the `#[cfg(feature = "r01c2-runtime")]` sender split, so both sender
shapes keep the probe (in init it ran inside `_start` ahead of the
loop dispatch; on the wire it prints before the sender's banner
either way). The probe's own ordering is unchanged: doomed thread at
priority 200 > caller 128 > starved registry server at 60 — a reply
before the deadline means the registry served the starved client,
i.e. the reply-failure latent.

## `experimental-multiprocess` — folded default-on

Decision required by the lane: fold into bootcheck default-on **or**
gate it. Chosen: **folded** — the flag was already `default =` on in
init's Cargo.toml, so every evidence profile ran the leg; gating it
off in bootcheck would silently drop default-on evidence. The leg is
now unconditional at its Phase-6 position inside `sender_loop`'s
validation spine (`if !validate_multi_process() { loop { yield_now();
} }`), the `experimental-multiprocess` feature decls are gone from
both `init/Cargo.toml` and `bootcheck/Cargo.toml`, the
`ENABLE_EXPERIMENTAL_MULTI_PROCESS_TEST` consts are gone from both
runtimes, and the flag's plumbing is gone from
`tools/run-qemu-linux-kvm.sh` (`--disable-multiprocess` /
`--enable-multiprocess` flags + the minimal-initramfs arm — the
initramfs is always the full `registry.elf llm_agent.elf
vision_agent.elf dummy.safetensors` set) and `tools/create-disk.ps1`
(`EnableMultiProcess`/`DisableMultiProcess` params + the two
conditional copy/tar arms).

## ioport/irq/demand/pager/keyboard legs — finalized

The c3 move left dead scaffolding in init: this step removes the last
init-side remnants — the `use bootcheck::payload_echo::*;` import, the
`mod registry_srv;` decl, the `extern` block over the init-image/`.rodata`
symbols the parked block read, the parked block itself, the doomed-probe
inline block + REG_DOOMED section, ~66 dead const rows in
`init/src/runtime.rs` (kept: the provisioning masters, the aux-cnode
plumbing `recovery_check_rax` still pins, `EXPECTED_PATCH_RAX`, and
`CPTR_REGISTRY_ENDPOINT`/`CPTR_POLICY_CAP` — now feeding the provision
mint), the five payload section collectors in `init/linker.ld`, the
`bootcheck` dep edge in `init/Cargo.toml`, and the
`experimental-multiprocess` feature decl. init's `bootcheck` mention
count drops to the provision/sentinel spine only (15).

## Slot surface — §13 amendment

`shared/src/slot_layout.rs` gains three `pub const` rows,
literal-equal aliases of the provisioning sources and the moved
probe's own slot:

- `BOOTCHECK_REGISTRY_ENDPOINT_SLOT: u64 = 51`
- `BOOTCHECK_REGISTRY_AGENT_TCB_SLOT: u64 = 201`
- `BOOTCHECK_REG_DOOMED_TCB_SLOT: u64 = 141`

`docs/ring0/ABI-FREEZE-1.0.md` §13 carries the amendment row;
`conformance/abi-freeze-1.0.manifest.txt` is rebaked via
`tools/freeze_manifest.py --amend` (3 drifted rows, 1 new marker).

## Bespoke runners

29 member-loop runners stage `bootcheck.elf` — the loop lists gain
`bootcheck` after `shell` (`run-u-corr2`, `run-u12`, `run-u13`–`run-u21`,
`run-u23`, `run-u25`–`run-u36`, `run-u38`–`run-u40`, `run-u6-vfs2`,
`run-u4-shell`, `run-u5-spawn`) and each gains the verbatim
`r01c2-runtime` feature-forwarding arm so the
`--init-features r01c2-runtime` flag reaches the bootcheck build too.
`run-u3-console`/`run-g3-assist` stage it inside the
`with_registry` arm. `run-u37` is untouched (no REG chain). The
manifest-driven runners already stage bootcheck.elf via
`tools/manifest.py members`.

## Pins

`kernel/tests/r01a-host/src/r_wave_a_c5.rs` — the moved items' absence
in init and verbatim presence in bootcheck, marker parity, the
probe's dispatch position, the provisioning mints, the flag fold
(no `experimental-multiprocess`/`MultiProcess`/`ENABLE_…` anywhere),
the `.registry_srv.text` linker move, runner staging, the §13
amendment + manifest rows, the `expected_count` census, bookkeeping,
and the lane's `Re-aim (wave-a-c5)` census.
