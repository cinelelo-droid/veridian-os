import io
p = 'tools/ci-boot-smoke.ps1'
d = open(p, 'r', encoding='utf-8').read()
old = """                # ^K (0x0B) kill-to-end: LEFT x3 parks on the space
                # after 'AA', the kill drops ' BB', 'CC' appends.
                @{ Command = 'echo KK AA BB' + [char]27 + '[D' + [char]27 + '[D' + [char]27 + '[D' + [char]11 + 'CC'
                   Expected = "KK AA CC`n" },"""
new = """                # ^K (0x0B) kill-to-end: LEFT x3 parks ON the space
                # after 'AA' (cursor index 10 of 13), the kill drops the
                # whole ' BB' tail, 'CC' appends right after 'AA' ->
                # 'echo KK AACC'. A dropped ^K leaves 'KK AA BBCC'; a
                # ^U-style whole-line kill leaves 'CC'.
                @{ Command = 'echo KK AA BB' + [char]27 + '[D' + [char]27 + '[D' + [char]27 + '[D' + [char]11 + 'CC'
                   Expected = "KK AACC`n" },"""
assert d.count(old) == 1, d.count(old)
open(p, 'w', encoding='utf-8', newline='').write(d.replace(old, new))
print('patched')
