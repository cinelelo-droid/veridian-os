# BLK-CONF v1

This standalone host crate is the Phase 29.2 oracle for the LDD `blk`
provider. It exercises the D3 block-provider wire contract. The core case
runner is `no_std`-compatible (the TCG client links it), while the host
leg uses the in-process loopback provider.

The contract is written against `shared/src/d3_contract.rs` (P28-R4 +
P29-R4: the contract wins over driver behavior), not against the driver
implementation.

Run the host leg with:

```text
# from outside the repo's .cargo/config.toml search path (build-std is
# kernel-only), as tools/validate_phase6.sh does for the other host crates:
(cd / && cargo test --manifest-path "$REPO/conformance/blk/Cargo.toml")
(cd / && cargo run  --manifest-path "$REPO/conformance/blk/Cargo.toml" --bin blk-conf)
```

## TCG leg

The TCG leg runs the same cases against the live Ring-3 `blk` provider:

```text
tools/run-blk-conf-tcg.sh --intremap 0 --repeat 3 \
  --run-root kernel/logs/r29-2/intremap-0
tools/run-blk-conf-tcg.sh --intremap 1 --repeat 3 \
  --run-root kernel/logs/r29-2/intremap-1
```

The wrapper is re-based on `tools/run-r28-svc-tcg.sh`. Under the conf
profile (init feature `blk-conf-profile`) the client ELF is staged as
`vfs_server.elf` — the claims-free DRIVER_DOMAINS spec mints the
DOMAIN_SERVICE_* band and suppresses the agent spawn (P26-R8), so zero
spec-table change is needed, and the real vfs is absent by design
(DQ-29-3). The vblk spec's revoke-under-service choreography is
suppressed: the provider door stays live on the fresh claim generation
for the whole run and the driver parks at wait-for-VFS_UP.

On the reply-bound door wire (28.x): every request is a deadline-armed
`SYS_CALL` whose single-word reply is the op's answer; a `D3_OP_CHUNK`
reply arms the per-word `D3_OP_NEXT` pull; `D3_OP_HELLO` deposits
`DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT`@99; `D3_OP_STORE_CHUNK` replies
`D3_OP_ACK` (the requester ignores it — P29-R4; the F-28-1 divergence is
absent on this tree). `fresh_provider: true` is honest — door_probe no
longer HELLOs (28.8 F-6), so `no-hello` runs live.

The wrapper extracts the `[BLK-CONF]` output to `blk-conf-table.txt` and
diffs it against `expected/native-tcg.txt` (pinned fresh on this tree).

The fixed case order is:

1. `no-hello`
2. `hello`
3. `load-single-sector`
4. `load-max-range`
5. `load-zero-count`
6. `load-oversized`
7. `store-readback`
8. `store-chunk-oversized`
9. `unknown-op`
10. `device-io`

### Observability (29.7b — 29-rev F-29-02)

Each transport declares which sub-assertions are observable on it
(`D3Link::observability`). On the reply-bound door wire
(`Observability::DOOR_WIRE`) the cells the client synthesizes —
chunk offsets, padding acceptance, the terminator's payload echo,
and post-terminal quiet — are unobservable and are reported on the
verdict line as `n/a-wire:<cells>` instead of asserting vacuously.
Where the wire can observe — the pulled payload — the cases check it:
`check_load_content` verifies the D1 image's deterministic LBA-0
header prefix plus a non-zero body on TCG, and every byte against
the loopback image on host. The door-wire-shaped host simulation
(`DoorWireSim` in `conformance/blk/src/tests.rs`) reproduces the
frame-pull shape and pins the same `n/a-wire` cells the TCG table
carries.

## Findings

None on this tree — the roadmap-branch findings (F-28-1 store-ack
divergence, F-28-2 agent-band spawn overflow) do not apply to the
merged domain-spawn path: the provider ACKs per the contract, and the
claims-free spec spawns the client off the agent index band entirely.
