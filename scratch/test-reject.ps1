$text = [System.IO.File]::ReadAllText('C:\Users\leo1l\Haze\repos\veridian-wt\lane01\target\ci\profile-default\boot-smoke.serial.log')
foreach ($m in [regex]::Matches($text, '(?im)^.*unhandled[^\r\n]*fault.*$')) {
    $line = $m.Value
    $a = ($line -match 'vector=6\b')
    $b = ($line -match 'fault_addr=0x0\b')
    $c = ($line -match 'unhandled fault park OK')
    $d = ($line -match 'unhandled-fault park gate: PASS')
    Write-Host ("LINE=" + $line.Trim())
    Write-Host ("  a=$a b=$b c=$c d=$d selftest=" + (($a -and $b) -or $c -or $d))
}
# also test the first scripted-shell reject
if ($text -match '(?i)receiver[- ]slot[^\r\n]*reused|\[FATAL\]') {
    Write-Host ("FIRST-REJECT MATCH: " + $Matches[0])
}
