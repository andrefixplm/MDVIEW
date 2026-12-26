[CmdletBinding()]
param(
    [switch]$SkipCargo,
    [switch]$SkipRedist
)

$ErrorActionPreference = 'Stop'

try {
    $repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
    $installerDir = Join-Path $repoRoot 'installer'
    $exePath = Join-Path $repoRoot 'target\release\mdview.exe'
    $redistDir = Join-Path $installerDir 'redist'
    $webViewBootstrapper = Join-Path $redistDir 'MicrosoftEdgeWebview2Setup.exe'
    $distDir = Join-Path $repoRoot 'dist'

    Push-Location $repoRoot
    try {
        $metadataText = & cargo metadata --no-deps --format-version 1
        if ($LASTEXITCODE -ne 0) {
            throw "cargo metadata falhou com código $LASTEXITCODE."
        }

        $metadata = $metadataText | ConvertFrom-Json
        $appPackages = @($metadata.packages | Where-Object { $_.name -eq 'mdview-app' })
        if ($appPackages.Count -ne 1 -or [string]::IsNullOrWhiteSpace($appPackages[0].version)) {
            throw 'Não foi possível localizar a versão do pacote mdview-app em cargo metadata.'
        }
        $appVersion = [string]$appPackages[0].version

        if (-not $SkipCargo) {
            # Não embutir o caminho do usuário (registro do cargo) nas mensagens de pânico do binário.
            $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
            $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$(Join-Path $cargoHome 'registry')=cargo"
            & cargo build --release -p mdview-app
            if ($LASTEXITCODE -ne 0) {
                throw "cargo build falhou com código $LASTEXITCODE."
            }
        }
        if (-not (Test-Path -LiteralPath $exePath -PathType Leaf)) {
            throw "Executável não encontrado: $exePath. Gere-o com cargo build --release -p mdview-app ou remova -SkipCargo."
        }

        if (-not (Test-Path -LiteralPath $webViewBootstrapper -PathType Leaf)) {
            if ($SkipRedist) {
                throw "Bootstrapper do WebView2 ausente: $webViewBootstrapper. Remova -SkipRedist para baixá-lo."
            }

            New-Item -ItemType Directory -Path $redistDir -Force | Out-Null
            $downloadUrl = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703'
            try {
                Invoke-WebRequest -Uri $downloadUrl -OutFile $webViewBootstrapper
            }
            catch {
                Remove-Item -LiteralPath $webViewBootstrapper -Force -ErrorAction SilentlyContinue
                throw "Falha ao baixar o bootstrapper do WebView2 de $downloadUrl. $($_.Exception.Message)"
            }

            if (-not (Test-Path -LiteralPath $webViewBootstrapper -PathType Leaf) -or
                (Get-Item -LiteralPath $webViewBootstrapper).Length -eq 0) {
                throw "O download do bootstrapper do WebView2 não produziu um arquivo válido: $webViewBootstrapper"
            }
        }
    }
    finally {
        Pop-Location
    }

    $isccCandidates = @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    )
    $isccPath = $isccCandidates | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
    if (-not $isccPath) {
        throw 'ISCC.exe não encontrado. Instale o Inno Setup 6 com: winget install JRSoftware.InnoSetup'
    }

    New-Item -ItemType Directory -Path $distDir -Force | Out-Null
    $outputFileName = "MDVIEW-Setup-$appVersion-x64.exe"
    $isccArgs = @(
        '/Qp',
        "/DAppVersion=$appVersion",
        "/DOutputBaseFilename=MDVIEW-Setup-$appVersion-x64",
        (Join-Path $installerDir 'mdview.iss')
    )
    & $isccPath @isccArgs
    if ($LASTEXITCODE -ne 0) {
        throw "ISCC.exe falhou com código $LASTEXITCODE."
    }

    $outputPath = Join-Path $distDir $outputFileName
    if (-not (Test-Path -LiteralPath $outputPath -PathType Leaf)) {
        throw "O compilador terminou sem gerar o instalador esperado: $outputPath"
    }

    $outputFile = Get-Item -LiteralPath $outputPath
    Write-Host "Instalador gerado: $($outputFile.FullName)"
    Write-Host ("Tamanho: {0:N2} MB ({1:N0} bytes)" -f ($outputFile.Length / 1MB), $outputFile.Length)
}
catch {
    [Console]::Error.WriteLine("Erro: $($_.Exception.Message)")
    exit 1
}
