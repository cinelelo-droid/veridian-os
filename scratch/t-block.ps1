                            } else {
                                # Wedge-recovery nudge: if the shell
                                # step has been outstanding >= 8s (the
                                # serial log may still be "growing" — the
                                # registry/agent flood never stops — so
                                # measure time since send/last nudge,
                                # not byte growth), poke a blank line.
                                # Bounded per step, so a truly dead
                                # console still fails with BOOT_TIMEOUT.
                                if ($null -ne $serialQuietSince -and
                                    ((Get-Date) - $serialQuietSince).TotalSeconds -ge 8 -and
                                    $shellNudgeCount -lt 6) {
                                    $serialStream.Write([byte[]]@(10), 0, 1)
                                    [System.IO.File]::AppendAllText($commandsLog,
                                        ("{0:F3}s: <nudge LF #{1}>`r`n" -f $swBoot.Elapsed.TotalSeconds, ($shellNudgeCount + 1)))
                                    Write-Ci ("shell {0}/{1} pending >=8s — nudging console with blank LF" -f ($shellStep + 1),
                                        $shellSteps.Count) "DarkYellow"
                                    $serialQuietSince = Get-Date
                                    $shellNudgeCount++
                                }
                            }
