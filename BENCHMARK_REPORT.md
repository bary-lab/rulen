# `rulen` Benchmark Report — Local Head-to-Head Verification

> **Test Environment**: Apple Silicon macOS (arm64), Rust `1.101.0` (`--profile release-lite`: `opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`), Graphviz `dot 16.1.2` (Homebrew), `@mermaid-js/mermaid-cli 12.2.0` (Node.js `v24.14.0` + Puppeteer + Headless Chromium).
>
> **Reproduce locally**: `python3 bench/run_bench.py && swift bench/make_board.swift`

![rulen vs Graphviz vs Mermaid-CLI Side-by-Side Comparison](renders/comparison_board.png)

---

## 1. Install Footprint & Dependency Audit

| Engine | Primary Artifact | Full Runtime / Dependency Footprint | Dynamic Non-OS Deps (`otool -L`) | Size Ratio vs `rulen` |
| :--- | :---: | :---: | :---: | :---: |
| **`rulen` (`v2.0.0`, `release-lite`)** | **`653 KB` (`669,136 B`)** | **`653 KB` (1 self-contained static binary)** | **0** (`/usr/lib/libSystem.B.dylib` only) | **1× (Baseline)** |
| **Graphviz (`dot 16.1.2`)** | `34 KB` wrapper + `8.2 MB` Cellar | **`~157 MB`** (`graphviz` 8.2M + `cairo` 9.1M + `pango` 7.4M + `harfbuzz` 29M + `librsvg` 13M + `icu4c` 85M + `gd` 1.4M + `gdk-pixbuf` 4.1M + …) | 7+ direct dylibs, 14 required Homebrew packages | **`240×` larger** |
| **Mermaid-CLI (`mmdc 12.2.0`)** | Node CLI (`192` packages) | **`941.5 MB`** (`360.7 MB` `node_modules` + `580.8 MB` Puppeteer Chromium cache) | Node.js runtime + Headless Chromium | **`1,475×` larger** |

### Raw `otool -L` Verification
```text
$ otool -L target/release-lite/rulen
target/release-lite/rulen:
	/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1356.0.0)
```

---

## 2. Speed & Throughput Benchmarks (Real-World 12-Service Cloud Microservices Topology)

| Workload | `rulen` (`v2.0.0`) | Graphviz (`dot 16.1.2`) | Mermaid-CLI (`mmdc 12.2.0`) | `rulen` Speedup |
| :--- | :---: | :---: | :---: | :---: |
| **Cold CLI Spawn — 1 SVG** *(median of 5)* | **`6.82 ms`** | `72.35 ms` | `592.05 ms` | **`10.6×` vs `dot` · `86.8×` vs `mmdc`** |
| **Cold CLI Spawn — 1 PNG** *(no browser)* | **`71.71 ms`** *(pure Rust SDF + TrueType)* | `81.88 ms` *(Cairo + Pango C)* | `616.81 ms` *(Headless Chromium)* | **`1.14×` vs `dot` · `8.6×` vs `mmdc`** |
| **Batch 100 Diagrams — SVG (100 CLI spawns)** | **`316.18 ms`** (`3.16 ms/diagram`) | `5,792.35 ms` (`57.92 ms/diagram`) | `66,107.76 ms`* (`661.1 ms/diagram`) | **`18.3×` vs `dot` · `209×` vs `mmdc`** |
| **Batch 100 Diagrams — SVG (in-process `rulen bench`)** | **`49.12 ms`** (`0.491 ms/diagram`) | `5,792.35 ms` | `66,107.76 ms`* | **`118×` vs `dot` · `1,346×` vs `mmdc`** |
| **Batch 100 Diagrams — PNG (`dot` CLI vs `rulen` 1×)** | **`~2,708 ms`** (`27.1 ms/diagram` in-proc) | `8,281.35 ms` | `~61,681 ms`* | **`3.1×` vs `dot` · `22.8×` vs `mmdc`** |

*\*`mmdc` 100-diagram time is projected linearly from 5 real consecutive cold CLI spawns measured at `3,305.39 ms` (`661.08 ms/diagram`) on the same machine.*

---

## 3. Quantitative Layout Quality & `--autofix` Optimization Across All 6 Flagship Diagrams

Measured via `rulen eval <file> --autofix --json` across 12 layout seeds:

| Flagship Complex Engineering Diagram | Theme | Baseline Score | `--autofix` Score | Edge Crossings | Node Overlaps | Label Overlaps | Edge-Thru-Node | Best Seed |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `01_cloud_microservices` (3-level VPC/EKS/Data) | `linear-dark` | `56.5` (9 cross) | **`79.7`** | `4` *(−56%)* | **`0`** | **`0`** | **`0`** | `1` |
| `02_multi_agent_mcp_sequence` (6 lifelines, `loop`/`par`/`alt`) | `stripe-light` | `98.9` | **`98.9`** | **`0`** | **`0`** | **`0`** | **`0`** | `0` |
| `03_gpu_raytracing_pipeline` (Vulkan RT + ReSTIR cycle) | `blueprint` | `72.0` (2 cross, 1 hit) | **`92.1`** | **`0`** *(−100%)* | **`0`** | **`0`** | **`0`** | `11` |
| `04_ecommerce_er` (8 tables, crow's-foot) | `notion` | `100.0` | **`100.0`** | **`0`** | **`0`** | **`0`** | **`0`** | `0` |
| `05_raft_consensus_fsm` (15-edge cyclic FSM + self-loops) | `nord` | `63.3` (6 cross) | **`88.5`** | **`1`** *(−83%)* | **`0`** | **`0`** | **`0`** | `11` |
| `06_layered_system_architecture` (5-tier AI grid) | `linear-dark` | `65.8` | **`65.8`** | `7` | **`0`** | **`0`** | **`0`** | `0` |
| `07_mermaid_compat.mmd` (Raw Mermaid flowchart) | All 5 themes | `98.2` | **`98.3`** | **`0`** | **`0`** | **`0`** | **`0`** | `3` |

---

## 4. Qualitative Visual Audit (Observed Directly on Rendered PNGs)

1. **Graphviz `dot`**:
   - Labels `"gRPC Order"` and `"Verify Token"` collide into a single unreadable string with a vertical arrow slicing through characters.
   - Curved spline `"ACID Write"` cuts diagonally across the `"EKS Service Mesh"` border and overlaps `"PaymentSettled"`.
   - Zero icons, monochrome 1990s defaults, no card hierarchy or ambient depth.
2. **Mermaid-CLI (`mmdc`)**:
   - Vertical arrows slice directly across `"EKS Service Mesh Istio Ambient"` and `"Data & Event Plane"` container header text.
   - Extreme tall/skinny vertical ribbon aspect ratio (~`1 : 2.1`) leaves wide wasted whitespace.
   - Harsh grey rectangular boxes behind edge labels, zero icons, no subtitles or design-system polish.
3. **`rulen` (`v2.0.0`)**:
   - **Zero** node overlaps, **zero** label overlaps, and **zero** edges cutting through card bodies or container titles (protected by foreground frosted header pills).
   - Built-in 25 minimalist vector tech icons, ambient SDF shadows, top specular card sheen, rounded orthogonal Bezier fillets, and crisp TrueType Latin + CJK typography rendered natively in pure Rust.

![rulen Six Flagship Real-World Engineering Diagrams](renders/flagship_gallery.png)
