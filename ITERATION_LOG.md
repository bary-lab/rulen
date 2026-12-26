# `rulen` Iteration Log

Autonomous engineering log tracking every version from `v0.1.0` through final release. All commits and tags remain strictly local.

---

## v0.1.0 — Competitive Research, Architecture & Core IR/Theme/Icons Foundation
- Completed deep competitive analysis (`COMPETITOR_ANALYSIS.md`) across Graphviz, PlantUML, Mermaid/`mermaid-cli`, D2, ELK, Pikchr, Kroki, Excalidraw, and Rust diagram engines.
- Selected unique project name **`rulen`** and initialized local workspace (`rulen-ast`, `rulen-theme`, `rulen-parse`, `rulen-layout`, `rulen-render`, `rulen-mcp`, `rulen-cli`) with **zero external crate dependencies** (`std`-only pure Rust) to guarantee a strict `<= 950 KB` `release-lite` binary.
- Implemented core AST/IR (`rulen-ast`) supporting 5 diagram kinds (`Arch`/`Flow`, `Sequence`, `State`, `Er`, `Grid`), nested containers, 15 shapes, 25 tech icons, rich edges, ER tables, sequence fragments, and layout evaluation metrics.
- Implemented 5 studio-grade themes (`linear-dark`, `stripe-light`, `blueprint`, `notion`, `nord`) and 25 shared vector tech icons in `rulen-theme`.

## v0.2.0 — Native `rulen` DSL Parser
- Implemented zero-dependency recursive/line-structured parser in `rulen-parse::native` supporting directives, inline `[key=val]` attributes, arbitrary-depth `group`/`tier` containers, ER `entity` blocks + crow's-foot relations, Sequence `participant`/`actor`/messages/activations/notes/nested fragments (`alt`/`else`/`loop`/`opt`/`par`), and State `[*]` + composite state blocks.

## v0.3.0 — Mermaid Compatibility Parser & Native DSL Formatter
- Added auto-detecting Mermaid parser (`rulen-parse::mermaid`) supporting `flowchart`/`graph`, `sequenceDiagram`, `stateDiagram-v2`, and `erDiagram`, including subgraphs, chained arrows, `&` fan-in/fan-out, inline labels, and CSS tone inference.
- Added `to_rulen_dsl` formatter (`rulen-parse::format`) for lossless Mermaid -> native `rulen` migration.

## v0.4.0–v0.5.0 — Sugiyama Hierarchical Layout, Brandes-Köpf Alignment & Nested Containers
- Implemented calibrated Latin + CJK text measurement, wrapping, and 17-shape node sizing (`rulen-layout::metrics`).
- Implemented complete Sugiyama layered pipeline (`rulen-layout::sugiyama`): Eades-Lin-Smyth FAS cycle removal, rank assignment & span tightening, virtual dummy nodes for multi-rank edges, cluster-aware barycenter + adjacent-transpose crossing minimization, and 4-pass Brandes-Köpf balanced coordinate assignment.
- Implemented arbitrary-depth bottom-up nested container bounding boxes, explicit header clearance, and sibling container collision separation (`rulen-layout::containers`).
