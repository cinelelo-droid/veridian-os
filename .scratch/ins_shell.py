import io
p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8').read()
anchor = '/// `help <topic>`: per-command detail. Aliases fold into their primary\n/// topic so `help lsinit` and `help ls` answer the same thing.'
assert s.count(anchor) == 1, ('anchor count', s.count(anchor))
code = io.open('.scratch/shell_cmd.rs', encoding='utf-8').read()
tail = '/// `help <topic>`: per-command detail. Aliases fold into their primary\n'
assert code.endswith(tail)
insert = code[:-len(tail)]
s2 = s.replace(anchor, insert + anchor)
assert s2 != s
io.open(p, 'w', encoding='utf-8', newline='').write(s2)
print('inserted', len(insert), 'chars')
