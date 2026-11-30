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
  const [history, setHistory] = useState<(string | null)[]>([null]);
  const [error, setError] = useState("");
  const after = history[history.length - 1];
  useEffect(() => {
    const controller = new AbortController();
    const signal = controller.signal;
    const request =
      relation.kind === "Entry"
        ? records.entry.findUnique(relation.id, signal).then((e) => ({
            lines: [`Category ${e.category} · Amount ${e.amount}`],
            next: null,
          }))
        : records.document
            .findMany({
              where: { entry_id: relation.id },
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
  }, [relation, after]);
  function move(next: (string | null)[]) {
    setResult(undefined);
    setError("");
    setHistory(next);
  }
  const title =
    relation.kind === "Entry"
      ? `Entry ${relation.id}`
      : `Documents for Entry ${relation.id}`;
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
      {relation.kind === "Documents" && (
        <div className="pager">
          <button
            disabled={history.length === 1}
            onClick={() => move(history.slice(0, -1))}
          >
            Previous documents
          </button>
          <span>Page {history.length}</span>
          <button
            disabled={!result?.next}
            onClick={() =>
              result?.next && move([...history, cursorHex(result.next)])
            }
          >
            Next documents
          </button>
        </div>
      )}
    </section>
  );
}
