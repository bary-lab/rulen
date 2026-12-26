# `rulen`

**亚 1MB（`653 KB`）、零外部依赖、纯 Rust 现代审美架构图与流程图引擎。**

[English README](README.md) · [实测性能报告](BENCHMARK_REPORT.md) · [竞品深度拆解](COMPETITOR_ANALYSIS.md) · [版本迭代日志](ITERATION_LOG.md)

---

`rulen` 可将简洁的文本 DSL（原生 `.rulen` 语法或直接兼容 Mermaid 子集）极速编译为**现代设计系统级矢量 SVG**、**纯 Rust 抗锯齿高清 PNG**（无需 Chromium / Puppeteer / Cairo / Pango / JVM）以及**终端 Unicode/ASCII 字符图** —— 单二进制仅 **653 KB**，零第三方依赖，单图 SVG 渲染耗时 **< 0.5 ms**。

![rulen vs Graphviz dot vs Mermaid-CLI 并排视觉与性能对比](renders/comparison_board.png)

## 本机实测：为什么选择 `rulen`？

| 指标 *(Apple Silicon macOS 本机实测)* | **`rulen` (`release-lite`)** | **Graphviz `dot 16.1.2`** | **Mermaid-CLI `12.2.0`** |
| :--- | :---: | :---: | :---: |
| **完整安装体量** | **`653 KB`** *(单文件，0 依赖)* | `~157 MB` *(14+ C 动态库)* | `941.5 MB` *(Node + Chromium)* |
| **冷启动单图 SVG** | **`6.82 ms`** | `72.35 ms` | `592.05 ms` |
| **冷启动单图 PNG** | **`71.71 ms`** *(纯 Rust 抗锯齿)* | `81.88 ms` *(Cairo C)* | `616.81 ms` *(无头 Chrome)* |
| **批量 100 张图 SVG** | **`49.12 ms`** (`0.49 ms/张`) | `5,792.35 ms` | `66,107.76 ms`* |
| **默认视觉审美** | **5 套现代主题 + 25 矢量图标 + 柔和阴影** | 1995 年黑白方块 | 扁平连线，箭头频繁穿标题 |
| **AI / MCP 原生闭环** | **内置 `<1,000` tokens MCP + `eval --autofix`** | 无 | 无 |

---

## 六大真实高复杂度工程大图实拍

![六大真实复杂工程大图总览](renders/flagship_gallery.png)

1. **云原生微服务拓扑**（`examples/01_cloud_microservices.rulen`）—— 3 层嵌套 VPC / EKS / 数据平面，`linear-dark` 主题。
2. **多 Agent MCP 交互时序图**（`examples/02_multi_agent_mcp_sequence.rulen`）—— 6 生命线、嵌套激活条、`loop`/`par`/`alt` 组合片段，`stripe-light` 主题。
3. **GPU 实时光追渲染管线**（`examples/03_gpu_raytracing_pipeline.rulen`）—— Vulkan 光追分支汇聚 + ReSTIR 时序回环，`blueprint` 蓝图主题（**0 交叉**）。
4. **电商核心 ER 图**（`examples/04_ecommerce_er.rulen`）—— 8 张数据表、`PK`/`FK`/`UK` 徽章、完整鸦足基数符号，`notion` 编辑部主题（**100.0/100 满分**）。
5. **分布式 Raft 共识状态机**（`examples/05_raft_consensus_fsm.rulen`）—— 平面同心彩虹回环边 + 自环 + 守卫标签，`nord` 极光主题（仅 1 处交叉）。
6. **AI 研发平台组件分层架构图**（`examples/06_layered_system_architecture.rulen`）—— 5 层对齐网格 + 无遮挡走廊总线布线，`linear-dark` 主题。

---

## 核心特性

- **完整高质量自动布局引擎**：
  - Sugiyama 分层布局：带 `[*]` 初始入口置顶的 FAS 去环、跨度最小化层级紧缩、面向宽边标签的自适应层间距、容器内聚的重心+相邻交换交叉最小化、Brandes-Köpf 四向平衡对齐。
  - 任意深度嵌套容器（`group` / `subgraph` / `vpc` / `tier`）：自底向上精确包围盒 + 前景磨砂标题胶囊（连线绝不穿透容器文字）。
  - 专用布局：时序图（**Sequence**）、状态机（**State**）、实体关系图（**ER**）与分层架构网格（**Grid**）。
- **圆角正交避障布线与零遮挡标签**：
  - 按目标坐标排序的非交叉端口分配，精确贴合菱形、圆柱、六边形、圆形、平行四边形边缘。
  - 合并区间走廊避障路由器 + 同心彩虹回环边嵌套 + 平行通道分轨。
  - 边标签浮动胶囊自动避让所有节点、容器标题、徽章、箭头和兄弟标签。
- **纯 Rust 零依赖三端原生渲染**：
  - **极净矢量 SVG**：语义分层、卡片微渐变与柔和阴影、点阵/蓝图/纸纹画布、25 枚 24×24 极简技术矢量图标。
  - **纯 Rust 高清 PNG**：SDF 解析抗锯齿圆角与阴影、内建纯 Rust TrueType（`ttf`/`ttc` `glyf`）中英文字体解析与 4× 扫描线抗锯齿光栅化（无系统字体环境自动回退内置几何矢量字体）、以及纯 Rust LZ77 + Fixed-Huffman DEFLATE 压缩编码器。
  - **终端 Unicode / ASCII 字符图**：4-bit 方向位掩码自动解析平滑拐角与十字交叉（`╭╮╰╯├┤┬┴┼▶▼`）。
- **5 套现代设计系统主题**：`linear-dark`、`stripe-light`、`blueprint`、`notion`、`nord`。
- **零门槛 Mermaid 迁移**：原生兼容 `flowchart`/`graph`、`sequenceDiagram`、`stateDiagram-v2`、`erDiagram`，并支持 `rulen convert` 一键转为原生 `.rulen` DSL。
- **AI 原生闭环**：
  - `rulen eval --autofix`：量化计算边交叉数、节点重叠数、标签重叠数、边穿节点数、拐点与画布长宽比（0–100 综合分），多种子自动择优。
  - `rulen mcp`：极简 stdio JSON-RPC 2.0 MCP 服务（Schema `< 1,000` tokens），暴露 `render_diagram`、`eval_layout`、`convert_mermaid`、`list_capabilities` 4 个核心工具。

---

## 快速开始

### 构建亚 1MB 单二进制
```bash
cargo build --profile release-lite
ls -lh target/release-lite/rulen   # 仅 653 KB!
```

### 常用命令
```bash
# 渲染原生 .rulen 或 Mermaid .mmd 为 SVG、2× 高清 PNG 或终端 Unicode 图
rulen render examples/01_cloud_microservices.rulen --autofix -o arch.svg
rulen render examples/01_cloud_microservices.rulen --autofix --theme stripe-light --scale 2.0 -o arch.png
rulen render examples/07_mermaid_compat.mmd --format unicode

# 布局量化评分 + 多种子自动择优输出最高分版本
rulen eval examples/05_raft_consensus_fsm.rulen --autofix --json -o raft_best.png

# 将 Mermaid 一键转换为原生 Rulen DSL
rulen convert examples/07_mermaid_compat.mmd -o migrated.rulen

# 本机百图渲染性能压测
rulen bench examples --iterations 100 --format svg

# 查看内置主题与 25 枚技术图标
rulen themes
rulen icons
```

### MCP 接入配置（`< 1,000` tokens）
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
