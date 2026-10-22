# Instalador do MDVIEW para Windows

## Pré-requisitos

- Rust com a toolchain MSVC instalada.
- Inno Setup 6.
- PowerShell 7 (`pwsh`).

## Gerar

Na raiz do repositório, execute:

```powershell
pwsh installer\build.ps1
```

O instalador será salvo em `dist\MDVIEW-Setup-<versão>-x64.exe`. O script compila o aplicativo e baixa o bootstrapper do WebView2 quando necessário.

## Instalar e desinstalar

Execute o instalador com duplo clique. Para instalação silenciosa:

```powershell
MDVIEW-Setup-<versão>-x64.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

Para desinstalar, use **MDVIEW** em **Aplicativos instalados** nas Configurações do Windows ou execute o desinstalador criado na pasta de instalação.

O executável não é assinado; o SmartScreen pode exibir um aviso durante a instalação.
