# On call

The component's page in the portal shows who is on call now.

## Card payments fail for everyone

Open the dashboard and look at **Gateway errors**. If they started after a release, run `deploy rollback payments-api`. If not, check the status page of the card network and tell #incidents.

## Payments stay pending

Payments worker is probably behind. Run `deploy scale payments-worker --workers 8` and watch the queue shrink.
