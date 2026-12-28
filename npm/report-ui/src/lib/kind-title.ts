import { kindWords } from "@seikika/ui/entity";
import type { ReportData } from "../types";

/** Use the configured kind title or turn a catalog identifier into readable words. */
export function kindTitle(data: ReportData, kind?: string | null): string {
  return data.kinds?.[kind ?? ""]?.title || kindWords(kind ?? "");
}
