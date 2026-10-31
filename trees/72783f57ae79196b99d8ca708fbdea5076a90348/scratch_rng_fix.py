path = 'init/src/main.rs'
raw = open(path, 'rb').read()
NL = b'\r\n'

# Fix glued lines from the previous patch.
g1 = b'        );    } else if raw_eq(topic_ptr, topic_len, &raw const *b"rand" as *const u8, 4) {'
r1 = b'        );' + NL + b'    } else if raw_eq(topic_ptr, topic_len, &raw const *b"rand" as *const u8, 4) {'
assert raw.count(g1) == 1
raw = raw.replace(g1, r1, 1)

g2 = b'        );        shell_write_str(' + NL + b'            shell_shmem,' + NL + b'            &raw const *b"  rand          Drain 32 bytes'
r2 = b'        );' + NL + b'        shell_write_str(' + NL + b'            shell_shmem,' + NL + b'            &raw const *b"  rand          Drain 32 bytes'
assert raw.count(g2) == 1
raw = raw.replace(g2, r2, 1)

g3 = b'        }    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"rand" as *const u8, 4) {'
r3 = b'        }' + NL + b'    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"rand" as *const u8, 4) {'
assert raw.count(g3) == 1
raw = raw.replace(g3, r3, 1)

# shell_rand sits flush against the next doc comment — add a blank line.
g4 = b'    shell_write_str(shell_shmem, &raw const *b"\\r\\n" as *const u8, 2);' + NL + b'}' + NL + b'/// Lane-01 TAB completion'
r4 = b'    shell_write_str(shell_shmem, &raw const *b"\\r\\n" as *const u8, 2);' + NL + b'}' + NL + NL + b'/// Lane-01 TAB completion'
assert raw.count(g4) == 1, raw.count(g4)
raw = raw.replace(g4, r4, 1)

open(path, 'wb').write(raw)
print("done")
