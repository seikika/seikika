import { routes, sortedEntries } from "../lib/agent-catalog";
import { scoreFor } from "../lib/scores";

import { rubric, rubricVersion, publishedOn } from "../../scoring/evidence.mjs";

export async function GET() {
  const standards = (await sortedEntries()).map(({ id, data }) => ({
    id,
    ...data,
    package: data.package ?? null,
    score: scoreFor(id),
    links: routes(id),
  }));
  return Response.json({
    version: 2,
    reviewedOn: standards.reduce(
      (latest, record) =>
        record.score.reviewedOn > latest ? record.score.reviewedOn : latest,
      publishedOn,
    ),
    rubric: { version: rubricVersion, publishedOn, dimensions: rubric },
    standards,
  });
}
