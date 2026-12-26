# Definições do Projeto — MDVIEW

## Objetivo

Oferecer um visualizador de Markdown **simples, rápido e bonito** para Windows,
que funcione tanto como aplicativo standalone quanto como parte natural do
Explorer (duplo-clique, "Abrir com", menu de contexto e, no futuro, painel de
visualização).

## Escopo

**Dentro (v1):**
- Renderização de GFM: tabelas, tasklists, footnotes, alertas, matemática em `$…$`, realce de sintaxe.
- Índice lateral, busca na página, tema claro/escuro, live reload ao salvar o arquivo.
- Navegação entre arquivos `.md` relativos, com histórico.
- Imagens locais referenciadas pelo documento.
- Integração HKCU com o Explorer e instância única.
- Instalador Windows x64 por usuário (sem administrador), com desinstalador.
- Identidade visual própria (M↓, gradiente azul→violeta) nos ícones do app, do `.md` e da janela.

**Fora (por enquanto):**
- Edição de Markdown (o app só visualiza).
- Sincronização, nuvem, plugins.
- Instalador para todos os usuários (HKLM) e build ARM64.
- Assinatura de código.
- Abas e drag & drop (planejados, não entraram na v1).

## Decisões de arquitetura

| Decisão | Motivo |
|---|---|
| **Rust** | Binário pequeno, abertura rápida, bom suporte a Windows (`windows-rs`). Go foi descartado por COM mais trabalhoso e por não estar instalado. |
| **Inno Setup, por usuário** | Instala em `%LOCALAPPDATA%\Programs\MDVIEW` e usa HKCU, como o próprio app já faz. Sem administrador, sem HKLM e sem mudar o código de registro para outro escopo. Atualização no lugar via `AppId` fixo e `CloseApplications`. |
| **WebView2 Bootstrapper** | O instalador verifica o WebView2 e, se faltar, roda o bootstrapper Evergreen embutido. Não embutimos o runtime inteiro para manter o instalador pequeno. |
| **Ícones gerados por script** | `branding/generate.py` só usa Pillow e é reproduzível. Ícones em `assets/icon`, incluindo `window-64.rgba` embutido com `include_bytes!`. |
| **wry + tao** (WebView2 direto) | Renderização HTML/CSS usando o WebView2 já presente no Windows. Sem Tauri: o app não precisa de seu framework de empacotamento e de atualização, que não são necessários para um visualizador simples. |
| **comrak** para Markdown | Implementação de GFM com extensões e saída HTML segura por padrão. |
| **syntect com classes CSS** | Permite trocar claro/escuro só com CSS, sem reprocessar o código. |
| **HTML cru escapado pelo comrak** | `render.unsafe` fica `false`, então HTML do Markdown vira texto. Não há sanitizador separado: a própria opção do comrak é a barreira. |
| **Assets embutidos** (`include_str!`) | Um único executável, funciona offline. |
| **Uma janela por arquivo** | Mais simples de implementar que abas; o histórico Alt+←/→ cobre a navegação entre `.md`. |
| **Protocolo interno só para imagens** | `mdview.localhost` serve apenas extensões de imagem, para que um `.md` não leia arquivos arbitrários. |
| **Instância única por TCP em loopback** | Sem dependências extras e sem privilégios. Qualquer processo local pode enviar caminhos; o efeito é só abrir o arquivo indicado. |
| **Registro só em HKCU** | Não exige administrador. O app padrão continua sendo escolha do usuário (o Windows protege o UserChoice). |
| **Observar a pasta, não o arquivo** | Editores que salvam por renomeação quebrariam um watcher no arquivo. |

## Módulos

- `mdview-core` — puro: Markdown → HTML. Não depende de janela; é testável sem GUI.
- `mdview-app` — tudo que toca o sistema: janelas, IPC, arquivos, registro, rede local.
- Planejado: `mdview-preview` (DLL COM para o Preview Handler do Explorer).

## Fluxo de comunicação

1. Página → app: `window.ipc.postMessage(JSON)` com tipos `open`, `external`, `shortcut`, `ready`.
2. App → página: `evaluate_script("window.mdview.setBody(...)")` no live reload.
3. Imagens: o núcleo reescreve `src` para `http://mdview.localhost/<caminho codificado>` (no Windows).

## Convenções

- Código, comentários e textos de interface em **português brasileiro**.
- Mensagens de erro para o usuário em português; identificadores em inglês quando técnicos.
- Testes unitários ficam junto ao código (`#[cfg(test)]`).
- Nenhum arquivo de usuário é gravado pelo app; a única escrita é o registro HKCU
  pelo comando `--register`.

## Segurança

- HTML do Markdown escapado; sem script de conteúdo.
- Protocolo de imagens restrito a extensões de imagem e a arquivos existentes.
- Links externos abrem via `explorer.exe` com o URL como argumento direto (sem shell).
- A instância única aceita caminhos em `127.0.0.1` sem autenticação; o risco é limitado a abrir arquivos indicados por processos locais.

## Integrações externas

- **WebView2 Runtime** (Microsoft) — obrigatório para renderizar.
- **Registro do Windows (HKCU)** — associações e verbos; usa `reg.exe`.
- **Explorer** — recebe o caminho pelo verbo registrado (`"%1"`).
- Nenhuma chamada de rede pelo app.

## Dependências principais

| Crate | Uso |
|---|---|
| comrak 0.57 | Markdown → HTML |
| syntect (via comrak) | realce de sintaxe |
| tao 0.37 / wry 0.57 | janela e WebView2 |
| notify 8 | live reload |
| rfd 0.17 | diálogo "Abrir arquivo" |
| serde_json, percent-encoding | IPC e URLs |

## Atualização de 2026-12-26 (ORDEM-011)

Substitui o que acima disser "uma janela por arquivo": o app usa uma janela única
com abas. A casca é servida dos bytes embutidos em `http://mdview.localhost/_app/`,
o estado pertence ao Rust (`%APPDATA%\MDView\estado.json`) e Mermaid/KaTeX vão
embutidos no executável. Contrato e decisões em `ORDEM-011_PLANO.md`.
