param(
    [switch]$Purge,
    [switch]$NoElevate
)

$ErrorActionPreference = "Stop"

function Test-Admin {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

if (-not (Test-Admin)) {
    if ($NoElevate) {
        throw "管理者権限で実行してください。"
    }
    $arguments = "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`""
    if ($Purge) { $arguments += " -Purge" }
    Start-Process "powershell.exe" -ArgumentList $arguments -Verb RunAs
    exit
}

$DataDir = Join-Path $env:LOCALAPPDATA "CstmRC"
$LegacyDataDir = Join-Path $env:LOCALAPPDATA "ExtensionChange"

Get-Process -Name "CstmRC", "ExtensionChange" -ErrorAction SilentlyContinue |
    Stop-Process -Force -ErrorAction SilentlyContinue

$packages = @()
foreach ($name in @("CstmRC", "ExtensionChange")) {
    $packages += @(Get-AppxPackage -Name $name -ErrorAction SilentlyContinue)
}
if ($packages.Count -gt 0) {
    foreach ($package in $packages) {
        Remove-AppxPackage -Package $package.PackageFullName
        Write-Host "パッケージの登録を解除しました: $($package.Name)"
    }
} else {
    Write-Host "パッケージは登録されていません。"
}

$registryEntries = @(
    @{
        Handler = "HKCU\Software\Classes\*\shellex\ContextMenuHandlers\CstmRC"
        Clsid = "{34765871-0a0b-436e-aac1-203015cd002c}"
    },
    @{
        Handler = "HKCU\Software\Classes\*\shellex\ContextMenuHandlers\CstmRCUpload"
        Clsid = "{aeb6f269-2728-4547-8edd-385be3445309}"
    },
    @{
        Handler = "HKCU\Software\Classes\*\shellex\ContextMenuHandlers\ExtensionChange"
        Clsid = "{1f3d8c2a-9e4b-4b7a-8c2d-6e5f4a3b2c10}"
    },
    @{
        Handler = "HKCU\Software\Classes\*\shellex\ContextMenuHandlers\ExtensionChangeUpload"
        Clsid = "{7b1e4a2c-3d5f-4a6b-9c8d-1e2f3a4b5c6d}"
    }
)
foreach ($entry in $registryEntries) {
    & reg.exe delete $entry.Handler /f 2>$null | Out-Null
    & reg.exe delete "HKCU\Software\Classes\CLSID\$($entry.Clsid)" /f 2>$null | Out-Null
}

if ($Purge) {
    foreach ($dir in @($DataDir, $LegacyDataDir)) {
        if (Test-Path -LiteralPath $dir) {
            Remove-Item -LiteralPath $dir -Recurse -Force
            Write-Host "設定とプラグインを削除しました: $dir"
        }
    }

    foreach ($subject in @("CN=CstmRC", "CN=ExtensionChange")) {
        Get-ChildItem "Cert:\LocalMachine\My" |
            Where-Object { $_.Subject -eq $subject } |
            Remove-Item -Force -ErrorAction SilentlyContinue
        Get-ChildItem "Cert:\LocalMachine\TrustedPeople" |
            Where-Object { $_.Subject -eq $subject } |
            Remove-Item -Force -ErrorAction SilentlyContinue
    }
    Write-Host "署名証明書を削除しました。"
}
