import type { Schema } from "./types";

export type BrowseCell =
  | "Absent"
  | "Truncated"
  | { Scalar: string }
  | { Sequence: BrowseCell[] }
  | { Map: [BrowseCell, BrowseCell][] }
  | { Record: [string, BrowseCell][] }
  | { Variant: [string, BrowseCell | null] };
export interface BrowseRequest {
  store: string;
  entity: string;
  after: number[] | null;
  key: string[] | null;
  rows: number;
  bytes: number;
}
export interface BrowsePage {
  fingerprint: string;
  columns: string[];
  rows: BrowseCell[][];
  next: number[] | null;
}
export type TargetStore = (weak: string | null, entity: string) => string | null;

export interface ExplorerHost {
  canisters: {
    id: string;
    label: string;
    stores: { key: string; schema: Schema & { schema_fingerprint: string } }[];
  }[];
  readPage(
    canister: string,
    request: BrowseRequest,
    signal: AbortSignal,
  ): Promise<BrowsePage>;
}
declare global {
  interface Window {
    icDbExplorer?: ExplorerHost;
  }
}
export const fixtureRead: ExplorerHost["readPage"] = async (
  _,
  request,
  signal,
) => {
  const response = await fetch("/api/browse", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(request),
    signal,
  });
  if (!response.ok) throw new Error(await response.text());
  return response.json();
};
