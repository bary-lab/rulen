//! 25 Built-in Minimalist 24x24 Vector Tech Icons shared between SVG and pure-Rust PNG renderers.

/// A simple vector primitive in a normalized 24×24 coordinate space.
#[derive(Debug, Clone, Copy)]
pub enum IconOp {
    Line(f64, f64, f64, f64),
    Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        r: f64,
        fill: bool,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        fill: bool,
    },
    Ellipse {
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
    },
    Polyline(&'static [(f64, f64)], bool),
}

pub fn all_icon_names() -> &'static [&'static str] {
    &[
        "db",
        "cache",
        "queue",
        "server",
        "gpu",
        "llm",
        "browser",
        "cloud",
        "lock",
        "shield",
        "globe",
        "api",
        "lambda",
        "container",
        "k8s",
        "storage",
        "metrics",
        "user",
        "bot",
        "router",
        "event",
        "search",
        "code",
        "mail",
        "mobile",
        "tensor",
        "memory",
        "balancer",
        "firewall",
        "pipeline",
        "terminal",
        "branch",
        "clock",
        "key",
        "mesh",
        "layers",
    ]
}

pub fn resolve_icon(name: &str) -> Option<&'static [IconOp]> {
    let key = name.trim().to_ascii_lowercase();
    match key.as_str() {
        "db" | "database" | "postgres" | "mysql" | "sql" | "clickhouse" => Some(ICON_DB),
        "cache" | "redis" | "bolt" | "zap" | "fast" => Some(ICON_CACHE),
        "queue" | "kafka" | "mq" | "stream" | "bus" => Some(ICON_QUEUE),
        "server" | "service" | "node" | "pod" | "compute" => Some(ICON_SERVER),
        "gpu" | "chip" | "cpu" | "cuda" | "shader" => Some(ICON_GPU),
        "llm" | "ai" | "brain" | "spark" | "model" => Some(ICON_LLM),
        "browser" | "web" | "ui" | "client" | "window" => Some(ICON_BROWSER),
        "cloud" | "vpc" | "aws" | "gcp" | "region" => Some(ICON_CLOUD),
        "lock" | "auth" | "tls" | "secret" => Some(ICON_LOCK),
        "shield" | "waf" | "security" | "guard" => Some(ICON_SHIELD),
        "globe" | "cdn" | "edge" | "dns" | "internet" => Some(ICON_GLOBE),
        "api" | "gateway" | "grpc" | "rest" | "http" => Some(ICON_API),
        "lambda" | "fn" | "function" | "serverless" => Some(ICON_LAMBDA),
        "container" | "docker" | "box" | "package" => Some(ICON_CONTAINER),
        "k8s" | "kubernetes" | "cluster" => Some(ICON_K8S),
        "storage" | "s3" | "bucket" | "disk" | "volume" => Some(ICON_STORAGE),
        "metrics" | "chart" | "grafana" | "prometheus" | "monitor" | "telemetry" => {
            Some(ICON_METRICS)
        }
        "user" | "actor" | "person" | "human" | "customer" => Some(ICON_USER),
        "bot" | "agent" | "robot" | "mcp" | "assistant" => Some(ICON_BOT),
        "router" | "envoy" | "nginx" | "ingress" | "proxy" => Some(ICON_ROUTER),
        "event" | "webhook" | "bell" | "notify" | "pubsub" => Some(ICON_EVENT),
        "search" | "vector" | "index" | "elastic" => Some(ICON_SEARCH),
        "code" | "repo" | "sandbox" => Some(ICON_CODE),
        "mail" | "email" | "message" | "notification" => Some(ICON_MAIL),
        "mobile" | "phone" | "app" | "ios" | "android" => Some(ICON_MOBILE),
        "tensor" | "gpu_cluster" | "matrix" | "tpu" => Some(ICON_TENSOR),
        "memory" | "kv" | "ram" | "hbm" => Some(ICON_MEMORY),
        "balancer" | "lb" | "load_balancer" | "split" => Some(ICON_BALANCER),
        "firewall" | "brick" | "filter" => Some(ICON_FIREWALL),
        "pipeline" | "workflow" | "dag" | "ci" => Some(ICON_PIPELINE),
        "terminal" | "cli" | "shell" | "bash" => Some(ICON_TERMINAL),
        "branch" | "git" | "pr" | "merge" => Some(ICON_BRANCH),
        "clock" | "timer" | "cron" | "schedule" => Some(ICON_CLOCK),
        "key" | "token" | "jwt" | "kms" => Some(ICON_KEY),
        "mesh" | "graph" | "network" | "rdma" => Some(ICON_MESH),
        "layers" | "stack" | "tier" | "platform" => Some(ICON_LAYERS),
        _ => None,
    }
}

const ICON_DB: &[IconOp] = &[
    IconOp::Ellipse {
        cx: 12.0,
        cy: 6.0,
        rx: 7.5,
        ry: 2.8,
    },
    IconOp::Line(4.5, 6.0, 4.5, 18.0),
    IconOp::Line(19.5, 6.0, 19.5, 18.0),
    IconOp::Polyline(
        &[
            (4.5, 12.0),
            (6.5, 13.7),
            (12.0, 14.5),
            (17.5, 13.7),
            (19.5, 12.0),
        ],
        false,
    ),
    IconOp::Polyline(
        &[
            (4.5, 18.0),
            (6.5, 19.7),
            (12.0, 20.5),
            (17.5, 19.7),
            (19.5, 18.0),
        ],
        false,
    ),
];

const ICON_CACHE: &[IconOp] = &[IconOp::Polyline(
    &[
        (13.5, 3.0),
        (5.5, 13.0),
        (11.5, 13.0),
        (10.5, 21.0),
        (18.5, 11.0),
        (12.5, 11.0),
    ],
    true,
)];

const ICON_QUEUE: &[IconOp] = &[
    IconOp::Rect {
        x: 3.5,
        y: 5.0,
        w: 17.0,
        h: 14.0,
        r: 2.5,
        fill: false,
    },
    IconOp::Line(8.0, 5.0, 8.0, 19.0),
    IconOp::Line(12.5, 5.0, 12.5, 19.0),
    IconOp::Line(17.0, 5.0, 17.0, 19.0),
];

const ICON_SERVER: &[IconOp] = &[
    IconOp::Rect {
        x: 3.5,
        y: 4.0,
        w: 17.0,
        h: 6.5,
        r: 2.0,
        fill: false,
    },
    IconOp::Rect {
        x: 3.5,
        y: 13.5,
        w: 17.0,
        h: 6.5,
        r: 2.0,
        fill: false,
    },
    IconOp::Circle {
        cx: 7.0,
        cy: 7.25,
        r: 1.0,
        fill: true,
    },
    IconOp::Circle {
        cx: 7.0,
        cy: 16.75,
        r: 1.0,
        fill: true,
    },
    IconOp::Line(11.0, 7.25, 17.0, 7.25),
    IconOp::Line(11.0, 16.75, 17.0, 16.75),
];

const ICON_GPU: &[IconOp] = &[
    IconOp::Rect {
        x: 6.5,
        y: 6.5,
        w: 11.0,
        h: 11.0,
        r: 2.0,
        fill: false,
    },
    IconOp::Rect {
        x: 9.5,
        y: 9.5,
        w: 5.0,
        h: 5.0,
        r: 0.8,
        fill: false,
    },
    IconOp::Line(9.0, 3.0, 9.0, 6.5),
    IconOp::Line(15.0, 3.0, 15.0, 6.5),
    IconOp::Line(9.0, 17.5, 9.0, 21.0),
    IconOp::Line(15.0, 17.5, 15.0, 21.0),
    IconOp::Line(3.0, 9.0, 6.5, 9.0),
    IconOp::Line(3.0, 15.0, 6.5, 15.0),
    IconOp::Line(17.5, 9.0, 21.0, 9.0),
    IconOp::Line(17.5, 15.0, 21.0, 15.0),
];

const ICON_LLM: &[IconOp] = &[
    IconOp::Polyline(
        &[
            (12.0, 3.0),
            (14.0, 9.5),
            (20.5, 11.5),
            (14.0, 13.5),
            (12.0, 20.0),
            (10.0, 13.5),
            (3.5, 11.5),
            (10.0, 9.5),
        ],
        true,
    ),
    IconOp::Circle {
        cx: 18.5,
        cy: 5.5,
        r: 1.2,
        fill: true,
    },
    IconOp::Circle {
        cx: 5.5,
        cy: 18.5,
        r: 1.0,
        fill: true,
    },
];

const ICON_BROWSER: &[IconOp] = &[
    IconOp::Rect {
        x: 3.0,
        y: 4.5,
        w: 18.0,
        h: 15.0,
        r: 2.5,
        fill: false,
    },
    IconOp::Line(3.0, 9.0, 21.0, 9.0),
    IconOp::Circle {
        cx: 6.0,
        cy: 6.75,
        r: 0.85,
        fill: true,
    },
    IconOp::Circle {
        cx: 8.8,
        cy: 6.75,
        r: 0.85,
        fill: true,
    },
    IconOp::Circle {
        cx: 11.6,
        cy: 6.75,
        r: 0.85,
        fill: true,
    },
];

const ICON_CLOUD: &[IconOp] = &[IconOp::Polyline(
    &[
        (7.0, 18.5),
        (17.5, 18.5),
        (19.8, 17.5),
        (20.6, 15.2),
        (19.6, 12.8),
        (17.4, 11.8),
        (16.5, 8.2),
        (13.5, 6.2),
        (9.8, 6.8),
        (7.8, 9.8),
        (5.2, 10.6),
        (3.6, 13.0),
        (4.2, 16.5),
    ],
    true,
)];

const ICON_LOCK: &[IconOp] = &[
    IconOp::Rect {
        x: 5.0,
        y: 10.5,
        w: 14.0,
        h: 9.5,
        r: 2.2,
        fill: false,
    },
    IconOp::Polyline(
        &[
            (8.0, 10.5),
            (8.0, 7.2),
            (9.5, 4.8),
            (12.0, 4.2),
            (14.5, 4.8),
            (16.0, 7.2),
            (16.0, 10.5),
        ],
        false,
    ),
    IconOp::Circle {
        cx: 12.0,
        cy: 15.0,
        r: 1.3,
        fill: true,
    },
];

const ICON_SHIELD: &[IconOp] = &[
    IconOp::Polyline(
        &[
            (12.0, 3.0),
            (19.5, 6.0),
            (19.0, 12.8),
            (15.8, 17.8),
            (12.0, 20.5),
            (8.2, 17.8),
            (5.0, 12.8),
            (4.5, 6.0),
        ],
        true,
    ),
    IconOp::Polyline(&[(9.0, 12.0), (11.2, 14.2), (15.5, 9.8)], false),
];

const ICON_GLOBE: &[IconOp] = &[
    IconOp::Circle {
        cx: 12.0,
        cy: 12.0,
        r: 8.5,
        fill: false,
    },
    IconOp::Ellipse {
        cx: 12.0,
        cy: 12.0,
        rx: 4.0,
        ry: 8.5,
    },
    IconOp::Line(3.8, 9.2, 20.2, 9.2),
    IconOp::Line(3.8, 14.8, 20.2, 14.8),
];

const ICON_API: &[IconOp] = &[
    IconOp::Polyline(&[(8.5, 6.5), (4.0, 12.0), (8.5, 17.5)], false),
    IconOp::Polyline(&[(15.5, 6.5), (20.0, 12.0), (15.5, 17.5)], false),
    IconOp::Line(13.5, 5.5, 10.5, 18.5),
];

const ICON_LAMBDA: &[IconOp] = &[
    IconOp::Polyline(&[(6.5, 5.0), (10.0, 5.0), (17.5, 19.0)], false),
    IconOp::Line(11.8, 11.8, 6.5, 19.0),
];

const ICON_CONTAINER: &[IconOp] = &[
    IconOp::Polyline(
        &[
            (12.0, 3.2),
            (19.8, 7.5),
            (19.8, 16.5),
            (12.0, 20.8),
            (4.2, 16.5),
            (4.2, 7.5),
        ],
        true,
    ),
    IconOp::Polyline(&[(4.2, 7.5), (12.0, 11.8), (19.8, 7.5)], false),
    IconOp::Line(12.0, 11.8, 12.0, 20.8),
];

const ICON_K8S: &[IconOp] = &[
    IconOp::Polyline(
        &[
            (12.0, 3.2),
            (19.5, 7.2),
            (19.5, 16.8),
            (12.0, 20.8),
            (4.5, 16.8),
            (4.5, 7.2),
        ],
        true,
    ),
    IconOp::Circle {
        cx: 12.0,
        cy: 12.0,
        r: 2.8,
        fill: false,
    },
    IconOp::Line(12.0, 3.2, 12.0, 9.2),
    IconOp::Line(19.5, 16.8, 14.4, 13.4),
    IconOp::Line(4.5, 16.8, 9.6, 13.4),
];

const ICON_STORAGE: &[IconOp] = &[
    IconOp::Rect {
        x: 4.0,
        y: 5.0,
        w: 16.0,
        h: 14.0,
        r: 2.5,
        fill: false,
    },
    IconOp::Line(4.0, 14.0, 20.0, 14.0),
    IconOp::Circle {
        cx: 16.5,
        cy: 16.5,
        r: 1.0,
        fill: true,
    },
    IconOp::Line(7.5, 16.5, 12.0, 16.5),
];

const ICON_METRICS: &[IconOp] = &[
    IconOp::Line(4.0, 19.5, 20.0, 19.5),
    IconOp::Line(4.0, 4.5, 4.0, 19.5),
    IconOp::Polyline(
        &[(6.5, 15.5), (10.5, 11.0), (14.0, 13.5), (19.0, 6.5)],
        false,
    ),
    IconOp::Circle {
        cx: 19.0,
        cy: 6.5,
        r: 1.2,
        fill: true,
    },
];

const ICON_USER: &[IconOp] = &[
    IconOp::Circle {
        cx: 12.0,
        cy: 8.0,
        r: 3.8,
        fill: false,
    },
    IconOp::Polyline(
        &[
            (5.0, 19.5),
            (6.2, 15.8),
            (9.0, 14.2),
            (15.0, 14.2),
            (17.8, 15.8),
            (19.0, 19.5),
        ],
        false,
    ),
];

const ICON_BOT: &[IconOp] = &[
    IconOp::Rect {
        x: 4.5,
        y: 7.5,
        w: 15.0,
        h: 11.5,
        r: 3.0,
        fill: false,
    },
    IconOp::Line(12.0, 3.8, 12.0, 7.5),
    IconOp::Circle {
        cx: 12.0,
        cy: 3.5,
        r: 1.0,
        fill: true,
    },
    IconOp::Circle {
        cx: 9.2,
        cy: 13.0,
        r: 1.3,
        fill: true,
    },
    IconOp::Circle {
        cx: 14.8,
        cy: 13.0,
        r: 1.3,
        fill: true,
    },
    IconOp::Line(9.5, 16.2, 14.5, 16.2),
];

const ICON_ROUTER: &[IconOp] = &[
    IconOp::Circle {
        cx: 12.0,
        cy: 12.0,
        r: 3.0,
        fill: false,
    },
    IconOp::Line(12.0, 3.5, 12.0, 9.0),
    IconOp::Line(12.0, 15.0, 12.0, 20.5),
    IconOp::Line(3.5, 12.0, 9.0, 12.0),
    IconOp::Line(15.0, 12.0, 20.5, 12.0),
    IconOp::Polyline(&[(9.5, 5.8), (12.0, 3.5), (14.5, 5.8)], false),
    IconOp::Polyline(&[(18.2, 9.5), (20.5, 12.0), (18.2, 14.5)], false),
];

const ICON_EVENT: &[IconOp] = &[
    IconOp::Circle {
        cx: 6.5,
        cy: 12.0,
        r: 2.2,
        fill: false,
    },
    IconOp::Circle {
        cx: 17.5,
        cy: 6.5,
        r: 2.2,
        fill: false,
    },
    IconOp::Circle {
        cx: 17.5,
        cy: 17.5,
        r: 2.2,
        fill: false,
    },
    IconOp::Line(8.6, 11.0, 15.4, 7.5),
    IconOp::Line(8.6, 13.0, 15.4, 16.5),
];

const ICON_SEARCH: &[IconOp] = &[
    IconOp::Circle {
        cx: 10.5,
        cy: 10.5,
        r: 6.0,
        fill: false,
    },
    IconOp::Line(15.0, 15.0, 20.0, 20.0),
];

const ICON_CODE: &[IconOp] = &[
    IconOp::Rect {
        x: 3.5,
        y: 4.5,
        w: 17.0,
        h: 15.0,
        r: 2.5,
        fill: false,
    },
    IconOp::Polyline(&[(7.5, 9.5), (10.5, 12.0), (7.5, 14.5)], false),
    IconOp::Line(12.5, 14.5, 16.5, 14.5),
];

const ICON_MAIL: &[IconOp] = &[
    IconOp::Rect {
        x: 3.5,
        y: 5.5,
        w: 17.0,
        h: 13.0,
        r: 2.2,
        fill: false,
    },
    IconOp::Polyline(&[(4.2, 6.8), (12.0, 13.0), (19.8, 6.8)], false),
];

const ICON_MOBILE: &[IconOp] = &[
    IconOp::Rect {
        x: 6.5,
        y: 3.0,
        w: 11.0,
        h: 18.0,
        r: 2.5,
        fill: false,
    },
    IconOp::Line(10.0, 17.8, 14.0, 17.8),
];

const ICON_TENSOR: &[IconOp] = &[
    IconOp::Rect { x: 3.5, y: 3.5, w: 7.0, h: 7.0, r: 1.5, fill: false },
    IconOp::Rect { x: 13.5, y: 3.5, w: 7.0, h: 7.0, r: 1.5, fill: false },
    IconOp::Rect { x: 3.5, y: 13.5, w: 7.0, h: 7.0, r: 1.5, fill: false },
    IconOp::Rect { x: 13.5, y: 13.5, w: 7.0, h: 7.0, r: 1.5, fill: false },
    IconOp::Line(10.5, 7.0, 13.5, 7.0),
    IconOp::Line(10.5, 17.0, 13.5, 17.0),
    IconOp::Line(7.0, 10.5, 7.0, 13.5),
    IconOp::Line(17.0, 10.5, 17.0, 13.5),
];

const ICON_MEMORY: &[IconOp] = &[
    IconOp::Rect { x: 3.0, y: 6.5, w: 18.0, h: 11.0, r: 2.0, fill: false },
    IconOp::Rect { x: 6.0, y: 9.5, w: 3.2, h: 5.0, r: 0.6, fill: false },
    IconOp::Rect { x: 10.4, y: 9.5, w: 3.2, h: 5.0, r: 0.6, fill: false },
    IconOp::Rect { x: 14.8, y: 9.5, w: 3.2, h: 5.0, r: 0.6, fill: false },
    IconOp::Line(6.0, 17.5, 6.0, 20.5),
    IconOp::Line(10.0, 17.5, 10.0, 20.5),
    IconOp::Line(14.0, 17.5, 14.0, 20.5),
    IconOp::Line(18.0, 17.5, 18.0, 20.5),
];

const ICON_BALANCER: &[IconOp] = &[
    IconOp::Circle { cx: 5.0, cy: 12.0, r: 2.2, fill: false },
    IconOp::Circle { cx: 19.0, cy: 5.5, r: 2.0, fill: false },
    IconOp::Circle { cx: 19.0, cy: 12.0, r: 2.0, fill: false },
    IconOp::Circle { cx: 19.0, cy: 18.5, r: 2.0, fill: false },
    IconOp::Line(7.2, 12.0, 17.0, 12.0),
    IconOp::Polyline(&[(7.0, 10.8), (11.5, 5.5), (17.0, 5.5)], false),
    IconOp::Polyline(&[(7.0, 13.2), (11.5, 18.5), (17.0, 18.5)], false),
];

const ICON_FIREWALL: &[IconOp] = &[
    IconOp::Rect { x: 3.5, y: 4.5, w: 17.0, h: 15.0, r: 2.0, fill: false },
    IconOp::Line(3.5, 9.5, 20.5, 9.5),
    IconOp::Line(3.5, 14.5, 20.5, 14.5),
    IconOp::Line(12.0, 4.5, 12.0, 9.5),
    IconOp::Line(8.5, 9.5, 8.5, 14.5),
    IconOp::Line(15.5, 9.5, 15.5, 14.5),
    IconOp::Line(12.0, 14.5, 12.0, 19.5),
];

const ICON_PIPELINE: &[IconOp] = &[
    IconOp::Circle { cx: 5.0, cy: 12.0, r: 2.2, fill: false },
    IconOp::Rect { x: 10.0, y: 9.5, w: 4.5, h: 5.0, r: 1.2, fill: false },
    IconOp::Circle { cx: 19.5, cy: 12.0, r: 2.2, fill: false },
    IconOp::Line(7.2, 12.0, 10.0, 12.0),
    IconOp::Line(14.5, 12.0, 17.3, 12.0),
];

const ICON_TERMINAL: &[IconOp] = &[
    IconOp::Polyline(&[(4.5, 7.0), (10.5, 12.0), (4.5, 17.0)], false),
    IconOp::Line(12.0, 17.0, 19.5, 17.0),
];

const ICON_BRANCH: &[IconOp] = &[
    IconOp::Circle { cx: 6.5, cy: 6.0, r: 2.2, fill: false },
    IconOp::Circle { cx: 6.5, cy: 18.0, r: 2.2, fill: false },
    IconOp::Circle { cx: 17.5, cy: 8.5, r: 2.2, fill: false },
    IconOp::Line(6.5, 8.2, 6.5, 15.8),
    IconOp::Polyline(&[(17.5, 10.7), (17.5, 14.0), (8.7, 17.0)], false),
];

const ICON_CLOCK: &[IconOp] = &[
    IconOp::Circle { cx: 12.0, cy: 12.0, r: 8.5, fill: false },
    IconOp::Polyline(&[(12.0, 7.0), (12.0, 12.0), (16.0, 14.2)], false),
];

const ICON_KEY: &[IconOp] = &[
    IconOp::Circle { cx: 8.0, cy: 12.0, r: 4.0, fill: false },
    IconOp::Line(12.0, 12.0, 20.5, 12.0),
    IconOp::Line(17.0, 12.0, 17.0, 15.5),
    IconOp::Line(20.0, 12.0, 20.0, 15.0),
];

const ICON_MESH: &[IconOp] = &[
    IconOp::Circle { cx: 12.0, cy: 5.0, r: 2.2, fill: false },
    IconOp::Circle { cx: 5.0, cy: 18.0, r: 2.2, fill: false },
    IconOp::Circle { cx: 19.0, cy: 18.0, r: 2.2, fill: false },
    IconOp::Line(10.8, 7.0, 6.2, 16.0),
    IconOp::Line(13.2, 7.0, 17.8, 16.0),
    IconOp::Line(7.2, 18.0, 16.8, 18.0),
];

const ICON_LAYERS: &[IconOp] = &[
    IconOp::Polyline(&[(12.0, 3.5), (20.5, 8.0), (12.0, 12.5), (3.5, 8.0)], true),
    IconOp::Polyline(&[(3.5, 12.5), (12.0, 17.0), (20.5, 12.5)], false),
    IconOp::Polyline(&[(3.5, 16.5), (12.0, 21.0), (20.5, 16.5)], false),
];
