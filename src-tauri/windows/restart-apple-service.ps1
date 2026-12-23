# Restarts Apple's service for iPhones. Exit codes: 0 running again, 3 not
# installed, 4 did not start, 5 permission refused. See apple.rs.
$name = 'Apple Mobile Device Service'
if (-not (Get-Service $name -ErrorAction SilentlyContinue)) {
    # Apple Devices from the Microsoft Store has a program instead of a service
    $app = Get-StartApps | Where-Object { $_.Name -in 'Apple Devices', 'iTunes' } | Select-Object -First 1
    if (-not $app) { exit 3 }
    Get-Process AppleMobileDeviceProcess -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Process "shell:AppsFolder\$($app.AppID)"
    exit 0
}
$inner = @'
$name = 'Apple Mobile Device Service'
Stop-Service $name -Force -NoWait -ErrorAction SilentlyContinue
for ($i = 0; $i -lt 20 -and (Get-Service $name).Status -ne 'Stopped'; $i++) { Start-Sleep -Milliseconds 500 }
if ((Get-Service $name).Status -ne 'Stopped') {
    Get-Process AppleMobileDeviceService -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep 1
}
Start-Service $name -ErrorAction SilentlyContinue
for ($i = 0; $i -lt 30 -and (Get-Service $name).Status -ne 'Running'; $i++) { Start-Sleep -Milliseconds 500 }
if ((Get-Service $name).Status -eq 'Running') { exit 0 } else { exit 4 }
'@
$code = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($inner))
try {
    $p = Start-Process powershell.exe -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '-NoProfile', '-NonInteractive', '-EncodedCommand', $code -ErrorAction Stop
} catch { exit 5 }
exit $p.ExitCode
