param(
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
    $process = Start-Process "powershell.exe" -ArgumentList $arguments -Verb RunAs -Wait -PassThru
    exit $process.ExitCode
}

$msix = Join-Path $PSScriptRoot "CstmRC.msix"
$cer = Join-Path $PSScriptRoot "CstmRC.cer"
$appinstaller = Join-Path $PSScriptRoot "CstmRC.appinstaller"

if (-not (Test-Path -LiteralPath $msix)) {
    throw "CstmRC.msix が見つかりません: $msix"
}
if (-not (Test-Path -LiteralPath $cer)) {
    throw "CstmRC.cer が見つかりません: $cer"
}

Get-Process -Name "CstmRC", "ExtensionChange" -ErrorAction SilentlyContinue |
    Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 500

Import-Certificate -FilePath $cer -CertStoreLocation "Cert:\LocalMachine\TrustedPeople" |
    Out-Null

foreach ($name in @("CstmRC", "ExtensionChange")) {
    Get-AppxPackage -Name $name -ErrorAction SilentlyContinue | ForEach-Object {
        Remove-AppxPackage -Package $_.PackageFullName
    }
}

if (Test-Path -LiteralPath $appinstaller) {
    try {
        Add-AppxPackage -Path $appinstaller -AppInstallerFile
    } catch {
        Write-Warning "App Installer でのインストールに失敗しました。直接インストールします: $_"
        Add-AppxPackage -Path $msix -ForceApplicationShutdown
    }
} else {
    Add-AppxPackage -Path $msix -ForceApplicationShutdown
}

$installed = Get-AppxPackage -Name "CstmRC" -ErrorAction SilentlyContinue
if ($installed) {
    $shellDll = Join-Path $installed.InstallLocation "shell_ext.dll"
    if (Test-Path -LiteralPath $shellDll) {
        try {
            & (Join-Path $PSScriptRoot "register_classic.ps1") -DllPath $shellDll
        } catch {
            Write-Warning "クラシック右クリックメニューを登録できませんでした: $_"
        }
    }
}

# 旧バージョン (ExtensionChange) の設定とプラグインを CstmRC へ引き継ぐ。
$migrate = Join-Path $PSScriptRoot "migrate_data.ps1"
if (Test-Path -LiteralPath $migrate) {
    & $migrate
} else {
    Write-Warning "migrate_data.ps1 が見つかりません: $migrate"
}

# 同梱の user-plugins をユーザー用プラグインフォルダへ入れる。
# ここに置いたプラグインは MSIX の更新では消えない。
$userPluginSource = Join-Path $PSScriptRoot "user-plugins"
if (Test-Path -LiteralPath $userPluginSource) {
    $userPluginRoot = Join-Path $env:LOCALAPPDATA "CstmRC\plugins"
    New-Item -ItemType Directory -Force -Path $userPluginRoot | Out-Null
    Get-ChildItem -LiteralPath $userPluginSource -Directory | ForEach-Object {
        $source = $_.FullName
        $target = Join-Path $userPluginRoot $_.Name
        New-Item -ItemType Directory -Force -Path $target | Out-Null
        Get-ChildItem -LiteralPath $source -File | ForEach-Object {
            $destination = Join-Path $target $_.Name
            if (-not ($_.Name -eq "config.json" -and (Test-Path -LiteralPath $destination))) {
                Copy-Item -LiteralPath $_.FullName -Destination $destination -Force
            }
        }
        $targetConfig = Join-Path $target "config.json"
        $exampleConfig = Join-Path $source "config.example.json"
        if (-not (Test-Path -LiteralPath $targetConfig) -and (Test-Path -LiteralPath $exampleConfig)) {
            Copy-Item -LiteralPath $exampleConfig -Destination $targetConfig -Force
        }
    }
}

Write-Host ""
Write-Host "インストール完了。"
Write-Host "エクスプローラーを再起動すると、右クリックメニューが反映されます。"
