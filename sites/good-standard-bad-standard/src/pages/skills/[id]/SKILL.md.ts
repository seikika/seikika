import { renderSkill } from "../../../lib/agent-skill";
import type {
  APIContext,
  GetStaticPaths,
  InferGetStaticPropsType,
} from "astro";
import { respond, sortedEntries } from "../../../lib/agent-catalog";

export const getStaticPaths = (async () =>
  (await sortedEntries()).map((entry) => ({
    params: { id: entry.id },
    props: { entry },
  }))) satisfies GetStaticPaths;

export function GET({
  props,
  site,
  url,
}: APIContext<InferGetStaticPropsType<typeof getStaticPaths>>) {
  return respond(renderSkill(props.entry, site ?? url).body, "text/markdown");
}
