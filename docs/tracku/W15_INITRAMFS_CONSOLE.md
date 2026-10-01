# W15-INITRAMFS-CONSOLE — the /init-silence root-cause: the committed initramfs had zero device nodes; /dev/console added (init bytes byte-identical)

Status: **BOUNDED-ADVANCED** on `impl/w15-initramfs-console` (base
`origin/wave1/integration` @`13364103c`). The w14 lanes closed the
vmm-side run tail (stack overflow, terminal marker); the guest-side
silence after `Freeing unused kernel image (initmem) memory: 2636K`
is this lane's root cause, and it is an **offline artifact defect**.

## 1. The evidence chain (all offline, all committed)

- The canonical logs' guest tail ends at initmem-free; the halt
  census then shows the idle loop: disassembly of the committed
  bzImage's `.text` (piggy.gz → vmlinux ELF64, sections parsed)
  proves the halt RIP pair is `safe_halt`:
  `0xffffffff819d2a1d: sti` / `0xffffffff819d2a1e: hlt` —
  `sti; hlt` with IF=1, the idle pair. The five `.init.text`
  return-address frames on the guest stack (0x8295xxxx range) are
  the `kernel_init` chain parked at the halt.
- The committed `kernel/payloads/linux/initramfs.cpio` parses (newc,
  070701) to **exactly one member**: `init`, mode 0100755,
  817,088 bytes — a static ELF64 (OSABI GNU, entry `0x401780`, no
  PT_INTERP) whose own strings carry the goal marker:
  `VeridianOS Linux guest init reached`. Plus `TRAILER!!!`. Nothing
  else — **zero device nodes**.
- `kernel_init` → `console_on_rootfs` (init/main.c) opens
  `/dev/console`; with no such node, the kernel falls back to the
  init-as-console-open path and the static init's stdio has nothing
  to bind: the run's guest stream ends at initmem-free, the marker
  never prints, and the kernel idles in `safe_halt`. The logs show
  no `unable to open an initial console` warning (the bootconsole
  handoff masks it) and no marker — the exact silence.

## 2. The fix (payload-only, zero kernel/src/vmm bytes)

The cpio is rebuilt with the device roster the static init needs,
`init` bytes **byte-identical** (817,088 B, verified in-test):

| member | mode | type | major:minor |
|---|---|---|---|
| `init` | 0100755 | reg | — |
| `dev` | 040755 | dir | — |
| `dev/console` | 020600 | char | 5:1 |
| `dev/null` | 020666 | char | 1:3 |
| `dev/ttyS0` | 020600 | char | 4:64 (COM1) |

`/dev/console` 5:1 is the node `console_on_rootfs` opens;
`/dev/ttyS0` 4:64 is the 8250 serial the cmdline already names
(`console=ttyS0,115200`); `/dev/null` is the universal fallback.

## 3. Evidence — pins EXECUTE the payload

`kernel/tests/r01a-host/src/r_w15_initramfs_console.rs` (6 tests)
parses the **real committed archive** in-test: roster, node
geometries (mode/rdev per member), the init byte-length + ELF64
identity + entry `0x401780` + the marker string, the defect chain
pinned against the canonical log (marker absent, console-warning
absent), the lane doc, bookkeeping. No log claims are made for the
guest — the K leg (marker printing on the next carrier run) is the
silicon-side proof and is **parked, named, not faked** (no /dev/kvm,
no QEMU in this sandbox).

## 4. What this does NOT change

- `bzImage` byte-identical; the `init` member byte-identical.
- Zero kernel/src, shared/, vmm_smoke, tools/ bytes.
- No ABI surface — `check-abi-freeze.sh` stays PASS.
