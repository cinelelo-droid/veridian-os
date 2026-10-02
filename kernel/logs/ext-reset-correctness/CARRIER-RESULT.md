# Real SysRq-C carrier: restart reached, reset door not reached

## Result

**BOUND, not a second boot.** The configured Linux 7.1.13 guest executed the
minimal init's real SysRq-C request, printed its panic and one-second reboot
timeout, then reached a 4,096-exit tight-loop bound at `RIP=0x9a03b`.
No 8042, CF9, or triple-fault request reached the VMM reset latch. No commit,
re-stage, model reconstruction, re-author, or second early boot is claimed.
The final carrier was rebuilt at integration `ab4bb929c`. The earlier carrier
at `11f4f700c` reached the same low-RIP bound; it is not the final evidence.

## Payload provenance

```text
CONFIG_MAGIC_SYSRQ=y
CONFIG_PROC_FS=y
CONFIG_PROC_SYSCTL=y
CONFIG_PANIC_TIMEOUT=0
config_sha256=23d3743bd5c15b86482c00d200942303194e8cac1aef9e8dd31d0cdb7c82ca01
bzImage_sha256=cb96e81b3501ee54e65c61517e7b11431d8d09e9a902f7a154e9a09ec1749515
trigger_init_sha256=ab9c53bd41968a5249854cb6c5c6830f3abd99ddd16998f38968b4c71077af9c
trigger_cpio_sha256=a1fe7b630bc902aac8f0571f3729d1888c03ee79d69f9ae9ee2d651bee7c4f12
```

The init mounts proc, writes `1\n` to `/proc/sys/kernel/panic`, and writes `c`
to `/proc/sysrq-trigger`. The serial record independently includes
`sysrq_handle_crash`, `write_sysrq_trigger`, and the panic stack. The raw
restart syscall alternative compiles but is not the selected carrier payload.

For this trigger the built upstream source calls `panic -> emergency_restart
-> machine_emergency_restart -> __machine_emergency_restart(1) ->
native_machine_emergency_restart`. `machine_restart` belongs to the alternate
normal reboot syscall path, rather than the selected panic path. The serial
record proves the panic and timeout; it does not identify every internal
function invocation or prove the cause of the low-RIP wedge.

## Verbatim evidence

Canonical record: `carrier-release.host-smp1-m768.log`, 76,040 lines,
raw SHA-256 `e0f9b5844ffff321b01f41f9cbe678d9d6feaaefcb6ce33c3969be75656e52b1`.
The committed file uses the lossless ASCII byte encoding described below.

```text
[guest] [    0.000000] Linux version 7.1.13 (buildroot@buildroot) (x86_64-buildroot-linux-uclibc-gcc.br_real (Buildroot 2026.08) 15.3.0, GNU ld (GNU Binutils) 2.45.1) #1 SMP PREEMPT_DYNAMIC Fri Sep  4 15:16:40 UTC 2026
[guest] ?e[   49.003471] sysrq: Trigger a crash
[guest] [   51.387578] Kernel panic - not syncing: sysrq triggered crash
[guest] [  151.147222] Rebooting in 1 seconds..
[HYP] VM-exit reason=0x0 qual=0x70 rip=0x9a03b -> stop
[vmm_smoke] w9 tight-loop bound: 4096 exits at rip=0x9a03b class=6
[vmm_smoke] w9 halt: rip=0x9a03b rsp=0xfd38 rflags=0x10046 if=0
[vmm_smoke] w4 run done: exits=13079 guest_bytes=3045 unsupported_msrs=0
[vmm_smoke] w15 done: kernel_hi=1 user_exits=4099 init_exits=1 first_rip=0x401000 @exit=5438 last_rip=0x9a03b exc_lines=16
[vmm_smoke] w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0 defer=0 pending=0 script=0/90 drain=0
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

There is exactly one `Linux version 7.1.13` line. The matching runner record
reports `backend=nested-VMX-KVM-Intel`, `carrier_cpu=host`, `smp=1`,
`memory_mib=768`, `iter1_terminal_marker=observed`, `marker_misses=0`, and
`exit_status=0`. Runner success means the terminal marker was observed; the
functional restart result is the bound above.

The selected door is **none**: all three door counters are zero. This is
distinct from the older carrier's early-boot #PF bound: this carrier reached
and executed the real guest panic request before the reboot-chain bound.

## ASCII byte encoding

Raw serial and compiler output include non-ASCII bytes. To satisfy the lane's
US-ASCII requirement, affected logs encode non-ASCII bytes, backslashes,
carriage returns, and trailing whitespace as `\xNN`. Other bytes and line
counts are preserved; decoding reproduces the quoted markers verbatim.
`ASCII-PROVENANCE.log` records raw and encoded digests. The encoder verifies a
byte-for-byte decode round trip. To verify the runner's raw digest:

```sh
perl -pe 's/\\x([0-9a-f]{2})/pack("C",hex($1))/ge' \
  kernel/logs/ext-reset-correctness/carrier-release.host-smp1-m768.log | sha256sum
```
