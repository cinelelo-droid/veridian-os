PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')

# Rebuild the corrupted line: file currently has literal TAB, LF, CR
# inside the byte literals.
BS = chr(92)
old = "        let ok = (0x20..0x7F).contains(&b) || b == b'" + chr(9) + "' || b == b'" + chr(10) + "' || b == b'" + chr(13) + "';"
new = "        let ok = (0x20..0x7F).contains(&b) || b == b'" + BS + "t' || b == b'" + BS + "n' || b == b'" + BS + "r';"

assert data.count(old) == 1, 'occurrences: %d' % data.count(old)
data = data.replace(old, new)
open(PATH, 'wb').write(data.encode('utf-8'))
print('H-fix ok')
