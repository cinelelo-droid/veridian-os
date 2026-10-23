import re,os,sys,collections,json
root=sys.argv[1]
rows=[]
for dp,dn,fn in os.walk(root):
    for f in fn:
        if not f.endswith('.rs'): continue
        p=os.path.join(dp,f)
        src=open(p,encoding='utf-8',errors='replace').read()
        lex=len(re.findall(r'\bunsafe\b',src))
        # strip comments for code-level counts
        code=re.sub(r'/\*.*?\*/','',src,flags=re.S)
        code='\n'.join(re.sub(r'//.*','',l) for l in code.split('\n'))
        code=re.sub(r'"(?:\\.|[^"\\])*"','""',code)
        c=dict(path=os.path.relpath(p,root),lex=lex,
          code=len(re.findall(r'\bunsafe\b',code)),
          blocks=len(re.findall(r'\bunsafe\s*\{',code)),
          fns=len(re.findall(r'\bunsafe\s+(?:extern\s+"[^"]*"\s+)?fn\b',code)),
          impls=len(re.findall(r'\bunsafe\s+impl\b',code)),
          attrs=len(re.findall(r'#\[unsafe\(',code)),
          asm=len(re.findall(r'\b(?:asm|naked_asm|global_asm)!',code)),
          dead=len(re.findall(r'allow\(\s*dead_code',src)))
        rows.append(c)
rows.sort(key=lambda r:r['path'])
json.dump(rows,open(sys.argv[2],'w'),indent=1)
tot=collections.Counter()
for r in rows:
    for k in ('lex','code','blocks','fns','impls','attrs','asm','dead'): tot[k]+=r[k]
print('files',len(rows),dict(tot))
