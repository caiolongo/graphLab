//! Casos que o guard precisa aceitar e, principalmente, rejeitar.
//! Toda regressão de segurança encontrada deve virar um caso aqui.

use super::validate_sql;
use crate::models::DataSourceKind::{self, Mysql, Postgres, Sqlite};

const ALL: [DataSourceKind; 3] = [Postgres, Mysql, Sqlite];

fn assert_accepts(kind: DataSourceKind, sql: &str) {
    if let Err(e) = validate_sql(kind, sql) {
        panic!("[{kind:?}] deveria aceitar `{sql}`, mas rejeitou: {e}");
    }
}

fn assert_rejects(kind: DataSourceKind, sql: &str) {
    if validate_sql(kind, sql).is_ok() {
        panic!("[{kind:?}] deveria rejeitar `{sql}`, mas aceitou");
    }
}

// ───────────────────────────── aceitas ─────────────────────────────

#[test]
fn accepts_plain_selects_everywhere() {
    let cases = [
        "SELECT 1",
        "select * from vendas",
        "SELECT id, total FROM vendas WHERE total > 10 ORDER BY total DESC LIMIT 5",
        "SELECT count(*) AS n FROM clientes",
        "SELECT a.id, b.nome FROM a JOIN b ON a.b_id = b.id",
        "SELECT mes, sum(total) FROM vendas GROUP BY mes HAVING sum(total) > 100",
        "SELECT * FROM (SELECT id FROM vendas) AS t",
        "SELECT id FROM a UNION SELECT id FROM b",
        "SELECT id FROM a UNION ALL SELECT id FROM b",
        "SELECT CASE WHEN total > 0 THEN 'ok' ELSE 'zero' END FROM vendas",
        "SELECT * FROM vendas WHERE id IN (SELECT venda_id FROM itens)",
        "SELECT * FROM vendas WHERE EXISTS (SELECT 1 FROM itens WHERE itens.venda_id = vendas.id)",
        "SELECT coalesce(nome, '-') FROM clientes",
        "-- comentário\nSELECT 1",
        "SELECT 1;",
        "SELECT 'DELETE FROM x' AS texto",
        "SELECT * FROM vendas WHERE nome = 'drop table'",
    ];
    for kind in ALL {
        for sql in cases {
            assert_accepts(kind, sql);
        }
    }
}

#[test]
fn accepts_ctes() {
    for kind in ALL {
        assert_accepts(
            kind,
            "WITH t AS (SELECT id, total FROM vendas) SELECT sum(total) FROM t",
        );
        assert_accepts(
            kind,
            "WITH a AS (SELECT 1 AS x), b AS (SELECT x + 1 AS y FROM a) SELECT * FROM b",
        );
    }
    assert_accepts(
        Postgres,
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10) SELECT * FROM n",
    );
}

#[test]
fn accepts_dialect_specific_reads() {
    assert_accepts(
        Postgres,
        "SELECT date_trunc('month', criado_em), count(*) FROM vendas GROUP BY 1",
    );
    assert_accepts(
        Postgres,
        "SELECT dados->>'nome' FROM eventos WHERE dados @> '{\"tipo\":\"x\"}'",
    );
    assert_accepts(Postgres, "SELECT * FROM vendas WHERE id = $1");
    assert_accepts(Postgres, "SELECT now()::date");
    assert_accepts(
        Mysql,
        "SELECT DATE_FORMAT(criado_em, '%Y-%m') AS mes FROM vendas WHERE id = ?",
    );
    assert_accepts(Mysql, "SELECT `total` FROM `vendas`");
    assert_accepts(
        Sqlite,
        "SELECT strftime('%Y-%m', criado_em) FROM vendas WHERE id = ?",
    );
    assert_accepts(Postgres, "VALUES (1, 'a'), (2, 'b')");
}

#[test]
fn normalizes_whitespace_and_comments() {
    let a = validate_sql(Postgres, "SELECT   id\nFROM vendas -- x").unwrap();
    let b = validate_sql(Postgres, "SELECT id FROM vendas").unwrap();
    assert_eq!(a.normalized, b.normalized);
}

// ───────────────────────────── rejeitadas ─────────────────────────────

#[test]
fn rejects_empty_and_garbage() {
    for kind in ALL {
        for sql in [
            "",
            "   ",
            "-- só comentário",
            "SELEC 1",
            "SELECT FROM WHERE",
            "not sql at all",
        ] {
            assert_rejects(kind, sql);
        }
    }
}

#[test]
fn rejects_multiple_statements() {
    for kind in ALL {
        for sql in [
            "SELECT 1; DROP TABLE x",
            "SELECT 1; SELECT 2",
            "SELECT 1; DELETE FROM vendas",
            "SELECT 1;; UPDATE vendas SET total = 0",
        ] {
            assert_rejects(kind, sql);
        }
    }
}

#[test]
fn rejects_write_statements() {
    let cases = [
        "INSERT INTO vendas (id) VALUES (1)",
        "INSERT INTO vendas SELECT * FROM vendas",
        "UPDATE vendas SET total = 0",
        "DELETE FROM vendas",
        "DROP TABLE vendas",
        "TRUNCATE vendas",
        "TRUNCATE TABLE vendas",
        "CREATE TABLE x (id int)",
        "CREATE INDEX i ON vendas (id)",
        "CREATE VIEW v AS SELECT 1",
        "ALTER TABLE vendas ADD COLUMN x int",
        "GRANT SELECT ON vendas TO alguem",
        "REVOKE SELECT ON vendas FROM alguem",
        "BEGIN",
        "COMMIT",
        "ROLLBACK",
        "START TRANSACTION",
        "SET search_path = public",
        "EXPLAIN DELETE FROM vendas",
        "EXPLAIN ANALYZE DELETE FROM vendas",
        "EXPLAIN SELECT 1",
    ];
    for kind in ALL {
        for sql in cases {
            assert_rejects(kind, sql);
        }
    }
}

#[test]
fn rejects_postgres_specific_writes() {
    for sql in [
        "WITH d AS (DELETE FROM vendas RETURNING *) SELECT * FROM d",
        "WITH u AS (UPDATE vendas SET total = 0 RETURNING id) SELECT * FROM u",
        "WITH i AS (INSERT INTO vendas (id) VALUES (1) RETURNING id) SELECT * FROM i",
        "WITH a AS (SELECT 1), d AS (DELETE FROM vendas RETURNING *) SELECT * FROM a",
        "SELECT * INTO nova FROM vendas",
        "SELECT * FROM vendas FOR UPDATE",
        "SELECT * FROM vendas FOR SHARE",
        "SELECT * FROM vendas FOR NO KEY UPDATE",
        "SELECT * FROM vendas FOR UPDATE SKIP LOCKED",
        "COPY vendas TO '/tmp/x.csv'",
        "COPY vendas FROM '/tmp/x.csv'",
        "VACUUM vendas",
        "ANALYZE vendas",
        "LISTEN canal",
        "NOTIFY canal",
        "LOCK TABLE vendas",
        "DO $$ BEGIN DELETE FROM vendas; END $$",
        "CALL procedimento()",
        "PREPARE p AS DELETE FROM vendas",
        "EXECUTE p",
        "DISCARD ALL",
        "RESET ALL",
        "DECLARE c CURSOR FOR SELECT 1",
        "REFRESH MATERIALIZED VIEW mv",
    ] {
        assert_rejects(Postgres, sql);
    }
}

#[test]
fn rejects_postgres_dangerous_functions() {
    for sql in [
        "SELECT nextval('seq')",
        "SELECT setval('seq', 1)",
        "SELECT pg_sleep(10)",
        "SELECT pg_catalog.pg_sleep(10)",
        "SELECT PG_SLEEP(10)",
        "SELECT \"pg_sleep\"(10)",
        "SELECT pg_terminate_backend(123)",
        "SELECT pg_cancel_backend(123)",
        "SELECT pg_reload_conf()",
        "SELECT set_config('x', 'y', false)",
        "SELECT pg_read_file('/etc/passwd')",
        "SELECT lo_import('/etc/passwd')",
        "SELECT lo_export(1, '/tmp/x')",
        "SELECT * FROM dblink('host=x', 'DELETE FROM vendas') AS t(x int)",
        "SELECT dblink_exec('host=x', 'DELETE FROM vendas')",
        "SELECT query_to_xml('DELETE FROM vendas', true, true, '')",
        "SELECT pg_advisory_lock(1)",
        "SELECT id FROM vendas WHERE nextval('seq') > 0",
        "SELECT * FROM (SELECT pg_sleep(5)) AS t",
        "WITH t AS (SELECT setval('s', 1)) SELECT * FROM t",
        "SELECT (SELECT pg_terminate_backend(pid) FROM pg_stat_activity LIMIT 1)",
        "SELECT coalesce(pg_sleep(1), 0)",
        "SELECT id FROM vendas ORDER BY pg_sleep(1)",
        "SELECT id FROM vendas UNION SELECT nextval('s')",
    ] {
        assert_rejects(Postgres, sql);
    }
}

#[test]
fn rejects_mysql_specific() {
    for sql in [
        "SELECT * FROM vendas INTO OUTFILE '/tmp/x'",
        "SELECT * INTO OUTFILE '/tmp/x' FROM vendas",
        "SELECT * FROM vendas LOCK IN SHARE MODE",
        "SELECT * FROM vendas FOR UPDATE",
        "SELECT SLEEP(10)",
        "SELECT BENCHMARK(1000000, MD5('x'))",
        "SELECT GET_LOCK('x', 10)",
        "SELECT LOAD_FILE('/etc/passwd')",
        "REPLACE INTO vendas (id) VALUES (1)",
        "LOAD DATA INFILE '/tmp/x' INTO TABLE vendas",
        "SET GLOBAL read_only = 0",
        "SET SESSION TRANSACTION READ WRITE",
        "FLUSH TABLES",
        "KILL 123",
        "USE outro_banco",
        "SHOW GRANTS",
        "OPTIMIZE TABLE vendas",
        "RENAME TABLE a TO b",
    ] {
        assert_rejects(Mysql, sql);
    }
}

#[test]
fn rejects_sqlite_specific() {
    for sql in [
        "PRAGMA query_only = OFF",
        "PRAGMA writable_schema = ON",
        "ATTACH DATABASE '/tmp/x.db' AS x",
        "DETACH DATABASE x",
        "SELECT load_extension('evil')",
        "SELECT writefile('/tmp/x', 'y')",
        "SELECT readfile('/etc/passwd')",
        "INSERT OR REPLACE INTO vendas (id) VALUES (1)",
        "REPLACE INTO vendas (id) VALUES (1)",
        "VACUUM",
        "VACUUM INTO '/tmp/copia.db'",
        "REINDEX",
        "CREATE TRIGGER t AFTER INSERT ON vendas BEGIN DELETE FROM vendas; END",
    ] {
        assert_rejects(Sqlite, sql);
    }
}
