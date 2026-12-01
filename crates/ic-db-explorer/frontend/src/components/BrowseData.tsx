import { useEffect, useState } from "react";
import type { BrowseCell, BrowsePage, ExplorerHost } from "../api/browse";
import type { Entity } from "../api/types";
import { EntityLink } from "../navigation";

function display(cell: BrowseCell, type?: string): string {
  if (cell === "Absent") return "—";
  if (cell === "Truncated") return "Truncated";
  if ("Scalar" in cell) {
    if (type === "Timestamp") {
      const date = new Date(Number(cell.Scalar));
      if (!Number.isNaN(date.getTime())) return date.toISOString();
      return cell.Scalar + " ms since Unix epoch";
    }
    if (type === "Duration") return cell.Scalar + " ms";
    return cell.Scalar;
  }
  if ("Sequence" in cell)
    return "[" + cell.Sequence.map((v) => display(v)).join(", ") + "]";
  if ("Record" in cell)
    return (
      "{" + cell.Record.map(([k, v]) => k + " = " + display(v)).join(", ") + "}"
    );
  if ("Map" in cell)
    return (
      "{" +
      cell.Map.map(([k, v]) => display(k) + " → " + display(v)).join(", ") +
      "}"
    );
  const [name, payload] = cell.Variant;
  return payload === null ? name : name + "(" + display(payload) + ")";
}
function member(
  cell: BrowseCell | undefined,
  path: string[],
): BrowseCell | undefined {
  for (const name of path) {
    if (!cell || typeof cell === "string" || !("Record" in cell)) return;
    cell = cell.Record.find(([key]) => key === name)?.[1];
  }
  return cell;
}
function scalar(cell: BrowseCell | undefined) {
  return cell && typeof cell === "object" && "Scalar" in cell
    ? cell.Scalar
    : null;
}

export function BrowseData({
  canister,
  store,
  entity,
  lookup,
  readPage,
  fingerprint,
  targetStore,
}: {
  canister: string;
  store: string;
  entity: Entity;
  lookup: string | null;
  readPage: ExplorerHost["readPage"];
  fingerprint: string;
  targetStore: (weak: string | null, entity: string) => string | null;
}) {
  const [history, setHistory] = useState<(number[] | null)[]>([null]);
  const [page, setPage] = useState<BrowsePage | null>(null);
  const [error, setError] = useState("");
  const after = history[history.length - 1];
  useEffect(() => {
    const ctrl = new AbortController();
    setPage(null);
    setError("");
    async function load() {
      const key: unknown = lookup === null ? null : JSON.parse(lookup);
      if (
        key !== null &&
        (!Array.isArray(key) ||
          key.length !== entity.primary_key.length ||
          !key.every((k) => typeof k === "string"))
      )
        throw Error("Invalid primary key");
      const result = await readPage(
        canister,
        { store, entity: entity.name, after, key, rows: 16, bytes: 4096 },
        ctrl.signal,
      );
      if (result.fingerprint !== fingerprint)
        throw Error(
          "The store schema has changed. Refresh its catalog before browsing.",
        );
      if (!ctrl.signal.aborted) setPage(result);
    }
    load().catch((e) => {
      if (!ctrl.signal.aborted) setError(String(e.message ?? e));
    });
    return () => ctrl.abort();
  }, [canister, store, entity, after, lookup, readPage, fingerprint]);
  function link(
    target: string,
    key: string[],
    label: string,
    weak: string | null = null,
  ) {
    const destination = targetStore(weak, target);
    if (!destination) return label;
    return (
      <EntityLink
        key={JSON.stringify([target, key])}
        store={destination}
        entity={target}
        lookup={JSON.stringify(key)}
      >
        {label}
      </EntityLink>
    );
  }
  const compounds = entity.indexes.filter((idx) => idx.reference);
  return (
    <section aria-label="Data">
      <div className="section-line">
        <h2>Data</h2>
        <div className="pager">
          <button
            disabled={history.length === 1}
            onClick={() => setHistory(history.slice(0, -1))}
          >
            Previous
          </button>
          <span>Page {history.length}</span>
          <button
            disabled={!page?.next}
            onClick={() => page?.next && setHistory([...history, page.next])}
          >
            Next
          </button>
        </div>
      </div>
      {error ? (
        <p role="alert">{error}</p>
      ) : !page ? (
        <p role="status">Reading records…</p>
      ) : page.rows.length === 0 ? (
        <p>No records found.</p>
      ) : (
        <div className="scroll">
          <table>
            <thead>
              <tr>
                {page.columns.map((n) => (
                  <th key={n}>{n}</th>
                ))}
                {compounds.length > 0 && <th>References</th>}
              </tr>
            </thead>
            <tbody>
              {page.rows.map((row, i) => (
                <tr key={i}>
                  {row.map((cell, j) => {
                    const f = entity.fields.find(
                        (f) => f.name === page.columns[j],
                      ),
                      ref = f?.reference;
                    function render(v: BrowseCell) {
                      const key = scalar(
                        member(v, ref?.member ? [ref.member] : []),
                      );
                      return ref && key !== null
                        ? link(
                            ref.target_entity,
                            [key],
                            ref.target_entity + " " + key,
                            ref.weak_store,
                          )
                        : display(v, f?.type);
                    }
                    return (
                      <td key={j}>
                        {ref && typeof cell === "object" && "Sequence" in cell
                          ? cell.Sequence.map((v, k) => (
                              <span key={k}>
                                {k > 0 ? ", " : ""}
                                {render(v)}
                              </span>
                            ))
                          : render(cell)}
                      </td>
                    );
                  })}
                  {compounds.length > 0 && (
                    <td>
                      {compounds.map((idx) => {
                        const parts = idx.fields.map((path) => {
                          const [col, ...rest] = path.split(".");
                          return scalar(
                            member(row[page.columns.indexOf(col)], rest),
                          );
                        });
                        return parts.every((v): v is string => v !== null)
                          ? link(
                              idx.reference!,
                              parts,
                              idx.reference! + " (" + parts.join(", ") + ")",
                            )
                          : null;
                      })}
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
