import io
p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8').read()
old = '''    // The chunk stride zero-pads the tail — the full buffer is the
    // splice target (want+48 can exceed it otherwise);  clips
    // the real bytes below, exactly like spawn_op_vfs_read.'''
assert s.count(old) == 1, s.count(old)
new = '''    // The chunk stride zero-pads the tail — the full buffer is the
    // splice target (want+48 can exceed it otherwise); `want` clips
    // the real bytes below, exactly like spawn_op_vfs_read.'''
io.open(p, 'w', encoding='utf-8', newline='').write(s.replace(old, new))
print('ok')
