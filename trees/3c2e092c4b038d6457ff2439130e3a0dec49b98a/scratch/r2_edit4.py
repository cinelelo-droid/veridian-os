P = 'init/src/main.rs'
d = open(P, 'rb').read().decode('utf-8').replace('\r\n', '\n')
orig = d

# Build old/new with explicit escapes — the Rust source holds the
# two-character text \r\n inside its string literals.
BS = chr(92)
old = (
    '        shell_write_str(\n'
    '            shell_shmem,\n'
    '            &raw const *b"  keys: ^C/^U kill, BS/DEL erase, arrows move, up/down hist, TAB' + BS + 'r' + BS + 'n" as *const u8,\n'
    '            66,\n'
    '        );'
)
l1 = '  keys: ^A/^E home/end, ^B/^F left/right, ^D del, up/down/^P/^N hist,'
l2 = '        TAB complete, ^L redraw, ^C abort, ^U/^K/^W kill, BS/DEL erase, ^Y yank'
new = (
    '        shell_write_str(\n'
    '            shell_shmem,\n'
    f'            &raw const *b"{l1}' + BS + 'r' + BS + f'n" as *const u8,\n'
    f'            {len(l1) + 2},\n'
    '        );\n'
    '        shell_write_str(\n'
    '            shell_shmem,\n'
    f'            &raw const *b"{l2}' + BS + 'r' + BS + f'n" as *const u8,\n'
    f'            {len(l2) + 2},\n'
    '        );'
)
assert d.count(old) == 1, d.count(old)
d = d.replace(old, new)
open(P, 'wb').write(d.replace('\n', '\r\n').encode('utf-8'))
print('help keys line updated')
