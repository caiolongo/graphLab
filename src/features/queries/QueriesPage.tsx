import { useEffect, useMemo, useRef, useState } from "react";
import Editor, { type OnMount } from "@monaco-editor/react";
import { errorMessage, ipc, type QueryResult, type SavedQuery, type Schema } from "../../ipc";
import { useApp } from "../../store";
import { languageFor, registerSchemaCompletion } from "./monaco";
import { ResultTable } from "./ResultTable";

interface Draft {
  id?: string;
  name: string;
  datasourceId: string;
  text: string;
  ttlSeconds: string;
}

type Validation = { status: "idle" | "checking" | "ok" } | { status: "error"; message: string };

function toDraft(q: SavedQuery): Draft {
  return {
    id: q.id,
    name: q.name,
    datasourceId: q.datasourceId,
    text: q.text,
    ttlSeconds: q.ttlSeconds.toString(),
  };
}

export function QueriesPage({ onNeedDatasource }: { onNeedDatasource: () => void }) {
  const { datasources, queries, saveQuery, deleteQuery } = useApp();
  const newDraft = (): Draft => ({
    name: "",
    datasourceId: datasources[0]?.id ?? "",
    text: "SELECT 1",
    ttlSeconds: "300",
  });

  const [draft, setDraft] = useState<Draft>(() => (queries[0] ? toDraft(queries[0]) : newDraft()));
  const [validation, setValidation] = useState<Validation>({ status: "idle" });
  const [result, setResult] = useState<QueryResult | null>(null);
  const [runError, setRunError] = useState<string | null>(null);
  const [running, setRunning] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [schema, setSchema] = useState<Schema | null>(null);

  const datasource = datasources.find((d) => d.id === draft.datasourceId);
  const language = datasource ? languageFor[datasource.kind] : "sql";

  // valida no backend (só o parser) enquanto o usuário digita
  useEffect(() => {
    if (!draft.datasourceId || !draft.text.trim()) {
      setValidation({ status: "idle" });
      return;
    }
    setValidation({ status: "checking" });
    const t = setTimeout(() => {
      ipc
        .queryValidate(draft.datasourceId, draft.text)
        .then(() => setValidation({ status: "ok" }))
        .catch((e) => setValidation({ status: "error", message: errorMessage(e) }));
    }, 350);
    return () => clearTimeout(t);
  }, [draft.datasourceId, draft.text]);

  // schema da conexão para o autocomplete
  useEffect(() => {
    setSchema(null);
    if (!draft.datasourceId) return;
    let alive = true;
    ipc
      .datasourceSchema(draft.datasourceId)
      .then((s) => alive && setSchema(s))
      .catch(() => alive && setSchema(null));
    return () => {
      alive = false;
    };
  }, [draft.datasourceId]);

  useEffect(() => registerSchemaCompletion(language, schema), [language, schema]);

  const run = async () => {
    if (!draft.datasourceId) return;
    setRunning(true);
    setRunError(null);
    try {
      setResult(await ipc.queryPreview(draft.datasourceId, draft.text));
    } catch (e) {
      setRunError(errorMessage(e));
    } finally {
      setRunning(false);
    }
  };

  // Ctrl/Cmd+Enter executa; a ref evita capturar um `run` antigo no Monaco
  const runRef = useRef(run);
  runRef.current = run;
  const onMount: OnMount = (editor, monaco) => {
    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.Enter, () => runRef.current());
  };

  const save = async () => {
    setSaveError(null);
    try {
      const saved = await saveQuery({
        id: draft.id,
        name: draft.name,
        datasourceId: draft.datasourceId,
        text: draft.text,
        ttlSeconds: Number(draft.ttlSeconds) || 300,
      });
      setDraft(toDraft(saved));
    } catch (e) {
      setSaveError(errorMessage(e));
    }
  };

  const remove = async () => {
    if (!draft.id || !confirm(`Apagar a query "${draft.name}"?`)) return;
    await deleteQuery(draft.id);
    reset(newDraft());
  };

  const reset = (d: Draft) => {
    setDraft(d);
    setResult(null);
    setRunError(null);
    setSaveError(null);
  };
  const select = (q: SavedQuery) => reset(toDraft(q));

  const byDatasource = useMemo(
    () => Object.fromEntries(datasources.map((d) => [d.id, d.name])),
    [datasources],
  );

  if (datasources.length === 0) {
    return (
      <div className="empty">
        <p>Crie uma conexão antes de escrever queries.</p>
        <button className="btn primary" onClick={onNeedDatasource}>
          Criar conexão
        </button>
      </div>
    );
  }

  return (
    <div className="split">
      <section className="list-pane">
        <header className="pane-head">
          <h2>Queries</h2>
          <button className="btn small" onClick={() => reset(newDraft())}>
            Nova
          </button>
        </header>
        <ul className="list">
          {queries.map((q) => (
            <li key={q.id}>
              <button
                className={draft.id === q.id ? "list-item active" : "list-item"}
                onClick={() => select(q)}
              >
                <span>{q.name}</span>
                <span className="muted">{byDatasource[q.datasourceId]}</span>
              </button>
            </li>
          ))}
          {queries.length === 0 && <li className="muted pad">Nenhuma query salva.</li>}
        </ul>
      </section>

      <section className="detail-pane editor-pane">
        <div className="toolbar">
          <input
            className="title-input"
            placeholder="Nome da query"
            value={draft.name}
            onChange={(e) => setDraft({ ...draft, name: e.target.value })}
          />
          <select
            value={draft.datasourceId}
            onChange={(e) => setDraft({ ...draft, datasourceId: e.target.value })}
          >
            {datasources.map((d) => (
              <option key={d.id} value={d.id}>
                {d.name}
              </option>
            ))}
          </select>
          <label className="inline" title="Por quanto tempo o resultado fica no cache">
            Cache
            <input
              className="narrow"
              value={draft.ttlSeconds}
              inputMode="numeric"
              onChange={(e) => setDraft({ ...draft, ttlSeconds: e.target.value.replace(/\D/g, "") })}
            />
            s
          </label>
          <span className="spacer" />
          <button className="btn" onClick={run} disabled={running || validation.status === "error"}>
            {running ? "Executando…" : "Executar ⌃↵"}
          </button>
          <button className="btn primary" onClick={save} disabled={validation.status === "error"}>
            Salvar
          </button>
          {draft.id && (
            <button className="btn danger" onClick={remove}>
              Apagar
            </button>
          )}
        </div>

        <div className="editor">
          <Editor
            language={language}
            value={draft.text}
            theme="vs-dark"
            onChange={(v) => setDraft((d) => ({ ...d, text: v ?? "" }))}
            onMount={onMount}
            options={{
              minimap: { enabled: false },
              fontSize: 13,
              scrollBeyondLastLine: false,
              automaticLayout: true,
              tabSize: 2,
            }}
          />
        </div>

        <div className={`validation ${validation.status}`}>
          {validation.status === "checking" && "Verificando…"}
          {validation.status === "ok" && "✓ Consulta somente leitura"}
          {validation.status === "error" && `✕ ${validation.message}`}
        </div>

        {saveError && <div className="alert error">{saveError}</div>}
        {runError && <div className="alert error">{runError}</div>}
        {result && <ResultTable result={result} />}
      </section>
    </div>
  );
}
