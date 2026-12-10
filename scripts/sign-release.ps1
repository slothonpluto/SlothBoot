param([Parameter(Mandatory=$true)][string]$Path)
$ErrorActionPreference = 'Stop'
$pin = $env:SLOTHBOOT_SIGNER_SHA256
$pfx = $env:SLOTHBOOT_SIGNING_PFX
$password = $env:SLOTHBOOT_SIGNING_PASSWORD
if ([string]::IsNullOrWhiteSpace($pin) -and [string]::IsNullOrWhiteSpace($pfx) -and [string]::IsNullOrWhiteSpace($password)) {
    Write-Host 'No signing credentials configured; publishing an unsigned manual-install preview.'
    exit 0
}
if ($pin -notmatch '^[0-9a-fA-F]{64}$' -or [string]::IsNullOrWhiteSpace($pfx) -or [string]::IsNullOrWhiteSpace($password)) { throw 'Incomplete code-signing configuration.' }
$file = Join-Path $env:RUNNER_TEMP ('slothboot-' + [guid]::NewGuid().ToString('N') + '.pfx')
$cert = $null
try {
    [IO.File]::WriteAllBytes($file,[Convert]::FromBase64String($pfx))
    $secure = ConvertTo-SecureString $password -AsPlainText -Force
    $certs = @(Import-PfxCertificate -FilePath $file -CertStoreLocation Cert:\CurrentUser\My -Password $secure)
    $matches = @($certs | Where-Object {
        $sha = [Security.Cryptography.SHA256]::Create()
        try { $hash = [BitConverter]::ToString($sha.ComputeHash($_.RawData)).Replace('-','') } finally { $sha.Dispose() }
        $_.HasPrivateKey -and $hash -ieq $pin
    })
    if ($matches.Count -ne 1) { throw 'Signing certificate does not match the configured SHA-256 pin.' }
    $cert = $matches[0]
    $sdk = Join-Path ([Environment]::GetEnvironmentVariable('ProgramFiles(x86)')) 'Windows Kits\10\bin\*\x64\signtool.exe'
    $signtool = Get-ChildItem -Path $sdk -ErrorAction Stop | Sort-Object FullName -Descending | Select-Object -First 1
    if ($null -eq $signtool) { throw 'SignTool not available.' }
    & $signtool.FullName sign /sha1 $cert.Thumbprint /fd SHA256 /tr 'http://timestamp.digicert.com' /td SHA256 $Path
    if ($LASTEXITCODE -ne 0) { throw 'SignTool signing failed.' }
    $sig = Get-AuthenticodeSignature -LiteralPath $Path
    if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Thumbprint -ne $cert.Thumbprint) { throw 'Signed artifact failed trust verification.' }
} finally {
    if ($null -ne $cert) { Remove-Item -LiteralPath ('Cert:\CurrentUser\My\' + $cert.Thumbprint) -ErrorAction SilentlyContinue }
    Remove-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue
}
