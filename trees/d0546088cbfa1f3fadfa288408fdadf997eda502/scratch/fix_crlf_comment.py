p = 'init/src/main.rs'
b = open(p, 'rb').read()
old = b"interleaved between '\x0d' and '\x0a' would"
new = b"interleaved between '\\r' and '\\n' would"
assert b.count(old) == 1, b.count(old)
with open(p, 'wb') as f:
    f.write(b.replace(old, new))
b2 = open(p, 'rb').read()
assert new in b2 and old not in b2
print('patched ok')
