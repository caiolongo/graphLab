-- Metadados do app: conexões, queries, dashboards e cards.
-- Senhas nunca ficam aqui: `credential_id` é a chave no keychain do SO.

CREATE TABLE datasource (
  id            TEXT PRIMARY KEY,
  name          TEXT NOT NULL,
  kind          TEXT NOT NULL,      -- postgres | mysql | sqlite | mssql | mongodb
  host          TEXT,
  port          INTEGER,
  database      TEXT,
  username      TEXT,
  credential_id TEXT,
  options_json  TEXT,               -- ssl, timeout, max_rows
  cache_to_disk INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE query (
  id            TEXT PRIMARY KEY,
  datasource_id TEXT NOT NULL REFERENCES datasource(id) ON DELETE CASCADE,
  name          TEXT NOT NULL,
  text          TEXT NOT NULL,      -- SQL ou JSON (Mongo)
  params_json   TEXT,               -- [{ name, type, default }]
  ttl_seconds   INTEGER NOT NULL DEFAULT 300,
  auto_refresh_seconds INTEGER      -- NULL = só manual
);

CREATE TABLE dashboard (
  id           TEXT PRIMARY KEY,
  name         TEXT NOT NULL,
  filters_json TEXT                 -- filtros globais ligados aos params
);

CREATE TABLE card (
  id           TEXT PRIMARY KEY,
  dashboard_id TEXT NOT NULL REFERENCES dashboard(id) ON DELETE CASCADE,
  query_id     TEXT REFERENCES query(id) ON DELETE SET NULL,
  title        TEXT,
  html         TEXT NOT NULL DEFAULT '',
  css          TEXT NOT NULL DEFAULT '',
  js           TEXT NOT NULL DEFAULT '',  -- vazio = modo template
  layout_json  TEXT NOT NULL              -- { x, y, w, h }
);

CREATE INDEX card_dashboard ON card(dashboard_id);
CREATE INDEX query_datasource ON query(datasource_id);

CREATE TABLE result_cache (         -- só para conexões com cache_to_disk = 1
  key        TEXT PRIMARY KEY,
  payload    BLOB NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
);
