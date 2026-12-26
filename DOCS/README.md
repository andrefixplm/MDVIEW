# MDVIEW

Visualizador rápido de arquivos Markdown para Windows, standalone e integrado ao
Explorer. Escrito em Rust, usa WebView2 (já presente no Windows 10/11) para a
renderização.

## Requisitos

- Windows 10 ou 11 com WebView2 Runtime (padrão no Windows 11)
- Rust stable com toolchain MSVC (`rustup default stable-x86_64-pc-windows-msvc`)
- Visual Studio Build Tools com o workload "Desenvolvimento para desktop com C++"
  (fornece o `link.exe`)
- Inno Setup 6 para gerar o instalador (`winget install JRSoftware.InnoSetup`)

## Compilar e executar

```powershell
cd D:\W\DEV\GENERAL_TOOLS\MDVIEW

cargo test -p mdview-core                 # testes do renderizador
cargo run -p mdview-app -- tests\fixtures\amostra.md
cargo build --release -p mdview-app       # executável em target\release\mdview.exe
pwsh installer\build.ps1                  # instalador em dist\MDVIEW-Setup-<versão>-x64.exe
```

## Instalador

`installer\build.ps1` compila o app em release, baixa o bootstrapper do WebView2
para `installer\redist\` (se faltar) e chama o ISCC com `installer\mdview.iss`.
O instalador é **por usuário** (sem administrador): instala em
`%LOCALAPPDATA%\Programs\MDVIEW`, registra o app em HKCU e tem desinstalador.
Na tela de tarefas, "Associar .md" define o MDVIEW como padrão; a alternativa
"Mostrar 'Abrir com MDVIEW' sem mudar o padrão" usa `--register --no-default`.

Instalação silenciosa:

```powershell
MDVIEW-Setup-0.1.0-x64.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

O executável não é assinado: o SmartScreen pode avisar na primeira execução.

## Uso

```powershell
mdview arquivo.md ...        # abre cada arquivo em uma janela
mdview                       # tela inicial (Ctrl+O para abrir)
mdview --register            # associa .md/.markdown ao MDVIEW (usuário atual)
mdview --register --no-default  # igual, mas sem tomar o app padrão de .md
mdview --unregister          # remove a integração
mdview --register-preview    # preview handler (painel Alt+P do Explorer)
mdview --unregister-preview  # remove o preview handler
```

Uma segunda chamada de `mdview arquivo.md` entrega o arquivo à instância já
aberta e encerra.

### Preview no Explorer

O painel de pré-visualização (Alt+P) mostra o `.md` renderizado pelo MDVIEW. O
registro é por usuário (HKCU), sem administrador, e a `mdview-preview.dll` precisa
ficar ao lado do `mdview.exe`.

> **Atenção:** com o Smart App Control ligado, o Windows bloqueia a carga de DLLs de
> preview handler sem assinatura de nível Enterprise. O registro funciona, mas o
> preview não abre até desligar o Smart App Control ou assinar a DLL. Detalhes em
> [`PREVIEW_HANDLER.md`](PREVIEW_HANDLER.md).

### Atalhos

| Atalho | Ação |
|---|---|
| Ctrl+F | Localizar no documento |
| Enter / Shift+Enter | Próximo / anterior resultado |
| Esc | Fechar a busca |
| Ctrl+O | Abrir arquivo |
| Ctrl+T | Nova janela |
| Ctrl+W | Fechar janela |
| Alt+← / Alt+→ | Voltar / avançar na navegação entre arquivos |

Links para outros `.md` (relativos) abrem no próprio app. Links `http(s)` e
`mailto:` abrem no navegador padrão.

## Estrutura

```text
MDVIEW/
  Cargo.toml                  workspace
  crates/
    mdview-core/              renderização Markdown → HTML (sem janela)
      src/lib.rs
    mdview-app/               executável `mdview`
      build.rs                embute ícones e metadados no .exe (Windows)
      src/main.rs             event loop, IPC da página, comandos de linha
      src/viewer.rs           janelas, histórico e live reload
      src/protocol.rs         serve imagens locais (só extensões de imagem)
      src/instance.rs         instância única por TCP em 127.0.0.1:47832
      src/registry.rs         integração com o Explorer (HKCU)
    mdview-preview/          DLL COM do preview handler (Alt+P)
      src/lib.rs              IPreviewHandler + IInitializeWithFile + WebView2
      src/tests.rs            teste ponta a ponta da sequência do shell
  assets/
    app.css                   tema claro/escuro e estilos do documento
    app.js                    índice, busca, links, atalhos
    icon/                     ícones do app, do .md e ícone da janela (gerados)
  branding/                   marca, guia (BRAND.md) e generate.py (só Pillow)
  installer/                  mdview.iss (Inno Setup), build.ps1, imagens do assistente
  tools/
    sign-preview-dll.ps1      assina a DLL do preview handler (administrador)
  tests/fixtures/             arquivos de exemplo para teste manual
  DOCS/                       esta documentação
```

Os arquivos de `assets/` são embutidos no executável com `include_str!`, então
o app não depende de arquivos externos em tempo de execução.

## Testes

```powershell
cargo test -p mdview-core
```

Os testes do app ainda não existem; a verificação de janela, Explorer e
instância única é manual (ver `STATUS.md`).
