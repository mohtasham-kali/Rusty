$ErrorActionPreference = "Stop"

$Repo = "mohtasham-kali/rusty"
$InstallDir = Join-Path $env:USERPROFILE ".rusty\bin"

function Get-RustyTarget {
    $arch = $env:PROCESSOR_ARCHITECTURE
    if ([System.Environment]::Is64BitOperatingSystem -and ($arch -eq "AMD64" -or $arch -eq "x86_64")) {
        return "x86_64-pc-windows-msvc"
    }
    if ($arch -eq "ARM64") {
        # Fallback to x86_64 emulation binary on Windows ARM64
        return "x86_64-pc-windows-msvc"
    }
    throw "Unsupported Windows architecture: $arch"
}

$Target = Get-RustyTarget
$ArchiveName = "rusty-$Target.zip"
$DownloadUrl = "https://github.com/$Repo/releases/latest/download/$ArchiveName"

$TempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("rusty-install-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TempDir | Out-Null

try {
    $ArchivePath = Join-Path $TempDir $ArchiveName
    Write-Host "Installing Rusty ($Target)..."
    Write-Host "Downloading $DownloadUrl"

    Invoke-WebRequest -Uri $DownloadUrl -OutFile $ArchivePath -UseBasicParsing

    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Expand-Archive -Path $ArchivePath -DestinationPath $InstallDir -Force

    # Register .rusty file icon in Windows Explorer (per-user HKCU, no admin required)
    $IcoPath = Join-Path $InstallDir "rusty.ico"
    $RustyExe = Join-Path $InstallDir "rusty.exe"
    if (Test-Path $IcoPath) {
        New-Item -Path "HKCU:\Software\Classes\.rusty" -Force | Out-Null
        Set-ItemProperty -Path "HKCU:\Software\Classes\.rusty" -Name "(Default)" -Value "Rusty.SourceFile"
        New-Item -Path "HKCU:\Software\Classes\Rusty.SourceFile" -Force | Out-Null
        Set-ItemProperty -Path "HKCU:\Software\Classes\Rusty.SourceFile" -Name "(Default)" -Value "Rusty Source File"
        New-Item -Path "HKCU:\Software\Classes\Rusty.SourceFile\DefaultIcon" -Force | Out-Null
        Set-ItemProperty -Path "HKCU:\Software\Classes\Rusty.SourceFile\DefaultIcon" -Name "(Default)" -Value "$IcoPath,0"
        New-Item -Path "HKCU:\Software\Classes\Rusty.SourceFile\shell\open\command" -Force | Out-Null
        Set-ItemProperty -Path "HKCU:\Software\Classes\Rusty.SourceFile\shell\open\command" -Name "(Default)" -Value "`"$RustyExe`" run `"%1`""
    }

    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $UserPath) {
        $UserPath = ""
    }

    $PathEntries = $UserPath -split ";" | Where-Object { $_ -ne "" }
    if ($PathEntries -notcontains $InstallDir) {
        $NewUserPath = if ($UserPath.Trim() -eq "") { $InstallDir } else { "$UserPath;$InstallDir" }
        [Environment]::SetEnvironmentVariable("Path", $NewUserPath, "User")
        Write-Host "Added $InstallDir to your User PATH."
    }

    if (($env:Path -split ";") -notcontains $InstallDir) {
        $env:Path = "$InstallDir;$env:Path"
    }

    Write-Host ""
    Write-Host "Rusty and rusty-pm installed to: $InstallDir"
    Write-Host "Restart your terminal if needed, then verify with:"
    Write-Host "  rusty info"
    Write-Host "  rusty-pm --help"
}
finally {
    if (Test-Path $TempDir) {
        Remove-Item -Recurse -Force $TempDir
    }
}

