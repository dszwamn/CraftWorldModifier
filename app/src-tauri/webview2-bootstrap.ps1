# Build-time only. The shipped application never invokes PowerShell.
# The optional source is intended for offline builds on Windows.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$source = $env:CTW_WEBVIEW2_BOOTSTRAPPER
$outFile = Join-Path $env:OUT_DIR 'MicrosoftEdgeWebview2Setup.exe'
$uri = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703'

function Read-VerifiedWebViewBootstrapper([string]$Path) {
    $item = Get-Item -LiteralPath $Path -ErrorAction Stop
    if ($item.PSIsContainer -or $item.Length -lt 65536 -or $item.Length -gt 8388608) {
        throw 'Unexpected WebView2 bootstrapper size.'
    }
    $file = [IO.File]::Open($item.FullName, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        $signature = Get-AuthenticodeSignature -LiteralPath $item.FullName
        if ($signature.Status -ne 'Valid' -or
            $signature.SignerCertificate.GetNameInfo([Security.Cryptography.X509Certificates.X509NameType]::SimpleName, $false) -ne 'Microsoft Corporation' -or
            $signature.SignerCertificate.Subject -notmatch '(?:^|, )O=Microsoft Corporation(?:,|$)') {
            throw 'Expected a valid Microsoft Corporation Authenticode signature.'
        }
        # Edge Update is also used for other products. Check the installer tag.
        $bytes = [IO.File]::ReadAllBytes($item.FullName)
        $tag = 'appguid={F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}&appname=Microsoft%20Edge%20Webview2%20Runtime&'
        $valid = $false
        foreach ($offset in @(0,1)) {
            $text = [Text.Encoding]::Unicode.GetString($bytes, $offset, $bytes.Length - $offset)
            if ($text.IndexOf($tag, [StringComparison]::OrdinalIgnoreCase) -ge 0) { $valid = $true; break }
        }
        if (!$valid) { throw 'The Microsoft installer is not tagged for the WebView2 Runtime.' }
        return ,$bytes
    } finally {
        $file.Dispose()
    }
}

if ($source) {
    $bytes = Read-VerifiedWebViewBootstrapper $source
} elseif (Test-Path -LiteralPath $outFile -PathType Leaf) {
    $null = Read-VerifiedWebViewBootstrapper $outFile
    return
} else {
    if ($env:CARGO_NET_OFFLINE -eq 'true') {
        throw 'Offline build: set CTW_WEBVIEW2_BOOTSTRAPPER to the signed MicrosoftEdgeWebview2Setup.exe.'
    }
    $tmp = Join-Path $env:OUT_DIR ('webview2-' + [guid]::NewGuid().ToString('N') + '.exe')
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -UseBasicParsing -Uri $uri -OutFile $tmp -TimeoutSec 90 -MaximumRedirection 5
        $bytes = Read-VerifiedWebViewBootstrapper $tmp
    } finally {
        if (Test-Path -LiteralPath $tmp -PathType Leaf) { Remove-Item -LiteralPath $tmp }
    }
}
[IO.File]::WriteAllBytes($outFile, $bytes)
