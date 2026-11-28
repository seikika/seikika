import study from "../../../studies/lighthouse.md?raw";
import { respond } from "../../../lib/agent-catalog";
export function GET() {
  return respond(study, "text/markdown");
}
