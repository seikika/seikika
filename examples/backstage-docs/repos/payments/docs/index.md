# Payments service

Payments takes card payments for checkout and refunds them. It keeps no card numbers: the
card processor holds them, and this service stores the processor's token.

![Checkout calls payments, which calls the card processor](img/flow.svg)

!!! warning "On call"
    Page the payments team before you replay a failed batch. A replay charges cards again
    unless every request keeps its idempotency key.

| Environment | Card processor | Real charges |
|---|---|---|
| Staging | Sandbox | No |
| Production | Live | Yes |

Next, read how to [issue a refund](guides/refunds.md#partial-refunds).
