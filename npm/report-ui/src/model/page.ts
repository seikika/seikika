/** The caller chooses the page size. A partial page never changes the total. */
export function slicePage<T>(items: T[], size: number, requested?: string) {
  const pages = Math.max(1, Math.ceil(items.length / size));
  const page = Math.min(pages, Math.max(1, Math.floor(Number(requested)) || 1));
  return { page, pages, rows: items.slice((page - 1) * size, page * size) };
}
