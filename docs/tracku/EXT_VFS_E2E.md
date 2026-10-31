# EXT_VFS_E2E — guest VFS syscalls on ramfs: the full syscall surface e2e

Lane `ext-vfs-e2e` (branch `feat/ext-vfs-e2e`, base `origin/wave1/integration`
`52d048e41`). The mission: prove syscall delivery + buffer copy + VFS in one
path — `/init` (through the helper this lane stages) performs
`openat → write → close → openat → read → verify` on a ramfs/tmpfs file inside
the LDD guest, the full syscall surface e2e.

## The payload

The guest is the recipe's own LDD image (`tools/linux-guest`, buildroot-2026.08,
linux 7.1.13, busybox/uClibc static). This lane adds one staged helper:

- `tools/linux-guest/src/vfs-e2e.c` — the probe. Static, one file, one pass:
  `openat(AT_FDCWD, path, O_CREAT|O_WRONLY|O_TRUNC, 0644)` → `write` the fixed
  `PROBE_PATTERN` → `close` → `openat(O_RDONLY)` → `read` → `memcmp` byte
  verify. Every step emits one `[VFS-E2E]`-tagged line; the closing line is
  `[VFS-E2E] done path=… status=PASS|FAIL`. A failure names its step and
  `errno` verbatim — never a silent return.
- `tools/linux-guest/post-build.sh` — stages `usr/bin/vfs-e2e` with the same
  cross toolchain and `-static` posture as `vsock-probe`.
- `tools/linux-guest/rootfs-overlay/init` — after the four kernel-fs mounts,
  `/init` mounts `ramfs` on `/ram` (the tmpfs mount on `/tmp` is already
  there) and runs the probe twice: `/ram/vfs-e2e.txt` and `/tmp/vfs-e2e.txt`.
  Both runs complete before `exec /bin/sh` takes the console, so one boot is
  the evidence and the serial record carries both verdict chains.

One file pass exercises exactly the chain the mission names: syscall delivery
(openat/write/close/openat/read all cross the syscall boundary), buffer copy
(write and read carry the pattern through the kernel copy paths), and VFS
(dentry/inode create, path lookup, file offsets, page cache on tmpfs, and the
ramfs inode lifetime between close and re-open).

## The run

`tools/run-ext-vfs-e2e.sh` — cloned from `tools/run-w3-linux-guest-r2.sh`'s
`--linux-guest-carrier` shape with the lane's own deltas: a vendor-agnostic
gate (`svm` or `vmx` in cpuinfo; the observed vendor picks the
`kvm_amd`/`kvm_intel` nested-parameter probe and the backend string recorded
verbatim in the cmd.txt sidecar — `nested-SVM-KVM-AMD` on this host), the lane
log name, and nothing else. Fail-closed without nested virt (exit 3, the leg
stays authored-run-ready-parked). The carrier features are the w3 triple
verbatim (`r02b-i1-logical-topology,pci-program,iommu-program-confirm,
hypervisor` — `hypervisor` builds both vendor backends).

Evidence lands verbatim at `kernel/logs/ext-vfs-e2e/` (the canonical serial
log + the runner's `.cmd.txt` sidecar with the log's sha256), tracked via the
`.gitignore` negation the w14/w15 lanes established.

## Prereq carried

`prereq(w16-svm)` (cherry-picked as `dc08bf763`, authored by the developer's
w16 carrier work): the guest-EFER SVME choke point (`set_guest_efer` ORs
`EFER_SVME`; the `sreg_write` CR-field arm funnels through it) and
`svm_exit_advances_rip` (CPUID/HLT/IOIO/MSR retire `RIP := NRIP` in the SVM
run arm). This host is AMD/SVM and every SVM-backend carrier run needs both
halves before the first `VMRUN` completes — without them the flat-32 entry
bounces `SVM_EXIT_INVALID` at rip=0x100000 or loops the first CPUID at the
same RIP. The prereq carries its own pin re-aim (`r29_7`, 5 → 6 armed) and is
attributed to the w16 work in its commit message.

## ABI posture

Zero `kernel/src` + `shared/src` bytes: the syscall surface is exercised,
never changed. No [DECISÃO] stop fires; `tools/check-abi-freeze.sh` stays
PASS against the committed manifest.

## Bookkeeping

- TRACK-U `+1` END row (`| ext-vfs-e2e |`).
- `kernel/tests/r01a-host/src/r_ext_vfs_e2e.rs` — host pins (probe surface,
  staging, /init ordering, runner gate, log negation, zero-ABI, bookkeeping).
- lib.rs x3: sorted MODS admit (`r_ext_vfs_e2e`), sorted ROWS admit
  (`| ext-vfs-e2e |`), END decl.
- Sidecar `kernel/logs/solo-integration/ext-vfs-e2e.cmd.txt`.
