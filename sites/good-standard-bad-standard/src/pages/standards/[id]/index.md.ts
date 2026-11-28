import type { GetStaticPaths, InferGetStaticPropsType } from "astro";
import { markdown, respond, sortedEntries } from "../../../lib/agent-catalog";

export const getStaticPaths = (async () =>
  (await sortedEntries()).map((entry) => ({
    params: { id: entry.id },
    props: { entry },
  }))) satisfies GetStaticPaths;

export function GET({
  props,
}: {
  props: InferGetStaticPropsType<typeof getStaticPaths>;
}) {
  return respond(markdown(props.entry), "text/markdown");
}
