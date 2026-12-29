import { shallowReactive, watch, type Ref } from "vue";
import type { ReportData } from "@seikika/astro-report/types";
import { subjectOf } from "./attention";
import { usePortalApi } from "./requests";

/** What each of these runs is about and who asked. Two requests for one action look alike until each says so. */
export function useRequests(runs: Ref<string[]>, data: () => ReportData) {
  const api = usePortalApi();
  const subjects = shallowReactive<Record<string, string>>({});
  const requesters = shallowReactive<Record<string, string>>({});
  const asked = new Set<string>();
  watch(runs, ids => {
    for (const id of ids) {
      if (asked.has(id)) continue;
      asked.add(id);
      void api("/v1/runs/" + encodeURIComponent(id)).then(({ status, body }) => {
        if (status !== 200) return;
        const subject = subjectOf(data(), body.action, body.inputs);
        if (subject) subjects[id] = subject;
        if (typeof body.requested_by === "string") requesters[id] = body.requested_by;
      }).catch(() => { asked.delete(id); });
    }
  }, { immediate: true });
  return { subjects, requesters };
}
