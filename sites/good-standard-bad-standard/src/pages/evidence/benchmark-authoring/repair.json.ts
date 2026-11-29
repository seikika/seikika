import results from "../../../../../../experiments/benchmark-authoring/calibration-pilot/results.json";
import { respond } from "../../../lib/agent-catalog";

export function GET() {
  return respond(JSON.stringify(results), "application/json");
}
