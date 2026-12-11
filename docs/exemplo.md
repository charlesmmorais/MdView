# Relatório de Contratações

Visualização **instantânea** de Markdown — com *tabelas*, `código`, fórmulas, diagramas e sumário lateral.

## Status

- [x] Termo de referência aprovado
- [x] Pesquisa de preços concluída
- [ ] Publicação do edital

| Item | Fundamento | Valor estimado |
|------|------------|---------------:|
| Licenças de software | Lei 13.303/2016 | R$ 1.250.000,00 |
| Suporte técnico | RILC | R$ 340.000,00 |

## Fluxo

```mermaid
flowchart LR
  A[Demanda] --> B{Aprovada?}
  B -- Sim --> C[Termo de Referência]
  B -- Não --> D[Arquivar]
  C --> E((Licitação))
```

## Cálculo

O preço de referência é a média saneada:

$$\bar{p} = \frac{1}{n}\sum_{i=1}^{n} p_i$$

## Código

```rust
fn media(precos: &[f64]) -> f64 {
    precos.iter().sum::<f64>() / precos.len() as f64
}
```
