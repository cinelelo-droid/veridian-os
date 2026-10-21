import io
p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8').read()
anchor = '/// Bounded-wait variant of `libveridian::syscalls::ipc_reply_recv` for\n/// the spawn service:'
assert s.count(anchor) == 1, ('anchor count', s.count(anchor))
new_fns = io.open('.scratch/svc_code.rs', encoding='utf-8').read()
# strip the duplicated tail of the anchor (the first two lines already
# present in svc_code.rs: the df-served print + SPAWN_REPLY_DATA + `}`)
head = '    print("[spawn-srv] vfs df served\\n");\n    SPAWN_REPLY_DATA | (w.pos as u64)\n}\n\n'
assert new_fns.startswith(head), 'scratch file head mismatch'
tail_marker = '\n/// Bounded-wait variant of `libveridian::syscalls::ipc_reply_recv` for\n'
assert new_fns.endswith(tail_marker.lstrip('\n')), 'scratch file tail mismatch'
insert = new_fns[:-len(tail_marker.lstrip('\n'))]
s2 = s.replace(anchor, insert + anchor)
assert s2 != s
io.open(p, 'w', encoding='utf-8', newline='').write(s2)
print('inserted', len(insert), 'chars')
