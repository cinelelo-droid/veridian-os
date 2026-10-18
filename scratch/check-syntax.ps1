$path = Join-Path $PSScriptRoot '..\tools\ci-boot-smoke.ps1'
$errs = $null
$tokens = $null
[void][System.Management.Automation.Language.Parser]::ParseFile(
    $path, [ref]$tokens, [ref]$errs)
if ($errs.Count -eq 0) {
    'PARSE-OK'
} else {
    $errs | ForEach-Object { "{0}: {1}" -f $_.Extent.StartLineNumber, $_.Message }
}
$bytes = [System.IO.File]::ReadAllBytes($path)
$shown = 0
for ($i = 0; $i -lt $bytes.Length -and $shown -lt 15; $i++) {
    if ($bytes[$i] -gt 127) {
        $line = ([System.IO.File]::ReadAllText($path).Substring(0, $i) -split "`n").Count
        Write-Host ("nonascii byte 0x{0:X2} near line {1}" -f $bytes[$i], $line)
        $shown++
    }
}
