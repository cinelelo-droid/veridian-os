# SPAWN-RUNV — SPAWN_OP_RUNV argv/envp transport

Lane `feat/spawn-runv` · commits `spawn-runv: ×N` · base
`hoplite/parion-f1e092d0` tip at lane start.

Track U Wave B item (PLAN-TRACKU-NEXT decision #2 — argv/envp to
programs): the spawn door grows a RUNV request that carries a bounded
argv/envp vector, and the child reads it back through its boot
contract (DDENV).

## Wire shape

```
RUNV := [0x7B, name_w0..w3, argc, envc]        (7 words)
ARG  := [0x7C, seq, str_w0..w3]                (6 words, ×(argc+envc))
```

RUNV **arms** an inbound staged-entry sequence on the session: the
caller then pushes `argc + envc` ARG requests, argv entries first
(seq 0..argc−1), then envp (seq argc..argc+envc−1). The ARG carrying
the final sequence number commits the spawn — since the wire rules
`argc < 1` `malformed` (argv[0] is the program name, POSIX), every
RUNV has at least one ARG push and there is no zero-entry commit path
(spawn-runv-r1-corr, R-RUNV-2: the earlier draft's `argc == envc == 0`
immediate-commit claim was doc drift — the `argc ≥ 1` refusal is the
ruling).

This is the reverse-direction mirror of the door's existing NEXT pull:
NEXT pulls staged words server→client, ARG pushes staged words
client→server — same bounded, sequence-checked, one-request-per-round
discipline. Chosen over a bounded inline vector because a RUNV row
has at most 3 free words after `op + name`, far under even one
32-byte entry; an inline vector would have meant either a much
smaller entry cap or a second wire shape for overflow — two parsers
for one feature. The pull/push mirror keeps one staging state machine
(`ArgStage` beside `Pull`) and one refusal alphabet.

Entry format (both argv and envp): one little-endian string packed
across `str_w0..w3` (`SPAWN_ARG_FIELD_WORDS` = 4 words =
`SPAWN_ARG_BYTES` = 32 bytes), NUL-terminated inside the field,
printable ASCII `0x20..=0x7E` only, zero tail after the NUL — i.e.
NUL-free *content* bounded to ≤31 bytes plus the terminator.
`spawn_entry_pack`/`spawn_entry_decode` in `shared/src/spawn_contract.rs`
are the single codec; the decode is strict (an all-32-nonzero field
has no NUL and decodes `None`).

Caps: `SPAWN_ARGV_MAX` = `SPAWN_ENVP_MAX` = 8 → a RUNV burst is at most
1 + 16 requests; `SPAWN_RUNV_WORDS` = 7, `SPAWN_ARG_WORDS` = 6. The
request band is now `0x70..=0x7C` (`SPAWN_REQUEST_OPS_V3 =
[0x7B, 0x7C]`).

## Versioning

`SPAWN_VERSION` 2→3 (`SPAWN_VERSION_MAX` 3; MIN stays 1). RUNV and ARG
on a session bound with `HELLO.version < 3` refuse
`SPAWN_ERR_UNSUPPORTED_VERSION` — a pre-v3 requester cannot reach the
new arms and mis-parse. ARG with no RUNV armed, wrong seq, overrun
entries, non-decodable fields, or a wire overrun all refuse typed
`SPAWN_ERR_*` **before** spawn — the door never partially spawns, and
every refusal arm revokes the deposited caps (door-1 hygiene). A
refused RUNV arm and any ERR reply lapse the armed stage, so a
half-staged vector cannot leak into a later RUN.

## Delivery to the child — DDENV, not a parallel channel

The child's boot contract is the DDENV page it already reads at
`DDENV_MAP_VADDR`. `Ddenv` grows a `args: DdenvArgs` record at offset
1104 (`DDENV_VERSION` 2→3; total 1632 B, still inside the one mapped
page): magic `"ARGV"`, version 1, `argc`/`envc`, `argv`/`envp` fixed
8×32 B fields, with `arg(i)`/`env(i)` returning `Option<&str>`.
`DdenvArgs::new()` stamps `argc == 0` — an honest no-argv record, so a
v3 child spawned via RUN (or `None` args) reads a well-formed empty
vector rather than garbage. `userland_rt::ddenv_args(rdi)` is the
typed reader; `loader::spawn_driver_domain(.., args)` stamps
`env.args` before the DDENV write, on the same unconditional leg —
the gate wraps only the stamp, never the door.

## Callers and consumer

`libveridian::syscalls::spawn_runv(ep, name, argv, envp)` pre-validates
client-side (count caps, printable ASCII, ≤31 content bytes), packs
the name inline (same LE 4-word NUL-padded shape as ServiceName), sends
RUNV then per-entry ARG `ipc_call`s, checks each `ACK | next_seq`, and
returns the door's reply verbatim.

Real consumer: the shell `run` verb splits its tail into tokens —
`run fetch /etc/motd` → `spawn_runv("fetch", ["fetch", "/etc/motd"], [])`
(argv[0] is the program name by convention). `user/fetch` reads
`args.arg(1)` as a path override and prints `[FETCH] argv1=…`, so the
whole path — shell → RUNV → ARG push → door → DDENV → child — is
exercised end to end with real argv. envp is wired but has no
in-tree consumer yet (`envc = 0` from the shell).

## Freeze

`spawn_contract.rs` and `ddenv.rs` are §7 WIRE_SOURCES — the drift is
recorded as a §13 amendment row in `docs/ring0/ABI-FREEZE-1.0.md` and
the manifest was rebaked with
`python3 tools/freeze_manifest.py --amend -o conformance/abi-freeze-1.0.manifest.txt`.

## Pins

`r_spawn_runv.rs` pins: the op codes/band/geometry, the codec's strict
decode legs (missing NUL, non-printable, non-zero tail, length cap),
the door's RUNV/ARG arms (bounds before spawn, `seq` order,
unsupported-version refusal, stage lapse on ERR), the DDENV v3
layout (offset 1104, 1632 B, fits the page), the loader stamp, and
the builder + both consumers' presence.
