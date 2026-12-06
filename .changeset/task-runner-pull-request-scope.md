---
"task-runner": minor
---

`ci-calls-tasks` counts only the commands a pull request runs in this checkout: it leaves out post-merge workflows (`pull_request: {types: [closed]}`), jobs and steps whose `if:` requires another event, steps in a working directory outside the checkout, scripts run from a second checkout, lines inside a quoted argument, and composite actions no pull-request workflow uses.
