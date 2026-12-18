param(
    [string]$LegacyDir = (Join-Path $env:LOCALAPPDATA "ExtensionChange"),
    [string]$TargetDir = (Join-Path $env:LOCALAPPDATA "CstmRC")
)

$ErrorActionPreference = "Stop"

function Copy-MissingTree {
    param(
        [string]$Source,
        [string]$Target
    )
    if (-not (Test-Path -LiteralPath $Source)) { return }
    if (Test-Path -LiteralPath $Target) {
        Get-ChildItem -LiteralPath $Source -Force | ForEach-Object {
            $destination = Join-Path $Target $_.Name
            if ($_.PSIsContainer) {
                Copy-MissingTree -Source $_.FullName -Target $destination
            } elseif (-not (Test-Path -LiteralPath $destination)) {
                Copy-Item -LiteralPath $_.FullName -Destination $destination -Force
            }
        }
    } else {
        Copy-Item -LiteralPath $Source -Destination $Target -Recurse -Force
    }
}

if (-not (Test-Path -LiteralPath $LegacyDir)) { exit 0 }
if ($LegacyDir -eq $TargetDir) { exit 0 }

New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
foreach ($name in @("config.json", "plugins", "tools", "ffmpeg")) {
    $source = Join-Path $LegacyDir $name
    if (Test-Path -LiteralPath $source) {
        Copy-MissingTree -Source $source -Target (Join-Path $TargetDir $name)
    }
}

Remove-Item -LiteralPath $LegacyDir -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "旧バージョンの設定とプラグインを引き継ぎました: $TargetDir"
