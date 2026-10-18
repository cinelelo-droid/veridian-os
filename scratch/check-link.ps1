foreach ($p in @('C:\Users\leo1l\Haze','C:\Users\leo1l\Haze\repos','C:\Users\leo1l\Haze\repos\veridian-wt','C:\Users\leo1l\Haze\repos\veridian-wt\lane01','C:\Users\leo1l\Haze\repos\veridian-wt\lane01\init','C:\Users\leo1l\Haze\repos\veridian-wt\lane01\init\src\main.rs')) {
  $i = Get-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue
  if ($i) { Write-Output ($p + '  LinkType=' + $i.LinkType + '  Target=' + $i.Target + '  Len=' + $i.Length) }
}
Write-Output ("pwd=" + (Get-Location).Path)
