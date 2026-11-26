use std::ops::ControlFlow;

use sqlparser::ast::{
    Expr, ObjectName, ObjectNamePart, Query, SetExpr, Statement, TableFactor, Visit, Visitor,
};
use sqlparser::dialect::{Dialect, MySqlDialect, PostgreSqlDialect, SQLiteDialect};
use sqlparser::parser::Parser;

use crate::error::AppError;
use crate::models::DataSourceKind;

/// Query aprovada pelo guard.
#[derive(Debug, Clone)]
pub struct ValidatedQuery {
    /// Texto normalizado (reimpresso a partir da AST): sem comentários e com espaçamento
    /// uniforme. É o que entra na chave do cache.
    pub normalized: String,
}

/// Funções que escrevem, mexem em estado do servidor, leem arquivos ou travam o banco.
/// A comparação é feita pelo último segmento do nome, em minúsculas
/// (`pg_catalog.pg_sleep` → `pg_sleep`).
const COMMON_DENY: &[&str] = &["sleep", "benchmark"];

const POSTGRES_DENY: &[&str] = &[
    "nextval",
    "setval",
    "pg_sleep",
    "pg_sleep_for",
    "pg_sleep_until",
    "pg_terminate_backend",
    "pg_cancel_backend",
    "pg_reload_conf",
    "pg_rotate_logfile",
    "pg_switch_wal",
    "pg_create_restore_point",
    "pg_promote",
    "pg_logical_emit_message",
    "pg_notify",
    "set_config",
    "pg_read_file",
    "pg_read_binary_file",
    "pg_ls_dir",
    "pg_stat_file",
    "pg_file_write",
    "lo_import",
    "lo_export",
    "lo_unlink",
    "lo_create",
    "lo_creat",
    "lo_from_bytea",
    "lo_put",
    "lo_truncate",
    "dblink",
    "dblink_exec",
    "dblink_connect",
    "dblink_send_query",
    "query_to_xml",
    "query_to_xml_and_xmlschema",
    "query_to_xmlschema",
    "cursor_to_xml",
    "pg_advisory_lock",
    "pg_advisory_lock_shared",
    "pg_advisory_xact_lock",
    "pg_advisory_xact_lock_shared",
    "pg_try_advisory_lock",
    "pg_try_advisory_lock_shared",
    "pg_try_advisory_xact_lock",
    "pg_try_advisory_xact_lock_shared",
    "txid_current",
    "pg_current_xact_id",
];

const MYSQL_DENY: &[&str] = &[
    "get_lock",
    "release_lock",
    "release_all_locks",
    "load_file",
    "sys_exec",
    "sys_eval",
    "master_pos_wait",
    "source_pos_wait",
    "wait_for_executed_gtid_set",
];

const SQLITE_DENY: &[&str] = &["load_extension", "writefile", "readfile", "edit", "fts3_tokenizer"];

fn dialect_for(kind: DataSourceKind) -> Result<Box<dyn Dialect>, AppError> {
    match kind {
        DataSourceKind::Postgres => Ok(Box::new(PostgreSqlDialect {})),
        DataSourceKind::Mysql => Ok(Box::new(MySqlDialect {})),
        DataSourceKind::Sqlite => Ok(Box::new(SQLiteDialect {})),
    }
}

fn deny_list(kind: DataSourceKind) -> &'static [&'static str] {
    match kind {
        DataSourceKind::Postgres => POSTGRES_DENY,
        DataSourceKind::Mysql => MYSQL_DENY,
        DataSourceKind::Sqlite => SQLITE_DENY,
    }
}

/// Valida uma query SQL para o banco `kind`. Qualquer coisa que o parser não entenda é
/// rejeitada.
pub fn validate_sql(kind: DataSourceKind, text: &str) -> Result<ValidatedQuery, AppError> {
    let dialect = dialect_for(kind)?;
    let statements = Parser::parse_sql(dialect.as_ref(), text)
        .map_err(|e| AppError::Guard(format!("não foi possível interpretar a query: {e}")))?;

    let statement = match statements.as_slice() {
        [] => return Err(AppError::Guard("a query está vazia".into())),
        [single] => single,
        _ => {
            return Err(AppError::Guard(
                "só é permitido um statement por query".into(),
            ))
        }
    };

    if !matches!(statement, Statement::Query(_)) {
        return Err(AppError::Guard(
            "só são permitidas consultas SELECT ou WITH".into(),
        ));
    }

    let mut checker = ReadOnlyChecker {
        deny: deny_list(kind),
    };
    if let ControlFlow::Break(reason) = statement.visit(&mut checker) {
        return Err(AppError::Guard(reason));
    }

    Ok(ValidatedQuery {
        normalized: statement.to_string(),
    })
}

struct ReadOnlyChecker {
    deny: &'static [&'static str],
}

impl ReadOnlyChecker {
    fn check_name(&self, name: &ObjectName) -> ControlFlow<String> {
        let Some(last) = name.0.last() else {
            return ControlFlow::Continue(());
        };
        let ObjectNamePart::Identifier(ident) = last else {
            return ControlFlow::Break(format!("nome de função não suportado: {name}"));
        };
        let lowered = ident.value.to_lowercase();
        if COMMON_DENY.contains(&lowered.as_str()) || self.deny.contains(&lowered.as_str()) {
            return ControlFlow::Break(format!("a função `{lowered}` não é permitida"));
        }
        ControlFlow::Continue(())
    }
}

/// Verifica só o corpo direto de uma query; queries aninhadas (CTEs, subqueries) são
/// visitadas separadamente pelo `Visitor`.
fn check_set_expr(body: &SetExpr) -> ControlFlow<String> {
    match body {
        SetExpr::Select(select) => {
            if select.into.is_some() {
                return ControlFlow::Break("SELECT ... INTO não é permitido".into());
            }
            ControlFlow::Continue(())
        }
        SetExpr::Query(_) | SetExpr::Values(_) | SetExpr::Table(_) => ControlFlow::Continue(()),
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left)?;
            check_set_expr(right)
        }
        SetExpr::Insert(_) | SetExpr::Update(_) | SetExpr::Delete(_) | SetExpr::Merge(_) => {
            ControlFlow::Break("INSERT, UPDATE, DELETE e MERGE não são permitidos".into())
        }
        #[allow(unreachable_patterns)]
        _ => ControlFlow::Break("tipo de consulta não suportado".into()),
    }
}

impl Visitor for ReadOnlyChecker {
    type Break = String;

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<Self::Break> {
        // O statement raiz já foi checado; qualquer statement aninhado que não seja query
        // (ex.: CTE com DELETE) é rejeitado.
        if !matches!(statement, Statement::Query(_)) {
            return ControlFlow::Break("statements de escrita não são permitidos".into());
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<Self::Break> {
        if !query.locks.is_empty() {
            return ControlFlow::Break("FOR UPDATE / FOR SHARE não são permitidos".into());
        }
        check_set_expr(&query.body)
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<Self::Break> {
        if let Expr::Function(function) = expr {
            self.check_name(&function.name)?;
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<Self::Break> {
        match factor {
            // Funções usadas como tabela: `SELECT * FROM dblink(...)`
            TableFactor::Table {
                name,
                args: Some(_),
                ..
            }
            | TableFactor::Function { name, .. } => self.check_name(name),
            _ => ControlFlow::Continue(()),
        }
    }
}
