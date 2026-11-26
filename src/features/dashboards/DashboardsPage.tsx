import { useEffect, useState } from "react";
import { errorMessage, ipc, type DashboardSummary } from "../../ipc";

// O grid (react-grid-layout) e os cards em modo template entram na próxima etapa da fase 1.
// O backend já grava e lê dashboards, cards e layout.
export function DashboardsPage() {
  const [list, setList] = useState<DashboardSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    ipc.dashboardList().then(setList).catch((e) => setError(errorMessage(e)));
  }, []);

  return (
    <div className="page">
      <h2>Dashboards</h2>
      {error && <div className="alert error">{error}</div>}
      <p className="muted">
        O grid de cards ainda não foi implementado. Por enquanto, crie conexões e queries: os cards
        vão apontar para essas queries.
      </p>
      {list && list.length > 0 && (
        <ul className="list">
          {list.map((d) => (
            <li key={d.id} className="list-item">
              <span>{d.name}</span>
              <span className="muted">{d.cardCount} cards</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
