---
availability:
  requires: [scim-provisioning]
title: Bring in people from Entra ID or Okta
description: Provision users and groups from Microsoft Entra ID or Okta with SCIM, match them at sign-in, and check that removed access ends.
sidebar:
  order: 14
---

Someone moves to another team. When do they lose access to the old team's data?

Your identity provider sends membership changes to the [SCIM connector](/connectors/scim/). The portal stores the changes and applies them at the next catalog update. That is when access tied to a deleted or deactivated account or a former group membership ends.

This setup was tested with the requests that Microsoft and Okta document, with an independent SCIM test client and with processes that were killed in the middle of changes. **No one has tried it with a real Entra ID or Okta tenant yet.** Start with one test user and one test group, and follow [Check that removed access ends](#check-that-removed-access-ends) before you rely on it.

## Before you start

You need:

- a [shared portal](/operators/deploy/) with Postgres and an [authorization model](/operators/access/#configure-permissions)
- the `seikika-connector-scim` program from the portal's release
- an HTTPS address for the connector that the provider can reach from the internet
- permission to add an application in Entra ID or Okta

## 1. Map people and groups

Add the connector and these two kinds to `seikika.yaml`.

```yaml
connectors:
  - name: idp
    package: builtin:scim
    runtime: remote
    records: [user, group]

kinds:
  - name: User
    identityFrom: [connector:idp]
    sources: {default: [connector:idp]}
    map:
      - from: idp/user
        id: "'user:' + record.login"
        set: >-
          {'name': record.name, 'email': record.email,
           'externalIds': has(record.externalId) ? ['idp:' + record.externalId] : []}
  - name: Group
    identityFrom: [connector:idp]
    sources: {default: [connector:idp]}
    map:
      - from: idp/group
        id: "'group:' + record.slug"
        set: >-
          {'title': record.displayName, 'members': record.members,
           'memberGroups': has(record.memberGroups) ?
             record.memberGroups.map(g, 'group:' + g) : []}
```

A group's ID is its lowercase display name with hyphens for spaces, so **Payments Team** becomes `group:payments-team`. Renaming the group changes the ID, and permissions that name the old ID stop applying.

## 2. Start the connector

The connector needs two secrets. One lets it write to the portal. The other lets the provider write to the connector.

1. On the portal, set `SEIKIKA_CONNECTOR_TOKENS` to `idp=<first secret>`.
2. Start the connector with both secrets.

   ```bash
   export SEIKIKA_CONNECTOR_TOKEN=<first secret>
   export SEIKIKA_SCIM_TOKEN=<second secret>
   seikika-connector-scim \
     --seikika https://portal.example.com \
     --listen 127.0.0.1:9100
   ```

3. Put an HTTPS proxy in front of it, for example at `https://scim.example.com`.

The connector prints `ready with 0 users and 0 groups` when it has read its state from the portal. It keeps nothing on its own disk, so you can restart it or run two of them behind the proxy.

## 3. Connect the provider

### Microsoft Entra ID

1. In the Entra admin center, open **Enterprise applications** and create an application that is not in the gallery.
2. Under **Provisioning**, choose automatic provisioning. Enter `https://scim.example.com/scim/v2` as the tenant URL and the second secret as the secret token. Select **Test Connection**.
3. In the user attribute mapping, change the source of `externalId` from `mailNickname` to `objectId`. The object ID never changes, and sign-in uses it in step 4.
4. Assign the users and groups that the portal should have, then start provisioning.

Entra ID sends changes in cycles of about 40 minutes. Use **Provision on demand** for a change that cannot wait. It provisions the direct members of a group that you assign. It does not provision members of groups inside that group, so assign those groups as well.

### Okta

1. In the Okta admin console, create an app integration and turn on SCIM provisioning for it.
2. Enter `https://scim.example.com/scim/v2` as the base URL and `userName` as the unique identifier field. Choose the HTTP header authentication mode with the second secret.
3. Under **To App**, turn on **Create Users**, **Update User Attributes** and **Deactivate Users**.
4. Assign people to the application, and add the groups under **Push Groups**.

Okta sends a change when it happens. If the portal cannot store it, Okta lists a failed task. Retry the task from the dashboard, because Okta does not repeat it by itself.

## 4. Match people when they sign in

Emails and logins can change, and someone new can get an old one. Match people by the ID that the provider never changes. Follow [Sign people in from the browser](/operators/browser-sign-in/), and add these variables.

| Provider | Variables |
|---|---|
| Entra ID | `SEIKIKA_SUBJECT_CLAIM=oid` and `SEIKIKA_SUBJECT_EXTERNAL_ID=idp` |
| Okta | `SEIKIKA_SUBJECT_CLAIM=sub` and `SEIKIKA_SUBJECT_EXTERNAL_ID=idp` |

The portal puts `idp:` before the claim's value and looks for the one `User` that has the result in `externalIds`. If nobody has it, or two people do, the sign-in is refused. Open `/v1/me` after you sign in to see who the portal thinks you are.

## Check that removed access ends

Do this with a test user whose access comes only from one group.

1. Sign in as the test user and open a page that only the group can see.
2. Remove the user from the group in the provider. With Entra ID, provision the group on demand.
3. Reload the page. The portal answers that it does not exist.
4. Add the user again, and check that the page is back.
5. Deactivate the user in the provider, and open `/v1/me` as that user. The answer is HTTP 403.

| What happens in the provider | What the portal does |
|---|---|
| A user is deactivated, unassigned or deleted | Removes the user and takes them out of every group. Their open sessions stop working |
| A user leaves a group | Removes that membership |
| A user or group is renamed | Gives it a new ID and keeps its members and memberships |
| A user is active again | Adds the user, and the memberships that the provider still lists. Their personal access tokens work again |

A [personal access token](/operators/access/#what-happens-to-a-token-when-its-owner-leaves) stops when its owner is removed and works again if the same person is reactivated. Somebody new with the same login cannot use it. Revoke the tokens of someone who will not return.

## When something is wrong

| What you see | What to do |
|---|---|
| The provider gets `401` | Compare its token with `SEIKIKA_SCIM_TOKEN` |
| The provider gets `503` | The connector cannot store changes in the portal. Read the connector's log. It names the portal's answer |
| The provider gets `409` | Another user has that login, or another group has a name that gives the same ID. Rename one of them |
| A group has no members | Check that its members are assigned to the application too. A member counts once the user arrives |
| Sign-in is refused with `identity-unmapped` | Compare the claim's value with the user's `externalIds` in the catalog |

**After you restore the portal's database from a backup,** the provider does not know that changes were lost. Restart provisioning in Entra ID, or push all users and groups again in Okta. Until then, people who were removed since the backup have their access back.

**After an upgrade from release 0.20 or earlier,** the connector does not know the users and groups it stored before, and says so in its log. They stay in the portal, and so does their access.

1. Restart provisioning, so that the provider sends everyone.
2. When it has finished, start the connector once with `--remove-unprovisioned`. This removes everyone the provider did not send.

## Check a change to the connector

From a source checkout, [the acceptance script](https://github.com/seikika/seikika/blob/main/scripts/scim-acceptance.py) changes people and groups at random while it kills the portal and the connector. It then compares what each person can open with what they should. [All settings of the connector](/connectors/scim/reference/)
