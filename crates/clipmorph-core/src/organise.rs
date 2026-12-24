//! Collections (including rule-based smart collections) and tags.

use crate::{classify::Kind, color, search::marks, Error, Result};
use rusqlite::{types::Value, Connection};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub field: String,
    pub op: String,
    pub value: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub smart: bool,
    pub match_all: bool,
    pub rules: Vec<Rule>,
    pub count: i64,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionInput {
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub smart: bool,
    #[serde(default = "yes")]
    pub match_all: bool,
    #[serde(default)]
    pub rules: Vec<Rule>,
}
fn yes() -> bool {
    true
}

#[derive(Clone, Serialize)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub count: i64,
}

pub fn check_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 60 || n.chars().any(char::is_control) || n.contains('"')
    {
        return Err(Error::Invalid(
            "Use a name of 1 to 60 characters, without quotation marks.".into(),
        ));
    }
    Ok(n.into())
}

fn check_color(c: &str) -> Result<String> {
    color::parse(c)
        .map(|c| c.hex())
        .ok_or_else(|| Error::Invalid("That isn't a valid colour.".into()))
}

/// Compiles one rule to SQL over `clips c`. Values are always bound, never spliced.
fn compile(rule: &Rule) -> Result<(String, Vec<Value>)> {
    let v = rule.value.trim();
    let bad = || Error::Invalid(format!("The rule for \"{}\" isn't complete.", rule.field));
    if v.is_empty() || v.len() > 200 {
        return Err(bad());
    }
    let escaped = || {
        format!(
            "%{}%",
            v.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        )
    };
    Ok(match (rule.field.as_str(), rule.op.as_str()) {
        ("type", op @ ("is" | "isNot")) => {
            let k = Kind::parse(v).ok_or_else(bad)?;
            let eq = if op == "is" { "=" } else { "<>" };
            (
                format!("c.kind {eq} ?"),
                vec![k.as_str().to_string().into()],
            )
        }
        ("text", op @ ("contains" | "notContains")) => {
            let not = if op == "contains" { "" } else { "NOT " };
            (
                format!("{not}(c.title LIKE ? ESCAPE '\\' OR c.body LIKE ? ESCAPE '\\')"),
                vec![escaped().into(), escaped().into()],
            )
        }
        ("tag", op @ ("is" | "isNot")) => {
            let not = if op == "is" { "" } else { "NOT " };
            (
                format!("{not}EXISTS(SELECT 1 FROM clip_tags ct JOIN tags t ON t.id = ct.tag_id WHERE ct.clip_id = c.id AND t.name = ?)"),
                vec![v.to_string().into()],
            )
        }
        ("app", "is") => (
            "c.source_app = ? COLLATE NOCASE".into(),
            vec![v.to_string().into()],
        ),
        ("language", "is") => ("c.language = ?".into(), vec![v.to_lowercase().into()]),
        ("age", "newerThanDays") => {
            let days: i64 = v
                .parse()
                .ok()
                .filter(|d| (1..=3650).contains(d))
                .ok_or_else(bad)?;
            // Evaluated when the collection is opened, so it keeps moving with the calendar.
            (
                "c.captured_at >= ?".into(),
                vec![(crate::now_ms() - days * 86_400_000).into()],
            )
        }
        ("status", "is") if v == "pinned" => ("c.pinned = 1".into(), vec![]),
        ("status", "is") if v == "favourite" => ("c.favourite = 1".into(), vec![]),
        _ => return Err(bad()),
    })
}

pub fn collection_filter(conn: &Connection, id: i64) -> Result<(String, Vec<Value>)> {
    let (smart, all): (bool, bool) = conn
        .prepare_cached("SELECT smart, match_all FROM collections WHERE id = ?1")?
        .query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if !smart {
        return Ok(("c.collection_id = ?".into(), vec![id.into()]));
    }
    let rules = rules(conn, id)?;
    if rules.is_empty() {
        return Ok(("0".into(), vec![]));
    }
    let mut sql = Vec::new();
    let mut args = Vec::new();
    for r in &rules {
        let (s, a) = compile(r)?;
        sql.push(s);
        args.extend(a);
    }
    Ok((
        format!("({})", sql.join(if all { " AND " } else { " OR " })),
        args,
    ))
}

fn rules(conn: &Connection, id: i64) -> Result<Vec<Rule>> {
    let mut st = conn.prepare_cached(
        "SELECT field, op, value FROM collection_rules WHERE collection_id = ?1 ORDER BY id",
    )?;
    let rows = st.query_map([id], |r| {
        Ok(Rule {
            field: r.get(0)?,
            op: r.get(1)?,
            value: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn collections(conn: &Connection) -> Result<Vec<Collection>> {
    let mut st = conn.prepare_cached(
        "SELECT id, name, color, smart, match_all FROM collections ORDER BY position, id",
    )?;
    let mut list: Vec<Collection> = st
        .query_map([], |r| {
            Ok(Collection {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                smart: r.get(3)?,
                match_all: r.get(4)?,
                rules: vec![],
                count: 0,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    for c in &mut list {
        c.rules = rules(conn, c.id)?;
        let (sql, args) = collection_filter(conn, c.id)?;
        c.count = conn
            .prepare_cached(&format!("SELECT count(*) FROM clips c WHERE {sql}"))?
            .query_row(rusqlite::params_from_iter(args), |r| r.get(0))?;
    }
    Ok(list)
}

pub fn save_collection(
    conn: &mut Connection,
    id: Option<i64>,
    input: &CollectionInput,
) -> Result<i64> {
    let name = check_name(&input.name)?;
    let color = check_color(&input.color)?;
    if input.smart {
        if input.rules.is_empty() || input.rules.len() > 20 {
            return Err(Error::Invalid("Add between 1 and 20 rules.".into()));
        }
        for r in &input.rules {
            compile(r)?;
        }
    }
    let taken: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM collections WHERE name = ?1 AND id IS NOT ?2)",
        (&name, id),
        |r| r.get(0),
    )?;
    if taken {
        return Err(Error::Invalid(format!(
            "You already have a collection called \"{name}\"."
        )));
    }
    let tx = conn.transaction()?;
    let id = match id {
        Some(id) => {
            let n = tx.execute(
                "UPDATE collections SET name = ?2, color = ?3, match_all = ?4 WHERE id = ?1 AND smart = ?5",
                (id, &name, &color, input.match_all, input.smart),
            )?;
            if n == 0 {
                return Err(Error::NotFound);
            }
            id
        }
        None => {
            tx.execute(
                "INSERT INTO collections(name, color, smart, match_all, position)
                 VALUES(?1, ?2, ?3, ?4, (SELECT coalesce(max(position), 0) + 1 FROM collections))",
                (&name, &color, input.smart, input.match_all),
            )?;
            tx.last_insert_rowid()
        }
    };
    tx.execute(
        "DELETE FROM collection_rules WHERE collection_id = ?1",
        [id],
    )?;
    if input.smart {
        for r in &input.rules {
            tx.execute(
                "INSERT INTO collection_rules(collection_id, field, op, value) VALUES(?1, ?2, ?3, ?4)",
                (id, &r.field, &r.op, r.value.trim()),
            )?;
        }
    }
    tx.commit()?;
    Ok(id)
}

pub fn delete_collection(conn: &Connection, id: i64) -> Result<()> {
    // Clips stay; the foreign key only clears their collection.
    match conn.execute("DELETE FROM collections WHERE id = ?1", [id])? {
        0 => Err(Error::NotFound),
        _ => Ok(()),
    }
}

pub fn reorder_collections(conn: &mut Connection, ids: &[i64]) -> Result<()> {
    let tx = conn.transaction()?;
    for (i, id) in ids.iter().enumerate() {
        tx.execute(
            "UPDATE collections SET position = ?2 WHERE id = ?1",
            (id, i as i64),
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn move_clips(conn: &mut Connection, ids: &[i64], collection: Option<i64>) -> Result<usize> {
    if let Some(id) = collection {
        let smart: bool =
            conn.query_row("SELECT smart FROM collections WHERE id = ?1", [id], |r| {
                r.get(0)
            })?;
        if smart {
            return Err(Error::Invalid(
                "Smart collections fill themselves from their rules. Pick a normal collection."
                    .into(),
            ));
        }
    }
    let mut args: Vec<Value> = vec![collection.map_or(Value::Null, Value::from)];
    args.extend(ids.iter().map(|i| Value::from(*i)));
    Ok(conn.execute(
        &format!(
            "UPDATE clips SET collection_id = ? WHERE id IN ({})",
            marks(ids.len())
        ),
        rusqlite::params_from_iter(args),
    )?)
}

pub fn tags(conn: &Connection) -> Result<Vec<Tag>> {
    let mut st = conn.prepare_cached(
        "SELECT t.id, t.name, t.color, count(ct.clip_id) FROM tags t
         LEFT JOIN clip_tags ct ON ct.tag_id = t.id GROUP BY t.id ORDER BY t.name",
    )?;
    let rows = st.query_map([], |r| {
        Ok(Tag {
            id: r.get(0)?,
            name: r.get(1)?,
            color: r.get(2)?,
            count: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn update_tag(conn: &Connection, id: i64, name: &str, color: &str) -> Result<()> {
    let name = check_name(name)?;
    let color = check_color(color)?;
    match conn.execute(
        "UPDATE OR IGNORE tags SET name = ?2, color = ?3 WHERE id = ?1",
        (id, &name, &color),
    )? {
        0 => Err(Error::Invalid(format!(
            "You already have a tag called \"{name}\"."
        ))),
        _ => refresh_tag_index(conn, "SELECT clip_id FROM clip_tags WHERE tag_id = ?1", id),
    }
}

pub fn delete_tag(conn: &mut Connection, id: i64) -> Result<()> {
    let tx = conn.transaction()?;
    let clips: Vec<i64> = {
        let mut st = tx.prepare("SELECT clip_id FROM clip_tags WHERE tag_id = ?1")?;
        let rows = st.query_map([id], |r| r.get(0))?;
        rows.collect::<std::result::Result<_, _>>()?
    };
    if tx.execute("DELETE FROM tags WHERE id = ?1", [id])? == 0 {
        return Err(Error::NotFound);
    }
    for c in clips {
        refresh_tag_index(&tx, "SELECT ?1", c)?;
    }
    tx.commit()?;
    Ok(())
}

pub fn tag_clips(conn: &mut Connection, ids: &[i64], name: &str, add: bool) -> Result<()> {
    let name = check_name(name)?;
    let tx = conn.transaction()?;
    if add {
        const PALETTE: [&str; 6] = [
            "#69B8AE", "#E98F72", "#AFC6B2", "#D9B45B", "#8FA8D8", "#C58FB5",
        ];
        let n: i64 = tx.query_row("SELECT count(*) FROM tags", [], |r| r.get(0))?;
        tx.execute(
            "INSERT OR IGNORE INTO tags(name, color) VALUES(?1, ?2)",
            (&name, PALETTE[n as usize % PALETTE.len()]),
        )?;
    }
    let tag: i64 = tx.query_row("SELECT id FROM tags WHERE name = ?1", [&name], |r| r.get(0))?;
    for id in ids {
        if add {
            tx.execute(
                "INSERT OR IGNORE INTO clip_tags SELECT id, ?2 FROM clips WHERE id = ?1",
                (id, tag),
            )?;
        } else {
            tx.execute(
                "DELETE FROM clip_tags WHERE clip_id = ?1 AND tag_id = ?2",
                (id, tag),
            )?;
        }
        refresh_tag_index(&tx, "SELECT ?1", *id)?;
    }
    tx.commit()?;
    Ok(())
}

pub(crate) fn refresh_tag_index(conn: &Connection, clip_ids: &str, arg: i64) -> Result<()> {
    conn.execute(
        &format!(
            "UPDATE clips_fts SET tags = coalesce((SELECT group_concat(t.name, ' ') FROM clip_tags ct
               JOIN tags t ON t.id = ct.tag_id WHERE ct.clip_id = clips_fts.rowid), '')
             WHERE rowid IN ({clip_ids})"
        ),
        [arg],
    )?;
    Ok(())
}
