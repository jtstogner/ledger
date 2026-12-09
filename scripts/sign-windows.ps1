<#
.SYNOPSIS
    Signs a Windows executable or installer with the project code-signing PFX.
.DESCRIPTION
    Invoked by Tauri's bundle.windows.signCommand (via %1) and by the CI
    post-build verification step so ledger-desktop.exe, NSIS uninstallers,
    *-setup.exe installers, and *.msi packages are all Authenticode-signed.
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$TargetFile
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $TargetFile -PathType Leaf)) {
    throw "Target file to sign does not exist: $TargetFile"
}

$resolvedTarget = (Resolve-Path -LiteralPath $TargetFile).Path
$pfxPath = $env:WINDOWS_PFX_PATH
$pfxPassword = $env:WINDOWS_CERTIFICATE_PASSWORD

if ([string]::IsNullOrWhiteSpace($pfxPath) -or -not (Test-Path -LiteralPath $pfxPath -PathType Leaf)) {
    throw "WINDOWS_PFX_PATH is unset or does not point to an existing .pfx file."
}

if ([string]::IsNullOrWhiteSpace($pfxPassword)) {
    throw "WINDOWS_CERTIFICATE_PASSWORD environment variable is unset or empty."
}

function Find-SignTool {
    $kitsBinRoot = "C:\Program Files (x86)\Windows Kits\10\bin"
    $archOrder = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") {
        @("arm64", "x64", "x86")
    } else {
        @("x64", "x86", "arm64")
    }

    if (Test-Path -LiteralPath $kitsBinRoot -PathType Container) {
        $versionDirs = Get-ChildItem -LiteralPath $kitsBinRoot -Directory |
            Sort-Object {
                $parsed = $null
                if ([version]::TryParse($_.Name, [ref]$parsed)) { $parsed } else { [version]"0.0" }
            } -Descending

        foreach ($verDir in $versionDirs) {
            foreach ($arch in $archOrder) {
                $candidate = Join-Path (Join-Path $verDir.FullName $arch) "signtool.exe"
                if (Test-Path -LiteralPath $candidate -PathType Leaf) {
                    return $candidate
                }
            }
        }
    }

    $cmd = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($cmd -and $cmd.Source) {
        return $cmd.Source
    }

    throw "Unable to locate signtool.exe in Windows Kits 10 or PATH."
}

$signTool = Find-SignTool
$timestampUrls = @(
    "http://timestamp.digicert.com",
    "http://timestamp.sectigo.com"
)

$signed = $false
$lastExitCode = 1

foreach ($tsUrl in $timestampUrls) {
    Write-Host "Signing '$([IO.Path]::GetFileName($resolvedTarget))' using timestamp server $tsUrl..."
    $signArgs = @(
        "sign",
        "/f", $pfxPath,
        "/p", $pfxPassword,
        "/fd", "sha256",
        "/tr", $tsUrl,
        "/td", "sha256",
        "/d", "Ledger",
        "/v", $resolvedTarget
    )
    & $signTool @signArgs
    $lastExitCode = $LASTEXITCODE
    if ($lastExitCode -eq 0) {
        $signed = $true
        break
    }
    Write-Host "::warning::signtool.exe exited with code $lastExitCode for timestamp server $tsUrl; trying fallback if available."
}

if (-not $signed) {
    throw "signtool.exe failed to sign '$resolvedTarget' (last exit code: $lastExitCode)."
}

$sig = Get-AuthenticodeSignature -FilePath $resolvedTarget
if ($sig.Status -eq "NotSigned" -or $null -eq $sig.SignerCertificate) {
    throw "Post-sign verification failed: '$resolvedTarget' is not signed (Status: $($sig.Status))."
}

$fileName = [IO.Path]::GetFileName($resolvedTarget)
if (-not [string]::IsNullOrWhiteSpace($env:WINDOWS_SIGN_LOG)) {
    "$fileName|$($sig.SignerCertificate.Thumbprint)|$resolvedTarget" |
        Out-File -FilePath $env:WINDOWS_SIGN_LOG -Append -Encoding utf8NoBOM
}

Write-Host "Signed '$fileName' | Subject: $($sig.SignerCertificate.Subject) | Thumbprint: $($sig.SignerCertificate.Thumbprint) | Status: $($sig.Status)"
