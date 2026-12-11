# Procurement Report

**Instant** Markdown viewing — with *tables*, `code`, math, diagrams and a table of contents.

## Status

- [x] Terms of reference approved
- [x] Market price research completed
- [ ] Tender notice published

| Item | Legal basis | Estimated value |
|------|-------------|----------------:|
| Software licenses | Law 13.303/2016 | $ 250,000.00 |
| Technical support | Internal rules | $ 68,000.00 |

## Flow

```mermaid
flowchart LR
  A[Request] --> B{Approved?}
  B -- Yes --> C[Terms of reference]
  B -- No --> D[Archive]
  C --> E((Tender))
```

## Math

The reference price is the trimmed mean:

$$\bar{p} = \frac{1}{n}\sum_{i=1}^{n} p_i$$

## Code

```rust
fn mean(prices: &[f64]) -> f64 {
    prices.iter().sum::<f64>() / prices.len() as f64
}
```
