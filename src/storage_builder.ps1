# Experimental storage builder; only explicitly confirmed matching WD test disk may be cleared.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$stage = 'Read build plan'
$created = @()
$verified = @()
$partitionNumbers = @()
try {
    $plan = ConvertFrom-Json -InputObject $env:SLOTHBOOT_STORAGE_PLAN
    $principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
    if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Run SlothBoot as administrator.' }
    if ([string]::IsNullOrWhiteSpace($plan.UniqueId) -or [string]::IsNullOrWhiteSpace($plan.SerialNumber)) { throw 'Missing stable disk identity.' }
    if ($plan.EraseWd -eq $true) {
        if ($plan.FriendlyName.Trim() -cne 'WD Game Drive' -or [uint64]$plan.Size -ne 2000365289472 -or $plan.Confirmation -cne ("ERASE WD GAME DRIVE " + $plan.Number)) { throw 'WD erase authorization mismatch.' }
    } elseif ($plan.Confirmation -cne ("CREATE DISK " + $plan.Number)) { throw 'Confirmation mismatch.' }
    $vols = @($plan.Volumes)
    if ($vols.Count -lt 1 -or $vols.Count -gt 16) { throw 'Choose 1–16 storage partitions.' }
    $total = [uint64]0
    foreach ($v in $vols) {
        if ($v.Label -cnotmatch '^[A-Za-z0-9 _-]{1,11}$' -or [string]::IsNullOrWhiteSpace($v.Label)) { throw 'Use simple labels of at most 11 characters.' }
        if ($v.FileSystem -cnotin @('NTFS','exFAT','FAT32','Unformatted')) { throw 'Unsupported filesystem.' }
        $size = [uint64]$v.Bytes
        if ($size -lt 1GB -or $size % 1MB -ne 0 -or ($v.FileSystem -ceq 'FAT32' -and $size -gt 32GB)) { throw 'Unsupported partition size.' }
        $total += $size
    }
    function Get-VerifiedTarget {
        $matches = @(Get-Disk -ErrorAction Stop | Where-Object { ([string]$_.UniqueId) -ceq ([string]$plan.UniqueId) })
        if ($matches.Count -ne 1) { throw 'Disk identity no longer resolves uniquely.' }
        $d = $matches[0]
        if ($d.Number -ne $plan.Number -or ([string]$d.SerialNumber) -cne ([string]$plan.SerialNumber) -or ([uint64]$d.Size) -ne ([uint64]$plan.Size) -or ([string]$d.FriendlyName) -cne ([string]$plan.FriendlyName)) { throw 'Disk changed; refresh and review.' }
        if ($d.IsBoot -ne $false -or $d.IsSystem -ne $false -or $d.IsOffline -ne $false -or $d.IsReadOnly -ne $false -or ([string]$d.BusType) -ne 'USB') { throw 'Protected, unavailable or non-USB disk.' }
        if ($d.Number -eq (Get-Partition -DriveLetter ($env:SystemDrive.TrimEnd(':')) -ErrorAction Stop).DiskNumber) { throw 'Windows OS disk is protected.' }
        return $d
    }
    $ventoyFirst = $null
    $ventoyWork = $null
    if ($plan.Ventoy -eq $true) {
        if ($vols[0].IsoLibrary -ne $true -or $vols[0].FileSystem -cne 'exFAT' -or [uint64]$vols[0].Bytes -lt 4GB -or @($vols | Where-Object IsoLibrary -eq $true).Count -ne 1) { throw 'USB boot requires a single first exFAT ISO Library of at least 4 GiB.' }
        $config = ConvertFrom-Json -InputObject $env:SLOTHBOOT_VENTOY_CONFIG
        if ($config.theme.file -cne '/ventoy/slothboot/theme.txt' -or [string]::IsNullOrWhiteSpace($env:SLOTHBOOT_VENTOY_THEME)) { throw 'Embedded SlothBoot menu assets are unavailable.' }
    }
    # Catch unavailable Storage-module parameters before any disk mutation.
    $stage = 'Validate Windows Storage commands'
    foreach ($entry in @(@{Name='New-Partition';Parameter='InputObject'}, @{Name='Format-Volume';Parameter='Partition'}, @{Name='Get-Volume';Parameter='Partition'})) {
        if (-not (Get-Command $entry.Name -ErrorAction Stop).Parameters.ContainsKey($entry.Parameter)) { throw "Missing Storage command parameter: $($entry.Name) / $($entry.Parameter)" }
    }
    $stage = 'Verify target and capacity'
    $d = Get-VerifiedTarget
    if ($total + 2GB -gt [uint64]$d.Size) { throw 'Insufficient capacity including reserved space.' }
    if ($null -eq $d.NumberOfPartitions) { throw 'Partition count unavailable.' }
    $stage = 'Validate source images'
    # Validate all ISO sources before making any changes; restrict sources to Windows volume.
    $systemVolume = Get-Volume -DriveLetter ($env:SystemDrive.TrimEnd(':')) -ErrorAction Stop
    $archives = @{}
    for ($index=0; $index -lt $vols.Count; $index++) {
        $v = $vols[$index]
        $records = @()
        $names = @{}
        $bytes = [uint64]0
        foreach ($source in @($v.Images | Where-Object { $_ })) {
            if (($plan.EraseWd -ne $true -and $plan.Ventoy -ne $true) -or $v.IsoLibrary -ne $true -or $v.FileSystem -cne 'exFAT') { throw 'Images require an approved exFAT ISO Library.' }
            if ($source -notmatch '^[A-Za-z]:\\' -or $source.Substring(2).Contains(':')) { throw 'Use absolute local ISO paths.' }
            $item = Get-Item -LiteralPath $source -ErrorAction Stop
            if ($item.PSIsContainer -or $item.Extension -ine '.iso' -or $item.Length -le 0) { throw 'Only nonempty ISO files are supported for copying.' }
            $parent = $item
            while ($null -ne $parent) {
                if ($parent.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'ISO paths must not use junctions, symlinks or cloud placeholders.' }
                if ($parent -is [IO.FileInfo]) { $parent = $parent.Directory } else { $parent = $parent.Parent }
            }
            $sourceVol = Get-Volume -FilePath $item.FullName -ErrorAction Stop
            if ([string]::IsNullOrWhiteSpace($systemVolume.UniqueId) -or $sourceVol.UniqueId -ne $systemVolume.UniqueId) { throw 'Keep ISO sources on the Windows system volume, not the drive being built.' }
            if ($names.ContainsKey($item.Name)) { throw 'Duplicate ISO filenames in an archive.' }
            $names[$item.Name]=$true
            $bytes += [uint64]$item.Length
            $hash = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash
            $records += [pscustomobject]@{Path=$item.FullName;Name=$item.Name;Hash=$hash;Length=$item.Length}
        }
        if ($records.Count -gt 0 -and $bytes + 64MB -gt [uint64]$v.Bytes) { throw 'ISO archive exceeds its allocated space.' }
        $archives[$index] = $records
    }
    if ($plan.Ventoy -eq $true -and @($archives[0]).Count -lt 1) { throw 'Add at least one ISO to make a boot menu.' }
    $stage = 'Verify erase safety'
    if ($plan.EraseWd -eq $true) {
        if (([string]$d.FriendlyName).Trim() -cne 'WD Game Drive' -or [uint64]$d.Size -ne 2000365289472) { throw 'WD hardware gate failed.' }
        if ([string]::IsNullOrWhiteSpace($env:SLOTHBOOT_APP_PATH) -or [IO.Path]::GetPathRoot($env:SLOTHBOOT_APP_PATH).TrimEnd('\') -ine $env:SystemDrive) { throw 'Run SlothBoot from the Windows system drive, not from USB.' }
        $pagefiles = @(Get-CimInstance Win32_PageFileUsage -ErrorAction Stop)
        foreach ($pf in $pagefiles) {
            $root = [IO.Path]::GetPathRoot([string]$pf.Name)
            if ($root -notmatch '^[A-Za-z]:\\$') { throw 'Unable to establish pagefile location.' }
            if ((Get-Partition -DriveLetter $root.Substring(0,1) -ErrorAction Stop).DiskNumber -eq $d.Number) { throw 'Active pagefile disk is protected.' }
        }
        if ($d.NumberOfPartitions -gt 0) {
            $existing = @(Get-Partition -DiskNumber $d.Number -ErrorAction Stop)
            if ($existing.Count -ne $d.NumberOfPartitions -or @($existing | Where-Object { $_.IsBoot -ne $false -or $_.IsSystem -ne $false }).Count -gt 0) { throw 'Existing partition safety check failed.' }
        }
    } elseif ($d.NumberOfPartitions -ne 0 -or $d.PartitionStyle -notin @('RAW','GPT')) {
        throw 'This USB is not blank. Existing partitions are protected; only confirmed WD erase mode can rebuild a partitioned disk.'
    }
    $d = Get-VerifiedTarget
    if ($plan.Ventoy -eq $true) {
        if ([string]::IsNullOrWhiteSpace($env:SLOTHBOOT_APP_PATH) -or [IO.Path]::GetPathRoot($env:SLOTHBOOT_APP_PATH).TrimEnd('\') -ine $env:SystemDrive) { throw 'Run SlothBoot from the Windows system drive, not USB.' }
        $stage = 'Download and verify Ventoy'
        # Fetch the pinned official engine; do not redistribute it in SlothBoot packages.
        $temp = [IO.Path]::GetTempPath()
        $tempVolume = Get-Volume -FilePath $temp -ErrorAction Stop
        if ($tempVolume.UniqueId -ne $systemVolume.UniqueId) { throw 'Temporary directory must be on Windows system volume.' }
        $ventoyWork = Join-Path $temp ('SlothBoot-Ventoy-' + [guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Path $ventoyWork -ErrorAction Stop | Out-Null
        $archive = Join-Path $ventoyWork 'ventoy.zip'
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/ventoy/Ventoy/releases/download/v1.1.18/ventoy-1.1.18-windows.zip' -OutFile $archive -ErrorAction Stop
        if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ine '082c478e8c432e1ac653899fcf50e3a4077a2851bc6112b5ddd30545962164a9') { throw 'Ventoy download hash mismatch; no disk changes made.' }
        Expand-Archive -LiteralPath $archive -DestinationPath $ventoyWork -ErrorAction Stop
        $engine = @(Get-ChildItem -LiteralPath $ventoyWork -Filter Ventoy2Disk.exe -Recurse -File)
        if ($engine.Count -ne 1) { throw 'Ventoy executable not found uniquely.' }
        $engineDir = $engine[0].Directory.FullName
        $done = Join-Path $engineDir 'cli_done.txt'
        if (Test-Path -LiteralPath $done) { throw 'Unexpected existing Ventoy result.' }
        $reserveMiB = [int64][Math]::Floor(([decimal]$d.Size - [decimal]$vols[0].Bytes - 64MB) / 1MB)
        if ($reserveMiB -lt 1024 -or $reserveMiB -gt [int]::MaxValue) { throw 'Ventoy reserve size unsupported.' }
        $d = Get-VerifiedTarget
        if ($plan.EraseWd -ne $true -and ($null -eq $d.NumberOfPartitions -or $d.NumberOfPartitions -ne 0 -or $d.PartitionStyle -notin @('RAW','GPT'))) { throw 'Target is no longer blank; refusing to install.' }
        $cli = @('VTOYCLI','/I',('/PhyDrive:' + $d.Number),'/GPT','/FS:EXFAT',('/R:' + $reserveMiB))
        $stage = 'Install Ventoy'
        $proc = Start-Process -FilePath $engine[0].FullName -WorkingDirectory $engineDir -ArgumentList $cli -Wait -PassThru -ErrorAction Stop
        if (-not (Test-Path -LiteralPath $done) -or (Get-Content -LiteralPath $done -Raw).Trim() -ne '0') { throw "Ventoy install failed or result missing. Logs: $engineDir" }
        $stage = 'Verify Ventoy partition layout'
        Update-HostStorageCache -ErrorAction Stop
        $d = Get-VerifiedTarget
        $vp = @(Get-Partition -DiskNumber $d.Number -ErrorAction Stop | Sort-Object Offset)
        if ($d.PartitionStyle -ne 'GPT' -or $vp.Count -ne 2 -or $vp[1].Size -lt 31MB -or $vp[1].Size -gt 33MB -or [string]$vp[1].GptType -ine '{c12a7328-f81f-11d2-ba4b-00a0c93ec93b}') { throw 'Ventoy GPT layout differs from expected. Inspect before retrying.' }
        $ventoyFirst = $vp[0]
        if ($ventoyFirst.Size -lt [uint64]$vols[0].Bytes -or $ventoyFirst.Size -gt ([uint64]$vols[0].Bytes + 128MB)) { throw 'Ventoy library size differs from planned size.' }
        $vv = Get-Volume -Partition $ventoyFirst -ErrorAction Stop
        if ($vv.FileSystem -ine 'exFAT' -or $vv.FileSystemLabel -ine 'Ventoy' -or [string]$vv.DriveLetter -notmatch '^[A-Za-z]$') { throw 'Ventoy data partition verification failed.' }
    } elseif ($plan.EraseWd -eq $true -and $d.PartitionStyle -ne 'RAW') {
        $stage = 'Clear existing WD partitions'
        Clear-Disk -InputObject $d -RemoveData -RemoveOEM -Confirm:$false -ErrorAction Stop | Out-Null
        $d = Get-VerifiedTarget
        if ($d.PartitionStyle -ne 'RAW' -or $d.NumberOfPartitions -ne 0) { throw 'Clear verification failed. Inspect target before retrying.' }
    }
    if ($d.PartitionStyle -notin @('RAW','GPT')) { throw 'Only RAW or empty GPT disks are supported.' }
    $stage = 'Initialize GPT'
    if ($d.PartitionStyle -eq 'RAW') { Initialize-Disk -InputObject $d -PartitionStyle GPT -ErrorAction Stop | Out-Null; Update-HostStorageCache -ErrorAction Stop }
    $d = Get-VerifiedTarget
    if ($d.PartitionStyle -ne 'GPT') { throw 'GPT initialization did not verify.' }
    # Verify the largest remaining contiguous extent before creating any additional volumes.
    $required = [uint64]0
    for ($i=0; $i -lt $vols.Count; $i++) {
        if ($plan.Ventoy -eq $true -and $i -eq 0) { continue }
        $required += [uint64]$vols[$i].Bytes
    }
    if ($required -gt [uint64]$d.LargestFreeExtent) { throw "Planned remaining partitions need $required bytes but only $($d.LargestFreeExtent) contiguous bytes are free." }
    for ($index=0; $index -lt $vols.Count; $index++) {
        $v = $vols[$index]
        $stage = "Partition $($index+1)/$($vols.Count): $($v.Label) - create or locate"
        $d = Get-VerifiedTarget
        if ($d.PartitionStyle -ne 'GPT') { throw 'GPT initialization failed.' }
        # The storage provider may reserve a small MSR partition automatically.
        $isVentoyLibrary = $plan.Ventoy -eq $true -and $index -eq 0
        if ($isVentoyLibrary) {
            $p = Get-Partition -DiskNumber $d.Number -PartitionNumber $ventoyFirst.PartitionNumber -ErrorAction Stop
            if ($p.Offset -ne $ventoyFirst.Offset -or $p.Size -ne $ventoyFirst.Size) { throw 'Ventoy library changed.' }
        } else {
            $argsNew = @{InputObject=$d;Size=([uint64]$v.Bytes);Alignment=1MB;ErrorAction='Stop'}
            if ($v.FileSystem -cne 'Unformatted') { $argsNew.AssignDriveLetter = $true }
            $p = New-Partition @argsNew
            Update-HostStorageCache -ErrorAction Stop
            $d = Get-VerifiedTarget
            $number = $p.PartitionNumber
            $offset = $p.Offset
            $stage = "Partition $($index+1)/$($vols.Count): $($v.Label) - wait for Windows storage metadata"
            for ($attempt=0; $attempt -lt 20; $attempt++) {
                $d = Get-VerifiedTarget
                $p = Get-Partition -DiskNumber $d.Number -PartitionNumber $number -ErrorAction SilentlyContinue
                if ($null -ne $p -and $p.Offset -eq $offset -and $p.Size -eq [uint64]$v.Bytes -and $p.IsBoot -eq $false -and $p.IsSystem -eq $false) { break }
                Start-Sleep -Milliseconds 500
                Update-HostStorageCache -ErrorAction Stop
            }
            if ($null -eq $p -or $p.Offset -ne $offset -or $p.IsBoot -ne $false -or $p.IsSystem -ne $false -or $p.Size -ne [uint64]$v.Bytes) { throw "New partition verification failed: expected $($v.Bytes) bytes at offset $offset, found $($p.Size) bytes at offset $($p.Offset)." }
        }
        if ($partitionNumbers -contains $p.PartitionNumber) { throw 'Partition number reused unexpectedly.' }
        $partitionNumbers += $p.PartitionNumber
        if ($v.FileSystem -ceq 'Unformatted') {
            $verified += [pscustomobject]@{Number=$p.PartitionNumber;Offset=$p.Offset;Size=$p.Size;FileSystem='Unformatted';Label=''}
            $created += ('Partition {0}: {1} (unformatted, no OS installed)' -f $p.PartitionNumber,$v.Label)
            continue
        }
        $stage = "Partition $($index+1)/$($vols.Count): $($v.Label) - format"
        if (-not $isVentoyLibrary) { $volume = Format-Volume -Partition $p -FileSystem $v.FileSystem -NewFileSystemLabel $v.Label -Confirm:$false -ErrorAction Stop }
        $stage = "Partition $($index+1)/$($vols.Count): $($v.Label) - verify filesystem"
        Update-HostStorageCache -ErrorAction Stop
        $d = Get-VerifiedTarget
        $p = Get-Partition -DiskNumber $d.Number -PartitionNumber $p.PartitionNumber -ErrorAction Stop
        $expectedLabel = if ($isVentoyLibrary) { 'Ventoy' } else { $v.Label }
        $check = $null
        for ($attempt=0; $attempt -lt 30; $attempt++) {
            $d = Get-VerifiedTarget
            $p = Get-Partition -DiskNumber $d.Number -PartitionNumber $p.PartitionNumber -ErrorAction Stop
            $check = Get-Volume -Partition $p -ErrorAction SilentlyContinue
            if ($null -ne $check -and $check.FileSystem -ieq $v.FileSystem -and ([string]$check.FileSystemLabel).Trim() -ieq $expectedLabel.Trim()) { break }
            Start-Sleep -Milliseconds 500
            Update-HostStorageCache -ErrorAction Stop
        }
        if ($null -eq $check -or $check.FileSystem -ine $v.FileSystem -or ([string]$check.FileSystemLabel).Trim() -ine $expectedLabel.Trim()) { throw "Filesystem readback failed. Expected $($v.FileSystem) / $expectedLabel; found $($check.FileSystem) / $($check.FileSystemLabel)." }
        $records = @($archives[$index])
        if ($records.Count -gt 0) {
            $stage = "Partition $($index+1)/$($vols.Count): $($v.Label) - copy and verify ISOs"
            if ([string]$check.DriveLetter -notmatch '^[A-Za-z]$') { throw 'ISO archive has no assigned letter.' }
            $root = ('{0}:\' -f $check.DriveLetter)
            $folder = Join-Path $root 'ISO'
            if (Test-Path -LiteralPath $folder) { throw 'Unexpected ISO directory already exists.' }
            New-Item -ItemType Directory -Path $folder -ErrorAction Stop | Out-Null
            foreach ($record in $records) {
                $d = Get-VerifiedTarget
                $p = Get-Partition -DiskNumber $d.Number -PartitionNumber $p.PartitionNumber -ErrorAction Stop
                $liveVolume = Get-Volume -Partition $p -ErrorAction Stop
                if ($liveVolume.UniqueId -ne $check.UniqueId -or $liveVolume.DriveLetter -ne $check.DriveLetter) { throw 'Destination volume changed.' }
                if ((Get-FileHash -LiteralPath $record.Path -Algorithm SHA256).Hash -ne $record.Hash) { throw 'Source ISO changed after preflight.' }
                $destination = Join-Path $folder $record.Name
                if (Test-Path -LiteralPath $destination) { throw 'Refusing to overwrite ISO.' }
                [IO.File]::Copy($record.Path,$destination,$false)
                if ((Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash -ne $record.Hash) { throw 'ISO copy verification failed.' }
            }
        }
        if ($isVentoyLibrary) {
            $stage = 'Install and verify the SlothBoot USB menu'
            $d = Get-VerifiedTarget
            $p = Get-Partition -DiskNumber $d.Number -PartitionNumber $ventoyFirst.PartitionNumber -ErrorAction Stop
            $liveVolume = Get-Volume -Partition $p -ErrorAction Stop
            if ($p.Offset -ne $ventoyFirst.Offset -or $p.Size -ne $ventoyFirst.Size -or $liveVolume.UniqueId -ne $check.UniqueId -or [string]::IsNullOrWhiteSpace($liveVolume.UniqueId) -or $liveVolume.DriveLetter -ne $check.DriveLetter) { throw 'USB menu destination changed.' }
            $menu = Join-Path ('{0}:\' -f $liveVolume.DriveLetter) 'ventoy'
            if (Test-Path -LiteralPath $menu) { throw 'Refusing to overwrite an existing Ventoy configuration.' }
            $themedir = Join-Path $menu 'slothboot'
            New-Item -ItemType Directory -Path $menu -ErrorAction Stop | Out-Null
            New-Item -ItemType Directory -Path $themedir -ErrorAction Stop | Out-Null
            $assetFiles = @(
                @{ Path = (Join-Path $themedir 'theme.txt'); Content = $env:SLOTHBOOT_VENTOY_THEME },
                @{ Path = (Join-Path $menu 'ventoy.json'); Content = $env:SLOTHBOOT_VENTOY_CONFIG }
            )
            $utf8 = [Text.UTF8Encoding]::new($false, $true)
            foreach ($asset in $assetFiles) {
                $bytes = $utf8.GetBytes($asset.Content)
                $stream = [IO.File]::Open($asset.Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
                try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) } finally { $stream.Dispose() }
                if ([Convert]::ToBase64String([IO.File]::ReadAllBytes($asset.Path)) -cne [Convert]::ToBase64String($bytes)) { throw 'SlothBoot menu file verification failed.' }
            }
        }
        $verified += [pscustomobject]@{Number=$p.PartitionNumber;Offset=$p.Offset;Size=$p.Size;FileSystem=$v.FileSystem;Label=$expectedLabel}
        $created += ('{0}: {1} ({2}; {3} verified ISO files)' -f $check.DriveLetter,$check.FileSystemLabel,$check.FileSystem,$records.Count)
    }
    $stage = 'Final readback of every requested partition'
    Update-HostStorageCache -ErrorAction Stop
    $d = Get-VerifiedTarget
    if ($verified.Count -ne $vols.Count) { throw 'Not all requested partitions were verified.' }
    foreach ($record in $verified) {
        $d = Get-VerifiedTarget
        $p = Get-Partition -DiskNumber $d.Number -PartitionNumber $record.Number -ErrorAction Stop
        if ($p.Offset -ne $record.Offset -or $p.Size -ne $record.Size -or $p.IsBoot -ne $false -or $p.IsSystem -ne $false) { throw "Partition $($record.Number) changed during the build." }
        if ($record.FileSystem -ne 'Unformatted') {
            $v = Get-Volume -Partition $p -ErrorAction Stop
            if ($v.FileSystem -ine $record.FileSystem -or ([string]$v.FileSystemLabel).Trim() -ine $record.Label.Trim()) { throw "Final filesystem readback failed for partition $($record.Number)." }
        }
    }
    $suffix = if ($plan.Ventoy -eq $true) { '. SlothBoot USB menu files installed and verified. Select the USB in your firmware boot picker, then select an ISO. Boot still needs to be tested on this PC. Logs: ' + $ventoyWork } else { '. Not bootable.' }
    [pscustomobject]@{Message=('Volumes created and verified: ' + ($created -join '; ') + $suffix)} | ConvertTo-Json -Compress
} catch {
    $detail = $_.Exception.Message
    $completed = if ($created.Count -gt 0) { $created -join '; ' } else { 'none verified' }
    [Console]::Error.WriteLine("Stage: $stage. Error: $detail. Verified volumes: $completed. Error ID: $($_.FullyQualifiedErrorId)")
    exit 1
}
