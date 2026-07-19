# V2C Workspace Diagnostic Comparison

## Baseline (0abc8ba8)

```
error: could not compile `init` (bin "init") due to 2 previous errors; 1 warning emitted
error: could not compile `scroll` (lib) due to 1 previous error
error: could not compile `veridian-kernel` (bin "veridian-kernel") due to 1 previous error; 13 warnings emitted
error: couldn't read `init/src/../../kernel/src/font8x16.raw`: No such file or directory (os error 2)
error: couldn't read `init/src/../../kernel/src/font8x16.raw`: No such file or directory (os error 2)
error: couldn't read `kernel/src/font8x16.raw`: No such file or directory (os error 2)
error[E0152]: duplicate lang item in crate `core` (which `scroll` depends on): `sized`
```

## Candidate (V2C-A)

```
error: could not compile `init` (bin "init") due to 2 previous errors; 1 warning emitted
error: could not compile `memchr` (lib) due to 1 previous error
error: could not compile `scroll` (lib) due to 1 previous error
error: could not compile `serde_core` (lib) due to 1 previous error
error: could not compile `veridian-kernel` (bin "veridian-kernel") due to 1 previous error; 13 warnings emitted
error: couldn't read `init/src/../../kernel/src/font8x16.raw`: No such file or directory (os error 2)
error: couldn't read `init/src/../../kernel/src/font8x16.raw`: No such file or directory (os error 2)
error: couldn't read `kernel/src/font8x16.raw`: No such file or directory (os error 2)
error[E0152]: duplicate lang item in crate `core` (which `scroll` depends on): `sized`
error[E0152]: duplicate lang item in crate `core` (which `serde_core` depends on): `sized`
error[E0152]: duplicate lang item in crate `core` (which `std` depends on): `sized`
```

## Analysis

- Baseline errors: 7 occurrences, 6 unique
- Candidate errors: 11 occurrences, 10 unique
- Candidate-only: 4 (all serde-related duplicate lang item errors)

All candidate-only errors are the same type as the pre-existing `scroll` error. They occur because serde dependencies are pulled into the kernel's no_std build context.

**veridian-trace itself compiles cleanly** (targeted check exit 0).
