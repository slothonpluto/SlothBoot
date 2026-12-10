$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$exe = $env:SLOTHBOOT_UPDATE_EXE
$build = $env:SLOTHBOOT_UPDATE_BUILD
$pin = $env:SLOTHBOOT_UPDATE_PIN
$parentId = [int]$env:SLOTHBOOT_UPDATE_PARENT
$lock = $null
$stage = $null
$restart = $false
$success = $false
$recoveryFailed = $false
try {
    if ($build -notmatch '^[1-9][0-9]{0,18}$' -or $pin -notmatch '^[0-9a-fA-F]{64}$') { throw 'Invalid update metadata.' }
    $pf = (Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion' -Name ProgramFilesDir).ProgramFilesDir
    $appDir = Join-Path $pf 'SlothBoot'
    if ($exe -ine (Join-Path $appDir 'SlothBoot.exe')) { throw 'Automatic updates require the standard Program Files installation.' }
    foreach ($path in @($pf, $appDir, $exe)) {
        if ((Get-Item -LiteralPath $path -ErrorAction Stop).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Reparse points are not allowed in the update path.' }
    }
    $running = Get-Process -Id $parentId -ErrorAction SilentlyContinue
    if ($null -ne $running) { try { Wait-Process -Id $parentId -Timeout 30 -ErrorAction Stop } catch { if (Get-Process -Id $parentId -ErrorAction SilentlyContinue) { throw } } }
    # The running app holds the same exclusive lock. Never terminate a competing instance.
    $lock = [IO.File]::Open((Join-Path $appDir 'SlothBoot.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
    $restart = $true
    $stage = Join-Path $appDir ('update-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $stage | Out-Null
    $setup = Join-Path $stage 'SlothBoot-Setup.exe'
    $sums = Join-Path $stage 'SHA256SUMS.txt'
    $base = 'https://github.com/slothonpluto/SlothBoot/releases/download/preview-' + $build
    Invoke-WebRequest -UseBasicParsing -TimeoutSec 30 -Uri ($base + '/SHA256SUMS.txt') -OutFile $sums
    $lines = @(Get-Content -LiteralPath $sums | Where-Object { $_ -match '^[0-9a-fA-F]{64} [ *]SlothBoot-Setup\.exe$' })
    if ($lines.Count -ne 1) { throw 'Missing or ambiguous installer checksum.' }
    $portableLines = @(Get-Content -LiteralPath $sums | Where-Object { $_ -match '^[0-9a-fA-F]{64} [ *]SlothBoot-Portable\.exe -Uri ($base + '/SlothBoot-Setup.exe') -OutFile $setup
    if ((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash -ine $lines[0].Substring(0,64)) { throw 'Installer checksum mismatch.' }
    $sig = Get-AuthenticodeSignature -LiteralPath $setup
    if ($sig.Status -ne 'Valid' -or $null -eq $sig.SignerCertificate) { throw 'Installer does not have a valid trusted Authenticode signature.' }
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $actual = [BitConverter]::ToString($sha.ComputeHash($sig.SignerCertificate.RawData)).Replace('-','') } finally { $sha.Dispose() }
    if ($actual -ine $pin) { throw 'Installer signer does not match the pinned publisher.' }
    $backup = Join-Path $stage 'previous.exe'
    Copy-Item -LiteralPath $exe -Destination $backup
    try {
        $proc = Start-Process -FilePath $setup -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/NOCLOSEAPPLICATIONS','/NORESTARTAPPLICATIONS','/SP-') -PassThru -Wait
        if ($proc.ExitCode -ne 0) { throw "Installer exited with code $($proc.ExitCode)." }
        if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Installed application missing.' }
        $newSig = Get-AuthenticodeSignature -LiteralPath $exe
        if ($newSig.Status -ne 'Valid' -or $null -eq $newSig.SignerCertificate) { throw 'Installed application signature invalid.' }
        $sha = [Security.Cryptography.SHA256]::Create()
        try { $actual = [BitConverter]::ToString($sha.ComputeHash($newSig.SignerCertificate.RawData)).Replace('-','') } finally { $sha.Dispose() }
        if ($actual -ine $pin) { throw 'Installed application publisher mismatch.' }
        if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -eq (Get-FileHash -LiteralPath $backup -Algorithm SHA256).Hash) { throw 'Installer did not replace the application.' }
        if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ine $portableLines[0].Substring(0,64)) { throw 'Installed executable does not match the published artifact.' }
        $probe = Start-Process -FilePath $exe -ArgumentList @('--verify-build',$build) -PassThru -Wait
        if ($probe.ExitCode -ne 0) { throw 'Installed application build number mismatch.' }
        $success = $true
    } catch {
        $failure = $_
        try { Copy-Item -LiteralPath $backup -Destination $exe -Force -ErrorAction Stop } catch { $recoveryFailed = $true; throw "Automatic recovery failed. Previous executable retained at $backup." }
        throw $failure
    }
} catch {
    # Keep the failed update from retrying immediately after relaunch.
    try {
        if ($restart) { Set-Content -LiteralPath (Join-Path $appDir 'last-update-error.txt') -Value $_.Exception.Message -Encoding UTF8 }
    } catch {}
} finally {
    if ($success) { Remove-Item -LiteralPath (Join-Path $appDir 'last-update-error.txt') -ErrorAction SilentlyContinue }
    if (-not $recoveryFailed -and $null -ne $stage -and (Test-Path -LiteralPath $stage)) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
    if ($null -ne $lock) { $lock.Dispose() }
    if ($restart -and -not $recoveryFailed -and (Test-Path -LiteralPath $exe -PathType Leaf)) {
        if ($success) { Start-Process -FilePath $exe } else { Start-Process -FilePath $exe -ArgumentList '--skip-update-once' }
    }
}
 })
    if ($portableLines.Count -ne 1) { throw 'Missing or ambiguous portable executable checksum.' }
    Invoke-WebRequest -UseBasicParsing -TimeoutSec 180 -Uri ($base + '/SlothBoot-Setup.exe') -OutFile $setup
    if ((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash -ine $lines[0].Substring(0,64)) { throw 'Installer checksum mismatch.' }
    $sig = Get-AuthenticodeSignature -LiteralPath $setup
    if ($sig.Status -ne 'Valid' -or $null -eq $sig.SignerCertificate) { throw 'Installer does not have a valid trusted Authenticode signature.' }
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $actual = [BitConverter]::ToString($sha.ComputeHash($sig.SignerCertificate.RawData)).Replace('-','') } finally { $sha.Dispose() }
    if ($actual -ine $pin) { throw 'Installer signer does not match the pinned publisher.' }
    $backup = Join-Path $stage 'previous.exe'
    Copy-Item -LiteralPath $exe -Destination $backup
    try {
        $proc = Start-Process -FilePath $setup -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/NOCLOSEAPPLICATIONS','/NORESTARTAPPLICATIONS','/SP-') -PassThru -Wait
        if ($proc.ExitCode -ne 0) { throw "Installer exited with code $($proc.ExitCode)." }
        if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Installed application missing.' }
        $newSig = Get-AuthenticodeSignature -LiteralPath $exe
        if ($newSig.Status -ne 'Valid' -or $null -eq $newSig.SignerCertificate) { throw 'Installed application signature invalid.' }
        $sha = [Security.Cryptography.SHA256]::Create()
        try { $actual = [BitConverter]::ToString($sha.ComputeHash($newSig.SignerCertificate.RawData)).Replace('-','') } finally { $sha.Dispose() }
        if ($actual -ine $pin) { throw 'Installed application publisher mismatch.' }
        if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -eq (Get-FileHash -LiteralPath $backup -Algorithm SHA256).Hash) { throw 'Installer did not replace the application.' }
        $success = $true
    } catch {
        Copy-Item -LiteralPath $backup -Destination $exe -Force -ErrorAction Stop
        throw
    }
} catch {
    # Keep the failed update from retrying immediately after relaunch.
    try {
        if ($restart) { Set-Content -LiteralPath (Join-Path $appDir 'last-update-error.txt') -Value $_.Exception.Message -Encoding UTF8 }
    } catch {}
} finally {
    if ($success) { Remove-Item -LiteralPath (Join-Path $appDir 'last-update-error.txt') -ErrorAction SilentlyContinue }
    if ($null -ne $stage -and (Test-Path -LiteralPath $stage)) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
    if ($null -ne $lock) { $lock.Dispose() }
    if ($restart -and (Test-Path -LiteralPath $exe -PathType Leaf)) {
        if ($success) { Start-Process -FilePath $exe } else { Start-Process -FilePath $exe -ArgumentList '--skip-update-once' }
    }
}
