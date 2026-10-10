rev-corr-vcpu-lifecycle-order evidence dir.

contents:
  own-pins.log      -- cargo test --lib r_rev_corr_vcpu_lifecycle_order tail
  abi-freeze.log    -- bash tools/check-abi-freeze.sh tail
  ambient.log       -- paired ambient modules run (expected reds)
