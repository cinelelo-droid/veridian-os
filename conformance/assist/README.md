# ASSIST-CONF v2

This standalone host crate is the G3 conformance oracle (leg 0) for the
`assistant` service domain. It exercises the ASSIST wire contract written
in `shared/src/assist_contract.rs` — session HELLO/CLOSE, prompt stage +
commit, the armed pull-stream, the epoch/lapse discipline cloned from
D3, and the v2 contract-internal extension (bounded turn history, SAVE,
the RESUME knob) added by G9. The core case runner is `no_std`-compatible (a future TCG or LDD
client links it); leg 0 drives only the in-process contract model — an
implementation independent of the domain, so divergence between the two
is evidence against the domain, not the oracle.

A future provider (the domain's door wire, or an LDD bridge) snaps in by
implementing `AssistLink`; the case set and pinned tables do not change.

Run the host leg with:

```text
# from outside the repo's .cargo/config.toml search path (build-std is
# kernel-only), as tools/validate_phase6.sh does for the other host crates:
(cd / && cargo test --manifest-path "$REPO/conformance/assist/Cargo.toml")
(cd / && cargo run  --manifest-path "$REPO/conformance/assist/Cargo.toml" --bin assist-conf)
```

The verdict table is pinned byte-for-byte in `expected/model.txt`.
