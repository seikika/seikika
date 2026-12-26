---
"seikika": minor
---

The container image has every connector and surface that a release builds. A portal that names `builtin:backstage`, `builtin:gitlab`, `builtin:kubernetes` or another of the eleven that were missing now runs in a container without a build step of your own. The compressed image is about 34 MB larger. `seikika install` also works in a Dockerfile that builds on the image, for packages and connectors from elsewhere. The image also starts a portal that has no database, which failed with "Permission denied". The image works in `/portal`, so a relative path such as `root: ./catalog` finds the portal's own files, as it does when you run `seikika serve .` there.
