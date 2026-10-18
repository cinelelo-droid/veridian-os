param([string]$Path)
$errs = $null; $tokens = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($Path, [ref]$tokens, [ref]$errs)
if ($errs.Count -eq 0) { 'OK' } else { $errs | ForEach-Object { "{0}: {1}" -f $_.Extent.StartLineNumber, $_.Message } }
