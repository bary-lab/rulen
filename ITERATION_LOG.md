# `rulen` Iteration Log

Autonomous engineering log tracking every version from `v0.1.0` through final release. All commits and tags remain strictly local.

---

## v0.1.0 — Competitive Research, Architecture & Core IR/Theme/Icons Foundation
- Completed deep competitive analysis (`COMPETITOR_ANALYSIS.md`) across Graphviz, PlantUML, Mermaid/`mermaid-cli`, D2, ELK, Pikchr, Kroki, Excalidraw, and Rust diagram engines.
- Selected unique project name **`rulen`** and initialized local workspace (`rulen-ast`, `rulen-theme`, `rulen-parse`, `rulen-layout`, `rulen-render`, `rulen-mcp`, `rulen-cli`) with **zero external crate dependencies** (`std`-only pure Rust) to guarantee a strict `<= 950 KB` `release-lite` binary.
- Implemented core AST/IR (`rulen-ast`) supporting 5 diagram kinds (`Arch`/`Flow`, `Sequence`, `State`, `Er`, `Grid`), nested containers, 15 shapes, 25 tech icons, rich edges, ER tables, sequence fragments, and layout evaluation metrics.
- Implemented 5 studio-grade themes (`linear-dark`, `stripe-light`, `blueprint`, `notion`, `nord`) and 25 shared vector tech icons in `rulen-theme`.
