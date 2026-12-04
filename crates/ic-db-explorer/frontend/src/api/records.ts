import type { Page, ResolvedSchema, Schema } from "./types";

// 64-bit integers cross JSON as decimal strings. Optional database fields retain null.
export interface EntryRow {
  id: string;
  category: string;
  amount: string;
}
export interface DocumentRow {
  id: string;
  entry_id: string;
  title: string;
  note: string | null;
  published: boolean;
  score: string;
  previous_score: string | null;
  priority: string | null;
}

export async function read<T>(path: string, signal?: AbortSignal): Promise<T> {
  const response = await fetch(path, { signal });
  if (!response.ok)
    throw new Error((await response.text()) || response.statusText);
  return response.json();
}

export async function readStoreSchema(store: string, signal: AbortSignal): Promise<ResolvedSchema> {
  const schema = await read<Schema>(`/api/schema?store=${encodeURIComponent(store)}`, signal);
  return {
    ...schema,
    schema_fingerprint: schema.schema_fingerprint ?? cursorHex(schema.status?.schema ?? []),
  };
}

type Selection<K extends PropertyKey> = { [P in K]: true };
function project<T extends object, K extends keyof T>(
  row: T,
  select?: Selection<K>,
): Pick<T, K> {
  if (!select) return row;
  const result = {} as Pick<T, K>;
  for (const key of Object.keys(select) as K[]) result[key] = row[key];
  return result;
}

async function findMany<
  D extends keyof DocumentRow = keyof DocumentRow,
  E extends keyof EntryRow = keyof EntryRow,
>({
  where,
  take = 2,
  after,
  select,
  include,
  signal,
}: {
  where?: { entry_id: string };
  take?: number;
  after?: string | null;
  select?: Selection<D>;
  include?: { entry: true | { select: Selection<E> } };
  signal?: AbortSignal;
} = {}) {
  const params = new URLSearchParams({
    take: String(take),
    include_entry: String(Boolean(include)),
  });
  if (where) params.set("entry_id", where.entry_id);
  if (after) params.set("after", after);
  const page = await read<{
    rows: (DocumentRow & { entry: EntryRow | null })[];
    next: number[] | null;
  }>(`/api/records-store/documents?${params}`, signal);
  const rows = page.rows.map(({ entry, ...doc }) => ({
    ...project(doc, select),
    ...(include && entry
      ? {
          entry: project(
            entry,
            include.entry === true ? undefined : include.entry.select,
          ),
        }
      : {}),
  }));
  return { rows, next: page.next };
}
export const records = {
  document: { findMany },
  entry: {
    findUnique: (id: string, signal?: AbortSignal) =>
      read<EntryRow>(
        `/api/records-store/entries/${encodeURIComponent(id)}`,
        signal,
      ),
  },
};
export function cursorHex(bytes: number[]) {
  return bytes.map((n) => n.toString(16).padStart(2, "0")).join("");
}

const documentColumns = [
  "id", "entry_id", "title", "note", "published", "score", "previous_score", "priority",
] as const satisfies readonly (keyof DocumentRow)[];

export async function readDocumentPage(
  after: string | null,
  includeEntry: boolean,
  signal: AbortSignal,
): Promise<Page> {
  const { rows, next } = await records.document.findMany({
    take: 2,
    after,
    include: includeEntry ? { entry: { select: { category: true, amount: true } } } : undefined,
    signal,
  });
  return {
    columns: [...documentColumns, ...(includeEntry ? ["entry.category", "entry.amount"] : [])],
    rows: rows.map((row) => [
      ...documentColumns.map((field) => String(row[field] ?? "—")),
      ...(row.entry ? [row.entry.category, row.entry.amount] : []),
    ]),
    next,
  };
}
