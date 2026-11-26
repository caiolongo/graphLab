// Wrappers tipados dos comandos IPC. O frontend nunca fala com banco nenhum: tudo passa
// por aqui e é validado no backend Rust.

import { invoke } from "@tauri-apps/api/core";
import type {
  AppError,
  AppInfo,
  Dashboard,
  DashboardSummary,
  DataSource,
  DataSourceInput,
  QueryInput,
  QueryResult,
  SavedQuery,
  Schema,
  TestReport,
} from "./types";

export * from "./types";

export function isAppError(e: unknown): e is AppError {
  return typeof e === "object" && e !== null && "kind" in e && "message" in e;
}

export function errorMessage(e: unknown): string {
  if (isAppError(e)) return e.message;
  if (e instanceof Error) return e.message;
  return String(e);
}

export const ipc = {
  appInfo: () => invoke<AppInfo>("app_info"),

  datasourceList: () => invoke<DataSource[]>("datasource_list"),
  datasourceSave: (input: DataSourceInput) =>
    invoke<DataSource>("datasource_save", { input }),
  datasourceDelete: (id: string) => invoke<void>("datasource_delete", { id }),
  datasourceTest: (id: string) => invoke<TestReport>("datasource_test", { id }),
  datasourceSchema: (id: string) => invoke<Schema>("datasource_schema", { id }),

  queryList: () => invoke<SavedQuery[]>("query_list"),
  querySave: (input: QueryInput) => invoke<SavedQuery>("query_save", { input }),
  queryDelete: (id: string) => invoke<void>("query_delete", { id }),
  queryValidate: (datasourceId: string, text: string) =>
    invoke<{ normalized: string }>("query_validate", { datasourceId, text }),
  queryRun: (queryId: string, params?: unknown[], force?: boolean) =>
    invoke<QueryResult>("query_run", { queryId, params, force }),
  queryPreview: (datasourceId: string, text: string, params?: unknown[]) =>
    invoke<QueryResult>("query_preview", { datasourceId, text, params }),

  dashboardList: () => invoke<DashboardSummary[]>("dashboard_list"),
  dashboardGet: (id: string) => invoke<Dashboard>("dashboard_get", { id }),
  dashboardSave: (dashboard: Dashboard) =>
    invoke<Dashboard>("dashboard_save", { dashboard }),
  dashboardDelete: (id: string) => invoke<void>("dashboard_delete", { id }),
};
