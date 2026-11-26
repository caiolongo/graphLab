import type { QueryResult } from "../../ipc";

function cell(v: unknown): string {
  if (v === null || v === undefined) return "∅";
  if (typeof v === "object") return JSON.stringify(v);
  return String(v);
}

export function ResultTable({ result }: { result: QueryResult }) {
  return (
    <div className="result">
      <div className="result-meta">
        {result.rows.length} linha{result.rows.length === 1 ? "" : "s"} · {result.elapsedMs} ms
        {result.fromCache && " · do cache"}
        {result.truncated && <span className="tag warn">limite de linhas atingido</span>}
      </div>
      <div className="table-wrap">
        <table>
          <thead>
            <tr>
              {result.columns.map((c, i) => (
                <th key={i} title={c.type}>
                  {c.name}
                  <span className="col-type">{c.type}</span>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {result.rows.map((row, r) => (
              <tr key={r}>
                {row.map((v, c) => (
                  <td key={c} className={v === null ? "null" : typeof v === "number" ? "num" : undefined}>
                    {cell(v)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
