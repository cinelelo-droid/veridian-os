# W25-V03-VIRTIO-ENABLE -- disarm queue on notify_off read failure

Lane `w25-v03-virtio-enable` on branch `fix/w25-v03-virtio-enable`,
PR base `wave1/integration`. Closes the finding the static audit
ledger (`docs/tracku/AUDIT_FINDINGS.md`) assigned this lane
(`V-03 | w25-v03-virtio-enable | IN-LANE`), implemented in
`kernel/src` under the dispatch's fix-lane grant (the w25-vmx-ept
precedent). Branched off `origin/wave1/integration` tip `e9059b8fe`.

## V-03 (P3): `setup_queue` left the queue armed under an Err return

`mmio::setup_queue` (`kernel/src/virtio/transport.rs`) programs a
queue in this order: select index (common offset 22), size (24),
the desc / avail / used ring addresses (32 / 40 / 48), then
queue_enable = 1 (offset 28), and finally reads queue_notify_off
(offset 30), which it returns to the caller.

Every step before the enable write is `?`-gated: a failure there
returns before enable is ever written, so the partial program is
inert -- enable == 0 is the device-visible arm gate. The enable
write itself can only fail before touching hardware
(`checked_mmio_addr` bounds the access first), so once it returns
Ok the queue IS armed.

The defect: the final `read_bar16` could still return Err (grant
bounds or overflow arithmetic), and the bare propagation left a
hardware queue ENABLED under a failed setup return -- armed state
no caller record referenced. The caller's Err arm does issue the
same enable = 0 write as teardown (the F-VIRT-REV-1-3 arm in
`kernel/src/syscall/mod.rs`), but the integrator ruling
(AUDIT_FINDINGS V-03, 2026-10-08: "earlier partial writes are
inert while enable==0, but enable-then-read-fail is the
armed-under-Err window") fixes the contract inside `setup_queue`
itself.

Fixed shape:

```rust
write_bar16(bar_base, common_offset + 28, 1, bar_len)?; // enable queue
match read_bar16(bar_base, common_offset + 30, bar_len) {
    Ok(queue_notify_off) => Ok(queue_notify_off),
    Err(e) => {
        let _ = write_bar16(bar_base, common_offset + 28, 0, bar_len);
        Err(e)
    }
}
```

The disarm is best-effort (`let _ =`): on a dead BAR the write can
itself fail, and the residue -- a possibly-armed queue no armed
record references -- is covered by the caller's identical teardown
write (the residual risk class is documented in-source). The read
error still propagates unchanged, and the success path (the Ok arm
returning `queue_notify_off`) is byte-identical.

## Scope

kernel/src bytes limited to `virtio/transport.rs` inside
`setup_queue` -- the dispatch's grant. Everything else is
records/test-domain: the pin file
`kernel/tests/r01a-host/src/r_fix_v03_virtio_enable.rs`, lib.rs x3
admits, the TRACK-U END row, this doc, the sidecar, .gitignore
negations, gate evidence under `kernel/logs/w25-v03-virtio-enable/`.

## Evidence

- Host pins `kernel/tests/r01a-host/src/r_fix_v03_virtio_enable.rs`
  -- 7 tests: enable -> read -> Err-arm disarm ordering; the
  pre-enable `?`-gated write sequence + the best-effort `let _ =`
  idiom; success path unchanged (Ok arm returns the read
  `queue_notify_off`); residual doc presence; the caller's
  teardown-write cover; the scope guard; lane bookkeeping.
- Paired r01a-host suite base-vs-head comm diff + verbatim tails in
  `kernel/logs/solo-integration/w25-v03-virtio-enable.cmd.txt`;
  per-gate logs under `kernel/logs/w25-v03-virtio-enable/`.
