# MDVIEW

Visualizador rápido de arquivos Markdown para Windows, standalone e integrado ao
Explorer. Escrito em Rust, usa WebView2 (já presente no Windows 10/11) para a
renderização.

## Requisitos

- Windows 10 ou 11 com WebView2 Runtime (padrão no Windows 11)
- Rust stable com toolchain MSVC (`rustup default stable-x86_64-pc-windows-msvc`)
- Visual Studio Build Tools com o workload "Desenvolvimento para desktop com C++"
  (fornece o `link.exe`)

## Compilar e executar

```powershell
cd D:\W\DEV\GENERAL_TOOLS\MDVIEW

cargo test -p mdview-core                 # testes do renderizador
cargo run -p mdview-app -- tests\fixtures\amostra.md
cargo build --release -p mdview-app       # executável em target\release\mdview.exe
```

## Uso

```powershell
mdview arquivo.md ...        # abre cada arquivo em uma janela
mdview                       # tela inicial (Ctrl+O para abrir)
mdview --register            # associa .md/.markdown ao MDVIEW (usuário atual)
mdview --unregister          # remove a integração
```

Uma segunda chamada de `mdview arquivo.md` entrega o arquivo à instância já
aberta e encerra.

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
      src/main.rs             event loop, IPC da página, comandos de linha
      src/viewer.rs           janelas, histórico e live reload
      src/protocol.rs         serve imagens locais (só extensões de imagem)
      src/instance.rs         instância única por TCP em 127.0.0.1:47832
      src/registry.rs         integração com o Explorer (HKCU)
  assets/
    app.css                   tema claro/escuro e estilos do documento
    app.js                    índice, busca, links, atalhos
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
