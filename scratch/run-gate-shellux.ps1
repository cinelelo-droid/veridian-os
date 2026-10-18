$ErrorActionPreference = 'Stop'
$bs=[char]8; $del=[char]127; $cu=[char]21; $cc=[char]3; $esc=[char]27
$steps=@(
  'help cat=>usage: cat',
  'help lsinit=>usage: ls',
  'help bogus=>no help for',
  "clear=>$esc[2J",
  "hep$($bs)lp=>Available commands:",
  "verr$($del)=>VeridianOS v0.1.0",
  "zzz$($cu)ver=>VeridianOS v0.1.0",
  "junk$($cc)=>^C",
  "zz$($bs)=>$bs $bs"
)
Set-Location 'C:\Users\leo1l\Haze\repos\veridian-wt\lane01'
& powershell -NoProfile -ExecutionPolicy Bypass -File tools\ci-boot-smoke.ps1 -Profile default -BuildMode debug -ScriptedShell -ExtraShellSteps ($steps -join ',')
exit $LASTEXITCODE
