// Parent index zero identifies a direct publisher in a compact publication.
export function checkOrganizationChildren(report, publicRepositories) {
  for (const child of [...(report.children ?? []), ...(report.sourceTree ?? []).filter(row => row.parent === 0)]) {
    if (!publicRepositories.has(child.key)) {
      throw new Error("Organization child snapshots require public GitHub repository data");
    }
  }
}
