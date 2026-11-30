import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import type { Entity, Field, Page, Schema } from "./api/types";
import { Pane } from "./components/Pane";
import { TableList } from "./components/TableList";
import "./index.css";

import { records, read, cursorHex } from "./api/records";
import { RelatedRecords, type Relation } from "./components/RelatedRecords";

function Fields({ fields, primary }: { fields: Field[]; primary?: string }) {
  return (
    <table>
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
              {[
                field.name === primary && "Primary key",
                field.info,
                field.reference?.target,
              ]
                .filter(Boolean)
                .join(" · ")}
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
                            <button
                              aria-label={`Open Entry ${cell}`}
                              onClick={() =>
                                setRelation({ kind: "Entry", id: cell })
                              }
                            >
                              {cell}
                            </button>
                          ) : cell.length > 32 ? (
                            <details className="record-value" key={cell}>
                              <summary>
                                <span>{cell}</span>
                              </summary>
                            </details>
                          ) : (
                            cell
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
          <Fields fields={orderedFields} primary={entity.primary_key} />
        </div>
      </section>
    </>
  );
}

function StoreView({ store }: { store: string }) {
  const [schema, setSchema] = useState<Schema | null>(null);
  const [selected, select] = useState("Entry");
  const [error, setError] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    read<Schema>(
      `/api/schema?store=${encodeURIComponent(store)}`,
      controller.signal,
    )
      .then((data) => {
        setSchema(data);
        select(
          data.entities.find((entity) => entity.name === "Entry")?.name ??
            data.entities[0]?.name ??
            "",
        );
      })
      .catch((e) => {
        if (!controller.signal.aborted) setError(e.message);
      });
    return () => controller.abort();
  }, [store]);
  const entity = schema?.entities.find((item) => item.name === selected);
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
                selected={selected}
                onSelect={select}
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
                        fields={entity.fields}
                        primary={entity.primary_key}
                      />
                    </div>
                  </section>
                ) : (
                  <EntityTables
                    key={entity.name}
                    store={store}
                    entity={entity}
                  />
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
                        </li>
                      ))}
                    </ul>
                  </section>
                )}
              </>
            ) : (
              <p>No entities in this schema.</p>
            )}
            {schema.types.length > 0 && (
              <details>
                <summary>Named types ({schema.types.length})</summary>
                {schema.types.map((type) => (
                  <section key={type.name}>
                    <h3>
                      {type.name} · {type.kind}
                    </h3>
                    <Fields fields={type.members} />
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
  const [store, choose] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    read<string[]>("/api/stores", controller.signal)
      .then((available) => {
        const requested =
          new URLSearchParams(location.search).get("store") ?? "";
        setStores(available);
        choose(available.includes(requested) ? requested : available[0]);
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
              onChange={(e) => {
                choose(e.target.value);
                const url = new URL(location.href);
                url.searchParams.set("store", e.target.value);
                window.history.replaceState(null, "", url);
              }}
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
        <StoreView key={store} store={store} />
      ) : (
        <p role="status">Reading stores…</p>
      )}
    </>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
