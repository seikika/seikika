# Federal delivery standards

The platform team owns the delivery standards for active GitLab repositories. The fleet scanner
reads their default branches. Teams can run the same standards in a checkout before pushing.

## Repository readiness

<!-- seikika:guide repository-readiness -->
Maintain a regular `README.md` at the repository root with the repository's purpose and the
commands a maintainer needs to get started. Add a root `CODEOWNERS` naming the team responsible
for the default review path. Keep the files in Git. The check measures their presence and file
type. Maintainers review the accuracy of the instructions and owner assignments.

Run `seikika report seikika.json --all` and open **Repository readiness** to verify the outcomes
before pushing.
<!-- /seikika:guide repository-readiness -->

## Security contact

<!-- seikika:guide security-contact -->
Maintain a regular `SECURITY.md` at the repository root with a monitored, private reporting
channel. Check with the platform security team before changing the contact route. The check
measures the presence and file type. Maintainers verify the channel is monitored.
<!-- /seikika:guide security-contact -->

[Shared standards design](../../../docs/design/federated-storage.md#shared-standards)
