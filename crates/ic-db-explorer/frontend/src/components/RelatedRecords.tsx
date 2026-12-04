import { useCursorHistory } from "../useCursorHistory";
import { useRead } from "../useRead";
import { useCallback } from "react";
import { records, cursorHex } from "../api/records";
export type Relation = { kind: "Entry" | "Documents"; id: string };

export function RelatedRecords({
  relation,
  close,
}: {
  relation: Relation;
  close: () => void;
}) {
  const { kind, id } = relation;
  const history = useCursorHistory<string>();
  const after = history.cursor;
  const { data: result, error } = useRead(useCallback(async (signal: AbortSignal) => {
    if (kind === "Entry") {
      const entry = await records.entry.findUnique(id, signal);
      return { lines: [`Category ${entry.category} · Amount ${entry.amount}`], next: null };
    }
    const page = await records.document.findMany({
      where: { entry_id: id },
      after,
      take: 2,
      select: { title: true, score: true },
      signal,
    });
    return { lines: page.rows.map((doc) => `${doc.title} · Score ${doc.score}`), next: page.next };
  }, [kind, id, after]));
  const title = kind === "Entry" ? `Entry ${id}` : `Documents for Entry ${id}`;
  return (
    <section aria-label={title}>
      <div className="section-line">
        <h3>{title}</h3>
        <button onClick={close}>Close</button>
      </div>
      {error ? (
        <p role="alert">{error}</p>
      ) : !result ? (
        <p role="status">Loading…</p>
      ) : result.lines.length ? (
        <ul>
          {result.lines.map((line, i) => (
            <li key={i}>{line}</li>
          ))}
        </ul>
      ) : (
        <p>No documents on this page.</p>
      )}
      {kind === "Documents" && (
        <div className="pager">
          <button
            disabled={history.pageNumber === 1}
            onClick={history.previous}
          >
            Previous documents
          </button>
          <span>Page {history.pageNumber}</span>
          <button
            disabled={!result?.next}
            onClick={() =>
              result?.next && history.next(cursorHex(result.next))
            }
          >
            Next documents
          </button>
        </div>
      )}
    </section>
  );
}
