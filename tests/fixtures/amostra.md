---
titulo: Amostra do MDVIEW
---

# MDVIEW

Visualizador de Markdown **rápido** e *bonito*, com ~~nada~~ tudo que importa do GFM.

## Tabelas

| Recurso        | Status | Obs.          |
|:---------------|:------:|--------------:|
| Realce         |   ✅   | syntect       |
| Mermaid        |   ✅   | offline       |
| Fórmulas       |   ✅   | `$...$`       |

## Tarefas

- [x] Renderizar GFM
- [x] Realce de sintaxe
- [ ] Preview Handler do Explorer

## Código

```rust
fn main() {
    let nome = "MDVIEW";
    println!("Olá, {nome}!");
}
```

## Alertas

> [!NOTE]
> Links `.md` relativos abrem dentro do app, como [este outro arquivo](outro.md).

> [!WARNING]
> HTML cru é escapado: <script>alert(1)</script> não executa.

## Imagens locais

![ícone de exemplo](img/icone.png)

## Notas[^1]

[^1]: Notas de rodapé também funcionam.
