# Experimental storage builder; only explicitly confirmed matching WD test disk may be cleared.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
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
    $d = Get-VerifiedTarget
    if ($total + 2GB -gt [uint64]$d.Size) { throw 'Insufficient capacity including reserved space.' }
    if ($null -eq $d.NumberOfPartitions) { throw 'Partition count unavailable.' }
    # Validate all ISO sources before making any changes; restrict sources to Windows volume.
    $systemVolume = Get-Volume -DriveLetter ($env:SystemDrive.TrimEnd(':')) -ErrorAction Stop
    $archives = @{}
    for ($index=0; $index -lt $vols.Count; $index++) {
        $v = $vols[$index]
        $records = @()
        $names = @{}
        $bytes = [uint64]0
        foreach ($source in @($v.Images | Where-Object { $_ })) {
            if ($plan.EraseWd -ne $true -or $v.FileSystem -cne 'exFAT') { throw 'ISO archive requires WD test and exFAT.' }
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
        $d = Get-VerifiedTarget
        if ($d.PartitionStyle -ne 'RAW') {
            Clear-Disk -InputObject $d -RemoveData -RemoveOEM -Confirm:$false -ErrorAction Stop | Out-Null
            $d = Get-VerifiedTarget
            if ($d.PartitionStyle -ne 'RAW' -or $d.NumberOfPartitions -ne 0) { throw 'Clear verification failed. Inspect target before retrying.' }
        }
    } elseif ($d.NumberOfPartitions -ne 0) { throw 'Existing partitions detected. Enable the separate WD erase test only for the approved disk.' }
    if ($d.PartitionStyle -notin @('RAW','GPT')) { throw 'Only RAW or empty GPT disks are supported.' }
    if ($d.PartitionStyle -eq 'RAW') { Initialize-Disk -InputObject $d -PartitionStyle GPT -ErrorAction Stop | Out-Null }
    $created = @()
    for ($index=0; $index -lt $vols.Count; $index++) {
        $v = $vols[$index]
        $d = Get-VerifiedTarget
        if ($d.PartitionStyle -ne 'GPT') { throw 'GPT initialization failed.' }
        # The storage provider may reserve a small MSR partition automatically.
        $argsNew = @{InputObject=$d;Size=([uint64]$v.Bytes);Alignment=1MB;ErrorAction='Stop'}
        if ($v.FileSystem -cne 'Unformatted') { $argsNew.AssignDriveLetter = $true }
        $p = New-Partition @argsNew
        $d = Get-VerifiedTarget
        $p = Get-Partition -DiskNumber $d.Number -PartitionNumber $p.PartitionNumber -ErrorAction Stop
        if ($p.IsBoot -ne $false -or $p.IsSystem -ne $false -or $p.Size -ne [uint64]$v.Bytes) { throw 'New partition verification failed.' }
        if ($v.FileSystem -ceq 'Unformatted') {
            $created += ('Partition {0}: {1} (unformatted, no OS installed)' -f $p.PartitionNumber,$v.Label)
            continue
        }
        $volume = Format-Volume -Partition $p -FileSystem $v.FileSystem -NewFileSystemLabel $v.Label -Confirm:$false -ErrorAction Stop
        $d = Get-VerifiedTarget
        $p = Get-Partition -DiskNumber $d.Number -PartitionNumber $p.PartitionNumber -ErrorAction Stop
        $check = Get-Volume -Partition $p -ErrorAction Stop
        if ($check.FileSystem -ne $v.FileSystem -or $check.FileSystemLabel -ne $v.Label) { throw 'Filesystem readback failed.' }
        $records = @($archives[$index])
        if ($records.Count -gt 0) {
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
        $created += ('{0}: {1} ({2}; {3} verified ISO files)' -f $check.DriveLetter,$check.FileSystemLabel,$check.FileSystem,$records.Count)
    }
    [pscustomobject]@{Message=('Storage volumes created and verified: ' + ($created -join '; ') + '. Not bootable.')} | ConvertTo-Json -Compress
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
}
