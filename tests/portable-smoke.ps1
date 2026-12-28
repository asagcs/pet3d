param([switch]$CheckBackground)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
$config = Get-Content src-tauri/tauri.conf.json -Raw -Encoding UTF8 | ConvertFrom-Json
$exeName = $config.productName + '.exe'
if (Get-Process -Name @('pet3d','3D桌宠',$config.productName) -ErrorAction SilentlyContinue) {
    throw 'Close the running app before this isolated smoke test.'
}
$archive = (Resolve-Path -LiteralPath "dist-portable/desktop-pet-$($config.version)-win-x64.zip").Path
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead($archive)
try {
    foreach ($entry in $zip.Entries) {
        $name = $entry.FullName
        if ($name -in @($exeName, 'README.txt')) { continue }
        if ($name -notmatch '^assets/live2d/' -or $name -match '/data/|[.]db|[.]log|settings[.]json|[.][.]') {
            throw "Unexpected archive entry: $name"
        }
    }
    Write-Output "$($zip.Entries.Count) entries checked"
} finally {
    $zip.Dispose()
}
$dir = Join-Path (Resolve-Path 'src-tauri/target').Path ('smoke-' + [guid]::NewGuid().ToString())
[IO.Compression.ZipFile]::ExtractToDirectory($archive,$dir)
$exe = Join-Path $dir $exeName
$built = (Resolve-Path 'src-tauri/target/release/pet3d.exe').Path
$sha = [Security.Cryptography.SHA256]::Create()
try {
    $actual = [BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($exe)))
    $expected = [BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($built)))
    if ($actual -ne $expected) { throw 'Release executable differs from package.' }
} finally { $sha.Dispose() }

Add-Type -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class PetSmokeWindows {
    delegate bool Callback(IntPtr window, IntPtr arg);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback cb, IntPtr arg);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder title, int size);
    public static string[] Titles(uint process) {
        var titles = new List<string>();
        EnumWindows((w, arg) => {
            uint id;
            GetWindowThreadProcessId(w, out id);
            if (id == process && IsWindowVisible(w)) {
                var text = new StringBuilder(256);
                if(GetWindowText(w,text,256)>0 && !text.ToString().EndsWith("-siw")) titles.Add(text.ToString());
            }
            return true;
        },IntPtr.Zero);
        return titles.ToArray();
    }
}
"@
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $dir 'webview'
Write-Output "Test directory: $dir"
$first = Start-Process -FilePath $exe -WorkingDirectory $dir -WindowStyle Hidden -PassThru
try {
    for ($n = 0; $n -lt 30; $n++) {
        Start-Sleep -Milliseconds 500
        if ($first.HasExited) { throw 'Unexpected early exit.' }
        $titles = [PetSmokeWindows]::Titles($first.Id)
        if ($titles.Count -gt 0) { break }
    }
    Write-Output "First launch: $titles"
    if ($titles.Count -eq 0) { throw 'Pet did not become visible.' }
    foreach ($path in @('data/task.db','data/settings.json')) {
        if (!(Test-Path -LiteralPath (Join-Path $dir $path))) {throw "Missing $path"}
    }
    $second = Start-Process -FilePath $exe -WorkingDirectory $dir -WindowStyle Hidden -PassThru
    if (!$second.WaitForExit(8000)) { throw 'Second instance did not exit.' }
    Start-Sleep -Seconds 3
    $after = [PetSmokeWindows]::Titles($first.Id)
    Write-Output "Second launch: $after"
    if ($after.Count -le $titles.Count) { throw 'Panel did not open.' }
    if ($CheckBackground) {
        # Wait past the idle FPS change and two renderer watchdog windows.
        Start-Sleep -Seconds 36
        $current = [PetSmokeWindows]::Titles($first.Id)
        if ($current -notcontains $config.productName) { throw 'Pet hidden after switching focus.' }
        Write-Output "After idle: $current"
    }
    $log = Get-Content -LiteralPath (Join-Path $dir 'data/logs/app.log') -Encoding UTF8
    if ($CheckBackground -and ($log -match 'WARN')) { throw 'Unexpected warning during background test.' }
    if ($log -match 'ERROR') { throw 'Application logged an error.' }
    Write-Output 'Portable smoke test passed.'
} finally {
    if ($second -and !$second.HasExited) { Stop-Process -InputObject $second }
    if (!$first.HasExited) { Stop-Process -InputObject $first }
}
