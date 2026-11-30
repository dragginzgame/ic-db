import { useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import type { Entity, Field, Page, Schema } from "./api/types";
import { Pane } from "./components/Pane";
import { TableList } from "./components/TableList";
import "./index.css";
import { EntityLink, navigate, selectionUrl, useSelection } from "./navigation";

import { records, read, cursorHex } from "./api/records";
import { RelatedRecords, type Relation } from "./components/RelatedRecords";

// Fixture pages carry exact millisecond counts as decimal strings.
function displayCell(value: string, type?: string) {
  if (type === "Timestamp" && /^-?\d+$/.test(value)) {
    const instant = new Date(Number(value));
    return Number.isNaN(instant.getTime())
      ? `${value} ms since Unix epoch`
      : instant.toISOString();
  }
  if (type === "Duration" && /^\d+$/.test(value)) {
    return value.endsWith("000") ? `${value.slice(0, -3)} s` : `${value} ms`;
  }
  return value;
}

function Fields({
  fields,
  primary,
  store,
}: {
  fields: Field[];
  primary?: string[];
  store: string;
}) {
  return (
    <table>
      {primary && primary.length > 1 && <caption>Primary key ({primary.join(", ")})</caption>}
      <thead>
        <tr>
          <th>Field</th>
          <th>Type</th>
          <th>Details</th>
        </tr>
      </thead>
      <tbody>
        {fields.map((field) => (
          <tr key={field.name}>
            <th>{field.name}</th>
            <td>
              {field.type}
              {field.optional ? "?" : ""}
            </td>
            <td>
              {[primary?.includes(field.name) && "Primary key", field.info]
                .filter(Boolean)
                .join(" · ")}
              {field.reference && (
                <>
                  {(primary?.includes(field.name) || field.info) && " · "}
                  {field.reference.member && `${field.reference.member} → `}
                  <EntityLink
                    store={store}
                    entity={field.reference.target_entity}
                  >
                    {referenceLabel(field.reference)}
                  </EntityLink>
                </>
              )}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function EntityTables({ entity, store }: { entity: Entity; store: string }) {
  const fields =
    store !== "RpgStore"
      ? []
      : entity.name === "Character"
        ? ["name", "class_name"]
        : ["terrain"];
  const [field, setField] = useState(fields[0] ?? "");
  const [value, setValue] = useState("");
  const [filter, setFilter] = useState<{ field: string; value: string } | null>(
    null,
  );
  const [history, setHistory] = useState<(string | null)[]>([null]);
  const [page, setPage] = useState<Page | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const documents = store === "RecordsStore" && entity.name === "Document";
  const entries = store === "RecordsStore" && entity.name === "Entry";
  const [includeEntry, setIncludeEntry] = useState(false);
  const [relation, setRelation] = useState<Relation | null>(null);
  const cursor = history[history.length - 1];
  useEffect(() => {
    const controller = new AbortController();
    const params = new URLSearchParams({
      store,
      entity: entity.name,
      ...filter,
    });
    if (cursor !== null) params.set("after", cursor);
    const request = documents
      ? records.document
          .findMany({
            take: 2,
            after: cursor,
            include: includeEntry
              ? { entry: { select: { category: true, amount: true } } }
              : undefined,
            signal: controller.signal,
          })
          .then((result) => {
            const fields = [
              "id",
              "entry_id",
              "title",
              "note",
              "published",
              "score",
              "previous_score",
              "priority",
            ] as const;
            return {
              page: {
                columns: [
                  ...fields,
                  ...(includeEntry ? ["entry.category", "entry.amount"] : []),
                ],
                rows: result.rows.map((row) => [
                  ...fields.map((f) => String(row[f] ?? "—")),
                  ...(row.entry ? [row.entry.category, row.entry.amount] : []),
                ]),
                next: result.next,
              },
            };
          })
      : read<{ page: Page }>(`/api/records?${params}`, controller.signal);
    request
      .then((result) => {
        if (!controller.signal.aborted) {
          setPage(result.page);
          setLoading(false);
        }
      })
      .catch((e) => {
        if (!controller.signal.aborted) setError(e.message);
      });
    return () => controller.abort();
  }, [store, entity.name, cursor, filter, documents, includeEntry]);
  function changePage(next: (string | null)[]) {
    setError("");
    setLoading(true);
    setRelation(null);
    setHistory(next);
  }
  const columnOrder = new Map(
    page?.columns.map((name, index) => [name, index]),
  );
  const fieldTypes = new Map(
    entity.fields.map((field) => [field.name, field.type]),
  );
  const rank = (field: Field) => columnOrder.get(field.name) ?? Infinity;
  const orderedFields = [...entity.fields].sort((a, b) => rank(a) - rank(b));
  return (
    <>
      <section aria-label="Stored records" className="records">
        <div className="section-line">
          <h2>Records</h2>
          <div className="pager">
            <button
              disabled={history.length === 1}
              onClick={() => changePage(history.slice(0, -1))}
            >
              Previous
            </button>
            <span>Page {history.length}</span>
            <button
              disabled={loading || Boolean(error) || !page?.next}
              onClick={() => {
                if (page?.next) changePage([...history, cursorHex(page.next)]);
              }}
            >
              Next
            </button>
          </div>
        </div>
        {documents && (
          <label>
            <input
              type="checkbox"
              checked={includeEntry}
              onChange={(e) => {
                setLoading(true);
                setError("");
                setIncludeEntry(e.target.checked);
              }}
            />{" "}
            Include Entry
          </label>
        )}
        {fields.length > 0 && (
          <form
            className="query"
            onSubmit={(event) => {
              event.preventDefault();
              if (
                ((!value && !filter) ||
                  (filter?.field === field && filter.value === value)) &&
                history.length === 1
              )
                return;
              changePage([null]);
              setFilter(value ? { field, value } : null);
            }}
          >
            <label>
              Filter by{" "}
              <select
                aria-label="Filter by"
                value={field}
                onChange={(e) => setField(e.target.value)}
              >
                {fields.map((f) => (
                  <option key={f}>{f}</option>
                ))}
              </select>
            </label>
            <label>
              {" "}
              equals{" "}
              <input
                value={value}
                onChange={(e) => setValue(e.target.value)}
                placeholder={
                  field === "terrain"
                    ? "ruins"
                    : field === "class_name"
                      ? "Wizard"
                      : "Gothmog"
                }
              />
            </label>
            <button type="submit">Run query</button>
            {filter && (
              <button
                type="button"
                onClick={() => {
                  setValue("");
                  setFilter(null);
                  changePage([null]);
                }}
              >
                Clear filter
              </button>
            )}
          </form>
        )}
        {error ? (
          <p role="alert">{error}</p>
        ) : loading || !page ? (
          <p role="status">Reading records…</p>
        ) : (
          <>
            <div className="scroll">
              <table>
                <thead>
                  <tr>
                    {page.columns.map((name) => (
                      <th key={name}>{name}</th>
                    ))}
                    {entries && <th>Related records</th>}
                  </tr>
                </thead>
                <tbody>
                  {page.rows.map((row, i) => (
                    <tr key={i}>
                      {row.map((cell, j) => (
                        <td key={j}>
                          {documents && page.columns[j] === "entry_id" ? (
                            <EntityLink
                              store={store}
                              entity="Entry"
                              lookup={cell}
                            >
                              Entry {cell}
                            </EntityLink>
                          ) : cell.length > 32 ? (
                            <details className="record-value" key={cell}>
                              <summary>
                                <span>{cell}</span>
                              </summary>
                            </details>
                          ) : (
                            displayCell(cell, fieldTypes.get(page.columns[j]))
                          )}
                        </td>
                      ))}
                      {entries && (
                        <td>
                          <button
                            aria-label={`Documents for Entry ${row[columnOrder.get("id")!]}`}
                            onClick={() =>
                              setRelation({
                                kind: "Documents",
                                id: row[columnOrder.get("id")!],
                              })
                            }
                          >
                            Documents
                          </button>
                        </td>
                      )}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            {page.rows.length === 0 && <p>No records on this page.</p>}
          </>
        )}
      </section>
      {relation && (
        <RelatedRecords
          key={relation.kind + relation.id}
          relation={relation}
          close={() => setRelation(null)}
        />
      )}
      <section aria-label="Schema">
        <h2>Schema</h2>
        <div className="scroll">
          <Fields
            store={store}
            fields={orderedFields}
            primary={entity.primary_key}
          />
        </div>
      </section>
    </>
  );
}

function referenceLabel(ref: NonNullable<Field["reference"]>) {
  return `${ref.target_entity}.${ref.target_field}`;
}

function schemaRelations(entities: Entity[]) {
  const keys = new Map(entities.map((e) => [e.name, e.primary_key]));
  return entities.flatMap((source) => [
    ...source.fields.flatMap((field) => {
      const ref = field.reference;
      if (!ref) return [];
      return [{
        source: source.name,
        field: ref.member ? `${field.name}.${ref.member}` : field.name,
        targetEntity: ref.target_entity,
        target: referenceLabel(ref),
        index: ref.index,
      }];
    }),
    ...source.indexes.flatMap((index) => {
      if (!index.reference) return [];
      return [{
        source: source.name,
        field: index.fields.join(", "),
        targetEntity: index.reference,
        target: `${index.reference}.(${keys.get(index.reference)!.join(", ")})`,
        index: index.name,
      }];
    }),
  ]);
}

function StoreView({
  store,
  selected,
}: {
  store: string;
  selected: string | null;
}) {
  const [schema, setSchema] = useState<Schema | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    read<Schema>(
      `/api/schema?store=${encodeURIComponent(store)}`,
      controller.signal,
    )
      .then((data) => {
        setSchema(data);
      })
      .catch((e) => {
        if (!controller.signal.aborted) setError(e.message);
      });
    return () => controller.abort();
  }, [store]);
  const entity = selected === null
    ? schema?.entities.find((item) => item.name === "Entry") ?? schema?.entities[0]
    : schema?.entities.find((item) => item.name === selected);
  const allRelations = useMemo(() => schemaRelations(schema?.entities ?? []), [schema]);
  const relations = allRelations.filter((ref) =>
    ref.source === entity?.name || ref.targetEntity === entity?.name
  );
  const lookup = useSelection().get("lookup");
  return (
    <>
      {error ? (
        <p role="alert">{error}</p>
      ) : !schema ? (
        <p role="status">Reading schema…</p>
      ) : (
        <main>
          <aside>
            <Pane title="Entities">
              <TableList
                entities={schema.entities}
                selected={entity?.name ?? ""}
                onSelect={(name) => navigate(selectionUrl(store, name))}
              />
            </Pane>
          </aside>
          <article>
            {entity ? (
              <>
                <h1>{entity.name}</h1>
                {schema.schema_only ? (
                  <section aria-label="Schema">
                    <h2>Schema</h2>
                    <div className="scroll">
                      <Fields
                        store={store}
                        fields={entity.fields}
                        primary={entity.primary_key}
                      />
                    </div>
                  </section>
                ) : store === "RecordsStore" &&
                  selected === "Entry" &&
                  lookup !== null ? (
                  <RelatedRecords
                    key={lookup}
                    relation={{ kind: "Entry", id: lookup }}
                    close={() => navigate(selectionUrl(store, entity.name))}
                  />
                ) : (
                  <EntityTables
                    key={entity.name}
                    store={store}
                    entity={entity}
                  />
                )}

                {relations.length > 0 && (
                  <section aria-label="Relations">
                    <h2>Relations</h2>
                    <div className="scroll">
                      <table>
                        <thead>
                          <tr>
                            <th>Referencing field</th>
                            <th>Target key</th>
                            <th>Lookup index</th>
                          </tr>
                        </thead>
                        <tbody>
                          {relations.map((ref) => (
                            <tr key={ref.source + "." + ref.field}>
                              <td>
                                {ref.source === entity.name ? (
                                  ref.source + "." + ref.field
                                ) : (
                                  <EntityLink store={store} entity={ref.source}>
                                    {ref.source}.{ref.field}
                                  </EntityLink>
                                )}
                              </td>
                              <td>
                                <EntityLink
                                  store={store}
                                  entity={ref.targetEntity}
                                >
                                  {ref.target}
                                </EntityLink>
                              </td>
                              <td>{ref.index}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  </section>
                )}
                {entity.indexes.length > 0 && (
                  <section>
                    <h2>Indexes</h2>
                    <ul>
                      {entity.indexes.map((index) => (
                        <li key={index.name}>
                          <code>{index.name}</code> · {index.fields.join(", ")}
                          {index.unique && " · unique"}
                          {index.present_only && " · present only"}
                          {index.filter && ` · ${index.filter[0]} = ${index.filter[1]}`}
                        </li>
                      ))}
                    </ul>
                  </section>
                )}
              </>
            ) : (
              selected === null ? <p>No entities in this schema.</p> :
                <p role="alert">Entity “{selected}” was not found in this store.</p>
            )}
            {schema.types.length > 0 && (
              <details>
                <summary>Named types ({schema.types.length})</summary>
                {schema.types.map((type) => (
                  <section key={type.name}>
                    <h3>
                      {type.name} · {type.kind}
                    </h3>
                    <Fields store={store} fields={type.members} />
                  </section>
                ))}
              </details>
            )}
          </article>
        </main>
      )}
    </>
  );
}

function App() {
  const [stores, setStores] = useState<string[]>([]);
  const selection = useSelection();
  const requested = selection.get("store");
  const store = requested && stores.includes(requested) ? requested : stores[0];
  const [error, setError] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    read<string[]>("/api/stores", controller.signal)
      .then((available) => {
        setStores(available);
      })
      .catch((e) => {
        if (!controller.signal.aborted) setError(e.message);
      });
    return () => controller.abort();
  }, []);
  return (
    <>
      <header>
        <h1>IC DB Explorer</h1>
        {stores.length > 0 && (
          <label>
            Store{" "}
            <select
              aria-label="Store"
              value={store}
              onChange={(e) => navigate(selectionUrl(e.target.value))}
            >
              {stores.map((name) => (
                <option key={name}>{name}</option>
              ))}
            </select>
          </label>
        )}
      </header>
      {error ? (
        <p role="alert">{error}</p>
      ) : store ? (
        <StoreView
          key={store}
          store={store}
          selected={selection.get("entity")}
        />
      ) : (
        <p role="status">Reading stores…</p>
      )}
    </>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
