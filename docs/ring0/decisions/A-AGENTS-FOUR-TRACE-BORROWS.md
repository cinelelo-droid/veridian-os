# A-AGENTS-FOUR-TRACE — restore the enabled causal-trace profile

Record-class companion to A-AGENTS-FOUR-BOOT-TRACE. The first build with
r01b-runtime-ipc enabled exposed 19 trace call sites passing a Capability
value to the existing event function's &Capability parameter.

## Surface touched

- `kernel/src/syscall/mod.rs`: body SYS_SEND, body SYS_RECV. Borrow the
  already-resolved local endpoint handle at each trace event call. The
  event signature, event ordering, feature gate, capability checks and IPC
  results retain their existing contracts. No syscall or wire allocation.

The production profile still compiles the calls out. The traced profile
is compiled and tested separately; neither changes the served ABI.
