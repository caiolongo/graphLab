//! Testes dos drivers contra bancos reais.
//!
//! - SQLite roda sempre (arquivo temporário).
//! - Postgres e MySQL rodam só com `GRAPHLAB_IT=1`, contra os bancos do
//!   `docker-compose.yml` (`docker compose run --rm test`). Os dados vêm de `docker/seed/`.
//!
//! Aqui a query é montada direto em `QuerySpec`, **sem passar pelo guard**, para provar que
//! a camada 3 (transação/conexão read-only) segura a escrita sozinha.

use serde_json::json;

use super::{build, DataSource, QuerySpec};
use crate::models::{DataSource as Config, DataSourceKind, DataSourceOptions};

fn raw(sql: &str) -> QuerySpec {
    QuerySpec {
        sql: sql.to_string(),
        limits: DataSourceOptions::default(),
    }
}

fn config(kind: DataSourceKind, host: Option<String>, port: u16, db: &str, user: &str) -> Config {
    Config {
        id: "it".into(),
        name: "it".into(),
        kind,
        host,
        port: Some(port),
        database: Some(db.into()),
        username: Some(user.into()),
        credential_id: None,
        has_password: false,
        options: DataSourceOptions::default(),
        cache_to_disk: false,
    }
}

async fn assert_write_blocked(source: &dyn DataSource, sql: &str) {
    let r = source.query(&raw(sql), &vec![]).await;
    assert!(r.is_err(), "a escrita `{sql}` deveria falhar na camada 3");
}

// ───────────────────────────── SQLite ─────────────────────────────

#[tokio::test]
async fn sqlite_reads_and_blocks_writes() {
    let dir = std::env::temp_dir().join(format!("graphlab-it-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("vendas.db");
    {
        use sqlx::{ConnectOptions, Executor};
        let mut conn = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .connect()
            .await
            .unwrap();
        conn.execute(
            "CREATE TABLE vendas (id INTEGER PRIMARY KEY, mes TEXT, total REAL, pago BOOLEAN);
             INSERT INTO vendas (mes, total, pago) VALUES ('2026-01', 10.5, 1), ('2026-02', 20, 0), ('2026-03', 30, 1);",
        )
        .await
        .unwrap();
    }

    let mut cfg = config(DataSourceKind::Sqlite, None, 0, path.to_str().unwrap(), "");
    cfg.options.max_rows = 2;
    let source = build(&cfg, None).unwrap();

    source.test().await.unwrap();
    assert!(!source.check_write_permission().await.unwrap());

    let schema = source.schema().await.unwrap();
    assert_eq!(schema.tables.len(), 1);
    assert_eq!(schema.tables[0].columns.len(), 4);

    let mut spec = raw("SELECT mes, total, pago FROM vendas WHERE total > ? ORDER BY id");
    spec.limits.max_rows = 2;
    let rs = source.query(&spec, &vec![json!(5)]).await.unwrap();
    assert_eq!(rs.columns.len(), 3);
    assert_eq!(rs.rows.len(), 2);
    assert!(rs.truncated, "limite de linhas deveria truncar");
    assert_eq!(rs.rows[0], vec![json!("2026-01"), json!(10.5), json!(true)]);

    let empty = source
        .query(&raw("SELECT mes FROM vendas WHERE 1 = 0"), &vec![])
        .await
        .unwrap();
    assert_eq!(empty.columns.len(), 1, "colunas mesmo sem linhas");

    for sql in [
        "DELETE FROM vendas",
        "UPDATE vendas SET total = 0",
        "INSERT INTO vendas (mes) VALUES ('x')",
        "DROP TABLE vendas",
        "CREATE TABLE x (id int)",
    ] {
        assert_write_blocked(source.as_ref(), sql).await;
    }
    let count = source
        .query(&raw("SELECT count(*) FROM vendas"), &vec![])
        .await
        .unwrap();
    assert_eq!(count.rows[0][0], json!(3));

    source.close().await;
    let _ = std::fs::remove_dir_all(dir);
}

// ─────────────────────── Postgres / MySQL (Docker) ───────────────────────

fn it_enabled() -> bool {
    std::env::var("GRAPHLAB_IT").as_deref() == Ok("1")
}

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}

#[tokio::test]
async fn postgres_layers() {
    if !it_enabled() {
        eprintln!("GRAPHLAB_IT != 1: pulando teste do Postgres");
        return;
    }
    let host = Some(env("GRAPHLAB_IT_PG_HOST", "localhost"));
    let port: u16 = env("GRAPHLAB_IT_PG_PORT", "5432").parse().unwrap();

    // Usuário dono das tabelas: pode escrever, então o app deve avisar, e mesmo assim a
    // transação read-only bloqueia a escrita.
    let owner = build(
        &config(DataSourceKind::Postgres, host.clone(), port, "graphlab_demo", "demo_owner"),
        Some("demo_owner".into()),
    )
    .unwrap();
    owner.test().await.unwrap();
    assert!(owner.check_write_permission().await.unwrap());
    for sql in [
        "DELETE FROM vendas",
        "UPDATE vendas SET total = 0",
        "CREATE TABLE x (id int)",
        "SELECT nextval('vendas_id_seq')",
    ] {
        assert_write_blocked(owner.as_ref(), sql).await;
    }

    // Timeout no banco
    let mut slow = raw("SELECT pg_sleep(5)");
    slow.limits.timeout_ms = 300;
    assert!(owner.query(&slow, &vec![]).await.is_err());

    // Usuário read-only recomendado
    let reader = build(
        &config(DataSourceKind::Postgres, host, port, "graphlab_demo", "demo_reader"),
        Some("demo_reader".into()),
    )
    .unwrap();
    assert!(!reader.check_write_permission().await.unwrap());
    let rs = reader
        .query(
            &raw("SELECT id, cliente, total, pago, criado_em, extra FROM vendas WHERE total > $1 ORDER BY id LIMIT 1"),
            &vec![json!(0)],
        )
        .await
        .unwrap();
    assert_eq!(rs.rows.len(), 1);
    let row = &rs.rows[0];
    assert!(row[0].is_i64());
    assert!(row[1].is_string());
    assert!(row[2].is_f64(), "numeric deveria virar número: {:?}", row[2]);
    assert!(row[3].is_boolean());
    assert!(row[4].is_string());
    assert!(row[5].is_object(), "jsonb deveria virar objeto: {:?}", row[5]);
    let schema = reader.schema().await.unwrap();
    assert!(schema.tables.iter().any(|t| t.name == "vendas"));
}

#[tokio::test]
async fn mysql_layers() {
    if !it_enabled() {
        eprintln!("GRAPHLAB_IT != 1: pulando teste do MySQL");
        return;
    }
    let host = Some(env("GRAPHLAB_IT_MYSQL_HOST", "localhost"));
    let port: u16 = env("GRAPHLAB_IT_MYSQL_PORT", "3306").parse().unwrap();

    let owner = build(
        &config(DataSourceKind::Mysql, host.clone(), port, "graphlab_demo", "demo_owner"),
        Some("demo_owner".into()),
    )
    .unwrap();
    owner.test().await.unwrap();
    assert!(owner.check_write_permission().await.unwrap());
    for sql in [
        "DELETE FROM vendas",
        "UPDATE vendas SET total = 0",
        "INSERT INTO vendas (cliente, total) VALUES ('x', 1)",
    ] {
        assert_write_blocked(owner.as_ref(), sql).await;
    }

    let reader = build(
        &config(DataSourceKind::Mysql, host, port, "graphlab_demo", "demo_reader"),
        Some("demo_reader".into()),
    )
    .unwrap();
    assert!(!reader.check_write_permission().await.unwrap());
    let rs = reader
        .query(
            &raw("SELECT id, cliente, total, pago, criado_em, extra FROM vendas WHERE total > ? ORDER BY id LIMIT 1"),
            &vec![json!(0)],
        )
        .await
        .unwrap();
    let row = &rs.rows[0];
    assert!(row[0].is_number());
    assert!(row[1].is_string());
    assert!(row[2].is_f64(), "decimal deveria virar número: {:?}", row[2]);
    assert!(row[3].is_boolean(), "tinyint(1) deveria virar bool: {:?}", row[3]);
    assert!(row[4].is_string());
    assert!(row[5].is_object(), "json deveria virar objeto: {:?}", row[5]);
}
