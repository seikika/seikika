# On call

The component's page in the portal shows who is on call now.

## The queue keeps growing

Add workers with `deploy scale order-placement --workers 8`, then look for the slow step on the dashboard. It is usually **Stock**.

## Orders fail after payment

The money is returned by itself within ten minutes. If it is not, run `orders undo ORDER_ID`.
