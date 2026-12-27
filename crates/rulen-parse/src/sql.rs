//! Zero-dependency SQL DDL parser (`rulen from-sql`) supporting PostgreSQL, MySQL, and SQLite.
//! Parses `CREATE TABLE` definitions (inline & table-level `PRIMARY KEY`, `UNIQUE`, `NOT NULL`,
//! `FOREIGN KEY ... REFERENCES ...`), `ALTER TABLE ... ADD FOREIGN KEY`, SQL comments (`--`, `/* */`),
//! and quoted identifiers (`"..."`, `` `...` ``, `[...]`) into a studio `DiagramKind::Er` AST.

use std::collections::{HashMap, HashSet};

use rulen_ast::{
    ArrowKind, Diagram, DiagramKind, Direction, Edge, Node, NodeShape, TableField, Tone,
};

use crate::ParseError;

#[derive(Debug, Clone)]
struct ParsedFk {
    from_table: String, // referenced parent (PK side)
    to_table: String,   // child table holding FK column
    fk_col: String,
    nullable: bool,
    unique: bool,
}

#[derive(Debug, Clone)]
struct ParsedTable {
    id: String,
    schema: Option<String>,
    name: String,
    fields: Vec<TableField>,
}

/// Parse PostgreSQL, MySQL, or SQLite DDL into a `DiagramKind::Er` IR.
pub fn parse_sql(input: &str) -> Result<Diagram, ParseError> {
    let cleaned = strip_sql_comments(input);
    let mut tables: Vec<ParsedTable> = Vec::new();
    let mut table_index: HashMap<String, usize> = HashMap::new();
    let mut fks: Vec<ParsedFk> = Vec::new();

    for stmt in split_sql_statements(&cleaned) {
        let s = stmt.trim();
        if s.is_empty() {
            continue;
        }
        let tokens = tokenize_sql_header(s);
        if tokens.len() < 3 {
            continue;
        }
        let kw0 = tokens[0].to_ascii_uppercase();
        if kw0 == "CREATE" {
            parse_create_table_stmt(s, &mut tables, &mut table_index, &mut fks);
        } else if kw0 == "ALTER" {
            parse_alter_table_fk_stmt(s, &mut tables, &table_index, &mut fks);
        }
    }

    let mut diag = Diagram {
        kind: DiagramKind::Er,
        direction: Direction::Lr,
        theme: Some("notion".to_string()),
        title: Some("Database ER Schema".to_string()),
        ..Diagram::default()
    };

    const TABLE_TONES: [Tone; 6] = [
        Tone::Primary,
        Tone::Info,
        Tone::Accent,
        Tone::Success,
        Tone::Warning,
        Tone::Danger,
    ];

    for (idx, tbl) in tables.iter().enumerate() {
        let mut node = Node::new(tbl.id.clone(), tbl.name.clone(), idx);
        node.shape = NodeShape::Table;
        node.tone = infer_table_tone(&tbl.name, TABLE_TONES[idx % TABLE_TONES.len()]);
        node.icon = Some(infer_table_icon(&tbl.name).to_string());
        if let Some(ref sc) = tbl.schema {
            node.subtitle = Some(format!("{sc}.{}", tbl.name));
        }
        node.fields = tbl.fields.clone();
        diag.nodes.push(node);
    }

    // Deduplicate & wire FK relationships (referenced PK table -> child FK table)
    let mut seen_edges: HashSet<(String, String, String)> = HashSet::new();
    for fk in fks {
        let Some(&from_idx) = table_index.get(&fk.from_table.to_ascii_lowercase()) else {
            continue;
        };
        let Some(&to_idx) = table_index.get(&fk.to_table.to_ascii_lowercase()) else {
            continue;
        };
        let from_id = tables[from_idx].id.clone();
        let to_id = tables[to_idx].id.clone();
        let key = (from_id.clone(), to_id.clone(), fk.fk_col.clone());
        if !seen_edges.insert(key) {
            continue;
        }
        let eid = diag.edges.len();
        let mut edge = Edge::new(eid, from_id, to_id);
        edge.start_arrow = ArrowKind::CrowOne;
        edge.end_arrow = if fk.unique {
            if fk.nullable {
                ArrowKind::CrowZeroOne
            } else {
                ArrowKind::CrowOne
            }
        } else if fk.nullable {
            ArrowKind::CrowZeroMany
        } else {
            ArrowKind::CrowMany
        };
        edge.label = Some(fk.fk_col);
        diag.edges.push(edge);
    }

    if !tables.is_empty() {
        diag.subtitle = Some(format!(
            "{} table(s) · {} foreign key relation(s)",
            tables.len(),
            diag.edges.len()
        ));
    }

    Ok(diag)
}

/// Strip `--` line comments and `/* ... */` block comments while preserving string literals & quoted identifiers.
fn strip_sql_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    let mut quote: Option<u8> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b >= 0x80 {
                let ch = src[i..].chars().next().unwrap_or(' ');
                out.push(ch);
                i += ch.len_utf8();
                continue;
            }
            out.push(b as char);
            if b == b'\\' && q != b'`' && i + 1 < bytes.len() {
                i += 1;
                let ch = src[i..].chars().next().unwrap_or(' ');
                out.push(ch);
                i += ch.len_utf8();
                continue;
            }
            if b == q {
                if i + 1 < bytes.len() && bytes[i + 1] == q {
                    out.push(q as char);
                    i += 2;
                    continue;
                }
                quote = None;
            }
            i += 1;
            continue;
        }

        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            out.push(' ');
            continue;
        }
        if b == b'\'' || b == b'"' || b == b'`' {
            quote = Some(b);
            out.push(b as char);
            i += 1;
            continue;
        }
        if b >= 0x80 {
            let ch = src[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        } else {
            out.push(b as char);
            i += 1;
        }
    }
    out
}

/// Split SQL source on top-level `;` outside quotes and parentheses.
fn split_sql_statements(src: &str) -> Vec<&str> {
    let mut stmts = Vec::new();
    let bytes = src.as_bytes();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if b >= 0x80 {
            i += src[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        if let Some(q) = quote {
            if b == b'\\' && q != b'`' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                if i + 1 < bytes.len() && bytes[i + 1] == q {
                    i += 2;
                    continue;
                }
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' | b'`' => quote = Some(b),
            b'(' => depth += 1,
            b')' => depth = (depth - 1).max(0),
            b';' if depth == 0 => {
                stmts.push(&src[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if start < src.len() {
        stmts.push(&src[start..]);
    }
    stmts
}

fn tokenize_sql_header(s: &str) -> Vec<&str> {
    s.split(|c: char| c.is_whitespace() || c == '(')
        .filter(|t| !t.is_empty())
        .take(8)
        .collect()
}

fn parse_create_table_stmt(
    stmt: &str,
    tables: &mut Vec<ParsedTable>,
    table_index: &mut HashMap<String, usize>,
    fks: &mut Vec<ParsedFk>,
) {
    let Some(open_paren) = find_first_unquoted_char(stmt, b'(') else {
        return;
    };
    let header = stmt[..open_paren].trim();
    let h_toks: Vec<&str> = header.split_whitespace().collect();
    let Some(tbl_kw_pos) = h_toks.iter().position(|t| t.eq_ignore_ascii_case("TABLE")) else {
        return;
    };
    // Ensure CREATE ... TABLE (reject CREATE VIEW / INDEX / TRIGGER / FUNCTION)
    if tbl_kw_pos == 0 || !h_toks[0].eq_ignore_ascii_case("CREATE") {
        return;
    }
    let mut name_pos = tbl_kw_pos + 1;
    if h_toks.get(name_pos).is_some_and(|t| t.eq_ignore_ascii_case("IF"))
        && h_toks.get(name_pos + 1).is_some_and(|t| t.eq_ignore_ascii_case("NOT"))
        && h_toks.get(name_pos + 2).is_some_and(|t| t.eq_ignore_ascii_case("EXISTS"))
    {
        name_pos += 3;
    }
    let Some(raw_table_name) = h_toks.get(name_pos) else {
        return;
    };
    let (schema, name) = split_schema_and_ident(raw_table_name);
    if name.is_empty() {
        return;
    }

    let Some(close_paren) = find_matching_paren(stmt, open_paren) else {
        return;
    };
    let body = &stmt[open_paren + 1..close_paren];
    let items = split_top_level_commas(body);

    let mut fields: Vec<TableField> = Vec::new();
    let mut table_pk_cols: Vec<String> = Vec::new();
    let mut table_uk_cols: Vec<String> = Vec::new();
    let mut table_fks: Vec<(String, String)> = Vec::new(); // (fk_col, ref_table)

    for raw_item in items {
        let item = raw_item.trim();
        if item.is_empty() {
            continue;
        }
        let first_word = item
            .split(|c: char| c.is_whitespace() || c == '(')
            .next()
            .unwrap_or("")
            .to_ascii_uppercase();

        if matches!(
            first_word.as_str(),
            "CONSTRAINT" | "PRIMARY" | "UNIQUE" | "FOREIGN" | "CHECK" | "KEY" | "INDEX" | "FULLTEXT" | "SPATIAL"
        ) {
            parse_table_constraint(item, &mut table_pk_cols, &mut table_uk_cols, &mut table_fks);
            continue;
        }

        if let Some((field, inline_ref)) = parse_column_def(item) {
            if let Some(ref_tbl) = inline_ref {
                fks.push(ParsedFk {
                    from_table: ref_tbl,
                    to_table: name.clone(),
                    fk_col: field.name.clone(),
                    nullable: field.nullable,
                    unique: field.uk,
                });
            }
            fields.push(field);
        }
    }

    // Apply table-level PK / UK / FK constraints back onto parsed fields
    for pk_col in &table_pk_cols {
        if let Some(f) = fields
            .iter_mut()
            .find(|f| f.name.eq_ignore_ascii_case(pk_col))
        {
            f.pk = true;
            f.nullable = false;
        }
    }
    for uk_col in &table_uk_cols {
        if let Some(f) = fields
            .iter_mut()
            .find(|f| f.name.eq_ignore_ascii_case(uk_col))
        {
            f.uk = true;
        }
    }
    for (fk_col, ref_tbl) in table_fks {
        let mut nullable = true;
        let mut unique = false;
        if let Some(f) = fields
            .iter_mut()
            .find(|f| f.name.eq_ignore_ascii_case(&fk_col))
        {
            f.fk = true;
            nullable = f.nullable;
            unique = f.uk;
        }
        fks.push(ParsedFk {
            from_table: ref_tbl,
            to_table: name.clone(),
            fk_col,
            nullable,
            unique,
        });
    }

    let key = name.to_ascii_lowercase();
    let id = sanitize_id(&name);
    if let Some(&existing) = table_index.get(&key) {
        tables[existing].fields = fields;
        if schema.is_some() {
            tables[existing].schema = schema;
        }
    } else {
        let idx = tables.len();
        table_index.insert(key, idx);
        tables.push(ParsedTable {
            id,
            schema,
            name,
            fields,
        });
    }
}

fn parse_alter_table_fk_stmt(
    stmt: &str,
    tables: &mut [ParsedTable],
    table_index: &HashMap<String, usize>,
    fks: &mut Vec<ParsedFk>,
) {
    let toks = lex_sql_tokens(stmt);
    if toks.len() < 8 {
        return;
    }
    if !toks[0].eq_ignore_ascii_case("ALTER") || !toks[1].eq_ignore_ascii_case("TABLE") {
        return;
    }
    let mut idx = 2usize;
    if toks.get(idx).is_some_and(|t| t.eq_ignore_ascii_case("ONLY")) {
        idx += 1;
    }
    let Some(raw_tbl) = toks.get(idx) else {
        return;
    };
    let (_, tbl_name) = split_schema_and_ident(raw_tbl);

    let Some(fk_pos) = toks
        .windows(2)
        .position(|w| w[0].eq_ignore_ascii_case("FOREIGN") && w[1].eq_ignore_ascii_case("KEY"))
    else {
        return;
    };
    let Some(fk_cols) = extract_paren_ident_list(stmt, "FOREIGN") else {
        return;
    };
    let Some(ref_pos) = toks[fk_pos..]
        .iter()
        .position(|t| t.eq_ignore_ascii_case("REFERENCES"))
        .map(|p| fk_pos + p)
    else {
        return;
    };
    let Some(raw_ref) = toks.get(ref_pos + 1) else {
        return;
    };
    let (_, ref_tbl) = split_schema_and_ident(raw_ref);
    if ref_tbl.is_empty() {
        return;
    }

    for fk_col in fk_cols {
        let mut nullable = true;
        let mut unique = false;
        if let Some(&tidx) = table_index.get(&tbl_name.to_ascii_lowercase())
            && let Some(f) = tables[tidx]
                .fields
                .iter_mut()
                .find(|f| f.name.eq_ignore_ascii_case(&fk_col))
        {
            f.fk = true;
            nullable = f.nullable;
            unique = f.uk;
        }
        fks.push(ParsedFk {
            from_table: ref_tbl.clone(),
            to_table: tbl_name.clone(),
            fk_col,
            nullable,
            unique,
        });
    }
}

fn parse_table_constraint(
    item: &str,
    pk_cols: &mut Vec<String>,
    uk_cols: &mut Vec<String>,
    fks: &mut Vec<(String, String)>,
) {
    let toks = lex_sql_tokens(item);
    let mut i = 0usize;
    if toks.get(i).is_some_and(|t| t.eq_ignore_ascii_case("CONSTRAINT")) {
        i += 2; // skip CONSTRAINT <name>
    }
    let Some(kw) = toks.get(i) else {
        return;
    };
    if kw.eq_ignore_ascii_case("PRIMARY")
        && toks.get(i + 1).is_some_and(|t| t.eq_ignore_ascii_case("KEY"))
    {
        if let Some(cols) = extract_paren_ident_list(item, "KEY") {
            pk_cols.extend(cols);
        }
    } else if kw.eq_ignore_ascii_case("UNIQUE") {
        if let Some(cols) = extract_paren_ident_list(item, "UNIQUE") {
            uk_cols.extend(cols);
        }
    } else if kw.eq_ignore_ascii_case("FOREIGN")
        && toks.get(i + 1).is_some_and(|t| t.eq_ignore_ascii_case("KEY"))
    {
        let cols = extract_paren_ident_list(item, "KEY").unwrap_or_default();
        if let Some(ref_pos) = toks
            .iter()
            .position(|t| t.eq_ignore_ascii_case("REFERENCES"))
            && let Some(raw_ref) = toks.get(ref_pos + 1)
        {
            let (_, ref_tbl) = split_schema_and_ident(raw_ref);
            if !ref_tbl.is_empty() {
                for col in cols {
                    fks.push((col, ref_tbl.clone()));
                }
            }
        }
    }
}

fn parse_column_def(item: &str) -> Option<(TableField, Option<String>)> {
    let toks = lex_sql_tokens(item);
    if toks.len() < 2 {
        return None;
    }
    let col_name = unquote_sql_ident(&toks[0]);
    if col_name.is_empty() {
        return None;
    }

    // Collect type tokens until first SQL column constraint keyword
    let mut ty_parts: Vec<String> = Vec::new();
    let mut i = 1usize;
    while i < toks.len() {
        let up = toks[i].to_ascii_uppercase();
        if matches!(
            up.as_str(),
            "NOT"
                | "NULL"
                | "PRIMARY"
                | "UNIQUE"
                | "REFERENCES"
                | "DEFAULT"
                | "CHECK"
                | "GENERATED"
                | "COLLATE"
                | "CONSTRAINT"
                | "AUTO_INCREMENT"
                | "AUTOINCREMENT"
                | "ON"
                | "COMMENT"
        ) {
            break;
        }
        // Handle multi-word Postgres types like `TIMESTAMP WITH TIME ZONE` or `DOUBLE PRECISION`
        if up == "WITH"
            || up == "WITHOUT"
            || up == "TIME"
            || up == "ZONE"
            || up == "VARYING"
            || up == "PRECISION"
            || up == "UNSIGNED"
            || ty_parts.is_empty()
        {
            ty_parts.push(toks[i].clone());
            i += 1;
        } else {
            break;
        }
    }
    let raw_ty = ty_parts.join(" ");
    let ty = compact_sql_type(&raw_ty);

    let mut pk = false;
    let mut fk = false;
    let mut uk = false;
    let mut nullable = true;
    let mut inline_ref: Option<String> = None;

    let mut j = i;
    while j < toks.len() {
        let up = toks[j].to_ascii_uppercase();
        if up == "PRIMARY" && toks.get(j + 1).is_some_and(|t| t.eq_ignore_ascii_case("KEY")) {
            pk = true;
            nullable = false;
            j += 2;
            continue;
        }
        if up == "UNIQUE" {
            uk = true;
            j += 1;
            continue;
        }
        if up == "NOT" && toks.get(j + 1).is_some_and(|t| t.eq_ignore_ascii_case("NULL")) {
            nullable = false;
            j += 2;
            continue;
        }
        if up == "REFERENCES"
            && let Some(raw_ref) = toks.get(j + 1)
        {
            let (_, ref_tbl) = split_schema_and_ident(raw_ref);
            if !ref_tbl.is_empty() {
                fk = true;
                inline_ref = Some(ref_tbl);
            }
            j += 2;
            continue;
        }
        j += 1;
    }

    Some((
        TableField {
            name: col_name,
            ty,
            pk,
            fk,
            uk,
            nullable,
            comment: None,
        },
        inline_ref,
    ))
}

fn compact_sql_type(raw: &str) -> String {
    let low = raw.trim().to_ascii_lowercase();
    if low.starts_with("timestamp with time zone") {
        "timestamptz".to_string()
    } else if low.starts_with("timestamp without time zone") {
        "timestamp".to_string()
    } else if low.starts_with("character varying") {
        low.replacen("character varying", "varchar", 1)
    } else if low == "double precision" {
        "float8".to_string()
    } else if low.is_empty() {
        "text".to_string()
    } else {
        low.replace(" ,", ",").replace(", ", ",")
    }
}

/// Lex a SQL clause keeping parenthesized type parameters like `VARCHAR(255)` or `DECIMAL(12, 2)` intact.
fn lex_sql_tokens(s: &str) -> Vec<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        let mut quote: Option<u8> = None;
        let mut paren = 0i32;

        while i < bytes.len() {
            let b = bytes[i];
            if b >= 0x80 {
                i += s[i..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            if let Some(q) = quote {
                if b == q {
                    quote = None;
                }
                i += 1;
                continue;
            }
            match b {
                b'\'' | b'"' | b'`' => {
                    quote = Some(b);
                    i += 1;
                }
                b'(' => {
                    paren += 1;
                    i += 1;
                }
                b')' => {
                    paren = (paren - 1).max(0);
                    i += 1;
                }
                b' ' | b'\t' | b'\n' | b'\r' if paren == 0 => break,
                _ => i += 1,
            }
        }
        let tok = s[start..i].trim();
        if !tok.is_empty() {
            out.push(tok.to_string());
        }
    }
    out
}

fn extract_paren_ident_list(clause: &str, after_keyword: &str) -> Option<Vec<String>> {
    let up = clause.to_ascii_uppercase();
    let kw_pos = up.find(&after_keyword.to_ascii_uppercase())?;
    let tail = &clause[kw_pos + after_keyword.len()..];
    let open = find_first_unquoted_char(tail, b'(')?;
    let close = find_matching_paren(tail, open)?;
    let inner = &tail[open + 1..close];
    let cols: Vec<String> = inner
        .split(',')
        .map(|p| {
            let first = p.split_whitespace().next().unwrap_or("");
            unquote_sql_ident(first)
        })
        .filter(|c| !c.is_empty())
        .collect();
    Some(cols)
}

fn find_first_unquoted_char(s: &str, target: u8) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b >= 0x80 {
            i += s[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'\'' || b == b'"' || b == b'`' {
            quote = Some(b);
        } else if b == target {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn find_matching_paren(s: &str, open_idx: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut i = open_idx;
    while i < bytes.len() {
        let b = bytes[i];
        if b >= 0x80 {
            i += s[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        if let Some(q) = quote {
            if b == b'\\' && q != b'`' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' | b'`' => quote = Some(b),
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn split_top_level_commas(s: &str) -> Vec<&str> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b >= 0x80 {
            i += s[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        if let Some(q) = quote {
            if b == b'\\' && q != b'`' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' | b'`' => quote = Some(b),
            b'(' => depth += 1,
            b')' => depth = (depth - 1).max(0),
            b',' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

fn split_schema_and_ident(raw: &str) -> (Option<String>, String) {
    // Strip trailing `(col)` if `REFERENCES target(id)` had no space before `(`
    let clean = raw.split('(').next().unwrap_or(raw).trim().trim_end_matches(';');
    if let Some((sc, nm)) = clean.split_once('.') {
        let s = unquote_sql_ident(sc);
        let n = unquote_sql_ident(nm);
        (if s.is_empty() { None } else { Some(s) }, n)
    } else {
        (None, unquote_sql_ident(clean))
    }
}

fn unquote_sql_ident(s: &str) -> String {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
        || (t.starts_with('`') && t.ends_with('`') && t.len() >= 2)
        || (t.starts_with('[') && t.ends_with(']') && t.len() >= 2)
    {
        t[1..t.len() - 1].trim().to_string()
    } else {
        t.to_string()
    }
}

fn sanitize_id(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "table".to_string()
    } else {
        out
    }
}

fn infer_table_icon(name: &str) -> &'static str {
    let low = name.to_ascii_lowercase();
    if low.contains("user") || low.contains("account") || low.contains("org") || low.contains("member") || low.contains("customer") {
        "user"
    } else if low.contains("pay") || low.contains("invoice") || low.contains("bill") || low.contains("ledger") || low.contains("credit") {
        "shield"
    } else if low.contains("event") || low.contains("webhook") || low.contains("job") || low.contains("queue") || low.contains("usage") {
        "queue"
    } else if low.contains("plan") || low.contains("product") || low.contains("sku") || low.contains("price") || low.contains("tier") {
        "layers"
    } else if low.contains("sub") || low.contains("order") || low.contains("item") {
        "storage"
    } else if low.contains("token") || low.contains("key") || low.contains("session") || low.contains("auth") {
        "lock"
    } else {
        "db"
    }
}

fn infer_table_tone(name: &str, fallback: Tone) -> Tone {
    let low = name.to_ascii_lowercase();
    if low.contains("org") || low.contains("tenant") || low.contains("user") || low.contains("customer") {
        Tone::Primary
    } else if low.contains("plan") || low.contains("product") || low.contains("price") {
        Tone::Success
    } else if low.contains("invoice") || low.contains("payment") || low.contains("ledger") {
        Tone::Warning
    } else if low.contains("sub") || low.contains("order") {
        Tone::Accent
    } else if low.contains("usage") || low.contains("event") || low.contains("webhook") {
        Tone::Info
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_postgres_mysql_and_sqlite_ddl_with_fks_and_comments() {
        let sql = r#"
            -- PostgreSQL & MySQL mixed DDL
            CREATE TABLE IF NOT EXISTS "billing"."organizations" (
                id UUID PRIMARY KEY,
                slug VARCHAR(120) UNIQUE NOT NULL,
                created_at TIMESTAMP WITH TIME ZONE NOT NULL
            );

            /* MySQL backticks + table-level FK */
            CREATE TABLE `subscriptions` (
                `id` BIGINT AUTO_INCREMENT,
                `org_id` UUID NOT NULL,
                `plan_code` VARCHAR(64) NOT NULL,
                `status` VARCHAR(32) NOT NULL DEFAULT 'active',
                PRIMARY KEY (`id`),
                UNIQUE (`org_id`, `plan_code`),
                CONSTRAINT fk_sub_org FOREIGN KEY (`org_id`) REFERENCES billing.organizations(`id`)
            );

            -- SQLite inline REFERENCES
            CREATE TABLE invoices (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                subscription_id BIGINT NOT NULL REFERENCES subscriptions(id),
                amount_cents INTEGER NOT NULL,
                paid_at TEXT
            );
        "#;

        let d = parse_sql(sql).expect("parse sql");
        assert_eq!(d.kind, DiagramKind::Er);
        assert_eq!(d.nodes.len(), 3);
        assert_eq!(d.edges.len(), 2);

        let orgs = d.find_node("organizations").expect("orgs");
        assert_eq!(orgs.subtitle.as_deref(), Some("billing.organizations"));
        assert!(orgs.fields[0].pk);
        assert!(orgs.fields[1].uk);
        assert_eq!(orgs.fields[2].ty, "timestamptz");

        let subs = d.find_node("subscriptions").expect("subs");
        assert!(subs.fields[0].pk);
        assert!(subs.fields[1].fk);

        let inv = d.find_node("invoices").expect("invoices");
        assert!(inv.fields[0].pk);
        assert!(inv.fields[1].fk);
        assert!(inv.fields[3].nullable);
        assert_eq!(d.edges[0].from, "organizations");
        assert_eq!(d.edges[0].to, "subscriptions");
        assert_eq!(d.edges[1].from, "subscriptions");
        assert_eq!(d.edges[1].to, "invoices");
    }

    #[test]
    fn survives_malformed_and_empty_sql_without_panic() {
        for bad in [
            "",
            "-- only a comment\n/* unclosed block comment",
            "CREATE TABLE broken (id INT, 'unclosed string",
            "SELECT * FROM nowhere; DROP TABLE x;",
            "CREATE TABLE () ; ALTER TABLE ghost ADD FOREIGN KEY (a) REFERENCES missing(id);",
        ] {
            let d = parse_sql(bad).expect("graceful sql parse");
            assert_eq!(d.kind, DiagramKind::Er);
        }
    }
}
