// Espelho dos tipos de `src-tauri/src/models.rs`. Mantenha os dois em sincronia.

export type DataSourceKind = "postgres" | "mysql" | "sqlite";

export interface DataSourceOptions {
  timeoutMs: number;
  maxRows: number;
  maxBytes: number;
  ssl: boolean;
}

export interface DataSource {
  id: string;
  name: string;
  kind: DataSourceKind;
  host: string | null;
  port: number | null;
  /** Nome do banco; no SQLite, caminho do arquivo. */
  database: string | null;
  username: string | null;
  hasPassword: boolean;
  options: DataSourceOptions;
  cacheToDisk: boolean;
}

export interface DataSourceInput {
  id?: string;
  name: string;
  kind: DataSourceKind;
  host?: string | null;
  port?: number | null;
  database?: string | null;
  username?: string | null;
  /** `undefined` mantém a senha atual, `""` remove, outro valor substitui. */
  password?: string;
  options?: Partial<DataSourceOptions>;
  cacheToDisk?: boolean;
}

export interface TestReport {
  ok: boolean;
  canWrite: boolean;
  tableCount: number;
  elapsedMs: number;
}

export interface SchemaColumn {
  name: string;
  type: string;
}

export interface SchemaTable {
  schema: string | null;
  name: string;
  columns: SchemaColumn[];
}

export interface Schema {
  tables: SchemaTable[];
}

export interface QueryParam {
  name: string;
  type: string;
  default: unknown;
}

export interface SavedQuery {
  id: string;
  datasourceId: string;
  name: string;
  text: string;
  params: QueryParam[];
  ttlSeconds: number;
  autoRefreshSeconds: number | null;
}

export interface QueryInput {
  id?: string;
  datasourceId: string;
  name: string;
  text: string;
  params?: QueryParam[];
  ttlSeconds?: number;
  autoRefreshSeconds?: number | null;
}

export interface Column {
  name: string;
  type: string;
}

export interface QueryResult {
  columns: Column[];
  rows: unknown[][];
  truncated: boolean;
  elapsedMs: number;
  /** Unix epoch em ms. */
  updatedAt: number;
  fromCache: boolean;
}

export interface Layout {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Card {
  id: string;
  queryId: string | null;
  title: string | null;
  html: string;
  css: string;
  js: string;
  layout: Layout;
}

export interface Dashboard {
  id: string;
  name: string;
  filters: unknown;
  cards: Card[];
}

export interface DashboardSummary {
  id: string;
  name: string;
  cardCount: number;
}

export interface AppInfo {
  version: string;
  secretBackend: "keyring" | "memory";
}

export type AppErrorKind =
  | "guard"
  | "not_found"
  | "invalid"
  | "timeout"
  | "database"
  | "secret"
  | "internal";

export interface AppError {
  kind: AppErrorKind;
  message: string;
}
