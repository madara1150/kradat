Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
Add-Type 'using System;using System.Runtime.InteropServices;public class M{[DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);[DllImport("user32.dll")]public static extern void mouse_event(uint f,uint x,uint y,uint d,UIntPtr e);[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();[DllImport("user32.dll")]public static extern bool SystemParametersInfo(uint a,uint b,IntPtr c,uint d);public static void Click(int x,int y){SetCursorPos(x,y);System.Threading.Thread.Sleep(120);mouse_event(2,0,0,0,UIntPtr.Zero);mouse_event(4,0,0,0,UIntPtr.Zero);}}'
[void][M]::SetProcessDPIAware(); [void][M]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 0)
$out = 'C:\out'; function Log($t) { "$(Get-Date -f HH:mm:ss.f) $t" | Out-File -Append -Encoding utf8 "$out\log.txt" }
function Check($n, $ok) { Log "$(if ($ok) { 'PASS' } else { 'FAIL' }) $n" }
$A = [Windows.Automation.AutomationElement]; $P = [Windows.Automation.PropertyCondition]
function Win($p) { for ($i = 0; $i -lt 100; $i++) { $p.Refresh(); if ($p.MainWindowHandle -ne 0) { return $A::FromHandle($p.MainWindowHandle) }; Start-Sleep -m 100 }; Log "no window"; $null }
function El($w, $id) { $w.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition($A::AutomationIdProperty, $id))) }
function Hit($w, $id) { $e = El $w $id; if (!$e) { Log "FAIL no $id"; return }; $r = $e.Current.BoundingRectangle; [M]::Click([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)) }
function Txt($w, $id) { $e = El $w $id; if ($e) { $e.Current.Name } }
function Shot($n, $w) { if ($w) { $r = $w.Current.BoundingRectangle; $x = [int]$r.X - 24; $y = [int]$r.Y - 24; $cw = [int]$r.Width + 48; $ch = [int]$r.Height + 48 } else { $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $x = 0; $y = 0; $cw = $s.Width; $ch = $s.Height }
  $b = New-Object Drawing.Bitmap $cw, $ch; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x, $y, 0, 0, $b.Size); $b.Save("$out\$n.png"); $g.Dispose(); $b.Dispose() }
function Until($s, $f) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt $s) { if (& $f) { return $true }; Start-Sleep -m 100 }; $false }
function Get-Http($path, $hostName = '127.0.0.1:4817') { try { $c = New-Object Net.Sockets.TcpClient '127.0.0.1', 4817; $c.ReceiveTimeout = 4000; $s = $c.GetStream(); $b = [Text.Encoding]::ASCII.GetBytes("GET $path HTTP/1.1`r`nHost: $hostName`r`n`r`n"); $s.Write($b, 0, $b.Length); $r = New-Object IO.StreamReader $s; $x = $r.ReadToEnd(); $c.Close(); $x } catch { "ERR $_" } }
$dir = "$env:LOCALAPPDATA\Programs\Kradat"; $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Kradat'
$sm = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\กระดาษ.lnk"; $dk = "$([Environment]::GetFolderPath('Desktop'))\กระดาษ.lnk"
try {
  Start-Sleep 3
  Log "OS $([Environment]::OSVersion.Version) scale $([Windows.Forms.Screen]::PrimaryScreen.Bounds)"
  Copy-Item C:\in\KradatSetup.exe C:\Users\Public\KradatSetup.exe; $setup = 'C:\Users\Public\KradatSetup.exe'
  # 1 install with clicks
  $p = Start-Process $setup -PassThru; $w = Win $p; Start-Sleep 1; Log "title: $(Txt $w 'Head') | $(Txt $w 'Where')"; Shot '1-welcome' $w
  Hit $w 'Go'; Start-Sleep -m 350; Shot '2-early' $w; Log "pct $(Txt $w 'Pct')"; Start-Sleep -m 350; Shot '3-late' $w; Log "pct $(Txt $w 'Pct')"
  Check 'install finishes' (Until 30 { (El $w 'Go').Current.Name -eq 'เปิดกระดาษ' }); Start-Sleep -m 60; Shot '4-fold' $w; Start-Sleep 1; Shot '5-done' $w
  Check 'files' ((Test-Path "$dir\Kradat.exe") -and (Test-Path "$dir\app\pkg\kradat_core_bg.wasm") -and !(Test-Path "$dir\~new"))
  Check 'start menu link' (Test-Path $sm); Check 'desktop link' (Test-Path $dk)
  Log "registry: $((Get-ItemProperty $key | Select-Object DisplayName, DisplayVersion, EstimatedSize, UninstallString) -join '')"
  # 2 open the app from the last page
  Hit $w 'Go'; Check 'app server answers' (Until 15 { (Get-Http '/manifest.webmanifest') -match '"kradat"' })
  Check 'setup window closed' (Until 5 { $p.HasExited })
  Check 'outside file refused' ((Get-Http '/../Kradat.exe') -match '^HTTP/1.1 404'); Check 'encoded path refused' ((Get-Http '/%2e%2e%5cinstalled.txt') -match '404'); Check 'other host refused' ((Get-Http '/' 'evil.example') -match '403')
  Check 'wasm complete' ((Get-Http '/pkg/kradat_core_bg.wasm') -match 'Content-Type: application/wasm')
  Start-Sleep 7; Shot '6-app'
  # 3 the link from the desktop opens a second window without a second server
  Start-Process $dk; Start-Sleep 4; Check 'one server only' (@(Get-Process Kradat -EA 0).Count -eq 1)
  Stop-Process -Name Kradat; Start-Sleep 1; Check 'port is free while the app window is open' (!(Get-NetTCPConnection -LocalPort 4817 -State Listen -EA 0)); Start-Process $dk; Check 'opens again' (Until 8 { (Get-Http '/') -match '200 OK' }); Start-Sleep 2
  # 4 update while it runs, without desktop link
  $old = (Get-Process Kradat).Id
  $p = Start-Process $setup -PassThru; $w = Win $p; Start-Sleep 1; Check 'offers update' ((Txt $w 'Head') -eq 'อัปเดตกระดาษ'); Hit $w 'Desk'; Start-Sleep -m 300; Shot '7-update' $w
  Hit $w 'Go'; Check 'update finishes' (Until 30 { (El $w 'Go').Current.Name -eq 'เปิดกระดาษ' }); Check 'old server stopped' (!(Get-Process -Id $old -EA 0)); Check 'desktop link gone' (!(Test-Path $dk)); Start-Sleep 1; Hit $w 'No'; [void](Until 5 { $p.HasExited })
  # 5 uninstall from the registry command; my own file must stay
  'mine' | Out-File "$dir\my-notes.txt"; Start-Process "$dir\Kradat.exe" -ArgumentList '--serve'; Start-Sleep 2
  $p = Start-Process ((Get-ItemProperty $key).UninstallString.Trim('"')) -PassThru; $w = Win $p; Start-Sleep 1; Shot '8-uninstall' $w
  Hit $w 'Go'; Start-Sleep -m 900; Shot '9-removing' $w; Check 'uninstall finishes' (Until 30 { (Txt $w 'Head') -eq 'ถอนออกแล้ว' }); Start-Sleep 1; Shot '10-removed' $w; Hit $w 'Go'
  Log "left: $((Get-ChildItem $dir -Recurse -Name) -join ', ')"
  Check 'only my file stays' (@(Get-ChildItem $dir -Recurse).Count -eq 1); Check 'links and registry gone' (!(Test-Path $sm) -and !(Test-Path $key)); Check 'server gone' (!(Get-Process Kradat -EA 0))
  # 6 silent, other folder with Thai letters
  $t = 'C:\ทดสอบ\Kradat'; $p = Start-Process $setup -ArgumentList '/S', "/D=$t" -PassThru -Wait; Check 'silent install' ($p.ExitCode -eq 0 -and (Test-Path "$t\Kradat.exe"))
  Start-Process "$t\Kradat.exe" -ArgumentList '--serve'; Check 'runs from a Thai folder' (Until 8 { (Get-Http '/') -match '200 OK' })
  $p = Start-Process "$t\Uninstall.exe" -ArgumentList '/S' -PassThru -Wait; Check 'silent uninstall' ($p.ExitCode -eq 0 -and !(Test-Path $t))
  # 7 a folder that does not exist, and the dark theme
  Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' AppsUseLightTheme 0
  $p = Start-Process $setup -ArgumentList '/D=Q:\Kradat' -PassThru; $w = Win $p; Start-Sleep 1; Shot '11-dark' $w; Hit $w 'Go'; Check 'error page' (Until 10 { (Txt $w 'Head') -eq 'ติดตั้งไม่สำเร็จ' }); Start-Sleep 1; Shot '12-error' $w; Log "error: $(Txt $w 'Text')"; Hit $w 'No'
} catch { Log "SCRIPT ERROR $_ $($_.InvocationInfo.PositionMessage)" }
Get-WinEvent -FilterHashtable @{LogName='Application'; Level=2} -MaxEvents 5 -EA 0 | ForEach-Object { Log "event: $($_.Message.Substring(0, [Math]::Min(600, $_.Message.Length)))" }
Log 'END'
