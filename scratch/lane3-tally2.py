import re
import sys
import collections

log = sys.argv[1] if len(sys.argv) > 1 else 'kernel/logs/lane3/r01a-host-windows-run-postlock.log'
lines = open(log, encoding='utf-8', errors='replace').read().split('\n')

summary = [l for l in lines if l.startswith('test result:')]
ok = sum(1 for l in lines if re.match(r'^test .* \.\.\. ok$', l))
failed = [re.match(r'^test (\S+) \.\.\. FAILED$', l).group(1)
          for l in lines if re.match(r'^test \S+ \.\.\. FAILED$', l)]
ignored = sum(1 for l in lines if re.match(r'^test .* \.\.\. ignored', l))

pat = re.compile(r"^thread '([^']+)'(?: \(\d+\))? panicked at ([^:]+:\d+:\d+):?$")
panics = collections.defaultdict(list)
for i, l in enumerate(lines):
    m = pat.match(l.strip())
    if not m:
        continue
    msg = []
    for j in range(i + 1, min(i + 6, len(lines))):
        s = lines[j].strip()
        if (not s or s.startswith('thread ') or s.startswith('test ')
                or s.startswith('note:') or s == 'stack backtrace:'):
            break
        msg.append(s)
    panics[m.group(1)].append((m.group(2), ' | '.join(msg)))

poison = [t for t in failed if t in panics and any('poison' in m.lower() for _, m in panics[t])]
root = [t for t in failed if t not in poison]
sites = collections.Counter()
for t in root:
    loc = panics.get(t, [('<none>', '')])[0][0]
    sites[loc] += 1

print('LOG  %s' % log)
print('  ok_lines=%d  failed=%d  ignored=%d  poison_cascades=%d  roots=%d'
      % (ok, len(failed), ignored, len(poison), len(root)))
print('  distinct root sites=%d  modules root-failing=%d'
      % (len(sites), len(set(t.rsplit('::', 1)[0] for t in root))))
if summary:
    print('  libtest: %s' % summary[-1].strip())
else:
    print('  libtest: NO SUMMARY LINE (run did not finish)')
if sites:
    print('  top root sites:')
    for loc, n in sites.most_common(8):
        print('    %4d  %s' % (n, loc))
