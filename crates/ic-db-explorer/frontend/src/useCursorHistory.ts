import { useState } from "react";

export function useCursorHistory<T>(onChange?: () => void) {
  const [history, setHistory] = useState<(T | null)[]>([null]);
  function move(next: (T | null)[]) {
    onChange?.();
    setHistory(next);
  }
  return {
    cursor: history[history.length - 1],
    pageNumber: history.length,
    next: (cursor: T) => move([...history, cursor]),
    previous: () => {
      if (history.length > 1) move(history.slice(0, -1));
    },
    reset: () => move([null]),
  };
}
