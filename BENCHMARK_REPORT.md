# `rulen` Benchmark Report — Local Head-to-Head Verification (`v3.1.0`)

> **Test Environment**: Apple Silicon macOS (arm64), Rust `1.101.0` (`--profile release-lite`: `opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`), Graphviz `dot 16.1.2` (Homebrew), `@mermaid-js/mermaid-cli 12.2.0` (Node.js `v24.14.0` + Puppeteer + Headless Chromium).
>
> **Reproduce locally**: `python3 bench/run_bench.py && swift bench/make_board.swift`

![rulen vs Graphviz vs Mermaid-CLI Side-by-Side Comparison](renders/comparison_board.png)

---

## 1. Install Footprint & Dependency Audit

| Engine | Primary Artifact | Full Runtime / Dependency Footprint | Dynamic Non-OS Deps (`otool -L`) | Size Ratio vs `rulen` |
| :--- | :---: | :---: | :---: | :---: |
| **`rulen` (`v3.1.0`, `release-lite`)** | **`702 KB` (`719,072 B`)** | **`702 KB` (1 self-contained static binary)** | **0** (`/usr/lib/libSystem.B.dylib` only) | **1× (Baseline)** |
| **Graphviz (`dot 16.1.2`)** | `34 KB` wrapper + `8.2 MB` Cellar | **`~157 MB`** (`graphviz` 8.2M + `cairo` 9.1M + `pango` 7.4M + `harfbuzz` 29M + `librsvg` 13M + `icu4c` 85M + `gd` 1.4M + `gdk-pixbuf` 4.1M + …) | 7+ direct dylibs, 14 required Homebrew packages | **`224×` larger** |
| **Mermaid-CLI (`mmdc 12.2.0`)** | Node CLI (`192` packages) | **`941.5 MB`** (`360.7 MB` `node_modules` + `580.8 MB` Puppeteer Chromium cache) | Node.js runtime + Headless Chromium | **`1,373×` larger** |

### Raw `otool -L` Verification
```text
$ otool -L target/release-lite/rulen
target/release-lite/rulen:
	/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1356.0.0)
```

---

## 2. Speed & Throughput Benchmarks (Real-World 12-Service Cloud Microservices Topology)

| Workload | `rulen` (`v3.1.0`) | Graphviz (`dot 16.1.2`) | Mermaid-CLI (`mmdc 12.2.0`) | `rulen` Speedup |
| :--- | :---: | :---: | :---: | :---: |
| **Cold CLI Spawn — 1 SVG** *(median of 5)* | **`3.20 ms`** | `54.81 ms` | `492.88 ms` | **`17.1×` vs `dot` · `154.0×` vs `mmdc`** |
| **Cold CLI Spawn — 1 PNG** *(demand-paged TrueType + Kern)* | **`35.99 ms`** *(CJK+Latin)* / **`17.32 ms`** *(Latin)* | `77.46 ms` *(Cairo + Pango C)* | `542.19 ms` *(Headless Chromium)* | **`2.15×` vs `dot` · `15.1×` vs `mmdc`** |
| **Batch 100 Diagrams — SVG (100 CLI spawns)** | **`285.41 ms`** (`2.85 ms/spawn`) | `6,297.03 ms` (`62.97 ms/spawn`) | `52,954.58 ms`* (`529.5 ms/spawn`) | **`22.1×` vs `dot` · `185.5×` vs `mmdc`** |
| **Batch 100 Diagrams — SVG (in-process `rulen bench`)** | **`47.38 ms`** (**`0.474 ms/diagram`**) | `6,297.03 ms` | `52,954.58 ms`* | **`132.9×` vs `dot` · `1,118×` vs `mmdc`** |
| **Batch 100 Diagrams — PNG (`dot` CLI vs `rulen` 1×)** | **`~3,599 ms`** *(100 cold CLI spawns)* | `9,189.59 ms` | `~54,219 ms`* | **`2.55×` vs `dot` · `15.1×` vs `mmdc`** |

*\*`mmdc` 100-diagram time is projected linearly from 5 real consecutive cold CLI spawns measured at `2,647.73 ms` (`529.55 ms/diagram`) on the same machine.*

---

## 3. Quantitative Layout Quality & `--autofix` Optimization Across All 9 Diagrams

Measured via `rulen eval <file> --autofix --json` across 12 layout seeds (Average Score: **`95.1 / 100`**, **7 of 9 diagrams with ZERO edge crossings**):

| Complex Engineering Diagram | Theme / Mode | Baseline Score | `--autofix` Score | Edge Crossings | Node Overlaps | Label Overlaps | Edge-Thru-Node | Best Seed |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `01_cloud_microservices` (3-level VPC/EKS/Data) | `linear-dark` | `65.7` (7 cross) | **`89.6`** | `2` *(−71%)* | **`0`** | **`0`** | **`0`** | `8` |
| `02_multi_agent_mcp_sequence` (`autonumber`, dividers, `loop`/`par`/`alt`) | `stripe-light` | `98.8` | **`98.8`** | **`0`** | **`0`** | **`0`** | **`0`** | `0` |
| `03_gpu_raytracing_pipeline` (Vulkan RT + ReSTIR cycle) | `blueprint` | `73.1` (2 cross, 1 hit) | **`92.8`** | **`0`** *(−100%)* | **`0`** | **`0`** | **`0`** | `9` |
| `04_ecommerce_er` (8 tables, exact `PK→FK` column ports) | `notion` | `99.4` | **`99.4`** | **`0`** | **`0`** | **`0`** | **`0`** | `0` |
| `05_raft_consensus_fsm` (15-edge cyclic FSM + rainbow arches) | `nord` | `73.6` (4 cross) | **`93.8`** | **`0`** *(−100%)* | **`0`** | **`0`** | **`0`** | `11` |
| `06_layered_system_architecture` (5-tier exact Grid solver) | `linear-dark` | `65.5` (7 cross) | **`89.3`** | `2` *(−71%)* | **`0`** | **`0`** | **`0`** | `3` |
| `07_mermaid_compat.mmd` (Drop-in Mermaid flowchart) | All 6 themes | `98.3` | **`98.4`** | **`0`** | **`0`** | **`0`** | **`0`** | `3` |
| `08_llm_inference_cluster` (Prefill/Decode RDMA LLM cluster) | `vercel-mono` | `91.1` | **`93.4`** | **`0`** | **`0`** | **`0`** | **`0`** | `3` |
| `09_whiteboard_sketch_demo` (Excalidraw-meets-Linear ink) | `notion` + `--sketch` | `100.0` | **`100.0`** | **`0`** | **`0`** | **`0`** | **`0`** | `0` |

---

## 4. Qualitative Visual Audit (Observed Directly on Rendered HD PNGs)

1. **Graphviz `dot`**:
   - Labels `"gRPC Order"` and `"Verify Token"` collide into a single unreadable string with a vertical arrow slicing through characters.
   - Curved spline `"ACID Write"` cuts diagonally across the `"EKS Service Mesh"` border and overlaps `"PaymentSettled"`.
   - Zero icons, monochrome 1990s defaults, no card hierarchy or ambient depth.
2. **Mermaid-CLI (`mmdc`)**:
   - Vertical arrows slice directly across `"EKS Service Mesh Istio Ambient"` and `"Data & Event Plane"` container header text.
   - Extreme tall/skinny vertical ribbon aspect ratio (~`1 : 2.1`) leaves wide wasted whitespace.
   - Harsh grey rectangular boxes behind edge labels, zero icons, no subtitles or design-system polish.
3. **`rulen` (`v3.1.0`)**:
   - **Zero** node overlaps, **zero** label overlaps, **zero** edges cutting through card bodies, and **circuit-schematic overpass halos** cleanly breaking any remaining non-planar wire intersections.
   - **Column-level ER `PK → FK` row ports**, **concentric rainbow back-edges**, **6 studio themes** (including `vercel-mono`), **36 minimalist 24×24 vector tech icons**, **whiteboard `--sketch` mode**, **interactive standalone HTML5 export**, and **demand-paged TrueType Latin+CJK typography with Format-0 pair kerning** — all in a **`702 KB`** pure-Rust zero-dependency binary.

![rulen Nine Complex Engineering Diagrams Gallery](renders/flagship_gallery.png)
