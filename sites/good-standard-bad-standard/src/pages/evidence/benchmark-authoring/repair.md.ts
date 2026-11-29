import study from "../../../../../../experiments/benchmark-authoring/calibration-pilot/README.md?raw";
import { respond } from "../../../lib/agent-catalog";

export function GET() {
  return respond(study, "text/markdown");
}
