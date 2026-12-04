export interface Field {
  name: string;
  type: string;
  optional: boolean;
  info: string;
  reference?: { target_entity: string; target_field: string; index: string | null; weak_store: string | null; member?: string | null } | null;
}
export interface Entity {
  name: string;
  primary_key: string[];
  fields: Field[];
  indexes: {
    name: string;
    fields: string[];
    unique: boolean;
    present_only: boolean;
    reference?: string | null;
    filter?: [string, boolean] | null;
  }[];
}
export interface Schema {
  schema_only?: boolean;
  schema_fingerprint?: string;
  status?: { schema: number[] };
  entities: Entity[];
  types: { name: string; kind: string; members: Field[] }[];
}
export interface ResolvedSchema extends Schema {
  schema_fingerprint: string;
}
export interface Page {
  columns: string[];
  rows: string[][];
  next: number[] | null;
}
