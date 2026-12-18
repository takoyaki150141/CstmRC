param(
    [Parameter(Mandatory = $true)]
    [string]$DllPath
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $DllPath)) {
    throw "shell_ext.dll not found: $DllPath"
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

foreach ($entry in $entries) {
    $class = "HKCU\Software\Classes\CLSID\$($entry.Clsid)"
    $inproc = "$class\InprocServer32"

    & reg.exe add $entry.Handler /ve /d $entry.Clsid /f | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "failed to register context menu: $($entry.Handler)" }

    & reg.exe add $class /ve /d $entry.Name /f | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "failed to register COM class: $($entry.Clsid)" }

    & reg.exe add $inproc /ve /d $DllPath /f | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "failed to register shell_ext.dll: $DllPath" }

    & reg.exe add $inproc /v ThreadingModel /d Apartment /f | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "failed to set threading model" }
}
