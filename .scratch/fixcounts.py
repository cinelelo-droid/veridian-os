import io
p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8').read()
fixes = [
    ('&raw const *b": source and destination are the same\\r\\n" as *const u8,\n            40,',
     '&raw const *b": source and destination are the same\\r\\n" as *const u8,\n            39,'),
    ('&raw const *b": src+dst exceeds the 48-byte wire limit\\r\\n" as *const u8,\n            43,',
     '&raw const *b": src+dst exceeds the 48-byte wire limit\\r\\n" as *const u8,\n            42,'),
    ('&raw const *b"\' already exists\\r\\n" as *const u8,\n            17,',
     '&raw const *b"\' already exists\\r\\n" as *const u8,\n            18,'),
    ('&raw const *b": source exceeds the 2048-byte stage bound\\r\\n" as *const u8,\n            45,',
     '&raw const *b": source exceeds the 2048-byte stage bound\\r\\n" as *const u8,\n            44,'),
    ('&raw const *b": VRD1FS is a flat layout - no directories\\r\\n" as *const u8,\n        43,',
     '&raw const *b": VRD1FS is a flat layout - no directories\\r\\n" as *const u8,\n        44,'),
]
for old, new in fixes:
    n = s.count(old)
    assert n == 1, (old[:60], n)
    s = s.replace(old, new)
io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('fixed', len(fixes), 'counts')
