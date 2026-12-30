# MDView by Andreunix

Visualizador rápido de arquivos Markdown para Windows, integrado ao Explorer. Feito em Rust, renderiza com o WebView2 e funciona offline.

![MDView](DOCS/evidencia/ORDEM-011/oficial-1600x900.png)

**Versão 0.2.0:** abas, arrastar e soltar, favoritos e recentes, árvore de arquivos, índice, busca na pasta, exportar HTML, imprimir/PDF, diagramas Mermaid, fórmulas KaTeX e modo apresentação.

## Compilar

Precisa de Windows 10 ou 11, Rust (MSVC) e, para o instalador, Inno Setup 6.

```powershell
cargo test --workspace
cargo build --release -p mdview-app
pwsh installer\build.ps1
```

O executável não é assinado, então o SmartScreen pode avisar na primeira execução.

Uso, atalhos e estrutura: [DOCS/README.md](DOCS/README.md).
