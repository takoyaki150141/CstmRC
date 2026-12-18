$ErrorActionPreference = "Stop"

$ScriptUrl = "https://github.com/takoyaki150141/extension_change/releases/latest/download/install_online.ps1"
$BaseUrl = "https://github.com/takoyaki150141/extension_change/releases/latest/download"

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

$temp = Join-Path $env:TEMP ("ExtensionChange-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $temp | Out-Null

try {
    $cer = Join-Path $temp "ExtensionChange.cer"
    $appinstaller = Join-Path $temp "ExtensionChange.appinstaller"

    Write-Host "Downloading the certificate..."
    Invoke-WebRequest -Uri "$BaseUrl/ExtensionChange.cer" -OutFile $cer -UseBasicParsing

    Write-Host "Downloading the update manifest..."
    Invoke-WebRequest -Uri "$BaseUrl/ExtensionChange.appinstaller" -OutFile $appinstaller -UseBasicParsing

    Get-Process -Name "ExtensionChange" -ErrorAction SilentlyContinue |
        Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 500

    Write-Host "Trusting the certificate..."
    Import-Certificate -FilePath $cer -CertStoreLocation "Cert:\LocalMachine\TrustedPeople" | Out-Null

    Write-Host "Installing Extension Change..."
    $installed = $null
    try {
        Add-AppxPackage -Path $appinstaller -AppInstallerFile
        $installed = Get-AppxPackage -Name "ExtensionChange" -ErrorAction SilentlyContinue
    } catch {
        Write-Warning "App Installer could not install the package: $_"
    }

    if (-not $installed) {
        Write-Host "Downloading the package..."
        $msix = Join-Path $temp "ExtensionChange.msix"
        Invoke-WebRequest -Uri "$BaseUrl/ExtensionChange.msix" -OutFile $msix -UseBasicParsing
        Add-AppxPackage -Path $msix -ForceApplicationShutdown
        $installed = Get-AppxPackage -Name "ExtensionChange" -ErrorAction SilentlyContinue
    }

    if (-not $installed) {
        throw "Extension Change is not installed."
    }

    $shellDll = Join-Path $installed.InstallLocation "shell_ext.dll"
    if (Test-Path -LiteralPath $shellDll) {
        Write-Host "Registering the classic context menu..."
        $entries = @(
            @{
                Handler = "HKCU\Software\Classes\*\shellex\ContextMenuHandlers\ExtensionChange"
                Clsid = "{1f3d8c2a-9e4b-4b7a-8c2d-6e5f4a3b2c10}"
                Name = "Extension Change"
            },
            @{
                Handler = "HKCU\Software\Classes\*\shellex\ContextMenuHandlers\ExtensionChangeUpload"
                Clsid = "{7b1e4a2c-3d5f-4a6b-9c8d-1e2f3a4b5c6d}"
                Name = "Extension Change Upload"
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

    Write-Host ""
    Write-Host "Installation finished."
    Write-Host "Restart Explorer to see the context menu."
} finally {
    Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
}
