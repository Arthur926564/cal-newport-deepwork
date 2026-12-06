//! The only code that writes to the database.
//!
//! Every persisted type is an [`Entity`] declared with [`entity!`]. Writes go through
//! [`insert`], [`update`] and [`soft_delete`], which maintain the sync columns.

pub mod bulk;

use rusqlite::types::Value;
use rusqlite::{Connection, Row, ToSql};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Meta {
    pub id: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}

impl Meta {
    pub fn new(now: i64) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }
    }
}

pub trait Entity: Sized {
    const TABLE: &'static str;
    /// Columns other than the four sync columns.
    const FIELDS: &'static [&'static str];
    fn meta(&self) -> &Meta;
    fn meta_mut(&mut self) -> &mut Meta;
    fn field_values(&self) -> Vec<&dyn ToSql>;
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self>;
}

/// Declare a persisted struct. Field names are the column names.
macro_rules! entity {
    (
        $(#[$meta:meta])*
        pub struct $name:ident in $table:literal {
            $($(#[$fmeta:meta])* pub $field:ident : $ty:ty),* $(,)?
        }
    ) => {
        #[derive(Debug, Clone, PartialEq, ::serde::Serialize, ::serde::Deserialize, ::ts_rs::TS)]
        #[serde(rename_all = "camelCase")]
        $(#[$meta])*
        pub struct $name {
            #[serde(flatten)]
            #[ts(flatten)]
            pub meta: $crate::repo::Meta,
            $($(#[$fmeta])* pub $field: $ty,)*
        }

        impl $crate::repo::Entity for $name {
            const TABLE: &'static str = $table;
            const FIELDS: &'static [&'static str] = &[$(stringify!($field)),*];

            fn meta(&self) -> &$crate::repo::Meta {
                &self.meta
            }

            fn meta_mut(&mut self) -> &mut $crate::repo::Meta {
                &mut self.meta
            }

            fn field_values(&self) -> Vec<&dyn ::rusqlite::ToSql> {
                vec![$(&self.$field as &dyn ::rusqlite::ToSql),*]
            }

            fn from_row(row: &::rusqlite::Row<'_>) -> ::rusqlite::Result<Self> {
                Ok(Self {
                    meta: $crate::repo::Meta {
                        id: row.get("id")?,
                        created_at: row.get("created_at")?,
                        updated_at: row.get("updated_at")?,
                        deleted_at: row.get("deleted_at")?,
                    },
                    $($field: row.get(stringify!($field))?,)*
                })
            }
        }
    };
}
pub(crate) use entity;

/// A fieldless enum stored as TEXT and serialised to the same strings.
macro_rules! sql_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident { $($(#[$vmeta:meta])* $variant:ident = $text:literal),* $(,)? }
    ) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, ::serde::Serialize, ::serde::Deserialize, ::ts_rs::TS)]
        $(#[$meta])*
        pub enum $name {
            $($(#[$vmeta])* #[serde(rename = $text)] $variant),*
        }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),*
                }
            }
        }

        impl ::rusqlite::ToSql for $name {
            fn to_sql(&self) -> ::rusqlite::Result<::rusqlite::types::ToSqlOutput<'_>> {
                Ok(self.as_str().into())
            }
        }

        impl ::rusqlite::types::FromSql for $name {
            fn column_result(
                value: ::rusqlite::types::ValueRef<'_>,
            ) -> ::rusqlite::types::FromSqlResult<Self> {
                match value.as_str()? {
                    $($text => Ok(Self::$variant),)*
                    other => Err(::rusqlite::types::FromSqlError::Other(
                        format!("unknown {}: {other}", stringify!($name)).into(),
                    )),
                }
            }
        }
    };
}
pub(crate) use sql_enum;

pub fn insert<E: Entity>(conn: &Connection, entity: &E) -> Result<()> {
    let mut columns = vec!["id", "created_at", "updated_at", "deleted_at"];
    columns.extend_from_slice(E::FIELDS);
    let placeholders = vec!["?"; columns.len()].join(", ");
    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({placeholders})",
        E::TABLE,
        columns.join(", ")
    );
    let m = entity.meta();
    let mut values: Vec<&dyn ToSql> = vec![&m.id, &m.created_at, &m.updated_at, &m.deleted_at];
    values.extend(entity.field_values());
    conn.execute(&sql, values.as_slice())?;
    Ok(())
}

/// Persist all fields of a live row and bump `updated_at`.
pub fn update<E: Entity>(conn: &Connection, entity: &mut E, now: i64) -> Result<()> {
    // Never move backwards, even if the wall clock does.
    let updated_at = now.max(entity.meta().updated_at);
    let assignments: String = E::FIELDS.iter().map(|f| format!(", {f} = ?")).collect();
    let sql = format!(
        "UPDATE {} SET updated_at = ?{assignments} WHERE id = ? AND deleted_at IS NULL",
        E::TABLE
    );
    let id = entity.meta().id.clone();
    let mut values: Vec<&dyn ToSql> = vec![&updated_at];
    values.extend(entity.field_values());
    values.push(&id);
    let changed = conn.execute(&sql, values.as_slice())?;
    if changed == 0 {
        return Err(Error::NotFound(E::TABLE));
    }
    entity.meta_mut().updated_at = updated_at;
    Ok(())
}

pub fn soft_delete<E: Entity>(conn: &Connection, id: &str, now: i64) -> Result<()> {
    let sql = format!(
        "UPDATE {} SET deleted_at = ?1, updated_at = max(updated_at, ?1) \
         WHERE id = ?2 AND deleted_at IS NULL",
        E::TABLE
    );
    if conn.execute(&sql, rusqlite::params![now, id])? == 0 {
        return Err(Error::NotFound(E::TABLE));
    }
    Ok(())
}

/// Live rows matching `filter`, an SQL tail such as `"date = ?1 ORDER BY created_at"`.
/// `filter` must be a constant written in this crate; user data goes in `params`.
pub fn find<E: Entity>(
    conn: &Connection,
    filter: &'static str,
    params: &[&dyn ToSql],
) -> Result<Vec<E>> {
    let filter = if filter.is_empty() { "1" } else { filter };
    let sql = format!(
        "SELECT * FROM {} WHERE deleted_at IS NULL AND {filter}",
        E::TABLE
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params, E::from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn find_one<E: Entity>(
    conn: &Connection,
    filter: &'static str,
    params: &[&dyn ToSql],
) -> Result<Option<E>> {
    Ok(find::<E>(conn, filter, params)?.into_iter().next())
}

pub fn get<E: Entity>(conn: &Connection, id: &str) -> Result<E> {
    find_one::<E>(conn, "id = ?1", &[&Value::Text(id.to_owned())])?.ok_or(Error::NotFound(E::TABLE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    entity! {
        pub struct Probe in "settings" {
            pub key: String,
            pub value: String,
        }
    }

    fn probe(now: i64) -> Probe {
        Probe {
            meta: Meta::new(now),
            key: "k".into(),
            value: "1".into(),
        }
    }

    #[test]
    fn insert_update_soft_delete() {
        let db = Db::open_in_memory().unwrap();
        let c = db.conn();
        let mut p = probe(100);
        insert(c, &p).unwrap();
        assert_eq!(get::<Probe>(c, &p.meta.id).unwrap(), p);

        p.value = "2".into();
        update(c, &mut p, 200).unwrap();
        let stored = get::<Probe>(c, &p.meta.id).unwrap();
        assert_eq!((stored.value.as_str(), stored.meta.updated_at), ("2", 200));
        assert_eq!(stored.meta.created_at, 100);

        update(c, &mut p, 50).unwrap();
        assert_eq!(p.meta.updated_at, 200, "updated_at is monotonic");

        soft_delete::<Probe>(c, &p.meta.id, 300).unwrap();
        assert!(matches!(
            get::<Probe>(c, &p.meta.id),
            Err(Error::NotFound(_))
        ));
        assert!(update(c, &mut p, 400).is_err(), "deleted rows are frozen");
        let kept: i64 = c
            .query_row("SELECT count(*) FROM settings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(kept, 1, "soft delete keeps the row");
    }
}
