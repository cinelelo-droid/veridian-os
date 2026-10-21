msgs = [
 '  cp <src> <dst>  Copy a file on the mounted volume\r\n',
 '  mv <src> <dst>  Rename a file (metadata only, no copy)\r\n',
 '  mkdir         (refuses: VRD1FS is flat - no directories)\r\n',
 '  cp - copy a file on the mounted volume\r\n  usage: cp <src> <dst>  (read+write via the vfs service; dst must not exist)\r\n',
 '  mv - rename a file on the mounted volume\r\n  usage: mv <src> <dst>  (metadata only; dst must not exist)\r\n',
 "  mkdir - refuses: VRD1FS is a flat layout, no directory node type\r\n  usage: mkdir  (file ops: 'help cp', 'help mv', 'help write')\r\n",
 ': source and destination are the same\r\n',
 ': src+dst exceeds the 48-byte wire limit\r\n',
 "' already exists\r\n",
 ': source exceeds the 2048-byte stage bound\r\n',
 ' <src> <dst>\r\n',
 ': VRD1FS is a flat layout - no directories\r\n',
]
for m in msgs:
    print(len(m.encode()), repr(m[:60]))
