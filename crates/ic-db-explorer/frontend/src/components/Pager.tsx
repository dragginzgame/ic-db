type PagerProps = {
  history: { pageNumber: number; previous: () => void };
  next?: () => void;
  subject?: string;
};

export function Pager({ history, next, subject }: PagerProps) {
  const suffix = subject ? ` ${subject}` : "";
  return (
    <div className="pager">
      <button disabled={history.pageNumber === 1} onClick={history.previous}>
        Previous{suffix}
      </button>
      <span>Page {history.pageNumber}</span>
      <button disabled={!next} onClick={next}>Next{suffix}</button>
    </div>
  );
}
