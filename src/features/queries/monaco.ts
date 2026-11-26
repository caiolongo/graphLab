// Monaco servido pelo próprio app, sem CDN: o `@monaco-editor/react` por padrão baixa o
// editor da internet, o que não funciona em redes isoladas.

import { loader } from "@monaco-editor/react";
import * as monaco from "monaco-editor/editor/editor.api";
import "monaco-editor/languages/definitions/sql/register";
import "monaco-editor/languages/definitions/pgsql/register";
import "monaco-editor/languages/definitions/mysql/register";
import EditorWorker from "monaco-editor/editor/editor.worker?worker";

import type { DataSourceKind, Schema } from "../../ipc";

self.MonacoEnvironment = {
  getWorker: () => new EditorWorker(),
};

loader.config({ monaco });

export const languageFor: Record<DataSourceKind, string> = {
  postgres: "pgsql",
  mysql: "mysql",
  sqlite: "sql",
};

let completion: monaco.IDisposable | null = null;

/** Registra o autocomplete de tabelas e colunas do schema da conexão atual. */
export function registerSchemaCompletion(language: string, schema: Schema | null) {
  completion?.dispose();
  completion = null;
  if (!schema) return;

  completion = monaco.languages.registerCompletionItemProvider(language, {
    provideCompletionItems(model, position) {
      const word = model.getWordUntilPosition(position);
      const range = {
        startLineNumber: position.lineNumber,
        endLineNumber: position.lineNumber,
        startColumn: word.startColumn,
        endColumn: word.endColumn,
      };
      const suggestions: monaco.languages.CompletionItem[] = [];
      for (const t of schema.tables) {
        suggestions.push({
          label: t.name,
          kind: monaco.languages.CompletionItemKind.Class,
          detail: t.schema ? `tabela · ${t.schema}` : "tabela",
          insertText: t.name,
          range,
        });
        for (const c of t.columns) {
          suggestions.push({
            label: c.name,
            kind: monaco.languages.CompletionItemKind.Field,
            detail: `${t.name} · ${c.type}`,
            insertText: c.name,
            range,
          });
        }
      }
      return { suggestions };
    },
  });
}
