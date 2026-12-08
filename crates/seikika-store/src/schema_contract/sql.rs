//! Just enough of Postgres's lexer to find the statements a migration must not contain: a
//! migration runs inside the migrator's transaction, so a `COMMIT` in its file would commit half
//! of a run and release the contract's lock, and a statement Postgres refuses inside a
//! transaction block would fail every run. Comments, string literals, quoted identifiers and
//! dollar-quoted bodies are skipped, so a function body's `BEGIN … END` is not mistaken for one.

/// The index after a `-- …` comment that starts at `i`.
fn line_comment(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i] != b'\n' {
        i += 1;
    }
    i
}

/// The index after a `/* … */` comment that starts at `i`. Block comments nest in Postgres.
fn block_comment(b: &[u8], mut i: usize) -> usize {
    let mut nest = 0;
    while i < b.len() {
        if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
            nest += 1;
            i += 2;
        } else if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
            nest -= 1;
            i += 2;
            if nest == 0 {
                break;
            }
        } else {
            i += 1;
        }
    }
    i
}

/// The index after a string literal that starts at `i`. `E'…'` allows backslash escapes; a
/// doubled quote is a quote in either form.
fn string(b: &[u8], mut i: usize) -> usize {
    let escapes = i > 0 && matches!(b[i - 1], b'e' | b'E');
    i += 1;
    while i < b.len() {
        let doubled = b[i] == b'\'' && b.get(i + 1) == Some(&b'\'');
        if (escapes && b[i] == b'\\') || doubled {
            i += 2;
        } else if b[i] == b'\'' {
            return i + 1;
        } else {
            i += 1;
        }
    }
    i
}

/// The index after a quoted identifier that starts at `i`.
fn quoted(b: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < b.len() && !(b[i] == b'"' && b.get(i + 1) != Some(&b'"')) {
        i += if b[i] == b'"' { 2 } else { 1 };
    }
    i + 1
}

/// The index after a `$tag$ … $tag$` body that starts at `i`, where the tag is empty or an
/// identifier; `None` if `$` starts no body here (`$1`, or a `$` inside a word).
fn dollar(b: &[u8], i: usize) -> Option<usize> {
    let ident = |c: &u8| c.is_ascii_alphanumeric() || *c == b'_';
    if b.get(i.wrapping_sub(1)).is_some_and(ident) {
        return None;
    }
    let end = i + 1 + b[i + 1..].iter().position(|c| !ident(c))?;
    if b[end] != b'$' || b[i + 1..end].first().is_some_and(u8::is_ascii_digit) {
        return None;
    }
    let tag = &b[i..=end];
    let body = end + 1;
    Some(
        b[body..]
            .windows(tag.len())
            .position(|w| w == tag)
            .map_or(b.len(), |n| body + n + tag.len()),
    )
}

/// The index after whatever starts at `i` and holds no words: a comment, a literal, a quoted
/// identifier or a dollar-quoted body. `None` if none starts there.
fn skip(b: &[u8], i: usize) -> Option<usize> {
    match (b[i], b.get(i + 1)) {
        (b'-', Some(b'-')) => Some(line_comment(b, i)),
        (b'/', Some(b'*')) => Some(block_comment(b, i)),
        (b'\'', _) => Some(string(b, i)),
        (b'"', _) => Some(quoted(b, i)),
        (b'$', _) => dollar(b, i),
        _ => None,
    }
}

/// The words of each top-level statement, uppercased, without literals or comments.
fn statements(sql: &str) -> Vec<Vec<String>> {
    let b = sql.as_bytes();
    let mut out = vec![Vec::new()];
    // Open `BEGIN ATOMIC` bodies and the `CASE`s inside them: their `;` do not end a statement.
    let mut depth = 0usize;
    let mut i = 0;
    while i < b.len() {
        if let Some(next) = skip(b, i) {
            i = next;
            continue;
        }
        let c = b[i];
        if c == b';' && depth == 0 {
            out.push(Vec::new());
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'_' | b'$')) {
                i += 1;
            }
            let word = sql[start..i].to_ascii_uppercase();
            let words = out.last_mut().expect("never empty");
            match word.as_str() {
                "ATOMIC" if words.last().is_some_and(|w| w == "BEGIN") => depth += 1,
                "CASE" if depth > 0 => depth += 1,
                "END" if depth > 0 => depth -= 1,
                _ => {}
            }
            words.push(word);
            continue;
        }
        i += 1;
    }
    out.retain(|s| !s.is_empty());
    out
}

/// Why a migration cannot run inside the migrator's transaction, if it cannot.
pub(super) fn outside_transaction(sql: &str) -> Option<String> {
    for words in statements(sql) {
        let w = |n: usize| words.get(n).map(String::as_str).unwrap_or("");
        let first = w(0);
        let why = match first {
            "BEGIN" | "START" | "COMMIT" | "END" | "ROLLBACK" | "ABORT" => Some(format!(
                "{first} controls the transaction, which the migrator owns: a migration \
                 runs inside it, so remove the statement"
            )),
            "PREPARE" if w(1) == "TRANSACTION" => {
                Some("PREPARE TRANSACTION ends the migrator's transaction".to_owned())
            }
            "VACUUM" => Some("VACUUM cannot run inside a transaction".to_owned()),
            "CREATE" | "DROP" | "REINDEX" if words.iter().any(|x| x == "CONCURRENTLY") => {
                Some(format!(
                    "{first} … CONCURRENTLY cannot run inside a transaction: build the index \
                     without CONCURRENTLY, or outside the contract"
                ))
            }
            "CREATE" | "DROP" if matches!(w(1), "DATABASE" | "TABLESPACE") => {
                Some(format!("{first} {} cannot run inside a transaction", w(1)))
            }
            "ALTER" if w(1) == "SYSTEM" => {
                Some("ALTER SYSTEM cannot run inside a transaction".to_owned())
            }
            _ => None,
        };
        if why.is_some() {
            return why;
        }
    }
    None
}

/// Postgres keywords that cannot name a table or a column unquoted (Appendix C: "reserved" and
/// "reserved (can be function or type)"), as of Postgres 18.
const RESERVED: &[&str] = &[
    "all",
    "analyse",
    "analyze",
    "and",
    "any",
    "array",
    "as",
    "asc",
    "asymmetric",
    "authorization",
    "binary",
    "both",
    "case",
    "cast",
    "check",
    "collate",
    "collation",
    "column",
    "concurrently",
    "constraint",
    "create",
    "cross",
    "current_catalog",
    "current_date",
    "current_role",
    "current_schema",
    "current_time",
    "current_timestamp",
    "current_user",
    "default",
    "deferrable",
    "desc",
    "distinct",
    "do",
    "else",
    "end",
    "except",
    "false",
    "fetch",
    "for",
    "foreign",
    "freeze",
    "from",
    "full",
    "grant",
    "group",
    "having",
    "ilike",
    "in",
    "initially",
    "inner",
    "intersect",
    "into",
    "is",
    "isnull",
    "join",
    "lateral",
    "leading",
    "left",
    "like",
    "limit",
    "localtime",
    "localtimestamp",
    "natural",
    "not",
    "notnull",
    "null",
    "offset",
    "on",
    "only",
    "or",
    "order",
    "outer",
    "overlaps",
    "placing",
    "primary",
    "references",
    "returning",
    "right",
    "select",
    "session_user",
    "similar",
    "some",
    "symmetric",
    "system_user",
    "table",
    "tablesample",
    "then",
    "to",
    "trailing",
    "true",
    "union",
    "unique",
    "user",
    "using",
    "variadic",
    "verbose",
    "when",
    "where",
    "window",
    "with",
];

pub(super) fn reserved(s: &str) -> bool {
    RESERVED.binary_search(&s).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reserved_list_is_sorted_for_binary_search() {
        assert!(RESERVED.windows(2).all(|w| w[0] < w[1]));
        assert!(reserved("user") && reserved("select") && !reserved("custom"));
    }

    #[test]
    fn finds_transaction_control_at_the_top_level_only() {
        for bad in [
            "BEGIN; CREATE TABLE t (id int); COMMIT;",
            "create table t (id int);\ncommit",
            "START TRANSACTION; SELECT 1;",
            "SELECT 1; rollback;",
            "SELECT 1; END;",
            "ABORT",
            "CREATE INDEX CONCURRENTLY i ON t (id);",
            "drop index concurrently i;",
            "REINDEX INDEX CONCURRENTLY i",
            "VACUUM t",
            "CREATE DATABASE x",
            "ALTER SYSTEM SET work_mem = '1MB'",
            "PREPARE TRANSACTION 'x'",
        ] {
            assert!(outside_transaction(bad).is_some(), "{bad}");
        }
        for good in [
            "CREATE TABLE t (id int); -- COMMIT later\n",
            "/* BEGIN; /* nested */ COMMIT; */ CREATE TABLE t (id int);",
            "INSERT INTO t VALUES ('COMMIT; END'), (E'it\\'s; COMMIT');",
            "CREATE TABLE \"commit\" (id int);",
            "DO $$ BEGIN PERFORM 1; END $$;",
            "CREATE FUNCTION f() RETURNS int AS $body$ BEGIN RETURN 1; END; $body$ LANGUAGE plpgsql;",
            "CREATE FUNCTION f(x int) RETURNS int LANGUAGE sql BEGIN ATOMIC \
             SELECT CASE WHEN x > 0 THEN 1 ELSE 0 END; SELECT 2; END; CREATE TABLE t (id int);",
            "REFRESH MATERIALIZED VIEW CONCURRENTLY v;",
            "SELECT $1::int; SELECT 'a$$b';",
            "SAVEPOINT a; RELEASE SAVEPOINT a;",
        ] {
            assert_eq!(outside_transaction(good), None, "{good}");
        }
    }

    #[test]
    fn splits_statements_like_postgres() {
        let got = statements("SELECT 'a;b'; /* ; */ SELECT \"x;\" ; -- ;\n SELECT $t$;$t$;");
        assert_eq!(got.len(), 3, "{got:?}");
    }
}
