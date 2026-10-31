# Lane-08 storage-d1 gate: boot the storage profile and wait for the
# ordered marker chain through the virtio-blk queue gate end-to-end.
# Assumes target\esp + target\d1\storage-d1.img already built
# (create-disk.ps1 -StorageD1) and .lck-qemu held by the caller (-NoLock).
& "$PSScriptRoot\..\tools\ci-boot-smoke.ps1" `
    -SkipBuild -NoLock -Smp 1 -QemuTimeoutSec 240 -BuildTimeoutSec 60 `
    -Markers @(
        'storage',
        '[D1] driver alive',
        '[PHASE4] dma translation verified',
        '[D1] queue ready',
        '[D1] blk status ok',
        '[D1] superblock magic VRD1FS',
        '[D1] VFS mount ok'
    ) `
    -QemuExtraArgs @(
        '-machine','q35',
        '-device','intel-iommu,dma-translation=on',
        '-drive','file=C:/Users/leo1l/Haze/repos/veridian-wt/lane08/target/d1/storage-d1.img,if=none,id=testdrv,format=raw',
        '-device','virtio-blk-pci,drive=testdrv,disable-legacy=on,iommu_platform=on',
        '-cpu','max'
    )
exit $LASTEXITCODE
