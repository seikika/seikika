# Issue a refund

Send the payment's id and an idempotency key. The [service overview](../index.md) explains
where card data lives.

=== "curl"

    ```sh
    curl -X POST https://payments.acme.example/v1/payments/pay_123/refunds \
      -H 'Idempotency-Key: 5f1c' -d '{"amount": 500}'
    ```

=== "Python"

    ```python
    client.refund("pay_123", amount=500, idempotency_key="5f1c")
    ```

## Partial refunds

Set `amount` below what was captured. You can refund a payment several times until nothing is
left of it.

## When a refund fails

??? question "The processor answered `insufficient_funds`"
    The merchant balance is too low. Retry after the next settlement with the same key.
