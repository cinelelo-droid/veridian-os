import io
p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8').read()
fixes = [
    # help table rows
    ('&raw const *b"  cp <src> <dst>  Copy a file on the mounted volume\\r\\n"\n                as *const u8,\n            52,',
     '&raw const *b"  cp <src> <dst>  Copy a file on the mounted volume\\r\\n"\n                as *const u8,\n            53,'),
    ('&raw const *b"  mv <src> <dst>  Rename a file (metadata only, no copy)\\r\\n"\n                as *const u8,\n            60,',
     '&raw const *b"  mv <src> <dst>  Rename a file (metadata only, no copy)\\r\\n"\n                as *const u8,\n            58,'),
    # help topics
    ('&raw const *b"  cp - copy a file on the mounted volume\\r\\n  usage: cp <src> <dst>  (read+write via the vfs service; dst must not exist)\\r\\n"\n                as *const u8,\n            114,',
     '&raw const *b"  cp - copy a file on the mounted volume\\r\\n  usage: cp <src> <dst>  (read+write via the vfs service; dst must not exist)\\r\\n"\n                as *const u8,\n            121,'),
    ('&raw const *b"  mv - rename a file on the mounted volume\\r\\n  usage: mv <src> <dst>  (metadata only; dst must not exist)\\r\\n"\n                as *const u8,\n            105,',
     '&raw const *b"  mv - rename a file on the mounted volume\\r\\n  usage: mv <src> <dst>  (metadata only; dst must not exist)\\r\\n"\n                as *const u8,\n            106,'),
    ('&raw const *b"  mkdir - refuses: VRD1FS is a flat layout, no directory node type\\r\\n  usage: mkdir  (file ops: \'help cp\', \'help mv\', \'help write\')\\r\\n"\n                as *const u8,\n            141,',
     '&raw const *b"  mkdir - refuses: VRD1FS is a flat layout, no directory node type\\r\\n  usage: mkdir  (file ops: \'help cp\', \'help mv\', \'help write\')\\r\\n"\n                as *const u8,\n            132,'),
]
for old, new in fixes:
    n = s.count(old)
    assert n == 1, (old[:70], n)
    s = s.replace(old, new)
io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('fixed', len(fixes), 'help-string counts')
