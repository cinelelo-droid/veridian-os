P = 'init/tests/exec-loader-host/src/shell_tests.rs'
d = open(P, 'rb').read().decode('utf-8').replace('\r\n', '\n')

# Locate the broken region: the second assert in esc_c0_passthrough
# through the line before the third assert.
start = d.find('    assert_eq!(\n        drive(b"\\x1b\\x0c[D"),')
end = d.find('    assert_eq!(\n        drive(b"\\x1b[3\\x7f~"),')
assert start != -1 and end != -1 and start < end, (start, end)

new_block = '''    assert_eq!(
        drive(b"\\x1b\\x0c[D"),
        // A C0 after a *lone* ESC: the ESC dies and the control
        // executes (ECMA-48) — the following '[D' is then literal
        // text, typed as two Inserts.
        vec![ShellEdit::Redraw, ShellEdit::Insert, ShellEdit::Insert]
    );
    assert_eq!(drive(b"\\x1b\\x17"), vec![ShellEdit::KillWordBack]);
'''
d = d[:start] + new_block + d[end:]
open(P, 'wb').write(d.replace('\n', '\r\n').encode('utf-8'))
print('fixed')
