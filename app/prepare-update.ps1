#Requires -Version 7.0
<#
  Prepare local attachments for one release. No GitHub credentials, network
  publication, tag creation or installation. Sign the manifest, not Windows PE.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string]$ReleaseNotes,
    [string]$SourceZip
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$tauri = Join-Path $PSScriptRoot 'src-tauri'
$meta = Get-Content -LiteralPath (Join-Path $tauri 'tauri.conf.json') -Raw -Encoding utf8 | ConvertFrom-Json
$version = [string]$meta.version
$exe = Get-Item -LiteralPath $Executable
if ($version -notmatch '^\d+\.\d+\.\d+$' -or $exe.Name -cne 'ctw-app.exe' -or
    $exe.VersionInfo.ProductVersion -ne $version -or $exe.VersionInfo.ProductName -ne $meta.productName) {
    throw '程序文件名、产品或版本号不符合当前源码。'
}
if (!$ReleaseNotes) { $ReleaseNotes = Join-Path $PSScriptRoot "../docs/CHANGELOG-v$version.md" }
$notes = Get-Content -LiteralPath $ReleaseNotes -Raw -Encoding utf8
if (!$notes.Trim() -or $notes -match '!\[|<img\b') { throw '发布摘要需要使用纯文字，不包含图片。' }
if ($SourceZip) {
    $archive = Get-Item -LiteralPath $SourceZip
    if ($archive.Extension -ne '.zip') { throw '源码包应为 ZIP 文件。' }
}
if (Test-Path -LiteralPath $OutputDirectory) { throw '为避免覆盖已有附件，请选一个新目录。' }
$keyPath = Join-Path $tauri 'src/updates/official-key.hex'
$key = (Get-Content -LiteralPath $keyPath -Raw -Encoding ascii).Trim()
if ($key -cnotmatch '^[0-9a-f]{64}$' -or ![Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe.FullName)).Contains($key)) {
    throw '当前程序未内置对应的更新验证公钥，请重新构建。'
}

$destination = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$primary = Join-Path $destination 'ctw-app.exe'
$compat = Join-Path $destination 'CraftWorldModifier.exe'
Copy-Item -LiteralPath $exe.FullName -Destination $primary
Copy-Item -LiteralPath $primary -Destination $compat
if ((Get-FileHash -LiteralPath $primary -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath $compat -Algorithm SHA256).Hash) {
    throw '旧版兼容附件与新版程序不一致。'
}
$manifestPath = Join-Path $tauri 'Cargo.toml'
& cargo run --locked --manifest-path $manifestPath --example update_release -- sign $destination
if ($LASTEXITCODE -ne 0) { throw '签名失败，当前目录的附件不完整。' }
$manifest = Get-Content -LiteralPath (Join-Path $destination 'ctw-app.manifest.json') -Raw -Encoding utf8 | ConvertFrom-Json
if ($manifest.version -ne $version -or $manifest.sha256 -ne (Get-FileHash -LiteralPath $primary).Hash -or
    $manifest.bytes -ne (Get-Item -LiteralPath $primary).Length -or
    (Get-Item -LiteralPath (Join-Path $destination 'ctw-app.manifest.sig')).Length -ne 64) {
    throw '更新清单与程序不一致。'
}
$notesName = "Release-Notes-v$version.md"
[IO.File]::WriteAllText((Join-Path $destination $notesName),$notes,[Text.UTF8Encoding]::new($false))
$names = @('ctw-app.exe','CraftWorldModifier.exe','ctw-app.manifest.json','ctw-app.manifest.sig',$notesName)
$guideName = "Quick-Start-v$version.txt"
$guide = Join-Path $PSScriptRoot "../docs/$guideName"
if (Test-Path -LiteralPath $guide -PathType Leaf) {
    Copy-Item -LiteralPath $guide -Destination (Join-Path $destination $guideName)
    $names += $guideName
}
if ($SourceZip) {
    $zipName = "CraftWorldToolbox-$version-source.zip"
    Copy-Item -LiteralPath $archive.FullName -Destination (Join-Path $destination $zipName)
    $names += $zipName
}
$rows = foreach ($name in $names) {
    $file = Join-Path $destination $name
    $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $name"
}
[IO.File]::WriteAllLines((Join-Path $destination 'SHA256SUMS.txt'), [string[]]$rows, [Text.UTF8Encoding]::new($false))
Write-Host "已在本地准备 v$version 附件，未上传。$destination"
