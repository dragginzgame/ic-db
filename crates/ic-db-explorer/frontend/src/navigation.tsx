// Store and entity selections are local browser history entries.
import { useSyncExternalStore, type ReactNode } from "react";

function subscribe(update: () => void) {
  window.addEventListener("popstate", update);
  return () => window.removeEventListener("popstate", update);
}

export function useSelection() {
  return new URLSearchParams(
    useSyncExternalStore(subscribe, () => location.search),
  );
}

export function selectionUrl(store: string, entity?: string, lookup?: string) {
  const url = new URL(location.href);
  url.searchParams.set("store", store);
  if (entity) url.searchParams.set("entity", entity);
  else url.searchParams.delete("entity");
  if (lookup !== undefined) url.searchParams.set("lookup", lookup);
  else url.searchParams.delete("lookup");
  return url;
}

export function navigate(url: URL) {
  if (url.href === location.href) return;
  window.history.pushState(null, "", url);
  window.dispatchEvent(new PopStateEvent("popstate"));
}

export function EntityLink({
  store,
  entity,
  children,
  lookup,
}: {
  store: string | null;
  entity: string;
  children: ReactNode;
  lookup?: string;
}) {
  if (store === null) return <>{children}</>;
  const url = selectionUrl(store, entity, lookup);
  return (
    <a
      className="schema-link"
      href={url.href}
      onClick={(event) => {
        if (
          event.button ||
          event.metaKey ||
          event.ctrlKey ||
          event.shiftKey ||
          event.altKey
        )
          return;
        event.preventDefault();
        navigate(url);
      }}
    >
      {children}
    </a>
  );
}
