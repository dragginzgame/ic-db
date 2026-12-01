import { useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import type { Entity, Field, Page, Schema } from "./api/types";
import { BrowseData } from "./components/BrowseData";
import {fixtureRead, type ExplorerHost} from "./api/browse";
import { Pane } from "./components/Pane";
import { TableList } from "./components/TableList";
import "./index.css";
import { EntityLink, navigate, selectionUrl, useSelection } from "./navigation";

import { readDocumentPage, read, cursorHex } from "./api/records";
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
                    store={referenceStore(store, field.reference.weak_store)}
                    entity={field.reference.target_entity}
                  >
                    {referenceLabel(field.reference)}
                  </EntityLink>
                  {field.reference.weak_store && " · weak"}
                </>
              )}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function EntityTables({ entity, store, lookup }: { entity: Entity; store: string; lookup: string | null }) {
  const fields =
    store !== "RpgStore"
      ? []
      : entity.name === "Character"
        ? ["name", "class_name"]
        : entity.name === "Grid" ? ["terrain"] : [];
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
      ...(lookup === null ? filter : { field: entity.primary_key[0], value: lookup }),
    });
    if (cursor !== null) params.set("after", cursor);
    const request = documents
      ? readDocumentPage(cursor, includeEntry, controller.signal)
      : read<{ page: Page }>(`/api/records?${params}`, controller.signal).then(({ page }) => page);
    request
      .then((page) => {
        if (!controller.signal.aborted) {
          setPage(page);
          setLoading(false);
        }
      })
      .catch((e) => {
        if (!controller.signal.aborted) setError(e.message);
      });
    return () => controller.abort();
  }, [store, entity, lookup, cursor, filter, documents, includeEntry]);
  function changePage(next: (string | null)[]) {
    setError("");
    setLoading(true);
    setRelation(null);
    setHistory(next);
  }
  const columnOrder = new Map(
    page?.columns.map((name, index) => [name, index]),
  );
  const schemaFields = new Map(entity.fields.map((field) => [field.name, field]));
  function renderCell(cell: string, column: string) {
    const field = schemaFields.get(column);
    const ref = field?.reference;
    if (ref && !ref.member && !field.type.startsWith("List") && cell !== "—" &&
        ((store === "RecordsStore" && ref.target_entity === "Entry") ||
         (store === "RpgStore" && ref.weak_store))) {
      return <EntityLink store={referenceStore(store, ref.weak_store)} entity={ref.target_entity} lookup={cell}>
        {ref.target_entity} {cell}
      </EntityLink>;
    }
    if (cell.length > 32) return <details className="record-value" key={cell}>
      <summary><span>{cell}</span></summary>
    </details>;
    return displayCell(cell, field?.type);
  }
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
        {lookup === null && fields.length > 0 && (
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
                          {renderCell(cell, page.columns[j])}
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
            {page.rows.length === 0 && <p>{lookup === null ? "No records on this page." : `No current ${entity.name} with ID ${lookup}.`}</p>}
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

// Compiled catalogs identify a store as canister-label/stable-key.
function referenceStore(store: string, weakStore: string | null) {
  const slash = store.indexOf("/");
  return weakStore && slash >= 0 ? store.slice(0, slash + 1) + weakStore : store;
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
        weakStore: ref.weak_store,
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
        weakStore: null,
        targetEntity: index.reference,
        target: `${index.reference}.(${keys.get(index.reference)?.join(", ") ?? "key"})`,
        index: index.name,
      }];
    }),
  ]);
}

function StoreView({
  store,
  selected, canister, catalog, readPage, exposedStores,
}: {
  exposedStores?:ExplorerHost["canisters"][number]["stores"]; canister?:string; catalog?:Schema; readPage?:ExplorerHost["readPage"];
  store: string;
  selected: string | null;
}) {
  const [schema, setSchema] = useState<Schema | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    if(catalog){setSchema(catalog);return;}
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
  }, [store,catalog]);
  const entity = selected === null
    ? schema?.entities.find((item) => item.name === "Entry") ?? schema?.entities[0]
    : schema?.entities.find((item) => item.name === selected);
  const allRelations = useMemo(() => schemaRelations(schema?.entities ?? []), [schema]);
  const relationGroups = [
    { title: "Relations", rows: allRelations.filter((ref) => ref.source === entity?.name) },
    { title: "Referenced by", rows: allRelations.filter((ref) =>
      ref.source !== entity?.name && ref.targetEntity === entity?.name &&
      referenceStore(store, ref.weakStore) === store
    ) },
  ];
  const selection = useSelection();
  const lookup = selection.get("lookup");
  const data = selection.get("view")==="data";
  const browse = readPage ?? (schema?.schema_only ? undefined : fixtureRead);
  function view(data:boolean){
    const url=selectionUrl(store,entity?.name);
    if(data)url.searchParams.set("view","data");else url.searchParams.delete("view");
    navigate(url);
  }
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
                {browse && <nav aria-label="Entity view"><button aria-pressed={!data} onClick={()=>view(false)}>{(catalog||schema.schema_only)?"Schema":"Overview"}</button> <button aria-pressed={data} onClick={()=>view(true)}>Data</button></nav>}
                {data && browse ? <BrowseData key={JSON.stringify([canister,store,entity.name,lookup])} canister={canister??"fixture"} store={store} entity={entity} lookup={lookup} readPage={browse}
                    fingerprint={schema.schema_fingerprint??cursorHex(schema.status?.schema??[])}
                    targetStore={(weak,target)=>{
                      if(exposedStores){
                        const key=weak??store;
                        return exposedStores.find(s=>s.key===key)?.schema.entities.some(e=>e.name===target)?key:null;
                      }
                      return !weak?store:weak==="m1.rpg.v1"?"RpgStore":weak==="m1.records.v1"?"RecordsStore":null;
                    }}/>
                 : (catalog || schema.schema_only) ? (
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
                    key={JSON.stringify([entity.name, lookup])}
                    lookup={lookup}
                    store={store}
                    entity={entity}
                  />
                )}

                {relationGroups.map(({ title, rows }) => rows.length > 0 && (
                  <section key={title} aria-label={title}>
                    <h2>{title}</h2>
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
                          {rows.map((ref) => (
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
                                  store={referenceStore(store, ref.weakStore)}
                                  entity={ref.targetEntity}
                                >
                                  {ref.target}
                                </EntityLink>
                              </td>
                              <td>{ref.index ?? `Weak · ${ref.weakStore}`}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  </section>
                ))}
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

function HostedApp({host}:{host:ExplorerHost}){
  const selection=useSelection();
  const canister=host.canisters.find(c=>c.id===selection.get("canister"))??host.canisters[0];
  const store=canister?.stores.find(s=>s.key===selection.get("store"))??canister?.stores[0];
  function select(id:string,key?:string){
    const url=new URL(location.href);url.searchParams.set("canister",id);
    for(const name of ["lookup","entity","store"])url.searchParams.delete(name);
    if(key)url.searchParams.set("store",key);navigate(url);
  }
  return <><header><h1>IC DB Explorer</h1><label>Canister <select value={canister?.id??""} onChange={e=>select(e.target.value)}>{host.canisters.map(c=><option key={c.id} value={c.id}>{c.label}</option>)}</select></label>
    {canister&&<label>Store <select value={store?.key??""} onChange={e=>select(canister.id,e.target.value)}>{canister.stores.map(s=><option key={s.key}>{s.key}</option>)}</select></label>}</header>
    {canister && store?<StoreView key={JSON.stringify([canister.id,store.key])} canister={canister.id} store={store.key} catalog={store.schema} exposedStores={canister.stores} selected={selection.get("entity")} readPage={host.readPage}/>:<p>No exposed stores.</p>}</>;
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

createRoot(document.getElementById("root")!).render(window.icDbExplorer?<HostedApp host={window.icDbExplorer}/>:<App />);
