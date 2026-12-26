param(
    [Parameter(Mandatory = $true)][string]$ServerPath,
    [Parameter(Mandatory = $true)][string]$OutputDirectory,
    [ValidateSet('x64', 'arm64')][string]$Architecture = 'x64',
    [string]$OnnxArchive
)

function Assert-PeMachine([string]$Path, [int]$Machine) {
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($Path))
    try {
        if ($reader.ReadUInt16() -ne 0x5A4D) { throw "Invalid Windows executable: $Path" }
        $reader.BaseStream.Position = 0x3C
        $header = $reader.ReadUInt32()
        $reader.BaseStream.Position = $header
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne $Machine) {
            throw "Expected a Windows $Architecture binary: $Path"
        }
    } finally {
        $reader.Dispose()
    }
}

$ErrorActionPreference = 'Stop'
$server = (Resolve-Path -LiteralPath $ServerPath).Path
$machine = @{ x64 = 0x8664; arm64 = 0xAA64 }[$Architecture]
Assert-PeMachine $server $machine
$output = (New-Item -ItemType Directory -Force -Path $OutputDirectory).FullName
$onnxVersion = '1.20.1'
$onnxName = "onnxruntime-win-$Architecture-$onnxVersion"
$expectedHash = @{
    x64 = '78D447051E48BD2E1E778BBA378BEC4ECE11191C9E538CF7B2C4A4565E8F5581'
    arm64 = '21DED41CF725DEC14BF138F891438AFD06F5363FE8B2477049E7262BD7238CE2'
}[$Architecture]
$serverName = "codegraph-server-win32-$Architecture.exe"
$download = $null

try {
    if (-not $OnnxArchive) {
        $download = Join-Path ([System.IO.Path]::GetTempPath()) ("codegraph-$([Guid]::NewGuid()).zip")
        Invoke-WebRequest -Uri "https://github.com/microsoft/onnxruntime/releases/download/v$onnxVersion/$onnxName.zip" -OutFile $download
        $OnnxArchive = $download
    }

    if ((Get-FileHash -LiteralPath $OnnxArchive -Algorithm SHA256).Hash -ne $expectedHash) {
        throw "ONNX Runtime $onnxVersion for Windows $Architecture archive checksum did not match."
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [System.IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $OnnxArchive).Path)
    try {
        $files = [ordered]@{
            "${onnxName}/lib/onnxruntime.dll" = 'onnxruntime.dll'
            "${onnxName}/LICENSE" = 'LICENSE-onnxruntime.txt'
            "${onnxName}/ThirdPartyNotices.txt" = 'ThirdPartyNotices-onnxruntime.txt'
        }
        foreach ($entryPath in $files.Keys) {
            $entry = $archive.GetEntry($entryPath)
            if (-not $entry) { throw "Missing entry in ONNX Runtime archive: $entryPath" }
            [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $output $files[$entryPath]), $true)
        }
    } finally {
        $archive.Dispose()
    }

    Assert-PeMachine (Join-Path $output 'onnxruntime.dll') $machine
    Copy-Item -LiteralPath $server -Destination (Join-Path $output $serverName)
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot '../LICENSE') -Destination (Join-Path $output 'LICENSE-CodeGraph.txt')
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot '../NOTICE') -Destination (Join-Path $output 'NOTICE-CodeGraph.txt')
    foreach ($asset in @($serverName, 'onnxruntime.dll')) {
        $path = Join-Path $output $asset
        $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $asset" | Set-Content -LiteralPath "$path.sha256" -Encoding ascii
    }
} finally {
    if ($download -and (Test-Path -LiteralPath $download)) {
        Remove-Item -LiteralPath $download
    }
}
