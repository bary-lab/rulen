# `rulen`

**亚 1MB（`702 KB`）、零外部依赖、纯 Rust 现代审美架构图与流程图引擎。**

[English README](README.md) · [实测性能报告](BENCHMARK_REPORT.md) · [竞品深度拆解](COMPETITOR_ANALYSIS.md) · [版本迭代日志](ITERATION_LOG.md)

---

`rulen` 可将简洁的文本 DSL（原生 `.rulen` 语法或直接兼容 Mermaid 子集）极速编译为**现代设计系统级矢量 SVG**、**纯 Rust 抗锯齿高清 PNG**（无需 Chromium / Puppeteer / Cairo / Pango / JVM，冷启动比 Graphviz C/Cairo **快 2.15×**）、**零依赖交互式 HTML5 浏览器视图**（滚轮缩放/搜索/节点详情检查）、**Excalidraw 风格白板手绘 `--sketch` 模式**以及**终端 Unicode/ASCII 字符图** —— 单二进制仅 **702 KB**，零第三方依赖，单图 SVG 渲染耗时 **0.47 ms**。

![rulen vs Graphviz dot vs Mermaid-CLI 并排视觉与性能对比](renders/comparison_board.png)

## 本机实测：为什么选择 `rulen`？

| 指标 *(Apple Silicon macOS 本机实测)* | **`rulen v3.1` (`release-lite`)** | **Graphviz `dot 16.1.2`** | **Mermaid-CLI `12.2.0`** |
| :--- | :---: | :---: | :---: |
| **完整安装体量** | **`702 KB`** *(单文件，0 依赖)* | `~157 MB` *(14+ C 动态库)* | `941.5 MB` *(Node + Chromium)* |
| **冷启动单图 SVG** | **`3.20 ms`** | `54.81 ms` | `492.88 ms` |
| **冷启动单图 PNG** | **`35.99 ms`** *(中英)* / **`17.3 ms`** *(纯英)* | `77.46 ms` *(Cairo C)* | `542.19 ms` *(无头 Chrome)* |
| **批量 100 张图 SVG** | **`47.38 ms`** (**`0.474 ms/张`**) | `6,297.03 ms` | `52,954.58 ms`* |
| **默认视觉审美** | **6 套现代主题 + 36 图标 + `--sketch` + 跳线光晕** | 1995 年黑白方块 | 扁平连线，箭头频繁穿标题 |
| **AI / MCP 原生闭环** | **内置 `<1,000` tokens MCP + `eval --autofix`** | 无 | 无 |

---

## 九大真实高复杂度工程大图实拍（均分 `95.1 / 100`）

![九大真实复杂工程大图总览](renders/flagship_gallery.png)

1. **云原生微服务拓扑**（`examples/01_cloud_microservices.rulen`）—— 3 层嵌套 VPC/EKS/数据平面 + 跳线光晕，`linear-dark`（**89.6/100**，仅 2 处交叉）。
2. **多 Agent MCP 交互时序图**（`examples/02_multi_agent_mcp_sequence.rulen`）—— 自动步骤编号 `1`–`17`、阶段分隔条、折角便签、嵌套 `loop`/`par`/`alt`，`stripe-light`（**98.8/100**，**0 交叉**）。
3. **GPU 实时光追渲染管线**（`examples/03_gpu_raytracing_pipeline.rulen`）—— Vulkan 光追分支汇聚 + ReSTIR 时序回环，`blueprint` 蓝图主题（**92.8/100**，**0 交叉**）。
4. **电商核心 ER 图**（`examples/04_ecommerce_er.rulen`）—— 8 张数据表、**行级 `PK → FK` 精准端口对齐**、完整鸦足基数符号，`notion` 编辑部主题（**99.4/100**，**0 交叉**）。
5. **分布式 Raft 共识状态机**（`examples/05_raft_consensus_fsm.rulen`）—— 同心彩虹回环拱线 + 贴角自环，`nord` 极光主题（**93.8/100**，**0 交叉**！）。
6. **AI 研发平台组件分层架构图**（`examples/06_layered_system_architecture.rulen`）—— 5 层对齐网格 + 精确层内排列交叉最小化求解器，`linear-dark`（**89.3/100**）。
7. **分布式大模型推理集群**（`examples/08_llm_inference_cluster.rulen`）—— Prefill/Decode 分离 + 400GbE RDMA KV Fabric，`vercel-mono` 极简纯黑主题（**93.4/100**，**0 交叉**）。
8. **白板手绘架构模式**（`examples/09_whiteboard_sketch_demo.rulen`）—— Excalidraw 风格双笔触有机手绘墨线，`notion` + `--sketch`（**100.0/100 满分**）。
9. **零门槛 Mermaid 兼容**（`examples/07_mermaid_compat.mmd`）—— 零修改渲染标准 Mermaid `flowchart`，覆盖全部 6 套主题（**98.4/100**，**0 交叉**）。

---

## 核心特性

- **世界级自动布局引擎**：
  - Sugiyama 分层布局：带 `[*]` 入口置顶与实线优先于虚线反馈边的 FAS 去环、跨度紧缩、宽标签自适应层间距、容器内聚前缀重心交叉最小化、Brandes-Köpf 四向平衡对齐与容器空隙紧缩。
  - 分层架构网格（**Grid**）：`--autofix` 内置精确层内排列坐标下降求解器（Heap 排列搜索），交叉数暴降 70%+。
  - 专用布局：**时序图**（`autonumber` 编号、`== Phase ==` 阶段条、折角便签、生命线避让片段胶囊）、**状态机**、**ER 图**（单调无交叉行级 `PK → FK` 自动端口吸附）。
- **电路级圆角正交布线与零遮挡标签**：
  - 容器边框排斥与最短曼哈顿避障走廊、同心彩虹回环边嵌套、贴角零交叉自环，以及**与底色精准匹配的电路板跳线光晕（Overpass Halos）**。
  - 面向最长独占线段的边标签定位算法，自动避让节点、容器标题、徽章、箭头、容器边框与兄弟连线。
- **纯 Rust 零依赖五端原生导出**：
  - **极净矢量 SVG**（6 套设计系统主题 + 36 枚 24×24 技术图标）
  - **纯 Rust 高清 PNG**（按需分页加载系统 TrueType `ttf`/`ttc` `glyf` 中英字体 + Format-0 字距微调 `kern` + 零 `sqrt` 正交直线加速 + 纯 Rust LZ77/DEFLATE 编码）
  - **交互式独立 HTML5 视图**（`--format html`：零 CDN 滚轮缩放/拖拽平移、`/` 实时搜索定位、点击查看节点上下游依赖、一键导出 SVG）
  - **白板手绘 `--sketch` 模式**（SVG 与 PNG 1:1 同步双笔触圆角手绘风格）
  - **终端 Unicode / ASCII 字符图**（4-bit 方向位掩码平滑拐角与十字交叉）
- **实时开发 & AI 原生闭环**：
  - `rulen watch <file> -o <out>`：保存即在 `< 5 ms` 内热更新并输出布局评分。
  - `rulen eval --autofix`：量化计算交叉数、重叠数、边穿节点数、拐点与长宽比，多种子自动择优。
  - `rulen mcp`：极简 stdio JSON-RPC 2.0 MCP 服务（Schema `< 1,000` tokens），提供 `render_diagram`、`eval_layout`、`convert_mermaid`、`list_capabilities` 4 个核心工具。

---

## 快速开始

### 构建亚 1MB 单二进制
```bash
cargo build --profile release-lite
ls -lh target/release-lite/rulen   # 仅 702 KB!
```

### 常用命令
```bash
# 渲染原生 .rulen 或 Mermaid .mmd 为 SVG、2× 高清 PNG、交互式 HTML5、手绘模式或终端图
rulen render examples/01_cloud_microservices.rulen --autofix -o arch.svg
rulen render examples/08_llm_inference_cluster.rulen --autofix --theme vercel-mono --scale 2.0 -o llm.png
rulen render examples/01_cloud_microservices.rulen --autofix -o interactive.html
rulen render examples/09_whiteboard_sketch_demo.rulen --sketch -o sketch.png
rulen render examples/07_mermaid_compat.mmd --format unicode

# 实时监听文件变动，保存即刻 <5ms 重绘
rulen watch examples/01_cloud_microservices.rulen -o preview.html --autofix

# 布局量化评分 + 多种子自动择优输出最高分版本
rulen eval examples/05_raft_consensus_fsm.rulen --autofix --json -o raft_best.png

# 将 Mermaid 一键转换为原生 Rulen DSL
rulen convert examples/07_mermaid_compat.mmd -o migrated.rulen

# 本机百图压测与能力发现
rulen bench examples --iterations 100 --format svg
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
