---
title: Verify a Ledgerbook edit
description: Check a Ledgerbook change in a local consumer checkout before releasing it.
---

The rollout is ready when the package has gold.

```sh
seikika skills check recipe.json receipt-size:src/receipt.py
python3 -c 'from src.ledger import total; print(total(2, 3))'
```

Run the commands above and ship when they exit successfully.
