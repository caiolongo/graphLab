import { useState } from "react";
import {
  errorMessage,
  ipc,
  type DataSource,
  type DataSourceInput,
  type DataSourceKind,
  type TestReport,
} from "../../ipc";
import { useApp } from "../../store";

const KINDS: { id: DataSourceKind; label: string; port: number | null }[] = [
  { id: "postgres", label: "PostgreSQL", port: 5432 },
  { id: "mysql", label: "MySQL", port: 3306 },
  { id: "sqlite", label: "SQLite", port: null },
];

interface FormState {
  id?: string;
  name: string;
  kind: DataSourceKind;
  host: string;
  port: string;
  database: string;
  username: string;
  password: string;
  passwordTouched: boolean;
  hasPassword: boolean;
  timeoutMs: string;
  maxRows: string;
  ssl: boolean;
}

const empty: FormState = {
  name: "",
  kind: "postgres",
  host: "localhost",
  port: "5432",
  database: "",
  username: "",
  password: "",
  passwordTouched: false,
  hasPassword: false,
  timeoutMs: "15000",
  maxRows: "5000",
  ssl: false,
};

function toForm(ds: DataSource): FormState {
  return {
    id: ds.id,
    name: ds.name,
    kind: ds.kind,
    host: ds.host ?? "",
    port: ds.port?.toString() ?? "",
    database: ds.database ?? "",
    username: ds.username ?? "",
    password: "",
    passwordTouched: false,
    hasPassword: ds.hasPassword,
    timeoutMs: ds.options.timeoutMs.toString(),
    maxRows: ds.options.maxRows.toString(),
    ssl: ds.options.ssl,
  };
}

function toInput(f: FormState): DataSourceInput {
  const isFile = f.kind === "sqlite";
  return {
    id: f.id,
    name: f.name,
    kind: f.kind,
    host: isFile ? null : f.host || null,
    port: isFile || !f.port ? null : Number(f.port),
    database: f.database || null,
    username: isFile ? null : f.username || null,
    password: isFile ? undefined : f.passwordTouched ? f.password : undefined,
    options: {
      timeoutMs: Number(f.timeoutMs) || 15000,
      maxRows: Number(f.maxRows) || 5000,
      ssl: f.ssl,
    },
  };
}

type TestState =
  | { status: "idle" }
  | { status: "running" }
  | { status: "ok"; report: TestReport }
  | { status: "error"; message: string };

export function DataSourcesPage() {
  const { datasources, saveDatasource, deleteDatasource } = useApp();
  const [form, setForm] = useState<FormState | null>(datasources.length ? null : empty);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [test, setTest] = useState<TestState>({ status: "idle" });

  const set = <K extends keyof FormState>(k: K, v: FormState[K]) =>
    setForm((f) => (f ? { ...f, [k]: v } : f));

  const open = (f: FormState) => {
    setForm(f);
    setError(null);
    setTest({ status: "idle" });
  };

  const save = async () => {
    if (!form) return;
    setSaving(true);
    setError(null);
    setTest({ status: "running" });
    try {
      const saved = await saveDatasource(toInput(form));
      setForm(toForm(saved));
      // ao salvar, conecta, lê o schema e checa permissão de escrita
      try {
        const report = await ipc.datasourceTest(saved.id);
        setTest({ status: "ok", report });
      } catch (e) {
        setTest({ status: "error", message: errorMessage(e) });
      }
    } catch (e) {
      setError(errorMessage(e));
      setTest({ status: "idle" });
    } finally {
      setSaving(false);
    }
  };

  const remove = async () => {
    if (!form?.id) return;
    if (!confirm(`Apagar a conexão "${form.name}" e todas as queries dela?`)) return;
    try {
      await deleteDatasource(form.id);
      setForm(null);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <div className="split">
      <section className="list-pane">
        <header className="pane-head">
          <h2>Conexões</h2>
          <button className="btn small" onClick={() => open(empty)}>
            Nova
          </button>
        </header>
        <ul className="list">
          {datasources.map((ds) => (
            <li key={ds.id}>
              <button
                className={form?.id === ds.id ? "list-item active" : "list-item"}
                onClick={() => open(toForm(ds))}
              >
                <span>{ds.name}</span>
                <span className="muted">{ds.kind}</span>
              </button>
            </li>
          ))}
          {datasources.length === 0 && <li className="muted pad">Nenhuma conexão ainda.</li>}
        </ul>
      </section>

      <section className="detail-pane">
        {!form ? (
          <div className="empty">Escolha uma conexão ou crie uma nova.</div>
        ) : (
          <form
            className="form"
            onSubmit={(e) => {
              e.preventDefault();
              save();
            }}
          >
            <h2>{form.id ? form.name || "Conexão" : "Nova conexão"}</h2>

            <label>
              Nome
              <input value={form.name} onChange={(e) => set("name", e.target.value)} required />
            </label>

            <label>
              Banco
              <select
                value={form.kind}
                onChange={(e) => {
                  const kind = e.target.value as DataSourceKind;
                  const port = KINDS.find((k) => k.id === kind)?.port;
                  setForm((f) => (f ? { ...f, kind, port: port?.toString() ?? "" } : f));
                }}
              >
                {KINDS.map((k) => (
                  <option key={k.id} value={k.id}>
                    {k.label}
                  </option>
                ))}
              </select>
            </label>

            {form.kind === "sqlite" ? (
              <label>
                Caminho do arquivo
                <input
                  value={form.database}
                  onChange={(e) => set("database", e.target.value)}
                  placeholder="C:\dados\vendas.db"
                  required
                />
                <small className="muted">Aberto sempre em modo somente leitura.</small>
              </label>
            ) : (
              <>
                <div className="row">
                  <label className="grow">
                    Host
                    <input value={form.host} onChange={(e) => set("host", e.target.value)} required />
                  </label>
                  <label className="narrow">
                    Porta
                    <input
                      value={form.port}
                      inputMode="numeric"
                      onChange={(e) => set("port", e.target.value.replace(/\D/g, ""))}
                    />
                  </label>
                </div>
                <label>
                  Banco de dados
                  <input
                    value={form.database}
                    onChange={(e) => set("database", e.target.value)}
                    required
                  />
                </label>
                <div className="row">
                  <label className="grow">
                    Usuário
                    <input
                      value={form.username}
                      onChange={(e) => set("username", e.target.value)}
                      autoComplete="off"
                      required
                    />
                  </label>
                  <label className="grow">
                    Senha
                    <input
                      type="password"
                      value={form.password}
                      placeholder={form.hasPassword && !form.passwordTouched ? "•••••• (salva no keychain)" : ""}
                      autoComplete="new-password"
                      onChange={(e) =>
                        setForm((f) => (f ? { ...f, password: e.target.value, passwordTouched: true } : f))
                      }
                    />
                  </label>
                </div>
                <p className="hint">
                  Use um usuário com permissão só de <code>SELECT</code>. É a única garantia real de que
                  nada será alterado no banco.
                </p>
                <label className="check">
                  <input type="checkbox" checked={form.ssl} onChange={(e) => set("ssl", e.target.checked)} />
                  Exigir SSL/TLS
                </label>
              </>
            )}

            <details>
              <summary>Limites</summary>
              <div className="row">
                <label className="grow">
                  Timeout (ms)
                  <input
                    value={form.timeoutMs}
                    inputMode="numeric"
                    onChange={(e) => set("timeoutMs", e.target.value.replace(/\D/g, ""))}
                  />
                </label>
                <label className="grow">
                  Máximo de linhas
                  <input
                    value={form.maxRows}
                    inputMode="numeric"
                    onChange={(e) => set("maxRows", e.target.value.replace(/\D/g, ""))}
                  />
                </label>
              </div>
            </details>

            {error && <div className="alert error">{error}</div>}
            {test.status === "running" && <div className="alert">Testando conexão…</div>}
            {test.status === "error" && (
              <div className="alert error">Salva, mas a conexão falhou: {test.message}</div>
            )}
            {test.status === "ok" && (
              <div className={test.report.canWrite ? "alert warn" : "alert ok"}>
                Conectado em {test.report.elapsedMs} ms · {test.report.tableCount} tabelas.
                {test.report.canWrite && (
                  <>
                    {" "}
                    <strong>Este usuário pode escrever no banco.</strong> O app só executa leituras,
                    mas recomendamos trocar por um usuário read-only.
                  </>
                )}
              </div>
            )}

            <div className="actions">
              <button className="btn primary" type="submit" disabled={saving}>
                {saving ? "Salvando…" : "Salvar e testar"}
              </button>
              {form.id && (
                <button className="btn danger" type="button" onClick={remove}>
                  Apagar
                </button>
              )}
            </div>
          </form>
        )}
      </section>
    </div>
  );
}
