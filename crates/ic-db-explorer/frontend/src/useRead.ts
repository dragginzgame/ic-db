import { useEffect, useState } from "react";

type Read<T> = (signal: AbortSignal) => Promise<T>;

export function useRead<T>(load: Read<T>): { data: T | null; error: string } {
  const [result, setResult] = useState<{
    load: Read<T>;
    data: T | null;
    error: string;
  }>();
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    async function read() {
      try {
        const data = await load(signal);
        if (!signal.aborted) setResult({ load, data, error: "" });
      } catch (cause) {
        if (!signal.aborted)
          setResult({ load, data: null, error: cause instanceof Error ? cause.message : String(cause) });
      }
    }
    void read();
    return () => controller.abort();
  }, [load]);
  return result?.load === load ? result : { data: null, error: "" };
}
