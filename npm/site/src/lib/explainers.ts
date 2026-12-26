import type { FlowEdge, FlowNode } from '@seikika/ui/flow-map';

/** One step of a picture whose places stay where they are: which take part, what each does, and what moves. */
export interface PictureStep {
  title: string;
  text: string;
  details: Record<string, string>;
  edges: FlowEdge[];
  off?: string[];
}

/** The picture's places as this step shows them. A place that the step does not mention stays, drawn quietly. */
export function placesAt(nodes: FlowNode[], step: PictureStep): FlowNode[] {
  return nodes.map(node => ({
    ...node,
    detail: step.details[node.id],
    state: step.off?.includes(node.id) ? 'off' : step.edges.some(e => e.from === node.id || e.to === node.id) ? 'active' : 'quiet',
  }));
}

/** A root-relative link inside the edition being read. `base` is Astro's BASE_URL. */
export const inEdition = (href: string, base: string) => href.startsWith('/') ? base.replace(/\/$/, '') + href : href;

/** The step's arrows over the ways that always exist, so an idle place still shows what it is joined to. */
export function movesAt(ways: Pick<FlowEdge, 'from' | 'to'>[], step: PictureStep): FlowEdge[] {
  const joined = (a: Pick<FlowEdge, 'from' | 'to'>, b: FlowEdge) => (a.from === b.from && a.to === b.to) || (a.from === b.to && a.to === b.from);
  return [...ways.filter(way => !step.edges.some(edge => joined(way, edge))).map(way => ({ ...way, label: '', idle: true })), ...step.edges];
}
