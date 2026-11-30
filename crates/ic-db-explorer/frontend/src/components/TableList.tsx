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
  const groups = new Map<string, Entity[]>([["", []]]);
  for (const entity of shown) {
    const dot = entity.name.indexOf(".");
    const namespace = dot < 0 ? "" : entity.name.slice(0, dot);
    const group = groups.get(namespace);
    if (group) group.push(entity);
    else groups.set(namespace, [entity]);
  }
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
      <div className="entity-groups">
        {Array.from(groups, ([namespace, members]) => members.length > 0 && (
          <div key={namespace}>
            {namespace && <h3>{namespace}</h3>}
            <ul aria-label={namespace || "Root entities"}>
              {members.map((entity) => (
                <li key={entity.name}>
                  <button
                    type="button"
                    aria-label={namespace ? entity.name : undefined}
                    aria-current={selected === entity.name ? "true" : undefined}
                    onClick={() => onSelect(entity.name)}
                  >
                    <strong>{namespace ? entity.name.slice(namespace.length + 1) : entity.name}</strong>
                    <small>{entity.fields.length} fields · {entity.indexes.length} indexes</small>
                  </button>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>
    </nav>
  );
}
