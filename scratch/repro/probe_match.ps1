$fs = [System.IO.FileStream]::new('target\ci\boot-smoke.serial.log','Open','Read','ReadWrite')
$sr = [System.IO.StreamReader]::new($fs)
$text = $sr.ReadToEnd() -replace [char]0,''
$sr.Close()
$off = $text.IndexOf('run hello')
$ci = $text.IndexOf('component spawned')
Write-Output ('len=' + $text.Length + ' echo-at=' + $off + ' expected-at=' + $ci)
Write-Output '--- context around echo ---'
Write-Output $text.Substring([Math]::Max(0,$off-250), 300)
