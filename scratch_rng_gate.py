path = 'tools/ci-boot-smoke.ps1'
raw = open(path, 'rb').read()
NL = b'\r\n'

# The script's line endings: detect
if NL not in raw:
    NL = b'\n'

def j(lines):
    return NL.join(lines)

# ── 1. marker profile 'virtio-rng' - appended after the 'virtio-net'
# profile block, before the closing '}' of $MarkerProfiles.
anchor = j([
 b"        '[NET] dns response rcode=',",
 b"        '[NET] rx n='",
 b"    )",
 b"}",
])
assert raw.count(anchor) == 1, "marker anchor %d" % raw.count(anchor)
block = j([
 b"        '[NET] dns response rcode=',",
 b"        '[NET] rx n='",
 b"    )",
 b"    # virtio-rng (lane-08 round-5): the storage recipe plus",
 b"    #   '-device virtio-rng-pci,disable-legacy=on,iommu_platform=on' -",
 b"    # the kernel-side rng driver (KernelFeatures virtio-rng) probes a",
 b"    # third BDF through the same broker-grant + VT-d machinery (domain",
 b"    # 3 / attachment 3; blk 1/1, net 2/2), negotiates VERSION_1 +",
 b"    # IOMMU_PLATFORM only (the entropy device defines no feature bits)",
 b"    # on a single requestq, posts ONE device-writable descriptor, and",
 b"    # bound-polls the used ring for the completion - QEMU's default",
 b"    # /dev/urandom backend fills it synchronously. The bytes pass a",
 b"    # constant-byte liveness pin (a trivially-broken backend's all-same",
 b"    # page is refused fail-closed), print '[RNG] n=<len> h=<hex>', and",
 b"    # land in the kernel entropy pool SYS_GET_RANDOM drains. No MSI-X",
 b"    # arm (used-ring poll is the completion contract) and no handoff-",
 b"    # table registration - the queue state is retained so the syscall",
 b"    # posts a fresh device request when the pool drains. Markers are",
 b"    # the blk provision anchors (two-BDF coexistence) then the ordered",
 b"    # rng chain ending at the pool fill.",
 b"    'virtio-rng' = @(",
 b"        '[BOOT] VeridianOS Bootloader',",
 b"        '[KERN] VeridianOS boot',",
 b"        '[PCI] device bdf=',",
 b"        '[D1] blk device found',",
 b"        '[PHASE4] virtio-pci transport initialized',",
 b"        '[PHASE4] broker provisioned virtio-blk',",
 b"        '[RNG] device found bdf=',",
 b"        '[RNG] virtio-pci transport initialized',",
 b"        '[RNG] broker MMIO grant issued',",
 b"        '[RNG] dma window hpa=',",
 b"        '[RNG] virtio-rng negotiated features=',",
 b"        '[RNG] device status DRIVER_OK',",
 b"        '[RNG] n=',",
 b"        '[RNG] pool filled bytes='",
 b"    )",
 b"}",
])
raw = raw.replace(anchor, block, 1)

# ── 2. gate row 'virtio-rng' - after the 'virtio-net' row.
anchor2 = j([
 b"        RequiresText   = 'create-disk.ps1 -StorageD1 staging (merged ff5dfe7) + QEMU SLIRP user networking (-netdev user)'",
])
assert raw.count(anchor2) == 1, "row anchor2"
# find the end of the virtio-net row (the Notes line then '    }')
i = raw.find(anchor2)
j2 = raw.find(b"Notes          = 'lane-08 virtio-net round-4", i)
assert j2 > 0
k = raw.find(NL + b"    }" + NL, j2)
assert k > 0
insert_at = k + len(NL + b"    }" + NL)
row = j([
 b"    'virtio-rng' = @{",
 b"        KernelFeatures = 'virtio-rng'",
 b"        StorageD1      = $true   # blk stays attached -> two-BDF VT-d coverage (blk domain 1 + rng domain 3) in one boot",
 b"        Markers        = @('virtio-rng')",
 b"        QemuExtraArgs  = @(",
 b"            '-machine', 'q35',",
 b"            '-cpu', 'max',",
 b"            '-device', 'intel-iommu,dma-translation=on',",
 b"            '-drive', 'file={BLKIMG},if=none,id=testdrv,format=raw',",
 b"            '-device', 'virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on',",
 b"            '-device', 'virtio-rng-pci,disable-legacy=on,iommu_platform=on'",
 b"        )",
 b"        Smp            = 1",
 b"        ScratchBlkImg  = $true",
 b"        ScriptedShell  = $true",
 b"        # The two `rand` steps are the live ring-3 half of the proof:",
 b"        # each drains 32 bytes through SYS_GET_RANDOM -> 'rand: n=32",
 b"        # h=<hex>' - drain semantics mean the second call serves the",
 b"        # NEXT 32 bytes (never a repeat), and a drained pool would",
 b"        # post a fresh device request through the retained queue.",
 b"        QemuTimeoutSec = 1200   # scripted-shell battery under TCG",
 b"        ExtraShellSteps = @(",
 b"            'rand=>rand: n=32 h=',",
 b"            'rand=>rand: n=32 h='",
 b"        )",
 b"        Advisory       = $true   # new row - flip to blocking after consecutive green runs (same discipline as virtio-net/storage-d3)",
 b"        RequiresText   = 'create-disk.ps1 -StorageD1 staging (merged ff5dfe7) + QEMU virtio-rng-pci (default /dev/urandom backend)'",
 b"        Notes          = 'lane-08 virtio-rng round-5: third VT-d BDF kernel rng driver - single requestq, one posted descriptor, used-ring poll, constant-byte liveness pin, kernel entropy pool + SYS_GET_RANDOM (verb 73) + `rand` shell verb live on the wire'",
 b"    }",
])
raw = raw[:insert_at] + row + raw[insert_at:]

open(path, 'wb').write(raw)
print("done")
