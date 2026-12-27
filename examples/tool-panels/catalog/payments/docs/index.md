# How a payment works

```mermaid
sequenceDiagram
  Web shop->>Payments: charge
  Payments->>Card network: authorize
  Card network-->>Payments: approved
  Payments-->>Web shop: receipt
```

A charge that the card network refuses is not tried again.
