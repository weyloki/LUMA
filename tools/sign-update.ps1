#requires -Version 7.2
using namespace System.Security.Cryptography
using namespace System.IO

[CmdletBinding(DefaultParameterSetName='Sign')]
param(
    [Parameter(Mandatory, ParameterSetName='Init')][switch]$Initialize,
    [Parameter(Mandatory, ParameterSetName='Sign')]
    [Parameter(Mandatory, ParameterSetName='Verify')][string]$Exe,
    [Parameter(Mandatory, ParameterSetName='Sign')]
    [Parameter(Mandatory, ParameterSetName='Verify')][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [Parameter(Mandatory, ParameterSetName='Verify')][switch]$Verify
)
$ErrorActionPreference = 'Stop'
$public = Join-Path $PSScriptRoot 'update-public.key'
$signer = [ECDsa]::Create([ECCurve]::CreateFromFriendlyName('nistP256'))
$private = $null
try {
    if ($IsWindows) {
        $folder = Join-Path $env:LOCALAPPDATA 'LUMA-signing'
        $key = Join-Path $folder 'update.p8.dpapi'
    }
    if ($Initialize) {
        if (!$IsWindows -or [File]::Exists($public) -or [File]::Exists($key)) {
            throw 'Инициализация разрешена только на Windows без существующей пары ключей.'
        }
        [void][Directory]::CreateDirectory($folder)
        $private = $signer.ExportPkcs8PrivateKey()
        $protected = [ProtectedData]::Protect($private, $null, [DataProtectionScope]::CurrentUser)
        $stream = [File]::Open($key, [FileMode]::CreateNew)
        try { $stream.Write($protected) } finally { $stream.Dispose() }
        $q = $signer.ExportParameters($false).Q
        [File]::WriteAllText($public, [Convert]::ToBase64String([byte[]](@(4) + $q.X + $q.Y)))
        return
    }

    $exePath = (Resolve-Path -LiteralPath $Exe).Path
    $actual = [Diagnostics.FileVersionInfo]::GetVersionInfo($exePath).ProductVersion
    if ($IsWindows -and $actual -and $actual -ne $Version) { throw 'Версия не совпадает с EXE.' }
    $sha = (Get-FileHash -LiteralPath $exePath -Algorithm SHA256).Hash.ToLowerInvariant()
    $message = [Text.Encoding]::ASCII.GetBytes("LUMA-Windows-v1`n$Version`n$sha")
    $expected = [Convert]::FromBase64String([File]::ReadAllText($public))
    if ($expected.Length -ne 65 -or $expected[0] -ne 4) { throw 'Некорректный открытый ключ.' }
    if ($Verify) {
        $params = $signer.ExportParameters($false)
        $point = [ECPoint]::new()
        $point.X = $expected[1..32]
        $point.Y = $expected[33..64]
        $params.Q = $point
        $signer.ImportParameters($params)
        $signature = [File]::ReadAllBytes("$exePath.sig")
    } else {
        if ($env:LUMA_SIGNING_KEY) {
            $private = [Convert]::FromBase64String($env:LUMA_SIGNING_KEY)
        } elseif ($IsWindows) {
            $private = [ProtectedData]::Unprotect([File]::ReadAllBytes($key), $null, [DataProtectionScope]::CurrentUser)
        } else { throw 'Нет ключа подписи обновлений.' }
        $read = 0
        $signer.ImportPkcs8PrivateKey($private, [ref]$read)
        $q = $signer.ExportParameters($false).Q
        if (![Linq.Enumerable]::SequenceEqual([byte[]](@(4) + $q.X + $q.Y), $expected)) {
            throw 'Закрытый ключ не соответствует открытому ключу LUMA.'
        }
        $signature = $signer.SignData($message, [HashAlgorithmName]::SHA256, [DSASignatureFormat]::IeeeP1363FixedFieldConcatenation)
    }
    if (!$signer.VerifyData($message, $signature, [HashAlgorithmName]::SHA256, [DSASignatureFormat]::IeeeP1363FixedFieldConcatenation)) {
        throw 'Подпись не совпадает.'
    }
    if (!$Verify) { [File]::WriteAllBytes("$exePath.sig", $signature) }
    Write-Output "LUMA $Version SHA-256 $sha"
} finally {
    if ($private) { [Array]::Clear($private, 0, $private.Length) }
    $signer.Dispose()
}
