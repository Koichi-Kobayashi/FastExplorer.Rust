#requires -Version 7.2
<#
Windows only. Compare file identity and version fields on synthetic files.
No application or Shell transfer, no overwrite of a user's file, no deletion.
The fresh, tiny fixture directory remains in the local temporary directory.
#>
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'This probe requires Windows.' }
if ([IO.Path]::GetTempPath() -notmatch '^[A-Za-z]:\\') { throw 'Use local TEMP storage.' }
if (-not ('PortAuditFileMetadata' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

public static class PortAuditFileMetadata {
    [StructLayout(LayoutKind.Sequential)]
    public struct Info {
        public uint Attributes;
        public uint CreatedLo, CreatedHi, AccessedLo, AccessedHi, ModifiedLo, ModifiedHi;
        public uint Volume, SizeHi, SizeLo, LinkCount, IndexHi, IndexLo;
    }
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern bool GetFileInformationByHandle(SafeFileHandle handle, out Info info);

    public static Info Read(SafeFileHandle file) {
        Info info;
        if (!GetFileInformationByHandle(file, out info))
            throw new Win32Exception(Marshal.GetLastWin32Error());
        if ((info.IndexHi | info.IndexLo) == 0 || info.LinkCount != 1 || (info.Attributes & 0x410) != 0)
            throw new InvalidOperationException("Expected one ordinary file with a stable identifier.");
        return info;
    }
}
'@
}

function New-AuditFixtureFile([string]$Path, [string]$Text) {
    $f = [IO.File]::Open($Path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
    try { $f.Write([Text.Encoding]::ASCII.GetBytes($Text)) } finally { $f.Dispose() }
}

function Read-AuditFixtureVersion([string]$Path) {
    $f = [IO.File]::OpenRead($Path)
    try {
        $i = [PortAuditFileMetadata]::Read($f.SafeFileHandle)
        # src/journal.rs Version::inspect_entry, using high/low pairs losslessly.
        $id = '{0:X8}-{1:X8}{2:X8}' -f $i.Volume, $i.IndexHi, $i.IndexLo
        $fields = [ordered]@{
            volume = $i.Volume
            file = '{0:X8}{1:X8}' -f $i.IndexHi, $i.IndexLo
            created = '{0:X8}{1:X8}' -f $i.CreatedHi, $i.CreatedLo
            size = '{0:X8}{1:X8}' -f $i.SizeHi, $i.SizeLo
            modified = '{0:X8}{1:X8}' -f $i.ModifiedHi, $i.ModifiedLo
            attrs = $i.Attributes
        }
        # WPF Services/FileContentHash.cs, main content only. No named streams in the model.
        $main = [Security.Cryptography.SHA256]::HashData($f)
        $hash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($main))
        return [pscustomobject]@{ Id = $id; Fields = $fields; Hash = $hash }
    } finally { $f.Dispose() }
}

function Compare-AuditVersionFields($Before, $After) {
    return @($Before.Fields.Keys | Where-Object { $Before.Fields[$_] -ne $After.Fields[$_] })
}

$root = [IO.Directory]::CreateTempSubdirectory('FastExplorerAudit-').FullName
$source = [IO.Directory]::CreateDirectory((Join-Path $root 'source')).FullName
$target = [IO.Directory]::CreateDirectory((Join-Path $root 'target')).FullName
New-AuditFixtureFile (Join-Path $source 'A') 'source A'
New-AuditFixtureFile (Join-Path $target 'A') 'target A'
$b = Join-Path $source 'B'
New-AuditFixtureFile $b 'first-B'
$paths = @((Join-Path $source 'A'), $b)
# Model transfer.rs prepare/batches for ordinary files, with Skip selected for A.
$conflicts = @($paths | Where-Object { [IO.File]::Exists((Join-Path $target ([IO.Path]::GetFileName($_)))) })
$old = Read-AuditFixtureVersion $b
Rename-Item -LiteralPath $b -NewName 'B-original'
New-AuditFixtureFile $b 'other-B'
$next = Read-AuditFixtureVersion $b
$normal = @($paths | Where-Object { $_ -notin $conflicts })
$case10 = [ordered]@{
    case = '10-14'
    conflicts = $conflicts.Count
    samePathInNormalBatch = ($normal.Count -eq 1 -and $normal[0] -ceq $b)
    sameFileId = ($old.Id -eq $next.Id)
    originalStillPresent = ((Read-AuditFixtureVersion (Join-Path $source 'B-original')).Id -eq $old.Id)
    transferred = $false
}
$case10 | ConvertTo-Json -Compress

# Same in-place edit as in the archive overwrite window. No archive publication.
$p = Join-Path $target 'archive-item.txt'
New-AuditFixtureFile $p 'version-one'
$time = [IO.File]::GetLastWriteTimeUtc($p)
$before = Read-AuditFixtureVersion $p
$f = [IO.File]::Open($p, [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
try {
    $null = [PortAuditFileMetadata]::Read($f.SafeFileHandle)
    $f.Write([Text.Encoding]::ASCII.GetBytes('version-two'))
} finally { $f.Dispose() }
[IO.File]::SetLastWriteTimeUtc($p, $time)
$after = Read-AuditFixtureVersion $p
$difference = @(Compare-AuditVersionFields $before $after)
$case13 = [ordered]@{
    case = '13-14'
    fields = @($before.Fields.Keys)
    differingFields = $difference
    sameFileId = ($before.Id -eq $after.Id)
    sameContentHash = ($before.Hash -eq $after.Hash)
    published = $false
}
$case13 | ConvertTo-Json -Compress

# Positive control for the version comparator. A time change must be detected.
[IO.File]::SetLastWriteTimeUtc($p, $time.AddMinutes(-5))
$control = @(Compare-AuditVersionFields $before (Read-AuditFixtureVersion $p))
[ordered]@{ case = 'control'; differingFields = $control } | ConvertTo-Json -Compress
if ($case10.conflicts -ne 1 -or -not $case10.samePathInNormalBatch -or $case10.sameFileId -or
    -not $case10.originalStillPresent -or $difference.Count -ne 0 -or $case13.sameContentHash -or
    $control.Count -ne 1 -or $control[0] -ne 'modified') {
    throw 'This filesystem or environment did not reproduce the expected preconditions.'
}
