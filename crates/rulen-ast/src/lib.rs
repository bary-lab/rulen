//! Core AST, Intermediate Representation (IR), Layout Geometry, and Quality Metrics for `rulen`.

use std::collections::BTreeMap;

/// High-level diagram family supported by `rulen`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiagramKind {
    #[default]
    Flow,
    Sequence,
    State,
    Er,
    Grid,
    Timeline,
    Gantt,
    Mindmap,
    Pie,
    Quadrant,
}

impl DiagramKind {
    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "flow" | "flowchart" | "arch" | "architecture" | "graph" | "dag" => Some(Self::Flow),
            "seq" | "sequence" | "sequencediagram" => Some(Self::Sequence),
            "state" | "fsm" | "statediagram" | "statediagram-v2" => Some(Self::State),
            "er" | "erd" | "erdiagram" | "schema" => Some(Self::Er),
            "grid" | "tier" | "tiers" | "layered" | "layers" => Some(Self::Grid),
            "timeline" | "roadmap" => Some(Self::Timeline),
            "gantt" | "schedule" => Some(Self::Gantt),
            "mindmap" | "mind" | "radial" => Some(Self::Mindmap),
            "pie" | "donut" => Some(Self::Pie),
            "quadrant" | "quadrantchart" => Some(Self::Quadrant),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Flow => "flow",
            Self::Sequence => "sequence",
            Self::State => "state",
            Self::Er => "er",
            Self::Grid => "grid",
            Self::Timeline => "timeline",
            Self::Gantt => "gantt",
            Self::Mindmap => "mindmap",
            Self::Pie => "pie",
            Self::Quadrant => "quadrant",
        }
    }
}

/// Primary layout flow direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Tb,
    Lr,
    Bt,
    Rl,
}

impl Direction {
    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "TB" | "TD" | "DOWN" => Some(Self::Tb),
            "LR" | "RIGHT" => Some(Self::Lr),
            "BT" | "UP" => Some(Self::Bt),
            "RL" | "LEFT" => Some(Self::Rl),
            _ => None,
        }
    }

    pub fn is_horizontal(self) -> bool {
        matches!(self, Self::Lr | Self::Rl)
    }

    pub fn is_reversed(self) -> bool {
        matches!(self, Self::Bt | Self::Rl)
    }
}

/// Edge routing style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RoutingMode {
    #[default]
    Ortho,
    Spline,
    Straight,
}

/// Semantic accent tone resolved by the active theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Neutral,
    Primary,
    Accent,
    Success,
    Warning,
    Danger,
    Info,
    Muted,
}

impl Tone {
    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "neutral" | "default" => Some(Self::Neutral),
            "primary" | "brand" | "indigo" | "purple" | "violet" => Some(Self::Primary),
            "accent" | "cyan" | "teal" | "highlight" => Some(Self::Accent),
            "success" | "green" | "ok" | "emerald" => Some(Self::Success),
            "warning" | "warn" | "amber" | "yellow" | "orange" => Some(Self::Warning),
            "danger" | "error" | "red" | "critical" | "rose" => Some(Self::Danger),
            "info" | "blue" | "sky" => Some(Self::Info),
            "muted" | "gray" | "grey" | "slate" => Some(Self::Muted),
            _ => None,
        }
    }
}

/// Visual node shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NodeShape {
    #[default]
    Card,
    Rect,
    Rounded,
    Pill,
    Diamond,
    Cylinder,
    Hexagon,
    Cloud,
    Bang,
    Queue,
    Circle,
    DoubleCircle,
    Document,
    Note,
    Table,
    Actor,
    Initial,
    Final,
}

impl NodeShape {
    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "card" | "service" => Some(Self::Card),
            "rect" | "box" | "rectangle" => Some(Self::Rect),
            "rounded" | "round" => Some(Self::Rounded),
            "pill" | "stadium" | "terminal" => Some(Self::Pill),
            "diamond" | "decision" | "rhombus" => Some(Self::Diamond),
            "cylinder" | "db" | "database" | "storage" => Some(Self::Cylinder),
            "hexagon" | "hex" | "prepare" => Some(Self::Hexagon),
            "cloud" => Some(Self::Cloud),
            "bang" | "burst" | "starburst" => Some(Self::Bang),
            "queue" | "parallelogram" | "io" | "stream" => Some(Self::Queue),
            "circle" => Some(Self::Circle),
            "doublecircle" | "double_circle" => Some(Self::DoubleCircle),
            "document" | "doc" => Some(Self::Document),
            "note" | "callout" => Some(Self::Note),
            "table" | "entity" => Some(Self::Table),
            "actor" | "person" | "user" => Some(Self::Actor),
            "initial" | "start" => Some(Self::Initial),
            "final" | "end" => Some(Self::Final),
            _ => None,
        }
    }
}

/// Edge line stroke style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EdgeStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
    Thick,
}

impl EdgeStyle {
    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "solid" | "normal" => Some(Self::Solid),
            "dashed" | "dash" | "async" => Some(Self::Dashed),
            "dotted" | "dot" => Some(Self::Dotted),
            "thick" | "bold" | "heavy" => Some(Self::Thick),
            _ => None,
        }
    }
}

/// Arrowhead / endpoint marker kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArrowKind {
    None,
    #[default]
    Filled,
    Open,
    Cross,
    Circle,
    CrowOne,
    CrowZeroOne,
    CrowMany,
    CrowZeroMany,
}

/// Cardinality metadata for ER relationships.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cardinality {
    One,
    ZeroOrOne,
    OneOrMore,
    ZeroOrMore,
}

impl Cardinality {
    pub fn to_arrow(self) -> ArrowKind {
        match self {
            Self::One => ArrowKind::CrowOne,
            Self::ZeroOrOne => ArrowKind::CrowZeroOne,
            Self::OneOrMore => ArrowKind::CrowMany,
            Self::ZeroOrMore => ArrowKind::CrowZeroMany,
        }
    }
}

/// A column/field inside an ER entity table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableField {
    pub name: String,
    pub ty: String,
    pub pk: bool,
    pub fk: bool,
    pub uk: bool,
    pub nullable: bool,
    pub comment: Option<String>,
}

/// A node in a Flow, State, ER, or Grid diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub subtitle: Option<String>,
    pub badge: Option<String>,
    pub shape: NodeShape,
    pub icon: Option<String>,
    pub tone: Tone,
    pub custom_fill: Option<String>,
    pub custom_stroke: Option<String>,
    pub custom_text: Option<String>,
    pub custom_stroke_width: Option<f64>,
    pub custom_dashed: bool,
    pub parent: Option<String>,
    pub fields: Vec<TableField>,
    pub order: usize,
    pub grid_col: Option<usize>,
    pub grid_row: Option<usize>,
    pub grid_span: usize,
}

impl Node {
    pub fn new(id: impl Into<String>, label: impl Into<String>, order: usize) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            subtitle: None,
            badge: None,
            shape: NodeShape::Card,
            icon: None,
            tone: Tone::Neutral,
            custom_fill: None,
            custom_stroke: None,
            custom_text: None,
            custom_stroke_width: None,
            custom_dashed: false,
            parent: None,
            fields: Vec::new(),
            order,
            grid_col: None,
            grid_row: None,
            grid_span: 1,
        }
    }
}

/// A nested grouping container (Cluster / VPC / Subgraph / Tier / Composite State).
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub id: String,
    pub label: String,
    pub subtitle: Option<String>,
    pub badge: Option<String>,
    pub icon: Option<String>,
    pub tone: Tone,
    pub parent: Option<String>,
    pub direction: Option<Direction>,
    pub cols: Option<usize>,
    pub dashed: bool,
    pub order: usize,
}

impl Group {
    pub fn new(id: impl Into<String>, label: impl Into<String>, order: usize) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            subtitle: None,
            badge: None,
            icon: None,
            tone: Tone::Neutral,
            parent: None,
            direction: None,
            cols: None,
            dashed: false,
            order,
        }
    }
}

/// Directed or undirected edge between nodes (or groups).
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub id: usize,
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub style: EdgeStyle,
    pub start_arrow: ArrowKind,
    pub end_arrow: ArrowKind,
    pub tone: Tone,
    pub custom_stroke: Option<String>,
    pub custom_stroke_width: Option<f64>,
    pub weight: u32,
}

impl Edge {
    pub fn new(id: usize, from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            id,
            from: from.into(),
            to: to.into(),
            label: None,
            style: EdgeStyle::Solid,
            start_arrow: ArrowKind::None,
            end_arrow: ArrowKind::Filled,
            tone: Tone::Neutral,
            custom_stroke: None,
            custom_stroke_width: None,
            weight: 1,
        }
    }
}

/// Sequence diagram participant.
#[derive(Debug, Clone, PartialEq)]
pub struct SeqParticipant {
    pub id: String,
    pub label: String,
    pub subtitle: Option<String>,
    pub icon: Option<String>,
    pub tone: Tone,
    pub is_actor: bool,
    pub group: Option<String>,
}

/// Sequence combined fragment kind (`alt`, `opt`, `loop`, `par`, `critical`, `break`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeqBlockKind {
    Alt,
    Opt,
    Loop,
    Par,
    Critical,
    Break,
}

impl SeqBlockKind {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Alt => "ALT",
            Self::Opt => "OPT",
            Self::Loop => "LOOP",
            Self::Par => "PAR",
            Self::Critical => "CRIT",
            Self::Break => "BREAK",
        }
    }
}

/// Placement for sequence notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteSide {
    Left,
    Right,
    Over,
}

/// An event inside a sequence diagram timeline.
#[derive(Debug, Clone, PartialEq)]
pub enum SeqEvent {
    Message {
        from: String,
        to: String,
        label: String,
        style: EdgeStyle,
        arrow: ArrowKind,
        tone: Tone,
        activate_target: bool,
        deactivate_source: bool,
    },
    Activate(String),
    Deactivate(String),
    Note {
        side: NoteSide,
        participants: Vec<String>,
        text: String,
        tone: Tone,
    },
    BlockStart {
        kind: SeqBlockKind,
        label: String,
    },
    BlockDivider {
        label: String,
    },
    BlockEnd,
    Divider(String),
}

/// A chronological period column in a `timeline` diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelinePeriod {
    pub section: Option<String>,
    pub label: String,
    pub events: Vec<String>,
}

/// Visual status tag for a `gantt` bar or milestone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GanttStatus {
    #[default]
    Normal,
    Done,
    Active,
    Critical,
    Milestone,
}

/// A scheduled task bar or milestone in a `gantt` roadmap diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct GanttTask {
    pub id: String,
    pub label: String,
    pub section: String,
    pub status: GanttStatus,
    pub is_crit: bool,
    pub is_milestone: bool,
    pub start_day: f64,
    pub duration_days: f64,
    pub start_label: String,
    pub end_label: String,
    pub after: Option<String>,
}

/// A data slice in a Mermaid `pie` chart.
#[derive(Debug, Clone, PartialEq)]
pub struct PieSlice {
    pub label: String,
    pub value: f64,
}

/// A plotted data point in a Mermaid `quadrantChart`.
#[derive(Debug, Clone, PartialEq)]
pub struct QuadrantPoint {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub radius: Option<f64>,
    pub custom_color: Option<String>,
}

/// Specification for a Mermaid `quadrantChart`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QuadrantSpec {
    pub x_low: String,
    pub x_high: String,
    pub y_low: String,
    pub y_high: String,
    pub q1: String,
    pub q2: String,
    pub q3: String,
    pub q4: String,
    pub points: Vec<QuadrantPoint>,
}

/// Complete parsed diagram IR.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Diagram {
    pub kind: DiagramKind,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub direction: Direction,
    pub routing: RoutingMode,
    pub theme: Option<String>,
    pub grid_cols: Option<usize>,
    pub autonumber: bool,
    pub sketch: bool,
    pub legend: bool,
    pub nodes: Vec<Node>,
    pub groups: Vec<Group>,
    pub edges: Vec<Edge>,
    pub participants: Vec<SeqParticipant>,
    pub seq_events: Vec<SeqEvent>,
    pub timeline_periods: Vec<TimelinePeriod>,
    pub gantt_tasks: Vec<GanttTask>,
    pub gantt_uses_dates: bool,
    pub pie_slices: Vec<PieSlice>,
    pub pie_show_data: bool,
    pub quadrant: Option<QuadrantSpec>,
    pub metadata: BTreeMap<String, String>,
}

impl Diagram {
    pub fn find_node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn find_node_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn find_group(&self, id: &str) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }

    pub fn find_group_mut(&mut self, id: &str) -> Option<&mut Group> {
        self.groups.iter_mut().find(|g| g.id == id)
    }

    pub fn ensure_node(&mut self, id: &str, parent: Option<&str>) -> usize {
        if let Some(idx) = self.nodes.iter().position(|n| n.id == id) {
            if self.nodes[idx].parent.is_none()
                && let Some(p) = parent
            {
                self.nodes[idx].parent = Some(p.to_string());
            }
            return idx;
        }
        let order = self.nodes.len();
        let mut node = Node::new(id, id, order);
        if let Some(p) = parent {
            node.parent = Some(p.to_string());
        }
        self.nodes.push(node);
        order
    }
}

// ---------------------------------------------------------------------------
// Laid-out Scene Geometry (shared contract between rulen-layout & rulen-render)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn dist(self, other: Self) -> f64 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(self) -> f64 {
        self.y + self.h
    }

    pub fn cx(self) -> f64 {
        self.x + self.w * 0.5
    }

    pub fn cy(self) -> f64 {
        self.y + self.h * 0.5
    }

    pub fn center(self) -> Point {
        Point::new(self.cx(), self.cy())
    }

    pub fn inset(self, pad: f64) -> Self {
        Self::new(
            self.x + pad,
            self.y + pad,
            (self.w - 2.0 * pad).max(0.0),
            (self.h - 2.0 * pad).max(0.0),
        )
    }

    pub fn expand(self, pad: f64) -> Self {
        Self::new(
            self.x - pad,
            self.y - pad,
            self.w + 2.0 * pad,
            self.h + 2.0 * pad,
        )
    }

    pub fn intersects(self, other: Self) -> bool {
        self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }

    pub fn overlap_area(self, other: Self) -> f64 {
        let ox = (self.right().min(other.right()) - self.x.max(other.x)).max(0.0);
        let oy = (self.bottom().min(other.bottom()) - self.y.max(other.y)).max(0.0);
        ox * oy
    }

    pub fn contains_point(self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutNode {
    pub id: String,
    pub label: String,
    pub subtitle: Option<String>,
    pub badge: Option<String>,
    pub shape: NodeShape,
    pub icon: Option<String>,
    pub tone: Tone,
    pub custom_fill: Option<String>,
    pub custom_stroke: Option<String>,
    pub custom_text: Option<String>,
    pub custom_stroke_width: Option<f64>,
    pub custom_dashed: bool,
    pub parent: Option<String>,
    pub fields: Vec<TableField>,
    pub rect: Rect,
    pub label_lines: Vec<String>,
    pub subtitle_lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutGroup {
    pub id: String,
    pub label: String,
    pub subtitle: Option<String>,
    pub badge: Option<String>,
    pub icon: Option<String>,
    pub tone: Tone,
    pub parent: Option<String>,
    pub depth: usize,
    pub dashed: bool,
    pub rect: Rect,
    pub header_rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutEdge {
    pub id: usize,
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub label_lines: Vec<String>,
    pub label_rect: Option<Rect>,
    pub style: EdgeStyle,
    pub start_arrow: ArrowKind,
    pub end_arrow: ArrowKind,
    pub tone: Tone,
    pub custom_stroke: Option<String>,
    pub custom_stroke_width: Option<f64>,
    pub points: Vec<Point>,
    pub corner_radius: f64,
    pub is_self_loop: bool,
    pub is_back_edge: bool,
    pub is_bezier: bool,
    pub seq_num: Option<usize>,
}

/// Sequence lifeline geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutLifeline {
    pub id: String,
    pub label: String,
    pub subtitle: Option<String>,
    pub icon: Option<String>,
    pub tone: Tone,
    pub is_actor: bool,
    pub x: f64,
    pub top_rect: Rect,
    pub bottom_rect: Rect,
    pub line_y_start: f64,
    pub line_y_end: f64,
}

/// Sequence activation bar geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutActivation {
    pub participant: String,
    pub rect: Rect,
    pub tone: Tone,
    pub depth: usize,
}

/// Sequence fragment frame (`alt`/`opt`/`loop`/`par`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutSeqBlock {
    pub kind: SeqBlockKind,
    pub label: String,
    pub rect: Rect,
    pub tab_rect: Rect,
    pub label_x: f64,
    pub divider_label_x: f64,
    pub dividers: Vec<(f64, String)>,
}

/// Sequence horizontal phase divider banner (`== Phase ==`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutDivider {
    pub y: f64,
    pub x0: f64,
    pub x1: f64,
    pub label: String,
}

/// Sequence note callout geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutNote {
    pub rect: Rect,
    pub lines: Vec<String>,
    pub tone: Tone,
}

/// Auto-generated legend entry displayed in a clean bottom legend bar when `legend: auto` is enabled.
#[derive(Debug, Clone, PartialEq)]
pub struct LegendItem {
    pub label: String,
    pub tone: Tone,
    pub edge_style: Option<EdgeStyle>,
}

/// Laid-out section header band for `timeline` or `gantt` roadmaps.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutRoadmapSection {
    pub label: String,
    pub rect: Rect,
    pub tone: Tone,
}

/// Laid-out chronological column in a `timeline` diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutTimelineColumn {
    pub section: Option<String>,
    pub period_label: String,
    pub period_rect: Rect,
    pub spine_y: f64,
    pub tone: Tone,
    pub event_cards: Vec<(Rect, Vec<String>)>,
}

/// Laid-out scheduled bar or milestone in a `gantt` chart.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutGanttBar {
    pub id: String,
    pub label: String,
    pub row_rect: Rect,
    pub bar_rect: Rect,
    pub tone: Tone,
    pub status: GanttStatus,
    pub is_crit: bool,
    pub is_milestone: bool,
    pub meta_label: String,
}

/// Laid-out `gantt` roadmap chart grid, time axis, section bands, bars, and dependencies.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutGanttChart {
    pub chart_rect: Rect,
    pub label_col_w: f64,
    pub header_h: f64,
    pub ticks: Vec<(f64, String)>,
    pub sections: Vec<LayoutRoadmapSection>,
    pub bars: Vec<LayoutGanttBar>,
    pub deps: Vec<(Point, Point, Tone)>,
}

/// Laid-out slice in a studio `pie` / donut chart.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutPieSlice {
    pub label: String,
    pub value: f64,
    pub percent: f64,
    pub start_angle: f64,
    pub end_angle: f64,
    pub tone: Tone,
    pub palette_idx: usize,
    pub label_pos: Point,
    pub legend_rect: Rect,
}

/// Laid-out `pie` / donut chart geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutPieChart {
    pub center: Point,
    pub outer_r: f64,
    pub inner_r: f64,
    pub total: f64,
    pub show_data: bool,
    pub legend_box: Rect,
    pub slices: Vec<LayoutPieSlice>,
}

/// Laid-out plotted point in a `quadrantChart`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutQuadrantPoint {
    pub label: String,
    pub x_norm: f64,
    pub y_norm: f64,
    pub pos: Point,
    pub radius: f64,
    pub tone: Tone,
    pub custom_color: Option<String>,
    pub label_rect: Rect,
    pub leader_needed: bool,
}

/// Laid-out `quadrantChart` geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutQuadrantChart {
    pub plot_rect: Rect,
    pub x_low: String,
    pub x_high: String,
    pub y_low: String,
    pub y_high: String,
    pub q1: String,
    pub q2: String,
    pub q3: String,
    pub q4: String,
    pub points: Vec<LayoutQuadrantPoint>,
}

/// Laid-out diagram ready for SVG, PNG, or Terminal rendering and quality evaluation.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayoutScene {
    pub kind: DiagramKind,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub width: f64,
    pub height: f64,
    pub header_height: f64,
    pub sketch: bool,
    pub legend_items: Vec<LegendItem>,
    pub groups: Vec<LayoutGroup>,
    pub nodes: Vec<LayoutNode>,
    pub edges: Vec<LayoutEdge>,
    pub lifelines: Vec<LayoutLifeline>,
    pub activations: Vec<LayoutActivation>,
    pub seq_blocks: Vec<LayoutSeqBlock>,
    pub dividers: Vec<LayoutDivider>,
    pub notes: Vec<LayoutNote>,
    pub timeline_sections: Vec<LayoutRoadmapSection>,
    pub timeline_cols: Vec<LayoutTimelineColumn>,
    pub gantt: Option<LayoutGanttChart>,
    pub pie: Option<LayoutPieChart>,
    pub quadrant: Option<LayoutQuadrantChart>,
    pub seed_used: u64,
}

/// Quantitative layout quality evaluation metrics.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutEval {
    pub score: f64,
    pub edge_crossings: usize,
    pub node_overlaps: usize,
    pub label_overlaps: usize,
    pub edge_node_crossings: usize,
    pub bend_count: usize,
    pub total_edge_length: f64,
    pub avg_edge_length: f64,
    pub width: f64,
    pub height: f64,
    pub aspect_ratio: f64,
    pub seed: u64,
    pub notes: Vec<String>,
}
