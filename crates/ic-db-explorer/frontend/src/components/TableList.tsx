import { useState } from "react";
import type { Entity } from "../api/types";

// Adapted from the Explorer's searchable, schema-ordered table list.
export function TableList({
  entities,
  selected,
  onSelect,
}: {
  entities: Entity[];
  selected: string;
  onSelect: (name: string) => void;
}) {
  const [filter, setFilter] = useState("");
  const shown = entities.filter((entity) =>
    entity.name.toLowerCase().includes(filter.trim().toLowerCase()),
  );
  return (
    <nav aria-label="Entities">
      <input
        type="search"
        value={filter}
        onChange={(e) => setFilter(e.target.value)}
        placeholder="Filter entities"
        aria-label="Filter entities"
      />
      {shown.length === 0 && <p>No matching entities.</p>}
      <ul>
        {shown.map((entity) => (
          <li key={entity.name}>
            <button
              type="button"
              aria-current={selected === entity.name ? "true" : undefined}
              onClick={() => onSelect(entity.name)}
            >
              <strong>{entity.name}</strong>
              <small>
                {entity.fields.length} fields · {entity.indexes.length} indexes
              </small>
            </button>
          </li>
        ))}
      </ul>
    </nav>
  );
}
