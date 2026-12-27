#requires -Version 7.2
# Проверяем файл без запуска. В stdout возвращаем только SHA-256 для проверки перед публикацией.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [switch]$RequireSignPath
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows) { throw 'Для проверки Authenticode нужна Windows.' }

$file = Get-Item -LiteralPath $Exe
$info = $file.VersionInfo
if ($info.ProductName -cne 'LUMA' -or $info.ProductVersion -cne $Version -or $info.FileVersion -cne $Version) {
    throw "В ресурсах EXE ожидалась LUMA $Version."
}

$signature = Get-AuthenticodeSignature -LiteralPath $file.FullName
if ($signature.Status -eq 'NotSigned' -and !$RequireSignPath) {
    Write-Warning 'EXE без подписи издателя Windows. Файл .sig проверяет только обновление LUMA.'
} else {
    if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode') {
        throw "Нет действительной встроенной подписи Authenticode ($($signature.Status))."
    }
    if (!$signature.TimeStamperCertificate) { throw 'Нет метки времени Authenticode.' }
    $publisher = $signature.SignerCertificate.GetNameInfo('SimpleName', $false)
    if ($RequireSignPath -and $publisher -cne 'SignPath Foundation') {
        throw "Неожиданный издатель Windows: $publisher."
    }
    Write-Host "Authenticode: $publisher"
}
(Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
