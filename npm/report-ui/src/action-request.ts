import { hrefTo } from "./lib/nav";

/** The hosted app supplies a same-origin request adapter. Offline reports use local previews. */
export type ActionRequest = (path: string, options: RequestInit) => Promise<{
  status: number;
  body: unknown;
}>;

/** Link to a visible run or the run list while retaining the current target filter. */
export function actionRunHref(id?: string, entity?: string) {
  const query = new URLSearchParams(id ? { run: id } : { view: "runs" });
  if (entity) query.set("entity", entity);
  return hrefTo("actions?" + query);
}
