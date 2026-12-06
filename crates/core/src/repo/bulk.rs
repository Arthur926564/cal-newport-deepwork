//! Whole-database reads and the one bulk write (replacing everything on import).
//! Generic over the schema, so new tables are exported and imported without changes here.

use rusqlite::types::{Value, ValueRef};
use rusqlite::Connection;
use serde_json::{Map, Number, Value as Json};

use crate::{Error, Result};

/// User tables in a stable order.
pub fn tables(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn columns(conn: &Connection, table: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")?;
    let rows = stmt.query_map([table], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn to_json(v: ValueRef<'_>) -> Json {
    match v {
        ValueRef::Null => Json::Null,
        ValueRef::Integer(i) => Json::Number(i.into()),
        ValueRef::Real(f) => Number::from_f64(f).map_or(Json::Null, Json::Number),
        ValueRef::Text(t) => Json::String(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => Json::Array(b.iter().map(|x| Json::Number((*x).into())).collect()),
    }
}

fn from_json(v: &Json) -> Result<Value> {
    Ok(match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Integer(i64::from(*b)),
        Json::Number(n) => match n.as_i64() {
            Some(i) => Value::Integer(i),
            None => Value::Real(n.as_f64().unwrap_or_default()),
        },
        Json::String(s) => Value::Text(s.clone()),
        _ => return Err(Error::invalid("Unsupported value in import file.")),
    })
}

/// Every row of `table`, soft-deleted ones included, ordered by id.
pub fn rows(conn: &Connection, table: &str) -> Result<(Vec<String>, Vec<Vec<Json>>)> {
    let cols = columns(conn, table)?;
    // `table` comes from sqlite_master, never from input.
    let mut stmt = conn.prepare(&format!("SELECT * FROM \"{table}\" ORDER BY id"))?;
    let n = cols.len();
    let rows = stmt.query_map([], |r| (0..n).map(|i| r.get_ref(i).map(to_json)).collect())?;
    Ok((cols, rows.collect::<rusqlite::Result<_>>()?))
}

/// Delete everything and load `data` (table -> list of row objects). Unknown tables or
/// columns are refused; columns missing from a row get the column's default.
pub fn replace_all(conn: &Connection, data: &Map<String, Json>) -> Result<usize> {
    let known = tables(conn)?;
    for name in data.keys() {
        if !known.contains(name) {
            return Err(Error::invalid(format!(
                "Unknown table \"{name}\" in import file."
            )));
        }
    }
    conn.pragma_update(None, "defer_foreign_keys", true)?;
    for table in &known {
        conn.execute(&format!("DELETE FROM \"{table}\""), [])?;
    }
    let mut count = 0;
    for table in &known {
        let Some(rows) = data.get(table) else {
            continue;
        };
        let cols = columns(conn, table)?;
        let rows = rows
            .as_array()
            .ok_or_else(|| Error::invalid(format!("\"{table}\" must be a list of rows.")))?;
        for row in rows {
            let obj = row
                .as_object()
                .ok_or_else(|| Error::invalid(format!("A row in \"{table}\" is not an object.")))?;
            if let Some(bad) = obj.keys().find(|k| !cols.contains(k)) {
                return Err(Error::invalid(format!(
                    "Unknown column \"{table}.{bad}\" in import file."
                )));
            }
            let names: Vec<&String> = obj.keys().collect();
            let sql = format!(
                "INSERT INTO \"{table}\" ({}) VALUES ({})",
                names
                    .iter()
                    .map(|n| format!("\"{n}\""))
                    .collect::<Vec<_>>()
                    .join(", "),
                vec!["?"; names.len()].join(", ")
            );
            let values: Vec<Value> = obj.values().map(from_json).collect::<Result<_>>()?;
            conn.execute(&sql, rusqlite::params_from_iter(values))
                .map_err(|e| {
                    Error::invalid(format!("Could not import a row of \"{table}\": {e}"))
                })?;
            count += 1;
        }
    }
    Ok(count)
}
