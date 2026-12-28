$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
$version = (Get-Content package.json -Raw -Encoding UTF8 | ConvertFrom-Json).version
$config = Get-Content src-tauri/tauri.conf.json -Raw -Encoding UTF8 | ConvertFrom-Json
if ($version -ne $config.version) { throw 'Package and Tauri versions differ.' }
& pnpm.cmd tauri build --no-bundle
if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }

Add-Type -AssemblyName System.IO.Compression.FileSystem
$folder = New-Item -ItemType Directory -Force -Path dist-portable
$archive = Join-Path $folder.FullName "pet3d-$version-win-x64.zip"
$temporary = Join-Path $folder.FullName ([guid]::NewGuid().ToString() + '.zip')
$zip = [IO.Compression.ZipFile]::Open($temporary, 'Create')
try {
    # WebView assets are embedded by Tauri. Never walk the user's portable directory.
    $exe = (Resolve-Path -LiteralPath 'src-tauri/target/release/pet3d.exe').Path
    [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $exe, $config.productName + '.exe')
    $guide = (Resolve-Path -LiteralPath 'scripts/portable.txt').Path
    [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $guide, 'README.txt')
    $assets = (Resolve-Path -LiteralPath 'src-tauri/assets').Path
    foreach ($file in Get-ChildItem -LiteralPath $assets -Recurse -File) {
        $name = 'assets/' + $file.FullName.Substring($assets.Length + 1).Replace([char]92, [char]47)
        if ($name -notmatch '^assets/(pets|live2d)/' -or $name -match '/data/|[.]db|[.]log|/settings[.]json') { throw "Unexpected resource: $name" }
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $file.FullName, $name)
    }
} finally {
    $zip.Dispose()
}
[IO.File]::Copy($temporary, $archive, $true)
Remove-Item -LiteralPath $temporary
$sha = [Security.Cryptography.SHA256]::Create()
$stream = [IO.File]::OpenRead($archive)
try {
    $digest = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '')
    Write-Output "$archive  SHA256 $digest"
} finally {
    $stream.Dispose()
    $sha.Dispose()
}
