//! Markdown fenced diagram auto-extractor (`rulen extract <file.md> --out <dir>`).
//! Scans fenced ```mermaid, ```dot / ```graphviz, and ```rulen blocks, compiles each block
//! into numbered/slugged SVG/PNG/HTML artifacts, and emits a structured JSON manifest with
//! resilient per-block error reporting.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use rulen_layout::{evaluate_scene, layout, layout_autofix};
use rulen_mcp::json::escape_json_str;
use rulen_parse::parse;
use rulen_render::{render_html, render_png, render_svg};
use rulen_theme::Theme;

use crate::{read_source, write_output_bytes};

#[derive(Debug, Clone)]
pub struct ExtractedBlock {
    pub index: usize,
    pub start_line: usize,
    pub dialect: &'static str,
    pub heading: Option<String>,
    pub source: String,
}

/// Scan Markdown text for fenced `mermaid`/`mmd`, `dot`/`graphviz`, and `rulen`/`rl` blocks.
pub fn scan_markdown_blocks(markdown: &str) -> Vec<ExtractedBlock> {
    let normalized = if markdown.contains('\r') {
        markdown.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        markdown.to_string()
    };

    let mut blocks = Vec::new();
    let mut last_heading: Option<String> = None;

    let mut in_fence = false;
    let mut fence_char = '`';
    let mut fence_len = 0usize;
    let mut active_dialect: Option<&'static str> = None;
    let mut block_start_line = 0usize;
    let mut block_heading: Option<String> = None;
    let mut buf = String::new();

    for (idx, line) in normalized.lines().enumerate() {
        let line_no = idx + 1;
        let leading_spaces = line.bytes().take_while(|&b| b == b' ').count();
        let trimmed = if leading_spaces <= 3 {
            &line[leading_spaces..]
        } else {
            ""
        };

        if !in_fence {
            // Track ATX Markdown headings (`# Title`, `## Architecture`, ...)
            if trimmed.starts_with('#') {
                let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
                if (1..=6).contains(&hashes)
                    && trimmed.as_bytes().get(hashes).is_some_and(|&b| b == b' ' || b == b'\t')
                {
                    let h = trimmed[hashes..].trim().trim_end_matches('#').trim();
                    if !h.is_empty() {
                        last_heading = Some(h.to_string());
                    }
                }
            }

            if let Some((fc, fl, info)) = parse_fence_open(trimmed) {
                in_fence = true;
                fence_char = fc;
                fence_len = fl;
                active_dialect = classify_fence_lang(info);
                block_start_line = line_no + 1;
                block_heading = last_heading.clone();
                buf.clear();
            }
        } else if is_fence_close(trimmed, fence_char, fence_len) {
            if let Some(dialect) = active_dialect
                && !buf.trim().is_empty()
            {
                blocks.push(ExtractedBlock {
                    index: blocks.len() + 1,
                    start_line: block_start_line,
                    dialect,
                    heading: block_heading.clone(),
                    source: buf.clone(),
                });
            }
            in_fence = false;
            active_dialect = None;
            buf.clear();
        } else if active_dialect.is_some() {
            buf.push_str(line);
            buf.push('\n');
        }
    }

    // Handle unterminated final fence gracefully
    if in_fence
        && let Some(dialect) = active_dialect
        && !buf.trim().is_empty()
    {
        blocks.push(ExtractedBlock {
            index: blocks.len() + 1,
            start_line: block_start_line,
            dialect,
            heading: block_heading,
            source: buf,
        });
    }

    blocks
}

fn parse_fence_open(trimmed: &str) -> Option<(char, usize, &str)> {
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = trimmed.chars().take_while(|&c| c == first).count();
    if count < 3 {
        return None;
    }
    let info = trimmed[count..].trim();
    // CommonMark: backtick info strings cannot contain backticks
    if first == '`' && info.contains('`') {
        return None;
    }
    Some((first, count, info))
}

fn is_fence_close(trimmed: &str, fc: char, min_len: usize) -> bool {
    let count = trimmed.chars().take_while(|&c| c == fc).count();
    count >= min_len && trimmed[count..].trim().is_empty()
}

fn classify_fence_lang(info: &str) -> Option<&'static str> {
    let token = info
        .split(|c: char| c.is_whitespace() || c == ',' || c == '{' || c == ':')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match token.as_str() {
        "mermaid" | "mmd" => Some("mermaid"),
        "dot" | "graphviz" => Some("dot"),
        "rulen" | "rl" => Some("rulen"),
        _ => None,
    }
}

fn slugify(raw: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut prev_us = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_us = false;
        } else if !prev_us && !out.is_empty() {
            out.push('_');
            prev_us = true;
        }
        if out.len() >= 40 {
            break;
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn cmd_extract(args: &[String]) -> i32 {
    let mut input: Option<String> = None;
    let mut out_dir: Option<String> = None;
    let mut format = String::from("svg");
    let mut theme_override: Option<String> = None;
    let mut manifest_opt: Option<String> = None;
    let mut scale: f64 = 2.0;
    let mut autofix = true;
    let mut sketch = false;
    let mut legend = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" | "--output" => {
                i += 1;
                out_dir = args.get(i).cloned();
            }
            "-f" | "--format" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    format = v.to_ascii_lowercase();
                }
            }
            "-t" | "--theme" => {
                i += 1;
                theme_override = args.get(i).cloned();
            }
            "--manifest" => {
                i += 1;
                manifest_opt = args.get(i).cloned();
            }
            "--scale" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<f64>().ok()) {
                    scale = v;
                }
            }
            "--autofix" => autofix = true,
            "--no-autofix" => autofix = false,
            "--sketch" => sketch = true,
            "--legend" => legend = true,
            val if input.is_none() => input = Some(val.to_string()),
            other => {
                eprintln!("unrecognized option: {other}");
                return 2;
            }
        }
        i += 1;
    }

    let Some(inp) = input else {
        eprintln!(
            "usage: rulen extract <file.md> --out <dir> [--format svg|png|html] [--theme <name>] [--manifest json|<path>]"
        );
        return 2;
    };

    let md = match read_source(&inp) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };

    let out_root = out_dir.unwrap_or_else(|| {
        let stem = Path::new(&inp)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("diagrams");
        format!("{stem}_diagrams")
    });
    let out_path_buf = PathBuf::from(&out_root);
    if let Err(e) = std::fs::create_dir_all(&out_path_buf) {
        eprintln!("failed creating output directory '{out_root}': {e}");
        return 1;
    }

    let ext = match format.as_str() {
        "png" => "png",
        "html" | "htm" => "html",
        _ => "svg",
    };

    let blocks = scan_markdown_blocks(&md);
    let mut entries_json = Vec::with_capacity(blocks.len());
    let mut succeeded = 0usize;
    let mut failed = 0usize;
    let mut slug_counts: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();

    for block in &blocks {
        match parse(&block.source) {
            Ok(mut diag) => {
                if sketch {
                    diag.sketch = true;
                }
                if legend {
                    diag.legend = true;
                }
                let title_raw = diag
                    .title
                    .clone()
                    .or_else(|| block.heading.clone())
                    .unwrap_or_else(|| format!("{} {}", block.dialect, block.index));
                let base_slug = slugify(&title_raw, block.dialect);
                let cnt = slug_counts.entry(base_slug.clone()).or_insert(0);
                *cnt += 1;
                let slug = if *cnt == 1 {
                    base_slug
                } else {
                    format!("{base_slug}_{cnt}")
                };

                let file_name = format!("{:02}_{slug}.{ext}", block.index);
                let full_path = out_path_buf.join(&file_name);
                let full_str = full_path.to_string_lossy().into_owned();

                let (scene, eval) = if autofix {
                    let (s, ev, _) = layout_autofix(&diag, 8);
                    (s, ev)
                } else {
                    let s = layout(&diag, 0);
                    let ev = evaluate_scene(&s);
                    (s, ev)
                };

                let theme_name = theme_override
                    .as_deref()
                    .or(diag.theme.as_deref())
                    .unwrap_or("linear-dark");
                let theme = Theme::by_name(theme_name);

                let write_res = match ext {
                    "png" => write_output_bytes(&full_str, &render_png(&scene, &theme, scale)),
                    "html" => write_output_bytes(&full_str, render_html(&scene, &theme).as_bytes()),
                    _ => write_output_bytes(&full_str, render_svg(&scene, &theme).as_bytes()),
                };

                match write_res {
                    Ok(()) => {
                        succeeded += 1;
                        let mut item = String::new();
                        let _ = write!(
                            item,
                            r#"{{"index":{},"line":{},"dialect":{},"kind":{},"title":{},"status":"ok","score":{:.1},"crossings":{},"overlaps":{},"output":{},"error":null}}"#,
                            block.index,
                            block.start_line,
                            escape_json_str(block.dialect),
                            escape_json_str(diag.kind.as_str()),
                            escape_json_str(&title_raw),
                            eval.score,
                            eval.edge_crossings,
                            eval.node_overlaps,
                            escape_json_str(&full_str)
                        );
                        entries_json.push(item);
                    }
                    Err(e) => {
                        failed += 1;
                        eprintln!(
                            "[warn] block #{} (line {}, {}): write error: {e}",
                            block.index, block.start_line, block.dialect
                        );
                        entries_json.push(format!(
                            r#"{{"index":{},"line":{},"dialect":{},"kind":{},"title":{},"status":"error","score":null,"crossings":null,"overlaps":null,"output":null,"error":{}}}"#,
                            block.index,
                            block.start_line,
                            escape_json_str(block.dialect),
                            escape_json_str(diag.kind.as_str()),
                            escape_json_str(&title_raw),
                            escape_json_str(&e)
                        ));
                    }
                }
            }
            Err(e) => {
                failed += 1;
                let err_msg = e.to_string();
                let title_raw = block
                    .heading
                    .clone()
                    .unwrap_or_else(|| format!("{} {}", block.dialect, block.index));
                eprintln!(
                    "[warn] block #{} (line {}, {}): parse error: {err_msg}",
                    block.index, block.start_line, block.dialect
                );
                entries_json.push(format!(
                    r#"{{"index":{},"line":{},"dialect":{},"kind":null,"title":{},"status":"error","score":null,"crossings":null,"overlaps":null,"output":null,"error":{}}}"#,
                    block.index,
                    block.start_line,
                    escape_json_str(block.dialect),
                    escape_json_str(&title_raw),
                    escape_json_str(&err_msg)
                ));
            }
        }
    }

    let manifest = format!(
        r#"{{"source":{},"out_dir":{},"format":{},"total":{},"succeeded":{},"failed":{},"diagrams":[{}]}}"#,
        escape_json_str(&inp),
        escape_json_str(&out_root),
        escape_json_str(ext),
        blocks.len(),
        succeeded,
        failed,
        entries_json.join(",")
    );

    match manifest_opt.as_deref() {
        Some("json") | Some("-") => {
            let default_manifest = out_path_buf.join("manifest.json");
            let _ = write_output_bytes(&default_manifest.to_string_lossy(), manifest.as_bytes());
            println!("{manifest}");
        }
        Some(path) => {
            if let Err(e) = write_output_bytes(path, manifest.as_bytes()) {
                eprintln!("{e}");
                return 1;
            }
            println!(
                "Extracted {succeeded}/{} diagram(s) ({failed} failed) into '{out_root}' (manifest: '{path}')",
                blocks.len()
            );
        }
        None => {
            println!(
                "Extracted {succeeded}/{} diagram(s) ({failed} failed) into '{out_root}'",
                blocks.len()
            );
        }
    }

    0
}
