//! `rulen` CLI — sub-1MB pure-Rust modern architecture & flowchart engine.

mod extract;
mod serve;

use std::io::{Read, Write};
use std::path::Path;
use std::time::Instant;

use rulen_layout::{diff_diagrams, evaluate_scene, layout, layout_autofix, DiffSummary, EdgeDiffEntry};
use rulen_mcp::json::escape_json_str;
use rulen_mcp::{eval_to_json, SYNTAX_GUIDE};
use rulen_parse::{parse, parse_compose, parse_sql, to_rulen_dsl};
use rulen_render::{render_ascii, render_html, render_png, render_svg, render_unicode};
use rulen_theme::{icons::all_icon_names, Theme};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        print_help();
        return;
    }

    let code = match args[0].as_str() {
        "render" => cmd_render(&args[1..]),
        "watch" => cmd_watch(&args[1..]),
        "serve" | "studio" => serve::cmd_serve(&args[1..]),
        "extract" => extract::cmd_extract(&args[1..]),
        "diff" => cmd_diff(&args[1..]),
        "from-sql" => cmd_import_source(&args[1..], true),
        "from-compose" => cmd_import_source(&args[1..], false),
        "eval" => cmd_eval(&args[1..]),
        "convert" | "fmt" => cmd_convert(&args[1..]),
        "bench" => cmd_bench(&args[1..]),
        "mcp" => match rulen_mcp::run_stdio() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("mcp error: {e}");
                1
            }
        },
        "themes" => {
            for t in Theme::all_names() {
                let th = Theme::by_name(t);
                println!("{:<14} {}", th.name, th.display_name);
            }
            0
        }
        "icons" => {
            println!("{}", all_icon_names().join(", "));
            0
        }
        "guide" | "cheatsheet" => {
            println!("{SYNTAX_GUIDE}");
            0
        }
        "-V" | "--version" | "version" => {
            println!("rulen {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "-h" | "--help" | "help" => {
            print_help();
            0
        }
        other => {
            // Shorthand: `rulen file.rulen -o out.svg`
            if Path::new(other).exists() {
                cmd_render(&args)
            } else {
                eprintln!("unknown subcommand '{other}'. Run `rulen --help`.");
                2
            }
        }
    };

    if code != 0 {
        std::process::exit(code);
    }
}

fn print_help() {
    println!(
        "rulen {} — Sub-1MB pure-Rust modern architecture & flowchart engine

USAGE:
  rulen render <input|-> [-o <output>] [--format svg|png|html|unicode|ascii]
                         [--theme <name>] [--scale <f>] [--sketch] [--autofix] [--seeds <n>] [--seed <n>]
  rulen watch   <input> -o <output> [--theme <name>] [--scale <f>] [--sketch] [--autofix]
  rulen serve   [file] [--port 4172] [--host 127.0.0.1] [--theme <name>] [--sketch] [--autofix]
  rulen extract      <file.md> --out <dir> [--format svg|png|html] [--theme <name>] [--manifest json|<path>]
  rulen diff         <old> <new> [-o <out.svg|png|html>] [--theme <name>] [--scale <f>] [--sketch] [--json]
  rulen from-sql     <schema.sql|-> [-o <out.svg|png|html|rulen>] [--emit-rulen] [--theme <name>] [--title <t>]
  rulen from-compose <compose.yml|-> [-o <out.svg|png|html|rulen>] [--emit-rulen] [--theme <name>] [--title <t>]
  rulen eval         <input|-> [--autofix] [--seeds <n>] [--sketch] [--json] [-o <best-output>] [--theme <name>]
  rulen convert <input|-> [-o <output>]
  rulen bench  <file-or-dir> [--iterations <n>] [--format svg|png]
  rulen mcp              Start slim AI-native MCP stdio server (< 1,000 schema tokens, multimodal PNG)
  rulen guide            Print compact ~250-token DSL cheat sheet for humans & AI agents
  rulen themes           List curated design-system themes
  rulen icons            List built-in 24x24 vector tech icons",
        env!("CARGO_PKG_VERSION")
    );
}

pub(crate) fn read_source(input: &str) -> Result<String, String> {
    if input == "-" {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("failed reading stdin: {e}"))?;
        Ok(buf)
    } else {
        std::fs::read_to_string(input).map_err(|e| format!("failed reading '{input}': {e}"))
    }
}

fn infer_format(explicit: Option<&str>, out_path: Option<&str>) -> String {
    if let Some(f) = explicit {
        return f.to_ascii_lowercase();
    }
    if let Some(p) = out_path {
        let low = p.to_ascii_lowercase();
        if low.ends_with(".png") {
            return "png".to_string();
        }
        if low.ends_with(".html") || low.ends_with(".htm") {
            return "html".to_string();
        }
        if low.ends_with(".txt") || low.ends_with(".ansi") {
            return "unicode".to_string();
        }
        if low.ends_with(".asc") || low.ends_with(".ascii") {
            return "ascii".to_string();
        }
        if low.ends_with(".rulen") || low.ends_with(".rl") {
            return "rulen".to_string();
        }
    }
    "svg".to_string()
}

fn cmd_render(args: &[String]) -> i32 {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut format: Option<String> = None;
    let mut theme_override: Option<String> = None;
    let mut scale: f64 = 2.0;
    let mut autofix = false;
    let mut sketch = false;
    let mut legend = false;
    let mut seeds: u64 = 12;
    let mut seed: u64 = 0;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                i += 1;
                output = args.get(i).cloned();
            }
            "-f" | "--format" => {
                i += 1;
                format = args.get(i).cloned();
            }
            "-t" | "--theme" => {
                i += 1;
                theme_override = args.get(i).cloned();
            }
            "--scale" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<f64>().ok()) {
                    scale = v;
                }
            }
            "--autofix" => autofix = true,
            "--sketch" => sketch = true,
            "--legend" => legend = true,
            "--seeds" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<u64>().ok()) {
                    seeds = v;
                }
            }
            "--seed" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<u64>().ok()) {
                    seed = v;
                }
            }
            val if input.is_none() => input = Some(val.to_string()),
            other => {
                eprintln!("unrecognized option: {other}");
                return 2;
            }
        }
        i += 1;
    }

    let Some(inp) = input else {
        eprintln!("missing input file (or '-' for stdin)");
        return 2;
    };

    let src = match read_source(&inp) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut diag = match parse(&src) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("parse error: {e}");
            return 1;
        }
    };
    if sketch {
        diag.sketch = true;
    }
    if legend {
        diag.legend = true;
    }

    let scene = if autofix {
        layout_autofix(&diag, seeds).0
    } else {
        layout(&diag, seed)
    };

    let theme_name = theme_override
        .as_deref()
        .or(diag.theme.as_deref())
        .unwrap_or("linear-dark");
    let theme = Theme::by_name(theme_name);
    let fmt = infer_format(format.as_deref(), output.as_deref());

    match fmt.as_str() {
        "png" => {
            let bytes = render_png(&scene, &theme, scale);
            match output.as_deref() {
                None | Some("-") => {
                    if let Err(e) = std::io::stdout().write_all(&bytes) {
                        eprintln!("failed writing PNG to stdout: {e}");
                        return 1;
                    }
                }
                Some(out_path) => {
                    if let Err(e) = write_output_bytes(out_path, &bytes) {
                        eprintln!("{e}");
                        return 1;
                    }
                }
            }
        }
        "html" => {
            let html = render_html(&scene, &theme);
            if let Err(e) = emit_text(output.as_deref(), &html) {
                eprintln!("{e}");
                return 1;
            }
        }
        "unicode" => {
            let text = render_unicode(&scene);
            if let Err(e) = emit_text(output.as_deref(), &text) {
                eprintln!("{e}");
                return 1;
            }
        }
        "ascii" => {
            let text = render_ascii(&scene);
            if let Err(e) = emit_text(output.as_deref(), &text) {
                eprintln!("{e}");
                return 1;
            }
        }
        _ => {
            let svg = render_svg(&scene, &theme);
            if let Err(e) = emit_text(output.as_deref(), &svg) {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    0
}

fn cmd_eval(args: &[String]) -> i32 {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut theme_override: Option<String> = None;
    let mut autofix = false;
    let mut sketch = false;
    let mut legend = false;
    let mut as_json = false;
    let mut seeds: u64 = 12;
    let mut scale: f64 = 2.0;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--autofix" => autofix = true,
            "--sketch" => sketch = true,
            "--legend" => legend = true,
            "--json" => as_json = true,
            "--seeds" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<u64>().ok()) {
                    seeds = v;
                }
            }
            "-o" | "--output" => {
                i += 1;
                output = args.get(i).cloned();
            }
            "-t" | "--theme" => {
                i += 1;
                theme_override = args.get(i).cloned();
            }
            "--scale" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<f64>().ok()) {
                    scale = v;
                }
            }
            val if input.is_none() => input = Some(val.to_string()),
            other => {
                eprintln!("unrecognized option: {other}");
                return 2;
            }
        }
        i += 1;
    }

    let Some(inp) = input else {
        eprintln!("missing input file");
        return 2;
    };
    let src = match read_source(&inp) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut diag = match parse(&src) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("parse error: {e}");
            return 1;
        }
    };
    if sketch {
        diag.sketch = true;
    }
    if legend {
        diag.legend = true;
    }

    let (scene, eval, base_opt) = if autofix {
        let (s, best, base) = layout_autofix(&diag, seeds);
        (s, best, Some(base))
    } else {
        let s = layout(&diag, 0);
        let ev = evaluate_scene(&s);
        (s, ev, None)
    };

    if let Some(ref out_path) = output {
        let theme_name = theme_override
            .as_deref()
            .or(diag.theme.as_deref())
            .unwrap_or("linear-dark");
        let theme = Theme::by_name(theme_name);
        let fmt = infer_format(None, Some(out_path));
        let res = match fmt.as_str() {
            "png" => write_output_bytes(out_path, &render_png(&scene, &theme, scale)),
            "html" => emit_text(Some(out_path), &render_html(&scene, &theme)),
            "unicode" => emit_text(Some(out_path), &render_unicode(&scene)),
            "ascii" => emit_text(Some(out_path), &render_ascii(&scene)),
            _ => emit_text(Some(out_path), &render_svg(&scene, &theme)),
        };
        if let Err(e) = res {
            eprintln!("{e}");
            return 1;
        }
    }

    if as_json {
        if let Some(base) = base_opt {
            println!(
                r#"{{"baseline":{},"optimized":{}}}"#,
                eval_to_json(&base),
                eval_to_json(&eval)
            );
        } else {
            println!("{}", eval_to_json(&eval));
        }
    } else {
        if let Some(base) = base_opt {
            println!(
                "Baseline score: {:.1}/100 (crossings={}, overlaps={}, label_overlaps={}, edge_node={})",
                base.score,
                base.edge_crossings,
                base.node_overlaps,
                base.label_overlaps,
                base.edge_node_crossings
            );
            println!(
                "Autofix  score: {:.1}/100 [seed={}] (crossings={}, overlaps={}, label_overlaps={}, edge_node={})",
                eval.score,
                eval.seed,
                eval.edge_crossings,
                eval.node_overlaps,
                eval.label_overlaps,
                eval.edge_node_crossings
            );
        } else {
            println!(
                "Layout score: {:.1}/100 (crossings={}, node_overlaps={}, label_overlaps={}, edge_node={}, bends={}, avg_len={:.0}px, canvas={:.0}x{:.0}, ar={:.2})",
                eval.score,
                eval.edge_crossings,
                eval.node_overlaps,
                eval.label_overlaps,
                eval.edge_node_crossings,
                eval.bend_count,
                eval.avg_edge_length,
                eval.width,
                eval.height,
                eval.aspect_ratio
            );
        }
        for note in &eval.notes {
            println!("  • {note}");
        }
    }
    0
}

fn cmd_convert(args: &[String]) -> i32 {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                i += 1;
                output = args.get(i).cloned();
            }
            val if input.is_none() => input = Some(val.to_string()),
            other => {
                eprintln!("unrecognized option: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let Some(inp) = input else {
        eprintln!("missing input file");
        return 2;
    };
    let src = match read_source(&inp) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let diag = match parse(&src) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("parse error: {e}");
            return 1;
        }
    };
    let dsl = to_rulen_dsl(&diag);
    if let Err(e) = emit_text(output.as_deref(), &dsl) {
        eprintln!("{e}");
        return 1;
    }
    0
}

fn cmd_watch(args: &[String]) -> i32 {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut theme_override: Option<String> = None;
    let mut scale: f64 = 2.0;
    let mut autofix = false;
    let mut sketch = false;
    let mut legend = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                i += 1;
                output = args.get(i).cloned();
            }
            "-t" | "--theme" => {
                i += 1;
                theme_override = args.get(i).cloned();
            }
            "--scale" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<f64>().ok()) {
                    scale = v;
                }
            }
            "--autofix" => autofix = true,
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

    let (Some(inp), Some(out_path)) = (input, output) else {
        eprintln!("usage: rulen watch <input> -o <output> [--theme <name>] [--autofix] [--sketch]");
        return 2;
    };

    let fmt = infer_format(None, Some(&out_path));
    println!("Watching '{inp}' -> '{out_path}' ({fmt}) ... press Ctrl+C to stop");
    let mut last_mtime = None;

    loop {
        let mtime = std::fs::metadata(&inp).and_then(|m| m.modified()).ok();
        if mtime != last_mtime {
            last_mtime = mtime;
            let t0 = Instant::now();
            match std::fs::read_to_string(&inp) {
                Ok(src) => match parse(&src) {
                    Ok(mut diag) => {
                        if sketch {
                            diag.sketch = true;
                        }
                        if legend {
                            diag.legend = true;
                        }
                        let (scene, eval) = if autofix {
                            let (s, e, _) = layout_autofix(&diag, 12);
                            (s, e)
                        } else {
                            let s = layout(&diag, 0);
                            let e = evaluate_scene(&s);
                            (s, e)
                        };
                        let theme_name = theme_override
                            .as_deref()
                            .or(diag.theme.as_deref())
                            .unwrap_or("linear-dark");
                        let theme = Theme::by_name(theme_name);
                        let res = match fmt.as_str() {
                            "png" => write_output_bytes(&out_path, &render_png(&scene, &theme, scale)),
                            "html" => emit_text(Some(&out_path), &render_html(&scene, &theme)),
                            "unicode" => emit_text(Some(&out_path), &render_unicode(&scene)),
                            "ascii" => emit_text(Some(&out_path), &render_ascii(&scene)),
                            _ => emit_text(Some(&out_path), &render_svg(&scene, &theme)),
                        };
                        let ms = t0.elapsed().as_secs_f64() * 1000.0;
                        match res {
                            Ok(()) => println!(
                                "[ok] rendered '{out_path}' in {ms:.2}ms (score={:.1}/100, crossings={})",
                                eval.score, eval.edge_crossings
                            ),
                            Err(e) => eprintln!("[err] write failed: {e}"),
                        }
                    }
                    Err(e) => eprintln!("[err] parse error: {e}"),
                },
                Err(e) => eprintln!("[err] read failed: {e}"),
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}

fn cmd_bench(args: &[String]) -> i32 {
    let mut target: Option<String> = None;
    let mut iterations: usize = 100;
    let mut format = String::from("svg");
    let mut scale: f64 = 1.0;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--iterations" | "-n" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<usize>().ok()) {
                    iterations = v.max(1);
                }
            }
            "--format" | "-f" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    format = v.to_ascii_lowercase();
                }
            }
            "--scale" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<f64>().ok()) {
                    scale = v;
                }
            }
            val if target.is_none() => target = Some(val.to_string()),
            _ => {}
        }
        i += 1;
    }

    let Some(path_str) = target else {
        eprintln!("missing file or directory for bench");
        return 2;
    };
    let path = Path::new(&path_str);
    let mut files = Vec::new();
    if path.is_dir() {
        if let Ok(rd) = std::fs::read_dir(path) {
            for ent in rd.flatten() {
                let p = ent.path();
                if let Some(ext) = p.extension().and_then(|e| e.to_str())
                    && matches!(ext, "rulen" | "rl" | "mmd")
                {
                    files.push(p);
                }
            }
        }
        files.sort();
    } else {
        files.push(path.to_path_buf());
    }

    if files.is_empty() {
        eprintln!("no diagram files found in {path_str}");
        return 1;
    }

    let sources: Vec<(String, String)> = files
        .iter()
        .filter_map(|p| {
            let name = p.file_name()?.to_string_lossy().into_owned();
            let text = std::fs::read_to_string(p).ok()?;
            Some((name, text))
        })
        .collect();

    let theme = Theme::linear_dark();
    let t0 = Instant::now();
    let mut total_bytes = 0usize;
    let mut renders = 0usize;

    for iter in 0..iterations {
        let (_, src) = &sources[iter % sources.len()];
        if let Ok(diag) = parse(src) {
            let scene = layout(&diag, 0);
            match format.as_str() {
                "png" => total_bytes += render_png(&scene, &theme, scale).len(),
                "unicode" => total_bytes += render_unicode(&scene).len(),
                _ => total_bytes += render_svg(&scene, &theme).len(),
            }
            renders += 1;
        }
    }

    let elapsed = t0.elapsed();
    let total_ms = elapsed.as_secs_f64() * 1000.0;
    let avg_ms = total_ms / (renders.max(1) as f64);
    println!(
        "Benchmarked {renders} {format} renders across {} diagram(s): total={total_ms:.2}ms, avg={avg_ms:.3}ms/diagram, output={} KB",
        sources.len(),
        total_bytes / 1024
    );
    0
}

pub(crate) fn write_output_bytes(path: &str, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = Path::new(path).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed creating parent dir: {e}"))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("failed writing '{path}': {e}"))
}

fn emit_text(output: Option<&str>, text: &str) -> Result<(), String> {
    match output {
        None | Some("-") => {
            print!("{text}");
            Ok(())
        }
        Some(path) => write_output_bytes(path, text.as_bytes()),
    }
}

fn cmd_diff(args: &[String]) -> i32 {
    let mut old_path: Option<String> = None;
    let mut new_path: Option<String> = None;
    let mut output: Option<String> = None;
    let mut format: Option<String> = None;
    let mut theme_override: Option<String> = None;
    let mut scale: f64 = 2.0;
    let mut autofix = true;
    let mut sketch = false;
    let mut as_json = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                i += 1;
                output = args.get(i).cloned();
            }
            "-f" | "--format" => {
                i += 1;
                format = args.get(i).cloned();
            }
            "-t" | "--theme" => {
                i += 1;
                theme_override = args.get(i).cloned();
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
            "--json" => as_json = true,
            val if old_path.is_none() => old_path = Some(val.to_string()),
            val if new_path.is_none() => new_path = Some(val.to_string()),
            other => {
                eprintln!("unrecognized option: {other}");
                return 2;
            }
        }
        i += 1;
    }

    let (Some(old_p), Some(new_p)) = (old_path, new_path) else {
        eprintln!(
            "usage: rulen diff <old> <new> [-o <out.svg|png|html>] [--theme <name>] [--scale <f>] [--sketch] [--json]"
        );
        return 2;
    };

    let old_src = match read_source(&old_p) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let new_src = match read_source(&new_p) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };

    let old_diag = match parse(&old_src) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("parse error in '{old_p}': {e}");
            return 1;
        }
    };
    let new_diag = match parse(&new_src) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("parse error in '{new_p}': {e}");
            return 1;
        }
    };

    let (mut merged, summary) = diff_diagrams(&old_diag, &new_diag);
    if sketch {
        merged.sketch = true;
    }

    let (scene, eval) = if autofix {
        let (s, ev, _) = layout_autofix(&merged, 12);
        (s, ev)
    } else {
        let s = layout(&merged, 0);
        let ev = evaluate_scene(&s);
        (s, ev)
    };

    let theme_name = theme_override
        .as_deref()
        .or(merged.theme.as_deref())
        .unwrap_or("linear-dark");
    let theme = Theme::by_name(theme_name);

    // Emit visual output when `-o` is specified OR when `--json` is not requested
    if output.is_some() || !as_json {
        let fmt = infer_format(format.as_deref(), output.as_deref());
        let res = match fmt.as_str() {
            "png" => {
                let bytes = render_png(&scene, &theme, scale);
                match output.as_deref() {
                    None | Some("-") => std::io::stdout()
                        .write_all(&bytes)
                        .map_err(|e| format!("failed writing PNG to stdout: {e}")),
                    Some(p) => write_output_bytes(p, &bytes),
                }
            }
            "html" => emit_text(output.as_deref(), &render_html(&scene, &theme)),
            "unicode" => emit_text(output.as_deref(), &render_unicode(&scene)),
            "ascii" => emit_text(output.as_deref(), &render_ascii(&scene)),
            _ => emit_text(output.as_deref(), &render_svg(&scene, &theme)),
        };
        if let Err(e) = res {
            eprintln!("{e}");
            return 1;
        }
    }

    if as_json {
        println!(
            "{}",
            diff_summary_to_json(&old_p, &new_p, output.as_deref(), &summary, &eval)
        );
    }
    0
}

fn cmd_import_source(args: &[String], is_sql: bool) -> i32 {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut format: Option<String> = None;
    let mut theme_override: Option<String> = None;
    let mut title_override: Option<String> = None;
    let mut scale: f64 = 2.0;
    let mut autofix = true;
    let mut sketch = false;
    let mut legend = false;
    let mut emit_rulen = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                i += 1;
                output = args.get(i).cloned();
            }
            "-f" | "--format" => {
                i += 1;
                format = args.get(i).cloned();
            }
            "-t" | "--theme" => {
                i += 1;
                theme_override = args.get(i).cloned();
            }
            "--title" => {
                i += 1;
                title_override = args.get(i).cloned();
            }
            "--scale" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<f64>().ok()) {
                    scale = v;
                }
            }
            "--emit-rulen" => emit_rulen = true,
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

    let sub = if is_sql { "from-sql" } else { "from-compose" };
    let Some(inp) = input else {
        eprintln!(
            "usage: rulen {sub} <input|-> [-o <out.svg|png|html|rulen>] [--emit-rulen] [--theme <name>] [--title <text>]"
        );
        return 2;
    };

    let src = match read_source(&inp) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };

    let mut diag = match if is_sql {
        parse_sql(&src)
    } else {
        parse_compose(&src)
    } {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{sub} parse error: {e}");
            return 1;
        }
    };

    if let Some(ref t) = title_override {
        diag.title = Some(t.clone());
    }
    if let Some(ref th) = theme_override {
        diag.theme = Some(th.clone());
    }
    if sketch {
        diag.sketch = true;
    }
    if legend {
        diag.legend = true;
    }

    let fmt = if emit_rulen {
        "rulen".to_string()
    } else {
        infer_format(format.as_deref(), output.as_deref())
    };

    if fmt == "rulen" {
        let dsl = to_rulen_dsl(&diag);
        if let Err(e) = emit_text(output.as_deref(), &dsl) {
            eprintln!("{e}");
            return 1;
        }
        return 0;
    }

    let scene = if autofix {
        layout_autofix(&diag, 12).0
    } else {
        layout(&diag, 0)
    };
    let theme_name = theme_override
        .as_deref()
        .or(diag.theme.as_deref())
        .unwrap_or("linear-dark");
    let theme = Theme::by_name(theme_name);

    let res = match fmt.as_str() {
        "png" => {
            let bytes = render_png(&scene, &theme, scale);
            match output.as_deref() {
                None | Some("-") => std::io::stdout()
                    .write_all(&bytes)
                    .map_err(|e| format!("failed writing PNG to stdout: {e}")),
                Some(p) => write_output_bytes(p, &bytes),
            }
        }
        "html" => emit_text(output.as_deref(), &render_html(&scene, &theme)),
        "unicode" => emit_text(output.as_deref(), &render_unicode(&scene)),
        "ascii" => emit_text(output.as_deref(), &render_ascii(&scene)),
        _ => emit_text(output.as_deref(), &render_svg(&scene, &theme)),
    };
    if let Err(e) = res {
        eprintln!("{e}");
        return 1;
    }
    0
}

fn str_array_json(items: &[String]) -> String {
    let inner: Vec<String> = items.iter().map(|s| escape_json_str(s)).collect();
    format!("[{}]", inner.join(","))
}

fn edge_diff_array_json(items: &[EdgeDiffEntry]) -> String {
    let inner: Vec<String> = items
        .iter()
        .map(|e| {
            let lbl = e
                .label
                .as_deref()
                .map(escape_json_str)
                .unwrap_or_else(|| "null".to_string());
            format!(
                r#"{{"from":{},"to":{},"label":{},"changes":{}}}"#,
                escape_json_str(&e.from),
                escape_json_str(&e.to),
                lbl,
                str_array_json(&e.changes)
            )
        })
        .collect();
    format!("[{}]", inner.join(","))
}

fn diff_summary_to_json(
    old_path: &str,
    new_path: &str,
    out_path: Option<&str>,
    s: &DiffSummary,
    eval: &rulen_ast::LayoutEval,
) -> String {
    let mod_nodes: Vec<String> = s
        .nodes_modified
        .iter()
        .map(|m| {
            format!(
                r#"{{"id":{},"changes":{}}}"#,
                escape_json_str(&m.id),
                str_array_json(&m.changes)
            )
        })
        .collect();
    let out_json = out_path
        .map(escape_json_str)
        .unwrap_or_else(|| "null".to_string());
    format!(
        r#"{{"old":{},"new":{},"output":{},"summary":{{"nodes_added":{},"nodes_removed":{},"nodes_modified":{},"nodes_unchanged":{},"edges_added":{},"edges_removed":{},"edges_modified":{},"edges_unchanged":{}}},"nodes":{{"added":{},"removed":{},"modified":[{}],"unchanged":{}}},"edges":{{"added":{},"removed":{},"modified":{},"unchanged":{}}},"layout":{}}}"#,
        escape_json_str(old_path),
        escape_json_str(new_path),
        out_json,
        s.nodes_added.len(),
        s.nodes_removed.len(),
        s.nodes_modified.len(),
        s.nodes_unchanged.len(),
        s.edges_added.len(),
        s.edges_removed.len(),
        s.edges_modified.len(),
        s.edges_unchanged.len(),
        str_array_json(&s.nodes_added),
        str_array_json(&s.nodes_removed),
        mod_nodes.join(","),
        str_array_json(&s.nodes_unchanged),
        edge_diff_array_json(&s.edges_added),
        edge_diff_array_json(&s.edges_removed),
        edge_diff_array_json(&s.edges_modified),
        edge_diff_array_json(&s.edges_unchanged),
        eval_to_json(eval)
    )
}
