$ErrorActionPreference = "Stop"

$ScriptUrl = "https://github.com/takoyaki150141/CstmRC/releases/latest/download/install_online.ps1"
$BaseUrl = "https://github.com/takoyaki150141/CstmRC/releases/latest/download"

function Test-Admin {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

if (-not (Test-Admin)) {
    $arguments = "-NoProfile -ExecutionPolicy Bypass -Command `"irm '$ScriptUrl' | iex`""
    $process = Start-Process "powershell.exe" -ArgumentList $arguments -Verb RunAs -Wait -PassThru
    if ($process.ExitCode -ne 0) {
        throw "Installation failed. Exit code: $($process.ExitCode)"
    }
    Write-Host ""
    Write-Host "Installation finished."
    return
}

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {
}

$temp = Join-Path $env:TEMP ("CstmRC-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $temp | Out-Null

try {
    $cer = Join-Path $temp "CstmRC.cer"
    $appinstaller = Join-Path $temp "CstmRC.appinstaller"

    Write-Host "Downloading the certificate..."
    Invoke-WebRequest -Uri "$BaseUrl/CstmRC.cer" -OutFile $cer -UseBasicParsing

    Write-Host "Downloading the update manifest..."
    Invoke-WebRequest -Uri "$BaseUrl/CstmRC.appinstaller" -OutFile $appinstaller -UseBasicParsing

    Get-Process -Name "CstmRC", "ExtensionChange" -ErrorAction SilentlyContinue |
        Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 500

    Write-Host "Trusting the certificate..."
    Import-Certificate -FilePath $cer -CertStoreLocation "Cert:\LocalMachine\TrustedPeople" | Out-Null

    foreach ($name in @("CstmRC", "ExtensionChange")) {
        Get-AppxPackage -Name $name -ErrorAction SilentlyContinue | ForEach-Object {
            Remove-AppxPackage -Package $_.PackageFullName
        }
    }

    Write-Host "Installing CstmRC..."
    $installed = $null
    try {
        Add-AppxPackage -Path $appinstaller -AppInstallerFile
        $installed = Get-AppxPackage -Name "CstmRC" -ErrorAction SilentlyContinue
    } catch {
        Write-Warning "App Installer could not install the package: $_"
    }

    if (-not $installed) {
        Write-Host "Downloading the package..."
        $msix = Join-Path $temp "CstmRC.msix"
        Invoke-WebRequest -Uri "$BaseUrl/CstmRC.msix" -OutFile $msix -UseBasicParsing
        Add-AppxPackage -Path $msix -ForceApplicationShutdown
        $installed = Get-AppxPackage -Name "CstmRC" -ErrorAction SilentlyContinue
    }

    if (-not $installed) {
        throw "CstmRC is not installed."
    }

    $shellDll = Join-Path $installed.InstallLocation "shell_ext.dll"
    if (Test-Path -LiteralPath $shellDll) {
        Write-Host "Registering the classic context menu..."
        $legacyEntries = @(
            @{
                Handler = "HKCU\Software\Classes\*\shellex\ContextMenuHandlers\ExtensionChange"
                Clsid = "{1f3d8c2a-9e4b-4b7a-8c2d-6e5f4a3b2c10}"
            },
            @{
                Handler = "HKCU\Software\Classes\*\shellex\ContextMenuHandlers\ExtensionChangeUpload"
                Clsid = "{7b1e4a2c-3d5f-4a6b-9c8d-1e2f3a4b5c6d}"
            }
        )
        foreach ($entry in $legacyEntries) {
            & reg.exe delete $entry.Handler /f 2>$null | Out-Null
            & reg.exe delete "HKCU\Software\Classes\CLSID\$($entry.Clsid)" /f 2>$null | Out-Null
        }
        $entries = @(
            @{
                Handler = "HKCU\Software\Classes\*\shellex\ContextMenuHandlers\CstmRC"
                Clsid = "{34765871-0a0b-436e-aac1-203015cd002c}"
                Name = "CstmRC"
            },
            @{
                Handler = "HKCU\Software\Classes\*\shellex\ContextMenuHandlers\CstmRCUpload"
                Clsid = "{aeb6f269-2728-4547-8edd-385be3445309}"
                Name = "CstmRC Upload"
            }
        )
        foreach ($entry in $entries) {
            $class = "HKCU\Software\Classes\CLSID\$($entry.Clsid)"
            $inproc = "$class\InprocServer32"
            & reg.exe add $entry.Handler /ve /d $entry.Clsid /f | Out-Null
            if ($LASTEXITCODE -ne 0) { throw "failed to register context menu: $($entry.Handler)" }
            & reg.exe add $class /ve /d $entry.Name /f | Out-Null
            if ($LASTEXITCODE -ne 0) { throw "failed to register COM class: $($entry.Clsid)" }
            & reg.exe add $inproc /ve /d $shellDll /f | Out-Null
            if ($LASTEXITCODE -ne 0) { throw "failed to register shell_ext.dll: $shellDll" }
            & reg.exe add $inproc /v ThreadingModel /d Apartment /f | Out-Null
            if ($LASTEXITCODE -ne 0) { throw "failed to set threading model" }
        }
    }

    Write-Host "Migrating settings and plugins..."
    $migrate = Join-Path $temp "migrate_data.ps1"
    try {
        Invoke-WebRequest -Uri "$BaseUrl/migrate_data.ps1" -OutFile $migrate -UseBasicParsing
        & $migrate
    } catch {
        Write-Warning "Could not migrate the previous data: $_"
    }

    Write-Host ""
    Write-Host "Installation finished."
    Write-Host "Restart Explorer to see the context menu."
} finally {
    Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
}
