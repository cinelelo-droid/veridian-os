# BLK-CONF v1

This standalone host crate is the Phase 28.2 oracle for the Phase 33 LDD
provider. It exercises the D3 block-provider wire contract without changing
the live Phase-27 lane. The core case runner is `no_std`-compatible for a
later Ring-3 client, while the host leg uses the in-process loopback
provider.

The contract is written against `shared/src/d3_contract.rs` (P28-R4), not
against the driver implementation.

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
PATH=/home/ubuntu/qemu-new/bin:$PATH \
  tools/run-blk-conf-tcg.sh --intremap 0 --repeat 1 \
  --run-root kernel/logs/r28-2/tcg
```

The wrapper copies the Phase-27 TCG runner, injects a build of
`conformance/blk-tcg-client`, and stages that ELF as `vfs_server.elf`.
The existing init profile then launches it as agent index 4 with the
registry and self-endpoint slots it needs. The wrapper extracts the
`[BLK-CONF]` output to `blk-conf-table.txt`.

The live provider has already deposited a requester endpoint during the
driver's in-process evidence session. Therefore the TCG client sets
`fresh_provider: false`; the `no-hello` case is reported as
`SKIP:provider already has a requester` while still HELLOing before the
remaining cases.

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

## Findings

**F-28-1** — `d3_contract.rs` documents `D3_OP_ACK` as the intermediate
`STORE_CHUNK` ack, while the 27.4 provider (a pure RECV+SEND loop) sends
nothing for `STORE_CHUNK`. BLK-CONF v1 follows the provider (no ack awaited)
and flags the doc/wire divergence for the architect.
