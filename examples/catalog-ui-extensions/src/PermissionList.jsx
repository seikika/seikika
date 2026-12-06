import React from "react";

// A version 2 block: the app's GitHub permissions as a list, placed by the GitHubApp page spec.
export default function PermissionList({ fields, params }) {
  const entries = Object.entries(fields.permissions ?? {}).sort(([a], [b]) => a.localeCompare(b));
  return <section aria-label={params.title ?? "Permissions"}>
    <p className="lead">{params.text}</p>
    <ul>{entries.map(([scope, access]) => <li key={scope}><code>{scope}</code> <span className={"access " + access}>{access}</span></li>)}</ul>
  </section>;
}
