# `rulen`

[![CI](https://github.com/bary-lab/rulen/actions/workflows/ci.yml/badge.svg)](https://github.com/bary-lab/rulen/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/bary-lab/rulen?sort=semver)](https://github.com/bary-lab/rulen/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

**亚 1MB（`946 KB`）、零外部依赖、内置 SQL/Compose 自动出图、语义 Diff 与浏览器 Studio 的纯 Rust AI 原生架构图引擎。**

```bash
# 一键 SHA-256 校验安装（macOS arm64 / Linux x86_64）
curl -fsSL https://raw.githubusercontent.com/bary-lab/rulen/main/install.sh | sh

# Windows x86_64 (PowerShell)
irm https://raw.githubusercontent.com/bary-lab/rulen/main/install.ps1 | iex
```

[English README](README.md) · [实测性能报告](BENCHMARK_REPORT.md) · [竞品深度拆解](COMPETITOR_ANALYSIS.md) · [版本迭代日志](ITERATION_LOG.md)

---

`rulen` 自动识别并编译 **4 种主流图表方言**（原生 `.rulen` DSL、**GitHub 级全特性 Mermaid 8 大子方言** `flowchart`/`sequence`/`state`/`er`/`classDiagram`/`timeline`/`gantt`/`mindmap`/`pie`/`quadrantChart` 含 `classDef`/`class`/`:::cls`/`style`/`linkStyle`/`%%{init}%%`、**Graphviz `.dot`** 以及 **AI 结构化 JSON Graph IR**），并支持**直接从真实 DevOps 文件自动生成架构图（`from-sql` SQL DDL → ER 图、`from-compose` Docker Compose YAML → 微服务拓扑图）**，一键输出**现代设计系统级矢量 SVG**、**纯 Rust 抗锯齿高清 PNG**（无需 Chromium / Puppeteer / Cairo / Pango / JVM，冷启动比 Graphviz C/Cairo **快 2.19×**）、**零依赖交互式 HTML5 视图**、**可视化语义架构 Diff（`rulen diff`）**、**内置浏览器分屏 Live Studio（`rulen serve`）**、**Markdown 围栏批量提取器（`rulen extract`）**、**Excalidraw 白板手绘 `--sketch` 模式**以及**终端 Unicode/ASCII 字符图** —— 单二进制仅 **946 KB**，零第三方依赖，单图 SVG 渲染耗时 **0.48 ms**。

为**新时代 AI Agent** 深度重构：内置 `<1,000` tokens 极简 stdio MCP 服务，调用 `render_diagram(format="png")` 时**原生返回多模态 `image/png` Base64 图像块 + 布局量化评分**，让 Vision 大模型可直接"看见"自己画的架构图并自我纠偏；支持 LLM Structured Output 零语法错误 **JSON IR**、自动剥离 Markdown 代码围栏、附带代码上下文与修复建议的自愈诊断、~250 tokens `rulen guide` / MCP `prompts/get` 速查，并提供零依赖 **`rulen-wasm`** 浏览器/边缘运行库。

![rulen vs Graphviz dot vs Mermaid-CLI 并排视觉与性能对比](renders/comparison_board.png)

## 本机实测：为什么选择 `rulen`？

| 指标 *(Apple Silicon macOS 本机实测)* | **`rulen v4.0` (`release-lite`)** | **Graphviz `dot 16.1.2`** | **Mermaid-CLI `12.2.0`** |
| :--- | :---: | :---: | :---: |
| **完整安装体量** | **`735 KB`** *(单文件，0 依赖)* | `~157 MB` *(14+ C 动态库)* | `941.5 MB` *(Node + Chromium)* |
| **冷启动单图 SVG** | **`3.76 ms`** | `58.54 ms` | `572.38 ms` |
| **冷启动单图 PNG** | **`37.20 ms`** *(中英)* / **`17.2 ms`** *(纯英)* | `81.54 ms` *(Cairo C)* | `591.23 ms` *(无头 Chrome)* |
| **批量 100 张图 SVG** | **`51.03 ms`** (`48.13 ms` = **`0.481 ms/张`**) | `6,142.28 ms` | `55,696.82 ms`* |
| **输入方言兼容** | **原生 `.rulen` + GitHub Mermaid (`classDef`/`timeline`/`gantt`/`mindmap`/`pie`/`quadrantChart`/`classDiagram`) + Graphviz `.dot` + JSON IR** | 仅 `.dot` | 仅 Mermaid |
| **默认视觉审美** | **6 套现代主题 + 36 图标 + `--sketch` + 自动图例 + 跳线光晕** | 1995 年黑白方块 | 扁平连线，箭头频繁穿标题 |
| **AI / Vision Agent 闭环** | **`<1,000` tok MCP + 多模态 `image/png` + `prompts/get` + `eval --autofix`** | 无 | 无 |

---

## 十六大真实复杂工程大图实拍（均分 `97.6 / 100`，14/16 零交叉）

![十六大真实复杂工程大图总览](renders/flagship_gallery.png)

1. **云原生微服务拓扑**（`examples/01_cloud_microservices.rulen`）—— 3 层嵌套 VPC/EKS/数据平面 + 交叉感知正交布线 + 跳线光晕，`linear-dark`（**98.0/100**，**0 交叉**！）。
2. **多 Agent MCP 交互时序图**（`examples/02_multi_agent_mcp_sequence.rulen`）—— 自动步骤编号 `1`–`17`、阶段分隔条、折角便签、嵌套 `loop`/`par`/`alt`，`stripe-light`（**98.8/100**，**0 交叉**）。
3. **GPU 实时光追渲染管线**（`examples/03_gpu_raytracing_pipeline.rulen`）—— Vulkan 光追分支汇聚 + ReSTIR 时序回环，`blueprint` 蓝图主题（**93.2/100**，**0 交叉**）。
4. **电商核心 ER 图**（`examples/04_ecommerce_er.rulen`）—— 8 张数据表、**行级 `PK → FK` 精准端口 + 零穿表正交避障布线**、完整鸦足基数符号，`notion` 编辑部主题（**99.3/100**，**0 交叉**）。
5. **分布式 Raft 共识状态机**（`examples/05_raft_consensus_fsm.rulen`）—— 同心彩虹回环拱线 + 贴角自环，`nord` 极光主题（**93.8/100**，**0 交叉**！）。
6. **AI 研发平台组件分层架构图**（`examples/06_layered_system_architecture.rulen`）—— 5 层对齐网格 + 精确层内排列交叉求解器 + 交叉感知走廊，`linear-dark`（**94.0/100**，仅 1 处交叉）。
7. **分布式大模型推理集群**（`examples/08_llm_inference_cluster.rulen`）—— Prefill/Decode 分离 + 400GbE RDMA KV Fabric，`vercel-mono` 极简纯黑主题（**93.4/100**，**0 交叉**）。
8. **白板手绘架构模式**（`examples/09_whiteboard_sketch_demo.rulen`）—— Excalidraw 风格双笔触有机手绘墨线，`notion` + `--sketch`（**100.0/100 满分**）。
9. **GitHub 真实 Mermaid `classDef` + `style` + `linkStyle`**（`examples/12_mermaid_github_styled.mmd`）—— 完整支持 `%%{init}%%`、`classDef`、`class`、`:::cls`、单节点 `style`、虚线轮廓与自定义彩色连线 `linkStyle`（**100.0/100 满分**，**0 交叉**）。
10. **Mermaid UML 类图兼容**（`examples/10_uml_class_architecture.mmd`）—— 命名空间分组、构造型标签（`<<interface>>`/`<<service>>`）、字段方法与 UML 关系箭头（**100.0/100 满分**，**0 交叉**）。
11. **Mermaid `gantt` 工程甘特路线图**（`examples/13_product_roadmap_gantt.mmd`）—— 分区泳道、`done`/`active`/`crit` 状态条、里程碑菱形、日历网格与 `after` 依赖连线（**100.0/100 满分**，**0 交叉**）。
12. **Mermaid `timeline` 架构演进时间轴**（`examples/14_architecture_timeline.mmd`）—— 分区色带、发光主轴、阶段胶囊徽章与自动换行事件卡片（**100.0/100 满分**，**0 交叉**）。
13. **Mermaid `mindmap` AI 平台能力思维导图**（`examples/15_ai_platform_mindmap.mmd`）—— 左右均衡放射树、6 大分支色系、`((圆))`/`(圆角)`/`[方框]`/`))星爆((`/`)云朵(` 造型与平滑三次贝塞尔枝干（**100.0/100 满分**，**0 交叉**）。
14. **零门槛 Mermaid 流程图兼容**（`examples/07_mermaid_compat.mmd`）—— 零修改渲染标准 Mermaid `flowchart`，覆盖全部 6 套主题（**98.4/100**，**0 交叉**）。
15. **AI 结构化 JSON IR + 自动图例**（`examples/11_json_graph_agent.json`）—— 面向大模型 Structured Output 的零语法错误 JSON 输入 + 磨砂玻璃自动图例栏（**97.4/100**，**0 交叉**）。
16. **零改写 Graphviz `.dot` 存量直出**（`bench/microservices.dot`）—— 直接吞入存量 `digraph`/`subgraph cluster_*` 自动升级为现代暗黑主题+矢量图标（**94.9/100**，仅 1 处交叉）。

---

## 核心特性

- **四方言自动识别，存量与 AI 零迁移门槛**：
  - **原生 `.rulen` DSL**：紧凑声明式语法（`group`/`tier`/`entity`/`participant`/`autonumber`/`legend: auto`/`sketch: true`）。
  - **GitHub 级全特性 Mermaid 兼容（8 大方言）**：自动识别 `flowchart`/`graph`（完整支持 `classDef`/`class`/`:::cls`/`style`/`linkStyle <idx|default>`/`%%{init:...}%%`、hex/`rgb()`/`rgba()`/CSS 具名配色与自动对比度文字）、`sequenceDiagram`、`stateDiagram-v2`、`erDiagram`、**`classDiagram`**、**`timeline` / `gantt` 路线图**、**`mindmap` 思维导图**，以及 **`pie` 环形图 / `quadrantChart` 四象限矩阵**。
  - **Graphviz DOT 兼容**：直接解析 `digraph`/`graph`、`rankdir`、多层 `subgraph cluster_*`、形状样式与 `\n` 副标题拆分，并自动映射语义图标与色调。
  - **结构化 JSON Graph IR**：纯 Rust 零依赖 JSON 图输入解析器，让 LLM 结合 Structured Output 做到 100% 零语法错误。
  - **大模型容错预处理**：自动剥离 Markdown 代码围栏（` ```rulen ` / ` ```mermaid ` / ` ```dot ` / ` ```json `）与 BOM，解析报错附带源码片段与可操作 `hint` 供 Agent 自愈重试。
- **世界级布局与交叉感知正交布线**：
  - Sugiyama 分层布局、精确层内排列 Grid 求解器、专用时序图 / 状态机 / 行级 `PK → FK` 避障 ER / **`timeline` & `gantt` 路线图** / **左右均衡 `mindmap` 思维导图**布局。
  - **交叉感知走廊与水平轨道正交布线**：逐候选走廊与轨道偏移量评估与已布线的实际交叉数，将 16 张高复杂度大图全部拉入 **`93.2–100.0` 区间（均分 `97.6`）**，辅以非端点实体严格避障、容器边框排斥、同心彩虹回环边与**底色匹配电路跳线光晕（Overpass Halos）**。
- **纯 Rust 零依赖五端原生导出 + 浏览器 WASM**：
  - **矢量 SVG**（6 套设计系统主题 + 36 枚 24×24 技术图标 + 磨砂玻璃自动图例栏 `--legend`）
  - **纯 Rust 高清 PNG**（按需分页系统 TrueType `ttf`/`ttc` 中英字体 + Format-0 字距微调 `kern` + 零 `sqrt` 正交加速 + 纯 Rust LZ77/DEFLATE 编码）
  - **交互式独立 HTML5 视图**（`--format html`：零 CDN 滚轮缩放/平移、`/` 实时搜索、点击查看节点上下游连接、一键下载 SVG）
  - **白板手绘 `--sketch` 模式**（SVG 与 PNG 1:1 同步双笔触有机手绘风格）
  - **终端 Unicode / ASCII 字符图**（4-bit 位掩码平滑拐角与十字交叉）
  - **`rulen-wasm` 零依赖 WASM 包**：C-ABI 线性内存导出 + 45 行无依赖 ESM 封装（`crates/rulen-wasm/rulen.mjs`），开箱嵌入网页、Obsidian、VS Code 与 Edge Worker。
- **内置浏览器实时 Studio & GitHub Markdown 文档批量提取**：
  - `rulen from-sql <schema.sql> [-o er.png|svg|html|rulen]`：零依赖解析 PostgreSQL / MySQL / SQLite DDL（含 inline/表级/`ALTER TABLE` 外键与注释），一键生成行级 `PK → FK` 精准端口 ER 图（或 `--emit-rulen` 导出原生 DSL）。
  - `rulen from-compose <docker-compose.yml> [-o arch.png|svg|html|rulen]`：零依赖解析 Docker Compose YAML（支持列表与映射形式 `depends_on:`、`networks:` 分组、`ports:` 端口徽章），自动将主流镜像（Postgres/Redis/Kafka/MinIO/Envoy/Prometheus/Grafana 等）映射为对应矢量图标与形状。
  - `rulen diff <old> <new> [-o diff.png|svg|html] [--json]`：跨方言语义架构 Diff（支持 `.rulen` / Mermaid / DOT / JSON），自动用翠绿 `+`（新增）、珊瑚红虚线 `-`（删除）、琥珀 `~`（变更）、弱化灰（未变）高亮架构演进差异，附带自动 Diff 图例与 `--json` 结构化差异报告。
  - `rulen serve [file] [--port 4172]`：纯标准库零依赖分屏浏览器 Studio IDE，支持 `.rulen`/Mermaid/DOT/JSON 自动识别编辑、`<2ms` 实时 SVG 预览、6 套主题与 `--sketch`/`--autofix` 实时切换、布局量化评分读数、本地文件保存自动热刷新，以及一键导出 SVG / HD PNG / HTML5。
  - `rulen extract <file.md> --out <dir> [--format svg|png] [--manifest json]`：自动扫描任意 Markdown 文档中的 `mermaid` / `dot` / `graphviz` / `rulen` 代码块并批量编译为编号命名图片 + 结构化 JSON Manifest，单块报错自动隔离不中断批处理。
- **AI 多模态视觉闭环 & 实时开发体验**：
  - `rulen mcp`：`<1,000` tokens 极简 stdio MCP 服务，`render_diagram(format="png")` 同时返回 JSON 质量报告与**原生 MCP `image/png` Base64 多模态图像块**，并提供 `prompts/list` & `prompts/get`（`rulen_syntax_guide`）。
  - `rulen guide`：一键输出 ~250 tokens 的 AI 语法速查提示词；支持 `-o -` 标准输出流式吐出 SVG/PNG。
  - `rulen watch` & `rulen eval --autofix`：保存 `<5 ms` 热重绘 + 多种子布局量化择优。

---

## 快速开始

### 一键 SHA-256 校验安装（[GitHub Releases](https://github.com/bary-lab/rulen/releases)）
每个正式版本均提供 macOS (`arm64`)、Linux (`x86_64`)、Windows (`x86_64`) 亚 1MB 预编译包与 `SHA256SUMS.txt` 校验文件：

```bash
# macOS (Apple Silicon) & Linux (x86_64) — 自动核验 SHA256SUMS.txt
curl -fsSL https://raw.githubusercontent.com/bary-lab/rulen/main/install.sh | sh
```

```powershell
# Windows (x86_64 PowerShell) — 自动通过 Get-FileHash 核验 SHA-256
irm https://raw.githubusercontent.com/bary-lab/rulen/main/install.ps1 | iex
```

### 从源码构建亚 1MB 单二进制
```bash
cargo build --profile release-lite -p rulen-cli
ls -lh target/release-lite/rulen   # 仅 946 KB (969,232 B)!
```

### 常用命令
```bash
# 从生产 SQL DDL 或 Docker Compose 一键自动生成架构图与 ER 图（也可 --emit-rulen 导出 DSL）
rulen from-sql examples/19_saas_billing_schema.sql --scale 2.0 -o billing_er.png
rulen from-compose examples/20_microservices_compose.yml --scale 2.0 -o compose_arch.png
rulen from-compose docker-compose.yml --emit-rulen -o stack.rulen

# 语义架构图 Diff 可视化 + 结构化 JSON 报告（支持跨方言比对！）
rulen diff examples/16_arch_v1.rulen examples/16_arch_v2.rulen --json -o arch_diff.png

# 启动零依赖分屏浏览器实时 Studio IDE（实时预览、6 主题、手绘切换、一键导出 SVG/PNG/HTML5）
rulen serve examples/15_ai_platform_mindmap.mmd --port 4172

# 自动提取并编译 Markdown 中的全部 mermaid / dot / rulen 代码块，输出 JSON Manifest
rulen extract docs/architecture.md --out docs/diagrams --format svg --manifest json

# 直接渲染 .rulen、GitHub Mermaid (8 大方言含 pie / quadrantChart)、Graphviz .dot 或 JSON IR
rulen render examples/01_cloud_microservices.rulen --autofix -o arch.svg
rulen render examples/12_mermaid_github_styled.mmd --autofix --scale 2.0 -o styled_mermaid.png
rulen render examples/13_product_roadmap_gantt.mmd --scale 2.0 -o roadmap_gantt.png
rulen render examples/14_architecture_timeline.mmd --scale 2.0 -o timeline.png
rulen render examples/15_ai_platform_mindmap.mmd --scale 2.0 -o mindmap.png
rulen render examples/17_mermaid_quadrant.mmd --scale 2.0 -o quadrant.png
rulen render examples/18_mermaid_pie.mmd --scale 2.0 -o pie.png
rulen render bench/microservices.dot --autofix --theme linear-dark --scale 2.0 -o dot_upgraded.png
rulen render examples/10_uml_class_architecture.mmd --autofix -o uml.png
rulen render examples/11_json_graph_agent.json --autofix --legend -o ai_pipeline.png
rulen render examples/01_cloud_microservices.rulen --autofix -o interactive.html
rulen render examples/09_whiteboard_sketch_demo.rulen --sketch -o sketch.png
rulen render examples/07_mermaid_compat.mmd --format unicode

# 管道 stdin 输入 + 原始 PNG / SVG 直接流式输出到 stdout (-o -)
cat examples/11_json_graph_agent.json | rulen render - --format png -o - > out.png

# 实时监听文件变动，保存即刻 <5ms 热更新
rulen watch examples/01_cloud_microservices.rulen -o preview.html --autofix

# 布局量化评分 + 多种子自动择优输出最高分版本
rulen eval examples/05_raft_consensus_fsm.rulen --autofix --json -o raft_best.png

# 将 Mermaid / DOT / JSON 一键转换为原生 Rulen DSL
rulen convert bench/microservices.dot -o migrated.rulen

# AI 250-token 速查指南、百图压测与能力发现
rulen guide
rulen bench examples --iterations 100 --format svg
rulen themes
rulen icons
```

### MCP 接入配置（`< 1,000` tokens + 多模态 `image/png` + `prompts/get`）
```json
{
  "mcpServers": {
    "rulen": {
      "command": "/path/to/rulen",
      "args": ["mcp"]
    }
  }
}
```
