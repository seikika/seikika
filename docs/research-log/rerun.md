# How to re-run the verifications

```bash
# Agent Plugins schemas (clone the spec repo to a scratch dir first)
python3 -c "import json,jsonschema; jsonschema.validate(json.load(open('plugins/seikika-operator/plugin.json')), json.load(open('<spec>/schemas/1.0.0/plugin.schema.json')))"
# Skills
skills-ref validate plugins/seikika-operator/skills/<skill>
# OpenFGA example: put the model from authorization.md §4.2 in authz/core.fga, an fga.mod beside it,
# and the §4.6 test file in authz/scorecards.fga.yaml, then:
fga model test --tests authz/scorecards.fga.yaml
```
