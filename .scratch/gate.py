import io
p = 'tools/ci-boot-smoke.ps1'
s = io.open(p, encoding='utf-8').read()

old_comment = """        # Lane-02 r4: shell<->VFS verb coverage appended after the
        # shared battery. One step per verb plus the routing proofs:
        # 'cat hello.txt' answers the MOUNTED bytes ('hello from
        # virtio-blk') which the initramfs member can never produce,
        # 'ls' defaults to the mounted volume and 'lsinit' keeps the
        # initramfs path pinned. Round-2 adds the write -> append ->
        # byte-exact readback chain (`append`, `echo >`, `echo >>`),
        # `stat`'s size/type/handles line, and `df`'s capacity/free
        # tail off the recorded device extent. Error-path semantics
        # (read-only mask, fixed-length ceiling, already-exists,
        # busy-delete, append bound/extent refusals) are covered by the
        # veridian-vfs-proto host tests instead of extra QEMU minutes."""
assert s.count(old_comment) == 1, s.count(old_comment)
new_comment = """        # Lane-02 r4: shell<->VFS verb coverage appended after the
        # shared battery. One step per verb plus the routing proofs:
        # 'cat hello.txt' answers the MOUNTED bytes ('hello from
        # virtio-blk') which the initramfs member can never produce,
        # 'ls' defaults to the mounted volume and 'lsinit' keeps the
        # initramfs path pinned. Round-2 adds the write -> append ->
        # byte-exact readback chain (`append`, `echo >`, `echo >>`),
        # `stat`'s size/type/handles line, and `df`'s capacity/free
        # tail off the recorded device extent. Error-path semantics
        # (read-only mask, fixed-length ceiling, already-exists,
        # busy-delete, append bound/extent refusals) are covered by the
        # veridian-vfs-proto host tests instead of extra QEMU minutes.
        # Round-3 adds cp/mv/mkdir: `cp` is a CLIENT-side read+write
        # composition over the stock wire ops (no format copy op
        # exists), `mv` rides the new D3_VFS_RENAME - a pure metadata
        # rewrite of the entry's inline name field persisted through
        # the superblock, no extent moves. `mkdir`/`rmdir` refuse
        # honestly: VRD1FS is a flat layout with no directory node
        # type, so there is no directory-listing step to add."""
s = s.replace(old_comment, new_comment)

Q = "'"  # single quote char
old_tail = """            'hexdump ci.txt=>OW-DATA-01-R2R3',
            'rm ci.txt=>removed',"""
assert s.count(old_tail) == 1, s.count(old_tail)
new_tail = """            'hexdump ci.txt=>OW-DATA-01-R2R3',
            # Lane-02 r5: cp/mv - `cp` copies through the svc's staging
            # buffer (source STAT -> OPEN/READ -> CREATE -> WRITE over
            # the stock wire ops; the byte-exact readback proves the
            # payload crossed the mount twice intact). `mv` is the
            # format-level D3_VFS_RENAME: the source name must vanish
            # ('stat ci2.txt' answers 'not found') while the SAME
            # bytes answer under the new name. Success echoes
            # `verb: 'src' -> 'dst'` - the arrow and quotes can never
            # appear in the echoed command text.
            'cp ci.txt ci2.txt=>-> Qci2.txtQ',
            'cat ci2.txt=>OW-DATA-01-R2R3',
            'mv ci2.txt ci3.txt=>-> Qci3.txtQ',
            'cat ci3.txt=>OW-DATA-01-R2R3',
            'stat ci2.txt=>not found',
            # mkdir/rmdir: the honest refusal - the flat layout has no
            # directory node type, so the verbs print the reason
            # instead of emulating one. No directory-listing step:
            # directories are not real.
            'mkdir sub=>no directories',
            'rmdir sub=>no directories',
            'rm ci3.txt=>removed',
            'rm ci.txt=>removed',""".replace('Q', Q)
s = s.replace(old_tail, new_tail)
io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('ok')
