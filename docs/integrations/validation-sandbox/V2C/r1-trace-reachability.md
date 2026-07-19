# V2C.R1 Trace Reachability Analysis

## Reverse Dependencies

```
cargo tree -i veridian-trace --workspace
```

Result: (see r1-trace-reverse-deps.raw.log)

## Forward Dependencies

```
cargo tree -p veridian-trace
```

Result: (see r1-trace-forward-deps.raw.log)

## Verification

- No baseline workspace package depends on veridian-trace
- kernel does not depend on trace
- bootloader does not depend on trace
- init does not depend on trace
- shared does not depend on trace
- no no_std validation crate depends on trace
- serde/serde_json closure is reachable only through veridian-trace

## Conclusion

veridian-trace is isolated from all bare-metal/no_std packages.
