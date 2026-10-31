$qemu_args = "-File .\tools\run-qemu.ps1 -NoGraphic"
$proc = Start-Process -FilePath powershell.exe -ArgumentList $qemu_args -RedirectStandardOutput qemu_out.txt -NoNewWindow -PassThru
Start-Sleep -Seconds 12
Stop-Process -Id $proc.Id -Force