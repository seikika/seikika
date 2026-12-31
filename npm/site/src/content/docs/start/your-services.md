---
title: See your own services in a portal
description: Turn the repositories on your laptop into a developer portal with owners and teams, without a database, a sign-in provider or an account.
availability:
  requires: [catalog-files]
sidebar:
  order: 1
---

Follow this page to open a developer portal on your own machine with your own services in it. Each service has a page with its owner and what it depends on. You need a terminal on macOS or Linux, Git, and a directory that holds a checkout of each repository. You do not need Backstage, Docker, a database or a source build.

The portal reads `catalog-info.yaml` files, the format that Backstage uses. If you later choose Backstage, your files work there too.

![A portal page for a service called Checkout. It shows its owner Payments, its lifecycle, the shop that uses it and the ledger it depends on.](/start/your-services.png)

## 1. Install the command

```sh
base=https://github.com/seikika/seikika/releases/latest/download
curl -fsSL "$base/seikika-cli-installer.sh" -o seikika-installer.sh
sh seikika-installer.sh
```

The installer puts one program, `seikika`, in `~/.cargo/bin` and prints how to add that directory to your `PATH`. Then check the version:

```sh
seikika --version
```

For Windows or pinned versions, see [Install Seikika](/start/install/).

## 2. Describe your services

Every service needs a `catalog-info.yaml` in its repository, and every service needs an owner. The examples use `~/code` for the directory of checkouts.

Write one file for each service:

```yaml
# ~/code/checkout/catalog-info.yaml
apiVersion: backstage.io/v1alpha1
kind: Component
metadata: {name: checkout, description: Takes a cart to a paid order}
spec: {type: service, lifecycle: production, owner: payments}
```

Put the teams and people in one more directory, `~/code/org`. It does not have to be a Git repository. Add more teams and people to the same file, separated by `---`:

```yaml
# ~/code/org/org.yaml
apiVersion: backstage.io/v1alpha1
kind: Group
metadata: {name: payments}
spec: {type: team, children: []}
---
apiVersion: backstage.io/v1alpha1
kind: User
metadata: {name: ada}
spec: {profile: {email: ada@acme.example}, memberOf: [payments]}
```

**If your repositories have `CODEOWNERS` files, you can draft the files instead.** First write down who is in which team, with one line for each membership:

```text
team,email
payments,ada@acme.example
web,grace@acme.example
```

Save it as `teams.csv`. The first command shows what the second one writes:

```sh
seikika catalog draft ~/code --members teams.csv --dry-run
seikika catalog draft ~/code --members teams.csv
```

The command lists the repositories that have no `CODEOWNERS` file and skips them. Write those files by hand. It writes `unknown` for type and lifecycle, which your teams can correct later. This needs release 0.21 or later.

**If nobody owns a service,** still write a name, such as `owner: nobody-yet`. The service's page then says that this owner is not in the catalog.

These files are new, uncommitted files in your checkouts. Nothing is sent anywhere.

## 3. Create and open the portal

```sh
seikika init portal --name acme --from-catalog ~/code --org-from org
seikika install portal
seikika serve portal
```

`init` writes the configuration to a new `portal` directory. `install` downloads the connectors and the permission server from GitHub and checks them against checksums. `serve` keeps running and prints its address.

`init` also prints commands that use a database and tokens. It warns that a group is missing and that there is no administrator. All of that is for a shared portal, and you can ignore it here.

Open `http://127.0.0.1:8080/?as=ada@acme.example` with the email of a person in your files. The home page lists what that person's team owns. Select **Component** to see every service. If the page says `identity-unmapped`, no person in `org.yaml` has that email.

**Keep this portal on your own machine.** It has no sign-in: whoever can open the address can choose any person after `?as=`. It keeps the catalog in memory and reads your files again when it starts.

## 4. Change something

Add a dependency to one of your files, inside `spec`:

```yaml
dependsOn: ["component:ledger"]
```

Save the file, wait a few seconds and reload the page. It shows the new line, and the page of `ledger` lists what uses it.

## If a service is missing

Look at the terminal where `serve` runs. A line that contains `WARN` names the file and what is wrong with it, such as `has no spec.owner`. Correct the file. You do not need to restart the portal.

If no line names the service, check that its repository has a `catalog-info.yaml` at the top. From release 0.21, `init` lists the repositories without one.

If the address is in use, choose another with `--listen 127.0.0.1:8090`.

## Decide what comes next

Commit the `catalog-info.yaml` files when you are happy with them. A shared portal reads the same files.

| You want to | Read |
| --- | --- |
| Give the portal to your team, with sign-in and a database | [Build a shared portal from catalog files](/operators/catalog-files/) |
| Show builds, incidents and code quality on each service | [Connect your tools](/operators/tool-panels/) |
| Show documentation and API definitions | [Show documentation](/operators/documentation/) |
| Know the risks before you invest more time | [Questions to ask before you choose Seikika](/compare/choosing/) |
| Compare it with Backstage | [Seikika vs Backstage](/compare/backstage/) |

To remove everything, stop the server with **Ctrl+C**. Delete the `portal` directory, the files you added to your checkouts, and `~/.cache/seikika`.
