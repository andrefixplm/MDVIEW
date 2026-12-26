<#
.SYNOPSIS
    Assina a DLL do preview handler do MDVIEW para o Smart App Control aceitar.

.DESCRIPTION
    O Windows 11 com Smart App Control (política "VerifiedAndReputableDesktop")
    só deixa o `prevhost.exe` carregar uma DLL de preview handler cuja assinatura
    seja validada no nível "Enterprise" — isto é, uma cadeia que termina numa
    autoridade certificadora raiz confiável **da máquina**.

    O script cria uma CA local de uso restrito (só assinatura de código), instala
    a raiz no store "Raiz de Certificados Confiáveis" da máquina e assina
    `mdview-preview.dll` com ela.

    Precisa ser executado como administrador (o store da máquina exige elevação).

.PARAMETER Dll
    Caminho da DLL a assinar. Padrão: C:\local\bin\mdview-preview.dll

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File .\tools\sign-preview-dll.ps1
#>
[CmdletBinding()]
param(
    [string]$Dll = 'C:\local\bin\mdview-preview.dll',
    [string]$Subject = 'CN=MDVIEW Local Code Signing'
)

$ErrorActionPreference = 'Stop'

$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = New-Object Security.Principal.WindowsPrincipal($identity)
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Error 'Execute este script como administrador (elevado).'
    exit 1
}

if (-not (Test-Path $Dll)) {
    Write-Error "DLL nao encontrada: $Dll"
    exit 1
}

Write-Host '== 1/4  criando a CA local de assinatura de codigo ==' -ForegroundColor Cyan
$cert = Get-ChildItem Cert:\LocalMachine\My |
    Where-Object { $_.Subject -eq $Subject -and $_.HasPrivateKey } |
    Sort-Object NotBefore -Descending |
    Select-Object -First 1

if (-not $cert) {
    $cert = New-SelfSignedCertificate `
        -Type CodeSigningCert `
        -Subject $Subject `
        -CertStoreLocation 'Cert:\LocalMachine\My' `
        -KeyUsage DigitalSignature `
        -KeyAlgorithm RSA `
        -KeyLength 2048 `
        -HashAlgorithm SHA256 `
        -NotAfter (Get-Date).AddYears(5)
    Write-Host "   criado: $($cert.Thumbprint)"
} else {
    Write-Host "   reutilizando: $($cert.Thumbprint)"
}

Write-Host '== 2/4  instalando a raiz no store confiavel da maquina ==' -ForegroundColor Cyan
$tmp = Join-Path $env:TEMP 'mdview-local-root.cer'
[System.IO.File]::WriteAllBytes($tmp, $cert.RawData)
$already = Get-ChildItem Cert:\LocalMachine\Root |
    Where-Object { $_.Thumbprint -eq $cert.Thumbprint }
if ($already) {
    Write-Host '   ja estava instalada.'
} else {
    # -f evita o aviso interativo de instalacao no store Root.
    certutil -addstore -f Root $tmp | Out-Null
    Write-Host '   instalada.'
}

Write-Host '== 3/4  assinando a DLL ==' -ForegroundColor Cyan
$sig = Set-AuthenticodeSignature -FilePath $Dll -Certificate $cert -HashAlgorithm SHA256
if ($sig.Status -ne 'Valid') {
    Write-Warning "Assinatura: $($sig.Status) - $($sig.StatusMessage)"
} else {
    Write-Host "   assinada com $($cert.Thumbprint)"
}
Write-Host "   Chain status: $((Get-AuthenticodeSignature -FilePath $Dll).Status)"

Write-Host '== 4/4  testando a carga da DLL pelo COM ==' -ForegroundColor Cyan
$log = 'C:\local\bin\mdview-preview.log'
if (Test-Path $log) { [System.IO.File]::WriteAllText($log, '') }
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class MdviewCoProbe {
  [DllImport("ole32.dll")]
  public static extern int CoCreateInstance(ref Guid clsid, IntPtr pUnkOuter, uint clsctx, ref Guid iid, out IntPtr ppv);
}
'@
$clsid = [Guid]'2C6F8A1D-5B47-4E93-9C28-7A1F3D6E0B58'
$iid = [Guid]'8895b1c6-b41f-4c1c-a562-0d564250836f'
$ptr = [IntPtr]::Zero
$hr = [MdviewCoProbe]::CoCreateInstance([ref]$clsid, [IntPtr]::Zero, 1, [ref]$iid, [ref]$ptr)
Write-Host ("   CoCreateInstance = 0x{0:X8}" -f $hr)
if ($hr -eq 0) {
    Write-Host '   OK: a DLL foi carregada pelo COM.' -ForegroundColor Green
} else {
    Write-Host ("   FALHOU: " + (New-Object System.ComponentModel.Win32Exception($hr)).Message) -ForegroundColor Red
}
Start-Sleep -Milliseconds 500
if (Test-Path $log) {
    Write-Host '   log do handler:'
    Get-Content $log | ForEach-Object { Write-Host "     $_" }
}
