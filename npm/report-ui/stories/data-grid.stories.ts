import { h, type VNode } from "vue";
import PageFrame from "@seikika/ui/components/PageFrame.vue";
import DataGridFixture from "./DataGridFixture.vue";

export default { title: "Design system/Components/Data grid" };

interface Service {
  id: string;
  name: string;
  kind: string;
  owner: string;
  tier: string;
  source: string;
  notes: string;
  series?: number[];
  incidents?: number;
  level?: string;
}

const services: Service[] = [
  { id: "service:checkout", name: "Checkout", kind: "Service", owner: "Payments", tier: "critical", source: "Payments", notes: "Card capture", incidents: 4, level: "gold", series: [0, 0, 0, 0, 1, 0, 1] },
  { id: "service:refunds", name: "Refunds", kind: "Service", owner: "Payments", tier: "standard", source: "Payments", notes: "Async refunds", incidents: 1, level: "silver", series: [0, 0, 1, 0, 0, 0, 0] },
  { id: "service:catalog", name: "Catalog", kind: "Service", owner: "Commerce", tier: "standard", source: "Commerce", notes: "Product read model", incidents: 0, level: "bronze" },
  { id: "team:payments", name: "Payments", kind: "Team", owner: "Commerce", tier: "", source: "Commerce", notes: "Owns checkout" },
  { id: "service:ledger", name: "Ledger", kind: "Service", owner: "", tier: "critical", source: "Finance", notes: "No owner on file", level: "none" },
  { id: "service:checkout-eu", name: "Checkout", kind: "Service", owner: "Payments", tier: "critical", source: "Europe", notes: "Same label, different service", incidents: 7, level: "gold" },
];

function story(props: Record<string, unknown> = {}, width?: string) {
  return {
    render: () => h(PageFrame, {}, {
      default: () => h("div", width ? { style: `max-width:${width}` } : {}, [h(DataGridFixture, { rows: services, ...props }) as VNode]),
    }),
  };
}

/** Group, sort, pin, resize, and show or hide columns. Tier and Notes start hidden. */
export const ServiceCatalog = story();

/** No leaf rows. The column menu and header bands remain. */
export const Empty = story({ rows: [] });

/** Missing owners stay in one Unassigned group. Two services share the label Checkout and keep distinct links. */
export const UnassignedAndDuplicateNames = story({
  grouping: ["owner"],
  rows: services.filter(row => !row.owner || row.name === "Checkout"),
});

/** Three grouping levels. Expand a kind, then an owner, to reach a single tier. */
export const DeepGrouping = story({ grouping: ["kind", "owner", "tier"] });

/** Every column except Name starts hidden. Add one back from Columns. */
export const OneColumn = story({
  grouping: [],
  columnVisibility: { name: true, kind: false, owner: false, source: false, tier: false, notes: false, entities: false, series: false },
});

const longNotes = "A constraint that does not fit the column: the settlement file repeats the same beneficiary reference for every partial capture, and the grid has to grow the row instead of clipping the evidence.";
/** A narrow frame and a long note. The row grows, and the pinned name stays at the start edge while the note scrolls. */
export const LongValues = story({
  grouping: [],
  height: "16rem",
  rows: [
    { ...services[0], notes: longNotes },
    { ...services[1], notes: longNotes + " " + longNotes },
  ],
}, "390px");

const many: Service[] = Array.from({ length: 2500 }, (_, index) => ({
  id: "service:" + index,
  name: "Service " + index,
  kind: index % 17 === 0 ? "Library" : "Service",
  owner: ["Payments", "Commerce", "Finance", ""][index % 4],
  tier: ["critical", "standard", ""][index % 3],
  source: index % 2 ? "Payments" : "Commerce",
  notes: index % 40 === 0 ? longNotes : "Generated row " + index,
  series: index % 5 === 0 ? [0, 0, 0, Number(index % 2), 0, 0, 1] : undefined,
}));
/** Enough rows that the scrollport mounts only a window of them. The status line reports how many are in the document. */
export const ThousandsOfRows = story({ grouping: ["kind"], height: "24rem", rows: many });
