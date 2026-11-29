import study from "../../../../../../experiments/benchmark-authoring/study/RESULTS.md?raw";
import { respond } from "../../../lib/agent-catalog";

export function GET() {
  return respond(study, "text/markdown");
}
