from pathlib import Path
import datetime,hashlib,json,os,signal,time
scratch=Path('/workspace/scratch');run=scratch/'u60-delivery-tcg'
marker=b'[NOTES] visible bytes=0 cursor=0 dirty=no pending=no status=ready'
while True:
 raw=(run/'serial.raw.log').read_bytes()
 at=raw.find(marker)
 if at>=0:
  png=run/'workspace-final-light.png';assert png.exists()
  assert b'[SHELL] con_read ERR=' not in raw and b'[CONSOLE] transport refusal=' not in raw
  targets=[]
  for p in Path('/proc').iterdir():
   if not p.name.isdigit():continue
   try:args=(p/'cmdline').read_bytes().split(b'\0')
   except (FileNotFoundError,PermissionError):continue
   if b'tools/run-u53-tcg.py' in args and str(run).encode() in args:targets.append(int(p.name))
  assert len(targets)==1,targets
  receipt={'completed_prefix':'run-u59-tcg.exercise','intentionally_stopped':True,'source_pin':'66158315e3b18933a398f9dfb31d4c32a0fb35b3','marker':marker.decode(),'marker_offset':at,'prefix_sha256':hashlib.sha256(raw[:at+len(marker)]).hexdigest(),'final_workspace_png_sha256':hashlib.sha256(png.read_bytes()).hexdigest(),'reason':'U53-U59 returned before the unique Notes-entry handoff; final U60 documents execute separately at final source. Overall combined session remains BOUND and is not credited as a full U60 PASS.','signal':'SIGINT','pid':targets[0],'timestamp':datetime.datetime.now(datetime.timezone.utc).isoformat()}
  (scratch/'u60-carried-handoff.json').write_text(json.dumps(receipt,indent=2)+'\n')
  os.kill(targets[0],signal.SIGINT)
  print('U53-U59 prefix complete; stopped combined session at U60 handoff.',flush=True)
  break
 if (run/'session.json').exists():raise SystemExit('Combined session ended before the declared handoff; inspect result.')
 time.sleep(1)
