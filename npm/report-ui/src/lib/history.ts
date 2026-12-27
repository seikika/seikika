/** Results over time, which only a served portal has. It fills the outlet, and a page places it. */
import { computed, inject, type ComputedRef, type InjectionKey, type Slot } from "vue";

export interface HistorySubject {
  scorecard?: string;
  campaign?: string;
  /** The levels, lowest first, each with the colour that the page draws it in. */
  levels?: { level: string; color: string }[];
}

export const historyOutlet: InjectionKey<ComputedRef<Slot<HistorySubject> | undefined>> = Symbol("history");

export function useHistoryOutlet() {
  return inject(historyOutlet, computed(() => undefined));
}
