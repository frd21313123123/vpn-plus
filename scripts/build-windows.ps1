param([string]$Version)

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
if (!$Version) { $Version = (Get-Content 'src-tauri/tauri.conf.json' -Raw | ConvertFrom-Json).version }
if ($Version -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
    throw 'Expected a stable version such as 0.2.1.'
}

$scratchDir = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
$resources = (New-Item -ItemType Directory -Force 'src-tauri/resources').FullName
New-Item -ItemType Directory $scratchDir | Out-Null
try {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archives = @(
        @{ Url = 'https://github.com/SagerNet/sing-box/releases/download/v1.9.3/sing-box-1.9.3-windows-amd64.zip'
           File = 'sing-box-1.9.3-windows-amd64/sing-box.exe'; Name = 'sing-box.exe' }
        @{ Url = 'https://www.wintun.net/builds/wintun-0.14.1.zip'
           File = 'wintun/bin/amd64/wintun.dll'; Name = 'wintun.dll' }
    )
    foreach ($asset in $archives) {
        $dest = Join-Path $resources $asset.Name
        if (Test-Path -LiteralPath $dest -PathType Leaf) { continue }
        $zip = Join-Path $scratchDir ($asset.Name + '.zip')
        Invoke-WebRequest -UseBasicParsing -Uri $asset.Url -OutFile $zip
        [IO.Compression.ZipFile]::ExtractToDirectory($zip, $scratchDir)
        Copy-Item -LiteralPath (Join-Path $scratchDir $asset.File) -Destination $dest
    }

    & npm.cmd ci --registry=https://registry.npmjs.org --replace-registry-host=always
    if ($LASTEXITCODE) { throw 'npm ci failed.' }

    $config = Join-Path $scratchDir 'tauri.release.json'
    [IO.File]::WriteAllText($config, (@{ version = $Version } | ConvertTo-Json -Compress))
    & npm.cmd run tauri build -- --no-bundle --target x86_64-pc-windows-msvc --config $config -- --locked
    if ($LASTEXITCODE) { throw 'Tauri build failed.' }

    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'src-tauri/target' }
    $binary = Get-Item (Join-Path $target 'x86_64-pc-windows-msvc/release/tauri-app.exe')
    if ($binary.VersionInfo.ProductVersion -cne $Version -or $binary.VersionInfo.ProductName -cne 'vpn-plus') {
        throw 'The Windows executable does not identify itself as the requested VPN Plus version.'
    }
    Copy-Item -LiteralPath $binary.FullName -Destination 'vpn-plus.exe' -Force
    Write-Output "VPN Plus $Version for Windows x64 is ready: vpn-plus.exe"
} finally {
    Remove-Item -LiteralPath $scratchDir -Recurse -Force
}
