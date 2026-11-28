import { respond } from "../../../lib/agent-catalog";

export function getStaticPaths() {
  const documents = import.meta.glob<string>("../../../evidence/*.md", {
    eager: true,
    query: "?raw",
    import: "default",
  });
  return Object.entries(documents).map(([path, markdown]) => ({
    params: { id: path.split("/").pop()!.slice(0, -3) },
    props: { markdown },
  }));
}

export function GET({ props }: { props: { markdown: string } }) {
  return respond(props.markdown, "text/markdown");
}
