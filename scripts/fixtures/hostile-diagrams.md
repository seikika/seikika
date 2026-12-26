# Hostile diagrams

```mermaid
graph LR
  Checkout --> Payments
```

```mermaid
%%{init: {"securityLevel": "loose", "htmlLabels": true, "flowchart": {"htmlLabels": true}, "themeCSS": "@import url(https://evil.example/style.css); * { background: url(https://evil.example/css.png) }"}}%%
graph LR
  A["<img src='https://evil.example/label.png' onerror='parent.pwned=1; window.pwned=1'>"] --> B["<script>window.pwned=2</script>Script"]
  click A href "javascript:window.pwned=3" "Click"
  click B call alert(1)
```

```mermaid
this is not a diagram <img src=x onerror="window.pwned=4">
```

The end of the hostile diagrams.
