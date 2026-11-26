import { useEffect, useState } from "react";
import { errorMessage } from "../ipc";
import { useApp } from "../store";
import { DataSourcesPage } from "../features/datasources/DataSourcesPage";
import { QueriesPage } from "../features/queries/QueriesPage";
import { DashboardsPage } from "../features/dashboards/DashboardsPage";

type Route = "dashboards" | "queries" | "datasources";

const NAV: { id: Route; label: string }[] = [
  { id: "dashboards", label: "Dashboards" },
  { id: "queries", label: "Queries" },
  { id: "datasources", label: "Conexões" },
];

export default function App() {
  const { load, loaded, info, datasources } = useApp();
  const [route, setRoute] = useState<Route>("datasources");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    load().catch((e) => setError(errorMessage(e)));
  }, [load]);

  useEffect(() => {
    if (loaded && datasources.length > 0) setRoute((r) => (r === "datasources" ? "queries" : r));
  }, [loaded]);

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">GraphLab</div>
        <nav>
          {NAV.map((n) => (
            <button
              key={n.id}
              className={route === n.id ? "nav-item active" : "nav-item"}
              onClick={() => setRoute(n.id)}
            >
              {n.label}
            </button>
          ))}
        </nav>
        <div className="sidebar-foot">
          {info && (
            <>
              <span>v{info.version}</span>
              {info.secretBackend === "memory" && (
                <span className="tag warn" title="Senhas ficam só na memória e somem ao fechar o app">
                  senhas em memória
                </span>
              )}
            </>
          )}
        </div>
      </aside>
      <main className="content">
        {error ? (
          <div className="alert error">Não foi possível iniciar: {error}</div>
        ) : !loaded ? (
          <div className="empty">Carregando…</div>
        ) : route === "datasources" ? (
          <DataSourcesPage />
        ) : route === "queries" ? (
          <QueriesPage onNeedDatasource={() => setRoute("datasources")} />
        ) : (
          <DashboardsPage />
        )}
      </main>
    </div>
  );
}
