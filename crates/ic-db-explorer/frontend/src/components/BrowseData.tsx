import { formatTimestamp } from "../timestamp";
import { Pager } from "./Pager";
import { useCursorHistory } from "../useCursorHistory";
import { useRead } from "../useRead";
import { useCallback } from "react";
import type { BrowseCell, ExplorerHost, TargetStore } from "../api/browse";
import type { Entity } from "../api/types";
import { EntityLink } from "../navigation";

function display(cell: BrowseCell, type?: string): string {
  if (cell === "Absent") return "—";
  if (cell === "Truncated") return "Truncated";
  if ("Scalar" in cell) {
    if (type === "Timestamp") return formatTimestamp(cell.Scalar);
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
  targetStore: TargetStore;
}) {
  const history = useCursorHistory<number[]>();
  const after = history.cursor;
  const { data: page, error } = useRead(useCallback(async (signal: AbortSignal) => {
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
      signal,
    );
    if (result.fingerprint !== fingerprint)
      throw Error(
        "The store schema has changed. Refresh its catalog before browsing.",
      );
    const fields = result.columns.map((name) => entity.fields.find((field) => field.name === name));
    const compounds = entity.indexes.flatMap(({ reference, fields }) => {
      if (!reference) return [];
      const components = fields.map((path) => {
        const [column, ...members] = path.split(".");
        return { position: result.columns.indexOf(column), members };
      });
      return [{ target: reference, components }];
    });
    return { ...result, fields, compounds };
  }, [canister, store, entity, after, lookup, readPage, fingerprint]));
  function link(
    target: string,
    key: string[],
    label: string,
    weak: string | null = null,
  ) {
    return (
      <EntityLink
        key={JSON.stringify([target, key])}
        store={targetStore(weak, target)}
        entity={target}
        lookup={JSON.stringify(key)}
      >
        {label}
      </EntityLink>
    );
  }
  const nextCursor = page?.next;
  return (
    <section aria-label="Data">
      <div className="section-line">
        <h2>Data</h2>
        <Pager
          history={history}
          next={nextCursor ? () => history.next(nextCursor) : undefined}
        />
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
                {page.compounds.length > 0 && <th>References</th>}
              </tr>
            </thead>
            <tbody>
              {page.rows.map((row, i) => (
                <tr key={i}>
                  {row.map((cell, j) => {
                    const field = page.fields[j];
                    const ref = field?.reference;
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
                        : display(v, field?.type);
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
                  {page.compounds.length > 0 && (
                    <td>
                      {page.compounds.map(({ target, components }) => {
                        const parts = components.map(({ position, members }) =>
                          scalar(member(row[position], members)),
                        );
                        return parts.every((v): v is string => v !== null)
                          ? link(
                              target,
                              parts,
                              target + " (" + parts.join(", ") + ")",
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
