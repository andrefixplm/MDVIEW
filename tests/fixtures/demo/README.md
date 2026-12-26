# Projeto Aurora (dados de demonstração)

Documentação **fictícia** de um sensor de horta. Serve para testes e capturas de tela.

![Ícone de demonstração](img/logo-demo.png)

## Instalação

Leia o [guia de instalação](guias/instalacao.md) antes de ligar o sensor.

| Sensor    | Leitura | Unidade |
|:----------|--------:|:--------|
| Umidade   |      62 | %       |
| Luz       |     840 | lux     |
| Solo      |    21.5 | °C      |

## Tarefas

- [x] Montar o suporte
- [ ] Calibrar o sensor de umidade

> [!TIP]
> Calibre com o solo seco e depois molhado.

## Fórmula

A umidade relativa é $U = \frac{m_a - m_s}{m_s} \times 100$.

$$
\bar{x} = \frac{1}{n}\sum_{i=1}^{n} x_i
$$

## Fluxo

```mermaid
flowchart LR
  A[Sensor] --> B{Solo seco?}
  B -- sim --> C[Regar]
  B -- não --> D[Esperar]
```

## Código

```rust
fn umidade(bruto: u16) -> f32 {
    bruto as f32 / 1023.0 * 100.0 // converte leitura
}
```

---

## Próximos passos

Veja a [calibração avançada](guias/avancado/calibracao.md).
