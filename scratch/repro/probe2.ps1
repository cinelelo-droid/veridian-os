$src = Get-Content -Raw 'tools\ci-boot-smoke.ps1'
# extract function bodies by name
foreach ($fn in 'Test-ShellPrompt','ConvertTo-ShellReplyView','Test-NoiseOnlyGap','Find-ShellResponseEnd') {
    if ($src -match "(?ms)function $fn \{(.*?)\n\}") {
        . ([scriptblock]::Create("function $fn {" + $Matches[1] + "`n}"))
    }
}
$fs = [System.IO.FileStream]::new('target\ci\boot-smoke.serial.log','Open','Read','ReadWrite')
$sr = [System.IO.StreamReader]::new($fs)
$text = $sr.ReadToEnd() -replace [char]0,''
$sr.Close()
$shellOffset = $text.IndexOf('veridian> [spawn-srv] request w0=1')
if ($shellOffset -lt 0) { $shellOffset = 17000 }
$reply = ConvertTo-ShellReplyView $text.Substring($shellOffset)
Write-Output ('reply len=' + $reply.Length)
Write-Output ('reply tail 300: ' + $reply.Substring([Math]::Max(0,$reply.Length-300)))
$end = Find-ShellResponseEnd $reply 'component spawned'
Write-Output ('responseEnd=' + $end)
if ($end -ge 0) { Write-Output ('promptOk=' + (Test-ShellPrompt $reply $end)) }
