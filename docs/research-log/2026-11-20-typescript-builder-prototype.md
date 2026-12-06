---
date: 2026-11-20
commit: 64acb34df4
---

# TypeScript builder prototype

**Checked:** TypeScript builder prototype (`experiments/typescript-builder`, TypeScript 7.0.2, tsx 4.23.15)

Rebuilds the reference `seikika.yaml` identically (598 canonical lines; a one-value change is detected); output passes the manifest schema; 8/8 deliberate mistakes are compile errors after adding `NoInfer`; tsc 0.38 s, print 0.34 s
