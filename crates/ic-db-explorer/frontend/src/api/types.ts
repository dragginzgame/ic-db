export interface Field {
  name: string;
  type: string;
  optional: boolean;
  info: string;
  reference?: { target: string; index: string } | null;
}
export interface Entity {
  name: string;
  primary_key: string;
  fields: Field[];
  indexes: {
    name: string;
    fields: string[];
    unique: boolean;
    present_only: boolean;
  }[];
}
export interface Schema {
  schema_only?: boolean;
  entities: Entity[];
  types: { name: string; kind: string; members: Field[] }[];
}
export interface Page {
  columns: string[];
  rows: string[][];
  next: number[] | null;
}
