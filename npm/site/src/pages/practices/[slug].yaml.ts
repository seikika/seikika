import { library } from "../../lib/practices.mjs";

export function getStaticPaths() {
  return Object.keys(library).map(slug => ({ params: { slug } }));
}

export function GET({ params }: { params: { slug: string } }) {
  return new Response(library[params.slug].raw, { headers: { "Content-Type": "application/yaml" } });
}
