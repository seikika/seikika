// Only the standalone export has this root and inline snapshot. The hosted
// module continues to export the component and Vue bindings to PortalApp.
import { createApp } from "vue";
import ReportApp from "@seikika/astro-report/app";

const root = document.getElementById("seikika-report-root");
const snapshot = document.getElementById("seikika-report-data");
if (root && snapshot) {
  const props = { data: JSON.parse(snapshot.textContent ?? "null") };
  createApp(ReportApp, props).mount(root);
}
