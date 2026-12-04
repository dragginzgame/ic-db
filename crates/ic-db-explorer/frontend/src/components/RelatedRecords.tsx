import { useCursorHistory } from "../useCursorHistory";
import { useEffect, useState } from "react";
import { records, cursorHex } from "../api/records";
export type Relation = { kind: "Entry" | "Documents"; id: string };

export function RelatedRecords({
  relation,
  close,
}: {
  relation: Relation;
  close: () => void;
}) {
  const [result, setResult] = useState<{
    lines: string[];
    next: number[] | null;
  }>();
  const [error, setError] = useState("");
  const { kind, id } = relation;
  const history = useCursorHistory<string>(() => {
    setResult(undefined);
    setError("");
  });
  const after = history.cursor;
  useEffect(() => {
    const controller = new AbortController();
    const signal = controller.signal;
    const request =
      kind === "Entry"
        ? records.entry.findUnique(id, signal).then((e) => ({
            lines: [`Category ${e.category} · Amount ${e.amount}`],
            next: null,
          }))
        : records.document
            .findMany({
              where: { entry_id: id },
              after,
              take: 2,
              select: { title: true, score: true },
              signal,
            })
            .then((p) => ({
              lines: p.rows.map((d) => `${d.title} · Score ${d.score}`),
              next: p.next,
            }));
    request
      .then((value) => {
        if (!signal.aborted) setResult(value);
      })
      .catch((e) => {
        if (!signal.aborted) setError(e.message);
      });
    return () => controller.abort();
  }, [kind, id, after]);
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
