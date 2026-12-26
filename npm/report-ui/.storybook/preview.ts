import "@seikika/ui/theme.css";
import "../src/report.css";
import { configure } from "storybook/test";

// A story waits for its page to load. One second, the default, is too short on a busy machine.
configure({ asyncUtilTimeout: 10_000 });

export default { parameters: {
  layout: "fullscreen",
  options: { storySort: { order: ["Start here", "Hosted portal", "Pages", "States", "Design system", ["Overview", ["Introduction", "Personas"], "Brand", "Foundations", "Components", "Patterns"], "Documentation"] } },
} };
