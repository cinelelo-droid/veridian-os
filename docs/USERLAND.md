# USERLAND — adding a program (Track U.2)

Every userspace program is a `no_std`/`no_main` binary crate that links
`userland_rt` and builds against the same `agent.ld` recipe the staged
domains use. `user/hello` is the template — copy it.

## Crate shape

```toml
[package]
name = "hello"            # or the program's name — the ELF basename
edition.workspace = true  # 2024
# + version/authors/license via workspace = true

[dependencies]
libveridian = { path = '../../libveridian' }
veridian-shared = { path = '../../shared' }
userland_rt = { path = '../../userland_rt' }
```

```rust
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { userland_rt::halt() }

// Emits `.weak _start`: captures the entry `rdi` into
// `userland_rt::ENTRY_RDI`, then tail-jumps `rust_entry`. Once.
userland_rt::domain_entry!();

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let rdi = userland_rt::entry_rdi();
    let arg0 = libveridian::syscalls::thread_arg0();
    // ... domain work ...
    userland_rt::park()
}
```

Rules:

- `#[unsafe(no_mangle)] pub extern "C" fn rust_entry() -> !` is
  mandatory — the trampoline's `entry = sym rust_entry` resolves it.
- `domain_entry!()` exactly once, at crate root. The emitted `_start`
  is `.weak` so a domain that ships a pinned `.global _start`
  (vfs_server) keeps its own; rustc merges `global_asm!` fragments
  across the crate graph, so the weak form is what keeps both
  assemblable in one build.
- On a `DRIVER_DOMAINS` spawn, entry `rdi` AND thread arg0 both carry
  `DDENV_MAP_VADDR`. A claims-free spec corroborates
  `corroborate_ddenv_zero(rdi)` — magic/version/`device_count == 0` —
  before touching anything else.
- `panic` → `userland_rt::halt()` (hlt loop). Deliberate exits →
  `userland_rt::park()` (yield loop).

## What `userland_rt` provides

- `domain_entry!` / `ENTRY_RDI` / `entry_rdi()` — the entry env.
- `print`, `print_hex`, `print_dec` — SYS_PRINT surface.
- `call_deadline`, `call_deadline_us`, `call_words`,
  `call_words_deadline` — reply-bound SYS_CALL legs
  (`IPC_REPLY_TIMEOUT_US` default; `CALL_ERROR`/`CALL_TIMEOUT` are
  `u64::MAX`/`u64::MAX - 1`); `recv_out`/`reply_one` — the provider
  door loop.
- `next_word`/`next_word_deadline` — the D3 `D3_OP_NEXT` pull shape.
- `lookup_service(registry_ep, name, retries)` — OP_LOOKUP →
  `cap_slots[0]` or `u64::MAX`.
- `register_service(registry_ep, name, service_ep, retries)` —
  OP_REGISTER with the EP copy riding `cap_transfer`.
- `corroborate_ddenv_zero`, `park`, `halt`.

vfs_server keeps its own pinned copies of `lookup_service`/`register`/
`call_deadline`/`reply_one` (r28_* source pins); new programs use the
rt versions, which are byte-identical in asm shape.

## Spec entry (U5 — not yet wired)

Programs spawn via `init::loader::DRIVER_DOMAINS` `DriverDomainSpec`
entries — the `assistant` spec is the claims-free service-domain shape
to follow: `requests: &[]`, an unused-`anchor_base`, a `stage_slot`
pair from the free band, `grant_untyped` per the declared memory
budget. A spec entry *claims* the initramfs member (P26-R8); without
one, `hello.elf` stages but is never spawned. The U2 template ships
the crate + this doc only — spawn wiring lands with U5.

## Staging recipe

Domains are ELF files in `initramfs.tar`, built per-crate:

```sh
AGENT_RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start \
  -C link-arg=-z -C link-arg=max-page-size=4096 \
  -C relocation-model=static -C code-model=small \
  -C link-arg=-static -C link-arg=--no-dynamic-linker"
RUSTFLAGS="$AGENT_RUSTFLAGS" cargo build -p <crate> \
  --target x86_64-unknown-none --release
cp target/x86_64-unknown-none/release/<crate> <name>.elf
```

then `tar --format=ustar` the staging dir — the same shape
`tools/run-g3-assist-tcg.sh` uses for `registry.elf`/`vfs_server.elf`/
`assistant.elf`.

## Slot rules (child CSpace, from `veridian_shared::slot_layout`)

The service band is minted by the spec at spawn:

| Slot | Object |
|------|--------|
| 96   | registry door EP (`DOMAIN_SERVICE_REGISTRY_SLOT`) |
| 97   | self EP the domain registers (`_SELF_ENDPOINT_SLOT`) |
| 98   | provider TCB (`_PROVIDER_TCB_SLOT`, spawned via `tcb_create`) |
| 99   | client-facing EP (`_CLIENT_ENDPOINT_SLOT`) |
| 100/101 | req/rsp notifications (`_REQ_NOTIF_SLOT`/`_RSP_NOTIF_SLOT`) |
| 102  | IRQ notification (`_IRQ_NOTIF_SLOT`) |

A claims-free program uses only 96 (discovery) — plus whatever its own
spec's `DomainDeviceRequest`s land at their `base_slot`s.
