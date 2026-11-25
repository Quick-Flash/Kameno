# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

param([switch]$Install, [switch]$Once, [string]$Distribution = 'Ubuntu')
$ErrorActionPreference = 'Stop'
$usbipd = Join-Path $env:ProgramFiles 'usbipd-win\usbipd.exe'
$homeDir = Join-Path $env:LOCALAPPDATA 'Supren'
$config = Join-Path $homeDir 'wsl-usb.json'
$installed = Join-Path $homeDir 'wsl-usb.ps1'

function Get-Devices {
    $state = & $usbipd state | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Could not read usbipd device state.' }
    $state.Devices
}

if ($Install) {
    $devices = @(Get-Devices)
    $ports = foreach ($pattern in 'USB\VID_1A86&PID_7522\*', 'USB\VID_303A&PID_4001\123456') {
        $matches = @($devices | Where-Object {
            $_.InstanceId -like $pattern -and $_.PersistedGuid
        })
        if ($matches.Count -ne 1) {
            throw "Expected one shared device matching $pattern. Plug in both CrowPanel ports and check usbipd list."
        }
        $matches[0].PersistedGuid
    }
    New-Item -ItemType Directory -Force -Path $homeDir | Out-Null
    Copy-Item -LiteralPath $PSCommandPath -Destination $installed -Force
    @{Distribution = $Distribution; Ports = @($ports)} |
        ConvertTo-Json | Set-Content -LiteralPath $config -Encoding UTF8
    $command = 'powershell.exe -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File "{0}"' -f $installed
    $runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    New-ItemProperty -Path $runKey -Name SuprenWslUsb -Value $command -PropertyType String -Force | Out-Null
    Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ('"{0}"' -f $installed)
    )
    Write-Output 'Installed Supren USB reconnect for this Windows login.'
    exit
}

$settings = Get-Content -LiteralPath $config -Raw | ConvertFrom-Json
$lock = [Threading.Mutex]::new($false, 'Local\SuprenWslUsb')
$acquired = $false
try {
    try { $acquired = $lock.WaitOne(0) } catch [Threading.AbandonedMutexException] { $acquired = $true }
    if (!$acquired) { exit }
    do {
        try {
            foreach ($device in Get-Devices) {
                if ($device.BusId -and !$device.ClientIPAddress -and $device.PersistedGuid -in $settings.Ports) {
                    & $usbipd attach --wsl $settings.Distribution --busid $device.BusId
                }
            }
        } catch {
            Write-Warning $_
        }
        if (!$Once) { Start-Sleep -Seconds 5 }
    } while (!$Once)
} finally {
    if ($acquired) { $lock.ReleaseMutex() }
    $lock.Dispose()
}
