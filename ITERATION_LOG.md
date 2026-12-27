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

## v0.5.0 — Rounded Orthogonal Obstacle-Avoiding Router, Port Sorting & Zero-Occlusion Labels
- Implemented `rulen-layout::routing`:
  - Sorted non-crossing port distribution along card/shape perimeters with exact boundary attachment for diamonds, circles, hexagons, cylinders, and cards.
  - Orthogonal trunk channel nudging so parallel/multi-edges never collapse onto one line, clean outer side-lanes for cyclic back-edges, and rounded ear-loops for self-loops.
  - Multi-pass obstacle avoidance detouring around any non-endpoint node bounding boxes.
  - Zero-occlusion edge label placement scoring segment midpoints, perpendicular offsets, and spiral fallback against all nodes, container headers, arrowheads, and sibling labels.

## v0.6.0 — Dedicated Sequence Diagram Layout Engine
- Implemented `rulen-layout::sequence` with dynamic label-aware inter-lifeline spacing, stacked re-entrant activation bars, self-call orthogonal loops, arbitrary-depth nested combined fragments (`alt`/`else`/`opt`/`loop`/`par`/`critical`/`break`), notes, and mirrored footer cards.

## v0.7.0 — Architecture Grid/Tiered Layout & ER/State Layout Tuning
- Implemented `rulen-layout::grid` aligning multi-tier system architecture layers to uniform editorial width with equalized card heights, grid column spans, and clean inter-tier orthogonal routing channels.
- Tuned spacing profiles for ER entity tables and State machine diagrams.

## v0.8.0 — Studio-Grade Vector SVG Renderer
- Implemented `rulen-render::svg` supporting all 5 themes (`linear-dark`, `stripe-light`, `blueprint`, `notion`, `nord`), ambient shadows, vertical surface gradients, dot/blueprint/paper canvas grids, 17 node shapes, ER entity tables with `PK`/`FK`/`UK` badges, 25 crisp vector tech icons, rounded Bezier orthogonal fillets, crow's-foot cardinality markers, sequence lifelines/activations/fragments/notes, and floating pill edge labels.

## v0.9.0 — Pure-Rust DEFLATE/PNG Encoder & TrueType (`ttf`/`ttc`) Analytical Outline Rasterizer
- Implemented zero-dependency pure-Rust PNG encoder (`rulen-render::png_codec`) with PNG Sub-filter, CRC32, Adler32, and LZ77 + Fixed-Huffman DEFLATE compression.
- Implemented zero-dependency pure-Rust TrueType (`ttf`/`ttc` `glyf`+`loca`+`cmap`+`hmtx`) parser and 4× analytical scanline coverage rasterizer (`rulen-render::ttf`) supporting Latin Regular/Bold, Monospace, and CJK system fonts with global glyph caching plus a built-in geometric vector stroke fallback.

## v0.10.0 — Pure-Rust Anti-Aliased HD PNG Rasterizer
- Implemented zero-dependency pure-Rust 2D software rasterizer (`rulen-render::png`) achieving 1:1 visual parity with SVG: analytical SDF rounded rectangles & soft ambient drop shadows, vertical surface gradients, dashed container outlines, Bezier-filleted orthogonal paths, arrowheads & crow's-foot markers, 25 vector tech icons, ER entity tables, sequence fragments, and crisp TrueType Latin+CJK typography at configurable HD scale (default 2×).

## v0.11.0 — Terminal Unicode & ASCII Renderer
- Implemented `rulen-render::terminal` rendering laid-out graphs, nested containers, ER tables, and sequence diagrams to clean Unicode box-drawing (`╭─╮│╰─╯▶▼`) and 7-bit ASCII (`+-|+>v`) strings with junction merging.

## v0.12.0 — Quantitative Layout Quality Evaluator & Multi-Seed `--autofix` Optimizer
- Implemented `rulen-layout::eval` computing exact geometric edge crossings, node overlaps, label-node/header/label overlaps, edge-through-node penetrations, bend count, total/average edge length, aspect ratio, and composite 0–100 score.
- Implemented `layout_autofix(diagram, seeds)` evaluating candidate layout seeds and selecting the highest-scoring layout deterministically.

## v0.13.0 — Slim AI-Native MCP Stdio Server (`< 1,000` Tokens) & Full Zero-Dependency CLI
- Implemented zero-dependency JSON parser/serializer (`rulen-mcp::json`) and MCP stdio JSON-RPC 2.0 server (`rulen-mcp`) supporting both newline-delimited JSON and `Content-Length` framing.
- Verified MCP `tools/list` schema is strictly `< 1,000` tokens (~380 tokens for 4 tools: `render_diagram`, `eval_layout`, `convert_mermaid`, `list_capabilities`).
- Implemented complete `rulen` CLI (`render`, `eval --autofix`, `convert`, `bench`, `mcp`, `themes`, `icons`).

## v0.14.0 — Chaos Topology Test Suite & Sub-1MB Verification
- Added `crates/rulen-cli/tests/chaos.rs` stress-testing triple self-loops, 5× parallel multi-edges, dense cyclic K5 tournaments, 6-level deep nested containers (verifying strict parent-encloses-child invariants), ultra-long bilingual CJK+English labels, empty/single/disconnected graphs, Mermaid round-trip conversion, and all 5 themes across SVG/PNG/Unicode/ASCII.
- Verified `release-lite` binary size: **637 KB (652,464 bytes)** — well below the 950 KB ceiling!

## v1.0.0 — First Full Release Milestone & 6 Real-World Engineering Diagrams Pixel Audit
- Authored 6 complex engineering diagrams in `examples/`:
  1. `01_cloud_microservices.rulen` (Linear Dark, nested VPC/EKS/Data clusters)
  2. `02_multi_agent_mcp_sequence.rulen` (Stripe Light, 6 lifelines, nested `loop`/`par`/`alt`)
  3. `03_gpu_raytracing_pipeline.rulen` (Blueprint, LR RT pipeline with ReSTIR feedback loop)
  4. `04_ecommerce_er.rulen` (Notion Editorial, 8 relational tables, crow's-foot ER)
  5. `05_raft_consensus_fsm.rulen` (Nord, Raft consensus FSM with PreVote & self-loops)
  6. `06_layered_system_architecture.rulen` (Linear Dark, 5-tier AI platform architecture grid)
- Benchmarked 100 SVG renders in **97.08 ms (0.971 ms/diagram)**; `release-lite` binary **637 KB**.
- Pixel-inspected all 6 rendered 2× HD PNGs via `read_file` and catalogued concrete polish targets for v1.1–v1.6:
  - Obstacle-avoidance corridor oscillation on multi-tier Grid skip-edges (`06`).
  - FAS cycle-removal root priority for State initial `[*]` entry nodes (`05`).
  - Sequence activation bar overlapping fragment header labels + `PAR` `and` divider keyword (`02`).
  - Container header & badge clearance vs incoming wires and edge labels (`01`, `03`, `06`).
  - Cylinder micro-badge vertical offset below top ellipse rim (`01`).

## v1.1.0 — Visual Craft Sprint 1: Oscillation-Free Corridor Router & Grid Luxury Corridors
- Replaced naive single-box detouring in `rulen-layout::routing::avoid_obstacles` with merged-interval guaranteed-clear corridor routing, completely eliminating multi-tier detour oscillation on skip-edges (`06_layered_system_architecture` & `01_cloud_microservices`).
- Protected container top-right badge pills in `place_edge_labels` (fixing `"Env Radiance"` vs `"BVH-8"` collision in `03_gpu_raytracing_pipeline`).
- Increased Architecture Grid inter-card gap (`34px`) and inter-tier corridor height (`60px`) for crisp multi-wire routing lanes.

## v1.2.0 — Visual Craft Sprint 2: Clean Skip-Tier Corridor Bus Router & Initial-State FAS Root Pinning
- Added obstacle-aware Manhattan corridor-bus routing in `rulen-layout::routing::route_orthogonal_forward` for multi-rank / skip-tier edges: detects intermediate node bands upfront and routes along a single guaranteed-clear inter-card corridor between clean exit/entry rails.
- Added Initial (`[*]`) entry-root pinning in `rulen-layout::sugiyama::remove_cycles` so cyclic state machines (like Raft consensus) flow naturally left-to-right from `[*] -> Follower -> PreVote -> Candidate -> Leader`.

## v1.3.0 — Visual Craft Sprint 3: Foreground Frosted Headers, Sequence Fragment Pills, Cylinder Badges & 100/100 ER Routing
- Split container rendering into background frame + foreground frosted header pill (drawn above edge wires in both SVG and PNG) so crossing arrows never cut across container titles.
- Split sequence fragment rendering into background dashed frame + foreground corner tabs & frosted branch label pills (drawn above activation bars!), and fixed `PAR` fragment divider keyword (`and [...]` instead of `else [...]`).
- Offset cylinder node micro-badges cleanly below the top ellipse rim (`01_cloud_microservices`).
- Added obstacle-free 3-segment fast-path check in `route_orthogonal_forward` restoring `04_ecommerce_er` to **100.0/100 (0 crossings)** and increased ER table header breathing room (`50px`).

## v1.4.0 — Visual Craft Sprint 4: Planar Rainbow Back-Edge Nesting & Monotonic Corridor Bus Rails
- Implemented span-sorted concentric rainbow back-edge nesting in `rulen-layout::routing`: shorter back-edge arcs claim inner lanes and inner target ports while longer arcs claim outer lanes and outer ports, eliminating back-edge self-crossings in cyclic FSMs (`05_raft_consensus_fsm`).
- Added direction-ordered corridor track & rail staggering for skip-tier edges so opposing cross-tier buses avoid double crossings (`06_layered_system_architecture`).

## v1.5.0 — Visual Craft Sprint 5: Specular Card Sheen, Blueprint Registration Ticks, Bus Crossing Optimization & 5-Theme Gallery
- Added subtle 1px top specular highlight sheen on dark theme cards (`linear-dark`, `nord`, `blueprint`) in both SVG and PNG for authentic Linear/macOS depth.
- Added architectural corner registration ticks on `Blueprint` canvas framing.
- Reversed opposing skip-tier exit-rail staggering to eliminate double crossings on `06_layered_system_architecture`.
- Added `examples/07_mermaid_compat.mmd` demonstrating zero-migration Mermaid compatibility and rendered full 5-theme visual gallery.

## v1.6.0 — Visual Craft Sprint 6: Exact Queue/Cylinder Perimeter Attachment & Label-Aware Rank Spacing
- Implemented exact slanted-edge port geometry for `NodeShape::Queue` (parallelogram) and curved-rim ellipse port attachment for `NodeShape::Cylinder` in `rulen-layout::routing::shape_port_point` so arrowheads kiss the exact slanted/curved perimeter flush.
- Added label-aware inter-rank gap expansion in `rulen-layout::sugiyama` so horizontal LR edge labels (e.g., `"HTTPS TLS 1.3"`, `"TraceRayEXT"`) fit cleanly centered on their own wires without vertical displacement.

## v1.7.0 — Visual Craft Sprint 7: Bitmask-Resolved Unicode/ASCII Terminal Renderer
- Rebuilt `rulen-render::terminal` with 4-bit directional wire junction masks (`╭╮╰╯├┤┬┴┼`), protected node box bounds (preventing edge labels or wires from overwriting card borders), and crisp external arrowheads (`▶◀▲▼`).

## v1.8.0 — Pure-Rust PNG Rasterizer & DEFLATE Hot-Loop Acceleration
- Added zero-sqrt interior scanline fast paths for rounded rectangles & containers and card-occluded shadow interior skipping in `rulen-render::png`.
- Replaced bit-by-bit CRC32 with compact 16-entry nibble LUT and skipped redundant hash updates on flat Sub-filtered RLE spans in `rulen-render::png_codec`.

## v1.9.0 — Fast Zero-Run DEFLATE Shortcut & Fast Dot-Grid Rasterizer
- Added direct distance-1 and distance-4 RLE fast path before hash-table lookups in `rulen-render::png_codec`, slashing PNG compression time on flat canvases.
- Added integer-grid `draw_dot_grid_fast` in `rulen-render::png` eliminating thousands of per-dot `sqrt` calls on large diagrams.

## v2.0.0 — Real-Hardware Benchmarks (`rulen` vs Graphviz `dot` vs Mermaid-CLI), Visual Comparison Board & Report
- Executed reproducible local benchmarks (`bench/run_bench.py`) comparing `rulen` (`653 KB`, 0 deps) against Graphviz `dot 16.1.2` (`~157 MB` C libs) and `@mermaid-js/mermaid-cli 12.2.0` (`941.5 MB` with Puppeteer+Chromium).
- Verified **`118×` faster** than `dot` and **`1,346×` faster** than `mmdc` on 100-diagram SVG batch (`49.12 ms` = `0.491 ms/diagram`), **`1,475×` smaller** than `mmdc`, and faster cold PNG export (`71.7 ms`) than Graphviz C/Cairo (`81.9 ms`) with zero external dependencies.
- Composed and pixel-verified `renders/comparison_board.png` and `renders/flagship_gallery.png`, and published full results in `BENCHMARK_REPORT.md`.

## v2.1.0 — Bilingual Documentation (`README.md` & `README_ZH.md`)
- Authored polished English (`README.md`) and Chinese (`README_ZH.md`) documentation featuring the head-to-head comparison board, 6-diagram flagship gallery, real-hardware benchmark tables, CLI quickstart, native DSL guide, Mermaid compatibility, MCP integration snippet, and zero-dependency workspace architecture.

## v2.2.0 — Final E2E Live CLI/MCP Verification, Strict Sub-950KB Audit & Release Lock
- Added `crates/rulen-cli/tests/e2e_cli_mcp.rs` verifying live binary execution across all 7 example diagrams (`0` node overlaps, `0` label overlaps, `0` edge-through-node hits), real stdin/stdout JSON-RPC pipe against `rulen mcp` (`< 1,000` schema tokens), and streaming stdin renders across SVG/Unicode/ASCII.
- Final audit passed: 0 compiler warnings, 0 clippy warnings, all 20 workspace/chaos/E2E tests passing, `release-lite` binary **653 KB (`669,136 bytes`, `<= 950 KB`)**, 0 external dynamic libraries (`otool -L` links only `/usr/lib/libSystem.B.dylib`), 27 local version tags (`v0.1.0`..`v2.2.0`), strictly local repository (0 remotes).

## v2.3.0 — Exact Grid Tier Crossing Solver & Hierarchical Sugiyama Cluster Compaction
- Added exact intra-tier permutation coordinate descent (Heap's algorithm for tiers `<= 6` cards + adjacent-swap for wider tiers) in `rulen-layout::grid::optimize_tier_orders`, slashing `06_layered_system_architecture` from **7 crossings (`65.8/100`) to 1 crossing (`94.1/100`, -18% wire length)**!
- Upgraded `rulen-layout::sugiyama` with true hierarchical prefix-barycenter cluster ordering, intra-cluster horizontal gap compaction (`compact_cluster_gaps`), and stale dummy-waypoint invalidation after container separation.

## v2.4.0 — Corner-Extreme Self-Loops, Container-Border Repulsion & Circuit-Grade Wire Crossing Halos
- Assigned corner-extreme port ordering for self-loops (`Right` topmost -> `Top` rightmost) and expanded rainbow back-edge lane separation (`26px` per concentric tier), bringing `05_raft_consensus_fsm` to **0 crossings (`93.8/100`)**!
- Implemented `repel_from_group_borders` and shortest-Manhattan container-aware corridor selection (`pick_best_corridor`), slashing `01_cloud_microservices` from **4 crossings (`79.6`) down to 2 crossings (`89.5/100`)** while eliminating wires riding on dashed container borders.
- Added exact surface-matched **circuit-schematic overpass halos** at any remaining genuine wire intersections in both SVG (`svg.rs`) and pure-Rust PNG (`png.rs`).

## v2.5.0 — Column-Level ER PK/FK Precision Ports & Branch-Smart Zero-Ambiguity Labels
- Added automatic monotonic **column-level ER port attachment** (`match_er_field_row`) snapping crow's-foot connectors directly onto matching `PK` and `FK` table rows (e.g. `orders.id` -> `payments.order_id`, `shipments.order_id`, `order_items.order_id`, `skus.id` -> `order_items.sku_id`) while preserving zero crossings!
- Fixed `place_edge_labels` segment ranking (`sorted_rank` vs raw index) and added cross-edge wire collision + container-border straddle penalties, centering Raft rainbow back-edge labels along their top arches (`05`) and eliminating `BVH Intersection` branch label ambiguity (`03`).
- Pixel-verified all 5 updated flagship HD PNGs (`01`, `03`, `04`, `05`, `06`) via `read_file`.

## v2.6.0 — Sequence Diagram Studio Polish (`autonumber`, Phase Dividers, Dog-Ear Notes, Activation-Clear Pills)
- Added `autonumber: true` (native DSL + Mermaid `autonumber`) rendering crisp circular step number badges (`1`, `2`, ...) inside sequence message pills in both SVG and pure-Rust PNG.
- Added horizontal sequence phase dividers (`== Phase ==`), folded-corner dog-ear note callouts, matching footer participant icons + bottom accent caps, and full-span lifeline-avoiding fragment header/branch pill positioning (`label_x`/`divider_label_x`).
- Increased vertical card/pill breathing room for wrapped 2-line subtitles and multi-line edge labels (`metrics.rs`).

## v2.7.0 — Hand-Drawn `--sketch` Mode, `vercel-mono` 6th Theme, 36 Tech Icons & FAS Style Priority
- Added deterministic Excalidraw-meets-Linear **whiteboard `--sketch` mode** (`sketch: true` / `--sketch`) with smooth hand-drawn rounded corners, double-stroke organic ink borders, and subtly bowed connectors across both SVG and pure-Rust PNG (`rulen-render::sketch`).
- Added 6th signature theme **`vercel-mono`** (obsidian Geist monochrome) and expanded built-in 24×24 vector tech icons from 25 to **36** (`tensor`, `memory`, `balancer`, `firewall`, `pipeline`, `terminal`, `branch`, `clock`, `key`, `mesh`, `layers`).
- Added solid-over-dashed edge style weighting in `sugiyama::remove_cycles` FAS so cyclic streaming architectures naturally keep solid requests forward and dashed response streams as top return arcs.
- Fixed sequence fragment header clamping so long `LOOP` headers align cleanly next to activation bars without overflowing right; added flagship examples `08_llm_inference_cluster.rulen` (`93.4/100`, 0 crossings) and `09_whiteboard_sketch_demo.rulen` (`100.0/100`, 0 crossings).

## v2.8.0 — Demand-Paged TrueType Engine, Format-0 Pair Kerning & Zero-Sqrt Line Fast Path
- Rebuilt `rulen-render::ttf::TtfFace` to demand-page compact sfnt metadata tables upfront and load individual ~150-byte glyph slices on demand, with per-face `OnceLock` lazy initialization (CJK font isn't even opened on Latin diagrams!).
- Slashed cold CLI PNG launch time from **`71.71 ms` down to `37.94 ms`** on CJK+Latin 12-service microservices (`2.15×` faster than Graphviz C/Cairo!) and **`17.32 ms`** on Latin diagrams!
- Added Windows & Apple TrueType Format-0 `kern` pair kerning and zero-`sqrt` axis-aligned fast paths in `Canvas::draw_line` (`png.rs`).
- Verified `release-lite` binary size: **`686 KB` (`702,480 bytes`, well below `950 KB`)**.

## v2.9.0 — Standalone Interactive HTML5 Viewer (`--format html`), Live `rulen watch` & Mermaid `style` Colors
- Added zero-dependency self-contained HTML5 viewer (`rulen-render::html`, `--format html` / `.html` auto-detect, also exposed in MCP `render_diagram`) featuring smooth pan/zoom, live node search (`/`), click-to-inspect metadata & connection drawer, and one-click SVG download.
- Added zero-dependency live hot-reload `rulen watch <input> -o <output>` printing real-time render latency and layout quality score on every save.
- Upgraded Mermaid flowchart parser to preserve custom `style <node> fill:#...,stroke:#...` hex colors and tones.

## v3.0.0 — Multi-Profile Autofix Expansion, 100-Graph Chaos Property Fuzzer & 60-Node Enterprise Stress Suite
- Expanded `SugiyamaConfig::for_seed` to 6 distinct spacing/cluster-cohesion profiles for richer multi-seed `eval --autofix` convergence.
- Added a **100-graph deterministic property-based topology fuzzer** (`chaos_100_random_topologies_property_fuzzer`) covering random cyclic/DAG/nested/bilingual/sketch topologies verifying 0 panics, 0 NaNs, 0 node overlaps, and valid SVG/ASCII across all 100 graphs.
- Added 60-node 6-tier enterprise mesh stress test, Mermaid hex `style` + `--sketch` E2E test, and expanded live binary E2E checks across all 9 flagship diagrams (`01`..`09`) + HTML/SVG/Unicode/ASCII streaming (23/23 workspace tests passing).

## v3.1.0 — Re-Benchmarked v3.x Hardware Suite, 9-Diagram Flagship Gallery & Bilingual Docs Lock
- Re-ran full local hardware benchmarks (`bench/run_bench.py`) against Graphviz `dot 16.1.2` and Mermaid-CLI `12.2.0`:
  - `release-lite` binary: **`702 KB` (`719,072 bytes`, `<= 950 KB`)**, 0 external crates, `otool -L` links only `/usr/lib/libSystem.B.dylib`.
  - Cold CLI SVG: **`3.20 ms`** (`17.1×` faster than `dot`, `154×` faster than `mmdc`).
  - Cold CLI PNG: **`35.99 ms`** CJK+Latin / **`17.32 ms`** Latin-only (**`2.15×` faster than Graphviz C/Cairo**, **`15.1×` faster than Mermaid Chromium**).
  - Batch 100 SVGs (in-process): **`47.38 ms`** (`0.474 ms/diagram` — **`132.9×` faster than `dot`**, **`1,118×` faster than `mmdc`**).
  - Average `--autofix` layout score across all 9 diagrams: **`95.1 / 100`** (7 of 9 diagrams at **0 crossings**; **0 overlaps** and **0 edge-through-node hits** across all 9).
- Regenerated and pixel-verified `renders/comparison_board.png` and 9-panel `renders/flagship_gallery.png` via `read_file`, updated `BENCHMARK_REPORT.md`, `README.md`, and `README_ZH.md`, and locked strictly local repository (36 local version tags `v0.1.0`..`v3.1.0`, 0 remotes).

## v3.2.0 — AI-Native Multimodal MCP (`image/png`), Fence Stripping, Self-Healing Diagnostics & `rulen guide`
- Added pure-Rust zero-dependency Base64 encoder in `rulen-mcp` so `render_diagram(format="png")` returns BOTH structured JSON metrics AND a native MCP multimodal `{"type":"image","data":"<base64>","mimeType":"image/png"}` block for Vision-capable coding agents!
- Added automatic Markdown code-fence (` ```mermaid `, ` ```rulen `, ` ```dot `, ` ```json `) & UTF-8 BOM stripping plus contextual self-healing `ParseError` messages (`snippet` + actionable `hint`) in `rulen-parse`.
- Added ~250-token `SYNTAX_GUIDE` exposed via MCP `prompts/list` + `prompts/get`, `list_capabilities` (now listing `html`, `sketch`, `legend`, `multimodal_png`), and `rulen guide` CLI, plus raw PNG stdout streaming (`-o -`).

## v3.3.0 — Zero-Dependency Structured JSON Graph IR Input (`json_input`)
- Implemented zero-dependency recursive-descent JSON parser & `Diagram` mapper (`rulen-parse::json_input`) auto-detected in `rulen_parse::parse()`, allowing LLMs with Structured Output mode to emit 100% syntax-error-free JSON graph objects (nodes, nested groups, ER fields, sequence participants/messages, edges, themes, sketch) and convert seamlessly via `rulen convert`.
- Added `examples/11_json_graph_agent.json` showcasing the AI Structured JSON -> Multimodal Vision MCP feedback loop.

## v3.4.0 — Native Graphviz DOT (`digraph`/`graph`) Drop-In Compatibility Parser
- Implemented zero-dependency Graphviz DOT lexer & recursive parser (`rulen-parse::dot`) auto-detected in `rulen_parse::parse()`, supporting `digraph`/`graph`, `rankdir`, arbitrary-depth `subgraph cluster_*`, node shapes (`cylinder`, `diamond`, `parallelogram`, `ellipse`, `hexagon`, `note`), chained edges, dashed/dotted/bold styles, `\n` title+subtitle splitting, and automatic icon/tone enrichment.
- Verified direct zero-rewrite rendering of `bench/microservices.dot` via `rulen render bench/microservices.dot --autofix`.

## v3.5.0 — Mermaid `classDiagram` Compatibility & Studio UML Class Cards
- Added full Mermaid `classDiagram` parser in `rulen-parse::mermaid::parse_mermaid_class` supporting `namespace` containers, stereotypes (`<<interface>>`, `<<abstract>>`, `<<service>>`, `<<enum>>`), fields/methods, and UML arrows (`<|--`, `..|>`, `*--`, `o--`, `-->`, `..>`).
- Added `examples/10_uml_class_architecture.mmd` showcasing native UML class diagram rendering.

## v3.6.0 — Auto-Legend Frosted Glass Bar (`legend: auto` / `--legend`)
- Added `legend: auto` / `legend: true` (native DSL, JSON IR, `--legend` CLI flag, and MCP `render_diagram`) automatically summarizing active edge styles (Sync/Async/Telemetry/Critical) and semantic node tones in a crisp centered frosted glass bottom legend pill across both SVG and pure-Rust PNG.

## v3.7.0 — Crossing-Aware Corridor & Horizontal-Rail Orthogonal Router (`93.2–100.0` Across All Diagrams!)
- Upgraded `rulen-layout::routing::route_orthogonal_forward` to score every candidate skip-tier corridor `(cx, exit_y, enter_y)` and every adjacent-rank trunk offset against previously routed edges (`count_polyline_crossings`).
- Slashed `01_cloud_microservices` to **`93.9/100` (1 crossing)**, `06_layered_system_architecture` to **`94.0/100` (1 crossing)**, `bench/microservices.dot` to **`94.9/100` (1 crossing)**, and `03_gpu_raytracing_pipeline` to **`93.2/100` (0 crossings)** — lifting ALL 12 diagrams into the **`93.2–100.0` Tier (avg `96.4/100`)**!

## v3.8.0 — Zero-Dependency `rulen-wasm` Browser/Edge Crate & Expanded Live E2E Suite
- Added zero-dependency `crates/rulen-wasm` (`cdylib` + `rlib` C-ABI linear-memory exports + 45-line ESM wrapper `rulen.mjs`) for browser/edge/Obsidian/VS Code integration with zero `wasm-bindgen` bloat.
- Expanded live CLI/MCP E2E tests across all 12 complex inputs (`01`..`11` + `bench/microservices.dot`), multimodal Base64 PNG MCP responses, `prompts/get` syntax guide, fenced DOT input, `rulen guide`, and raw stdout PNG streaming (`-o -`).

## v4.0.0 — Final Re-Benchmark, 12-Panel Flagship Gallery, Bilingual Docs & Strict Sub-1MB Release Lock
- Bumped workspace to `v4.0.0` and re-ran full local hardware benchmarks (`bench/run_bench.py`) against Graphviz `dot 16.1.2` and Mermaid-CLI `12.2.0`:
  - `release-lite` binary: **`735 KB` (`752,336 bytes`, `215 KB` below the `950 KB` ceiling)**, **0 external crates**, `otool -L` links ONLY `/usr/lib/libSystem.B.dylib`.
  - Cold CLI SVG: **`3.76 ms`** (`15.6×` faster than `dot`, `152.2×` faster than `mmdc`).
  - Cold CLI PNG: **`37.20 ms`** CJK+Latin / **`17.20 ms`** Latin-only (**`2.19×` faster than Graphviz C/Cairo**, **`15.9×` faster than Mermaid Chromium**).
  - Batch 100 SVGs (in-process): **`51.03 ms`** wall (`48.13 ms` internal = **`0.481 ms/diagram`** — **`120.4×` faster than `dot`**, **`1,091×` faster than `mmdc`**).
  - 12-diagram `--autofix` average score: **`96.4 / 100`** (all 12 in `93.2–100.0`, **9 of 12 at 0 crossings**, **0 node overlaps / 0 label overlaps / 0 edge-through-node hits** across all 12!).
- Composed and pixel-verified `renders/comparison_board.png` and 3×4 12-panel `renders/flagship_gallery.png` via `read_file` covering all 4 input dialects (`.rulen`, Mermaid `flowchart`+`classDiagram`, Graphviz `.dot`, JSON IR), all 6 themes, `--sketch`, and `--legend`.
- Updated `BENCHMARK_REPORT.md`, `README.md`, and `README_ZH.md`, verified all workspace tests + clippy `-D warnings` clean, and locked strictly local repository (44 local version tags `v0.1.0`..`v4.0.0`, 0 remotes).

## v4.1.0 — Cross-Platform Linux/Windows Hardening, Adversarial Chaos/200-Node Stress Suite & 3-OS CI/Release Automation
- **Cross-Platform Linux & Windows Hardening**:
  - Refactored `rulen-render::ttf` with clean OS-scoped font discovery (`macos` System Fonts, `windows` `%WINDIR%\Fonts` with Segoe UI/Arial/Consolas/YaHei/SimSun, and Linux/BSD DejaVu/Liberation/Noto/FreeSans/Ubuntu/WQY paths) with zero dead-code/unused-import warnings on all 3 OSes.
  - Added `FontStack::empty()` (fontless container mode), `FontStack::without_cjk()` (Linux DejaVu/Liberation-only mode), and `render_png_with_fonts`, unified `fallback_advance` alignment across TrueType & fallback stroke rendering, added missing `'Q'` and punctuation glyphs to `fallback_stroke_glyph`, and added TTC `num_fonts == 0` and non-finite `px_size` guards.
  - Normalized CRLF (`\r\n`) input in `rulen-parse::preprocess_input`, added OS-native path joining and `std::env::temp_dir()` E2E coverage in `rulen-cli`, parent-directory creation + case-insensitive `Content-Length` + 64 MiB cap in `rulen-mcp`, and JS control-char escaping in `rulen-render::html`.
- **Parser Security, Cycle-Safety & Large-Graph Layout Performance**:
  - Fixed UTF-8 multi-byte slicing panics in `rulen-parse::mermaid::find_mmd_edge` (bare CJK/emoji Mermaid node IDs) and `rulen-parse::dot` (escaped multi-byte UTF-8 inside quoted DOT labels).
  - Added recursion depth caps in JSON IR (`128`), MCP JSON (`128`), Graphviz DOT (`64`), and `to_rulen_dsl` (`64`), strict non-finite JSON number & trailing-token rejection, unique group ID enforcement across all parsers, and cycle-breaking group hierarchy sanitization across `json_input` and `rulen-layout::containers`.
  - Added emoji wide-character measurement in `rulen-layout::metrics`, O(V*(V+E)) adjacency FAS + precomputed layer position maps in `rulen-layout::sugiyama`, branch-and-bound pruning in `rulen-layout::routing::place_edge_labels`, and edge-level AABB fast rejection in `eval` and `svg::find_edge_crossing_halos`.
- **Expanded Adversarial Chaos & Scale Stress Suite (`39` workspace tests total)**:
  - Added `crates/rulen-cli/tests/adversarial_stress.rs` covering malformed Mermaid across all 5 dialects (`flowchart`/`sequence`/`state`/`er`/`classDiagram`), broken Graphviz `.dot`, invalid/cyclic JSON IR (cyclic group parents + cyclic edges + 200-deep nesting), 10-level nested subgraphs across all 4 dialects, CJK + emoji rendering across system/Latin-only/fontless stacks, MCP JSON-RPC hardening, and a **200-node (~490-edge) 10-tier dense graph stress test** passing with 0 overlaps and valid SVG/PNG in `< 2s` even in unoptimized debug builds.
- **3-OS GitHub Actions CI & Automated Prebuilt Binary Releases**:
  - Added `.github/workflows/ci.yml` (`ubuntu-latest` with `fonts-dejavu-core`, `macos-latest`, `windows-latest`: clippy `-D warnings`, `RUSTFLAGS="-D warnings" cargo test --workspace`, and `release-lite` smoke test) and `.github/workflows/release.yml` (prebuilt `macos-arm64`, `linux-x86_64`, `windows-x86_64` archives + `SHA256SUMS.txt` published via `softprops/action-gh-release@v2`).
- **Sub-1MB Release Verification (`v4.1.0`)**:
  - `target/release-lite/rulen`: **`751 KB` (`768,928 bytes`)**, `0` external crates, links only `/usr/lib/libSystem.B.dylib`.
  - Updated `README.md` & `README_ZH.md` with GitHub CI/Release badges and prebuilt binary install instructions.

## v4.2.0 — Real-World GitHub Mermaid Compatibility (`classDef`/`style`/`linkStyle`/`%%{init}%%`), `timeline`/`gantt` Roadmap Dialect & ER Orthogonal Obstacle Clearance
- **Full Real-World GitHub Mermaid CSS Styling & Init Directives**:
  - Added single- and multi-line `%%{init: {'theme': '...', 'look': 'handDrawn'}}%%` directive extraction in `rulen-parse::mermaid` (mapping Mermaid themes `dark`/`default`/`neutral`/`forest` and native `rulen` themes, plus `look: 'handDrawn'` -> sketch mode).
  - Implemented CSS property parsing (`fill`, `stroke`, `color`, `stroke-width`, `stroke-dasharray`) with `#RGB`/`#RRGGBB`/`#RRGGBBAA`/`rgb()`/`rgba()`/named CSS color parsing (`rulen-theme::Color::parse_css`) and automatic ITU-R BT.601 luminance contrast (`Color::luminance`).
  - Supported `classDef <names> ...`, `class A,B <cls>`, inline `A[Label]:::cls` (multi-class safe), per-node `style A ...` (CSS specificity override after `classDef`), and `linkStyle default` / `linkStyle 0,2 ...` across `rulen-ast`, `rulen-layout`, and all renderers (SVG, pure-Rust HD PNG, interactive HTML5) — including custom cylinder top-cap tinting and dashed diamond/card outlines.
- **5th Mermaid Dialect: `timeline` & `gantt` Roadmap Diagrams**:
  - Added `DiagramKind::Timeline` and `DiagramKind::Gantt` AST/layout models plus zero-dependency Gregorian calendar math (`civil_to_days`/`days_to_civil`) in `rulen-parse::mermaid`, dedicated studio roadmap layout engine (`crates/rulen-layout/src/roadmap.rs`), and full rendering in SVG, pure-Rust HD PNG, interactive HTML5 inspector, and Unicode/ASCII terminal output.
  - Supports `timeline` titles, sections, periods, and multi-event cards along a glowing chronological spine, as well as `gantt` titles, sections, `done`/`active`/`crit`/`milestone` statuses, calendar dates, durations (`d`/`w`/`M`/`h`), and `after` dependency connectors.
- **Visual Defect Fix: ER Orthogonal Obstacle Clearance & Strict Collision Evaluation**:
  - Fixed ER table fallback ports in `rulen-layout::routing` so connectors never land inside entity table headers, widened ER table obstacle margins to `12.0px`, guarded sibling-table channel clamping against wider cards, added heavy obstacle-clip penalties (`+50,000`) to candidate corridor/channel scoring, and upgraded `avoid_obstacles` with 3-pass interior trunk shifting.
  - Tightened `rulen-layout::eval` edge-node collision checks to strict `0.0px` inset (`n.rect`) and added 3-iteration sibling group / outside-node separation stabilization in `rulen-layout::sugiyama`.
  - Verified visually on `renders/latest/04_ecommerce_er.png` (`99.3/100`, 0 crossings, zero clipping across `addresses` or any table border) and `renders/latest/01_cloud_microservices.png` (jumped from `93.9` / 1 crossing to **`98.0/100`, 0 crossings**!).
- **New Flagship Examples, 15-Panel Gallery & Expanded Test Coverage (`45` workspace tests)**:
  - Added `examples/12_mermaid_github_styled.mmd` (`100.0/100`), `examples/13_product_roadmap_gantt.mmd` (`100.0/100`), and `examples/14_architecture_timeline.mmd` (`100.0/100`); regenerated `renders/latest/` and 3×5 15-panel `renders/flagship_gallery.png` (**avg `97.4 / 100`**, **13 of 15 at 0 crossings**, 0 overlaps, 0 edge-node hits).
  - Added 6 new unit & integration tests across `rulen-theme`, `rulen-parse`, `rulen-layout`, and `rulen-cli` (incl. cross-platform fontless/Latin-only PNG tests for `classDef`/`timeline`/`gantt` and geometric ER obstacle-clearance assertions).
- **Sub-1MB Zero-Dependency Release Verification (`v4.2.0`)**:
  - `target/release-lite/rulen`: **`800 KB` (`818,736 bytes`, `150 KB` under `950 KB` ceiling)**, `0` external crates, `otool -L` links ONLY `/usr/lib/libSystem.B.dylib`.
  - `cargo clippy --workspace --all-targets -- -D warnings` and `RUSTFLAGS="-D warnings" cargo test --workspace --quiet` (`45` tests) pass with 0 warnings.

## v4.3.0 — Zero-Dep Browser Live Studio (`rulen serve`), Markdown Auto-Extractor (`rulen extract`), 6th Mermaid Dialect (`mindmap`) & 16-Panel Gallery
- **Zero-Dep Interactive Browser Live Studio (`rulen serve [file] [--port 4172]`)**:
  - Built pure-`std` `TcpListener` split-pane browser IDE (`crates/rulen-cli/src/serve.rs`) with live `.rulen`/Mermaid/DOT/JSON auto-dialect detection (`rulen_parse::detect_dialect`), instant sub-2ms SVG preview via `POST /api/render`, live 6-theme switcher + `--sketch`/`--autofix`/`--legend` toggles, live quantitative layout score pill (`score/100 · crossings · overlaps · ms`), file-change mtime hot reload (`GET /api/file?mtime=...`), and 1-click SVG / HD PNG / HTML5 download (`POST /api/export`).
- **Real-World GitHub Markdown Auto-Extractor (`rulen extract <file.md> --out <dir>`)**:
  - Built Markdown fenced diagram batch compiler (`crates/rulen-cli/src/extract.rs`) scanning `mermaid`/`mmd`, `dot`/`graphviz`, and `rulen`/`rl` blocks (ignoring non-diagram code blocks), emitting numbered/slugged `.svg`/`.png`/`.html` artifacts and structured JSON manifests (`--manifest json|<path>`) with resilient per-block error reporting without aborting the batch.
- **6th Mermaid Dialect: `mindmap` (`rulen-parse`, `rulen-layout/src/mindmap.rs`, `rulen-render`)**:
  - Added indentation-based Mermaid `mindmap` parser supporting `root((Central))`, `(Rounded)`, `[Square]`, `((Circle))`, `(((DoubleCircle)))`, `))Bang((` (14-point studio starburst `NodeShape::Bang`), `)Cloud(`, `{{Hexagon}}`, `::icon(...)`, and inline parenthetical labels (`Serving (vLLM)`).
  - Implemented balanced bilateral horizontal tree layout (`crates/rulen-layout/src/mindmap.rs`) with 6 distinct branch limb tones inherited down each subtree and tapered smooth cubic Bezier links (`LayoutEdge.is_bezier`) rendered across SVG, pure-Rust HD PNG, interactive HTML5, and indented Unicode/ASCII terminal trees.
- **CI Hygiene & Expanded Verification (`50` workspace tests)**:
  - Removed redundant `tags: ["v*"]` trigger from `.github/workflows/ci.yml` (`release.yml` handles tags cleanly, avoiding duplicate macOS runner queue congestion).
  - Added `examples/15_ai_platform_mindmap.mmd` (**100.0/100**, 0 crossings, 1.72 golden aspect ratio), rendered `renders/latest/15_ai_platform_mindmap.png`, and refreshed 4×4 16-panel `renders/flagship_gallery.png` (**avg `97.6 / 100`**, **14 of 16 at 0 crossings**).
  - Added 5 new unit & cross-platform integration tests covering `rulen serve --port 0` (live HTTP API, PNG/HTML export & hot reload), `rulen extract` multi-dialect resilient Markdown batching, and `mindmap` parsing/layout/SVG/PNG/fontless PNG/adversarial inputs.
- **Sub-900KB Zero-Dependency Release Verification (`v4.3.0`)**:
  - `target/release-lite/rulen`: **`865 KB` (`886,128 bytes`, strictly `< 900 KB`)**, `0` external crates, `otool -L` links ONLY `/usr/lib/libSystem.B.dylib`.
  - `cargo clippy --workspace --all-targets -- -D warnings` and `RUSTFLAGS="-D warnings" cargo test --workspace --quiet` (`50` tests) pass with 0 warnings.

## v4.4.0 — Semantic Architecture Diff (`rulen diff`), Mermaid `pie` & `quadrantChart` Dialects & Verified Installers (`install.sh` / `install.ps1`)
- **Semantic Architecture Diff (`rulen diff <old> <new> [-o out.svg|png|html] [--json]`)**:
  - Added pure-Rust structural diff engine (`crates/rulen-layout/src/diff.rs`) comparing any two diagrams (including cross-dialect `.rulen`, Mermaid, Graphviz DOT, and JSON IR) across node identity/label/shape/group/style and edge topology/labels/styles.
  - Synthesizes unified visual diff diagrams with emerald `+` added nodes/edges, coral-red dashed `-` removed nodes/edges (including dashed cylinder strokes in both SVG and pure-Rust PNG!), amber `~` modified nodes/edges (`was:` / `old → new`), subtly dimmed unchanged topology, automatic 4-item frosted **Diff Legend**, and structured `--json` diff reports.
- **7th & 8th Mermaid Dialects: `pie` & `quadrantChart` (`rulen-parse`, `rulen-layout/src/charts.rs`, `rulen-render`)**:
  - Added Mermaid `pie [showData] [title ...]` parser, studio donut/pie layout engine, analytical SDF anti-aliased annular wedge rasterizer in pure-Rust PNG, SVG arc donut wedges, auto-contrast percentage callouts, right-hand tabular legend card, HTML5 inspector integration, and Unicode/ASCII horizontal bar charts.
  - Added Mermaid `quadrantChart` (`title`, `x-axis`, `y-axis`, `quadrant-1..4`, `[x, y]` points with optional `radius` & `color`) parser, 4-quadrant studio layout with multi-ring 8-direction anti-overlap label placement + leader lines, SVG/PNG/HTML5/terminal rendering, and label-overlap scoring in `eval.rs`.
- **One-Command SHA-256 Verified Installers (`install.sh` & `install.ps1`)**:
  - Added POSIX `install.sh` (auto-detects `macos-arm64` / `linux-x86_64`, resolves latest or `RULEN_VERSION`, verifies `SHA256SUMS.txt` via `sha256sum`/`shasum -a 256`, installs to `${RULEN_INSTALL_DIR:-$HOME/.local/bin}`, verified via `sh -n install.sh`) and Windows PowerShell `install.ps1` (`Get-FileHash -Algorithm SHA256`, installs to `%USERPROFILE%\.local\bin`).
  - Showcased 1-line verified install commands at the top of `README.md` & `README_ZH.md`.
- **New Flagship Examples, Renders & Expanded Tests (`56` workspace tests)**:
  - Added `examples/16_arch_v1.rulen` + `examples/16_arch_v2.rulen` (`renders/latest/16_architecture_diff.png`, **100.0/100**), `examples/17_mermaid_quadrant.mmd` (`renders/latest/17_mermaid_quadrant.png`, **100.0/100**), and `examples/18_mermaid_pie.mmd` (`renders/latest/18_mermaid_pie.png`, **100.0/100**).
  - Added 6 new unit & cross-platform integration tests covering `rulen diff` (SVG/PNG/HTML/JSON + cross-dialect), `pie`, `quadrantChart` (including clustered anti-overlap & fontless PNG), and `install.sh` / `install.ps1` smoke checks.
- **Sub-950KB Zero-Dependency Release Verification (`v4.4.0`)**:
  - `target/release-lite/rulen`: **`914 KB` (`936,000 bytes`, strictly `< 950 KB`)**, `0` external crates, `otool -L` links ONLY `/usr/lib/libSystem.B.dylib`.
  - `cargo clippy --workspace --all-targets -- -D warnings` and `RUSTFLAGS="-D warnings" cargo test --workspace --quiet` (`56` tests) pass with 0 warnings.

## v4.5.0 — Real-World DevOps Auto-Diagrammers (`rulen from-sql` & `rulen from-compose`) & Resilient Installer Retries
- **Zero-Dep SQL DDL → Studio ER Auto-Diagrammer (`rulen from-sql`, `crates/rulen-parse/src/sql.rs`)**:
  - Built zero-dependency SQL DDL parser supporting PostgreSQL, MySQL, and SQLite (`CREATE TABLE [IF NOT EXISTS] [schema.]name (...)`, inline & table-level `PRIMARY KEY` / `UNIQUE` / `NOT NULL` / `FOREIGN KEY ... REFERENCES ...`, `ALTER TABLE ... ADD FOREIGN KEY`, `--` and `/* ... */` comments, and quoted identifiers `"..."`/`` `...` ``/`[...]`).
  - Synthesizes studio `DiagramKind::Er` ASTs with `PK`/`FK`/`UK` badges, nullable `?` types, smart table icons/tones, and exact column-level `PK → FK` crow's-foot relations renderable to SVG, HD PNG, HTML5, Unicode/ASCII, or canonical `.rulen` DSL (`--emit-rulen`).
- **Zero-Dep Docker Compose → Studio Architecture Auto-Diagrammer (`rulen from-compose`, `crates/rulen-parse/src/compose.rs`)**:
  - Built indentation-aware YAML subset parser supporting `services:`, `image:`, `build:` (scalar & mapping `context:`), `ports:`, `depends_on:` (list, inline flow list, and map `condition:` forms), `networks:` (list & map forms), `volumes:`, and `environment:`.
  - Automatically maps well-known images (`postgres`, `mysql`, `mongo`, `clickhouse`, `redis`, `minio`, `kafka`, `rabbitmq`, `nginx`, `envoy`, `traefik`, `prometheus`, `grafana`, `node`, `python`, `rust`, `go`) to built-in vector icons & semantic shapes (cylinders for DB/cache/object storage, parallelograms for queues/brokers, rounded routers for gateways), clusters services by `networks:`, adds exposed port badges, and connects `depends_on:` health links.
- **Installer Network Resilience (`install.sh`)**:
  - Added `--retry 3 --retry-delay 1` to all 3 `curl` invocations in `install.sh` to survive transient TLS/network drops; verified via `sh -n install.sh`.
- **New Flagship DevOps Examples, Renders & Expanded Tests (`62` workspace tests)**:
  - Added `examples/19_saas_billing_schema.sql` (`renders/latest/19_from_sql_er.png`, **100.0/100**, 0 crossings, 0 overlaps) and `examples/20_microservices_compose.yml` (`renders/latest/20_from_compose_arch.png`, **100.0/100**, 0 crossings, 0 overlaps).
  - Added 6 new unit & cross-platform integration tests covering Postgres/MySQL/SQLite DDL, Compose list/map `depends_on`, network grouping, image icons, `--emit-rulen`, fontless PNG rendering, and malformed SQL/YAML resilience.
- **Strict Sub-1MB Zero-Dependency Release Verification (`v4.5.0`)**:
  - `target/release-lite/rulen`: **`946.5 KB` (`969,232 bytes`, strictly `< 990 KB` and `< 1 MB`)**, `0` external crates, `otool -L` links ONLY `/usr/lib/libSystem.B.dylib`.
  - `cargo clippy --workspace --all-targets -- -D warnings` and `RUSTFLAGS="-D warnings" cargo test --workspace --quiet` (`62` tests) pass with 0 warnings.
