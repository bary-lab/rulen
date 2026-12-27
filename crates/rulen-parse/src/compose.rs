//! Zero-dependency Docker Compose YAML subset parser (`rulen from-compose`).
//! Parses `services:`, `image:`, `build:`, `ports:`, `depends_on:` (list & map forms),
//! `networks:`, `volumes:`, and `environment:` into a studio `DiagramKind::Flow` architecture IR
//! with automatic image-to-icon/shape detection, network cluster grouping, and port badges.

use std::collections::{BTreeMap, HashMap, HashSet};

use rulen_ast::{
    ArrowKind, Diagram, DiagramKind, Direction, Edge, EdgeStyle, Group, Node, NodeShape, Tone,
};

use crate::ParseError;

#[derive(Debug, Default)]
struct ComposeService {
    name: String,
    image: Option<String>,
    build: Option<String>,
    ports: Vec<String>,
    depends_on: Vec<(String, Option<String>)>,
    networks: Vec<String>,
    volumes: Vec<String>,
    env_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TopSection {
    None,
    Services,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ServiceField {
    None,
    Build,
    Ports,
    DependsOn,
    Networks,
    Volumes,
    Environment,
    Other,
}

/// Parse a Docker Compose YAML file (`docker-compose.yml` / `compose.yaml`) into a `Diagram` IR.
pub fn parse_compose(input: &str) -> Result<Diagram, ParseError> {
    let normalized = if input.contains('\r') {
        input.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        input.to_string()
    };

    let mut section = TopSection::None;
    let mut service_indent: Option<usize> = None;
    let mut prop_indent: Option<usize> = None;
    let mut active_field = ServiceField::None;
    let mut active_dep_key: Option<String> = None;

    let mut services: Vec<ComposeService> = Vec::new();
    let mut current_svc: Option<ComposeService> = None;

    for raw_line in normalized.lines() {
        let line = strip_yaml_comment(raw_line);
        if line.trim().is_empty() {
            continue;
        }
        let indent = measure_yaml_indent(line);
        let trimmed = line.trim();

        // Top-level keys (indent == 0)
        if indent == 0 {
            if let Some(svc) = current_svc.take() {
                services.push(svc);
            }
            service_indent = None;
            prop_indent = None;
            active_field = ServiceField::None;
            active_dep_key = None;

            if let Some((k, _)) = trimmed.split_once(':') {
                let key = unquote_yaml(k.trim()).to_ascii_lowercase();
                section = if key == "services" {
                    TopSection::Services
                } else {
                    TopSection::Other
                };
            }
            continue;
        }

        if section != TopSection::Services {
            continue;
        }

        // Establish service key indentation from first child under `services:`
        let svc_ind = *service_indent.get_or_insert(indent);
        if indent == svc_ind {
            if let Some(svc) = current_svc.take() {
                services.push(svc);
            }
            prop_indent = None;
            active_field = ServiceField::None;
            active_dep_key = None;

            if let Some((k, _)) = trimmed.split_once(':') {
                let name = unquote_yaml(k.trim());
                if !name.is_empty() {
                    current_svc = Some(ComposeService {
                        name,
                        ..ComposeService::default()
                    });
                }
            }
            continue;
        }

        let Some(ref mut svc) = current_svc else {
            continue;
        };

        let p_ind = *prop_indent.get_or_insert(indent);
        if indent == p_ind {
            active_dep_key = None;
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = unquote_yaml(k.trim()).to_ascii_lowercase();
                let val = v.trim();
                match key.as_str() {
                    "image" => {
                        active_field = ServiceField::None;
                        let img = unquote_yaml(val);
                        if !img.is_empty() {
                            svc.image = Some(img);
                        }
                    }
                    "build" => {
                        active_field = ServiceField::Build;
                        let b = unquote_yaml(val);
                        if !b.is_empty() {
                            svc.build = Some(b);
                        }
                    }
                    "ports" => {
                        active_field = ServiceField::Ports;
                        for item in parse_inline_yaml_list(val) {
                            svc.ports.push(item);
                        }
                    }
                    "depends_on" => {
                        active_field = ServiceField::DependsOn;
                        for item in parse_inline_yaml_list(val) {
                            svc.depends_on.push((item, None));
                        }
                    }
                    "networks" => {
                        active_field = ServiceField::Networks;
                        for item in parse_inline_yaml_list(val) {
                            svc.networks.push(item);
                        }
                    }
                    "volumes" => {
                        active_field = ServiceField::Volumes;
                        for item in parse_inline_yaml_list(val) {
                            svc.volumes.push(item);
                        }
                    }
                    "environment" => {
                        active_field = ServiceField::Environment;
                    }
                    _ => {
                        active_field = ServiceField::Other;
                    }
                }
            }
            continue;
        }

        // Nested items under a service property (`indent > p_ind`)
        match active_field {
            ServiceField::Build => {
                if let Some((k, v)) = trimmed.split_once(':')
                    && unquote_yaml(k.trim()).eq_ignore_ascii_case("context")
                {
                    let ctx = unquote_yaml(v.trim());
                    if !ctx.is_empty() {
                        svc.build = Some(ctx);
                    }
                }
            }
            ServiceField::Ports => {
                if let Some(item) = trimmed.strip_prefix('-') {
                    let s = unquote_yaml(item.trim());
                    if let Some((k, v)) = s.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("published") {
                            let p = unquote_yaml(v.trim());
                            if !p.is_empty() {
                                svc.ports.push(p);
                            }
                        } else if !s.is_empty() {
                            svc.ports.push(s);
                        }
                    } else if !s.is_empty() {
                        svc.ports.push(s);
                    }
                } else if let Some((k, v)) = trimmed.split_once(':')
                    && k.trim().eq_ignore_ascii_case("published")
                {
                    let p = unquote_yaml(v.trim());
                    if !p.is_empty() {
                        svc.ports.push(p);
                    }
                }
            }
            ServiceField::DependsOn => {
                if let Some(item) = trimmed.strip_prefix('-') {
                    let dep = unquote_yaml(item.trim());
                    if !dep.is_empty() {
                        svc.depends_on.push((dep, None));
                    }
                    active_dep_key = None;
                } else if let Some((k, v)) = trimmed.split_once(':') {
                    let key = unquote_yaml(k.trim());
                    let val = unquote_yaml(v.trim());
                    if key.eq_ignore_ascii_case("condition") {
                        if let Some(ref dep_name) = active_dep_key
                            && let Some(entry) = svc
                                .depends_on
                                .iter_mut()
                                .rev()
                                .find(|(d, _)| d == dep_name)
                        {
                            entry.1 = Some(val);
                        }
                    } else if !key.is_empty() && !key.eq_ignore_ascii_case("restart") {
                        svc.depends_on.push((key.clone(), None));
                        active_dep_key = Some(key);
                    }
                }
            }
            ServiceField::Networks => {
                if let Some(item) = trimmed.strip_prefix('-') {
                    let net = unquote_yaml(item.trim());
                    if !net.is_empty() && !svc.networks.contains(&net) {
                        svc.networks.push(net);
                    }
                } else if let Some((k, _)) = trimmed.split_once(':') {
                    // Only treat direct children of `networks:` as network names (skip nested `aliases:`/`ipv4_address:`)
                    if indent <= p_ind + 4 {
                        let net = unquote_yaml(k.trim());
                        if !net.is_empty()
                            && !matches!(
                                net.to_ascii_lowercase().as_str(),
                                "aliases" | "ipv4_address" | "ipv6_address" | "priority"
                            )
                            && !svc.networks.contains(&net)
                        {
                            svc.networks.push(net);
                        }
                    }
                }
            }
            ServiceField::Volumes => {
                if let Some(item) = trimmed.strip_prefix('-') {
                    let v = unquote_yaml(item.trim());
                    if !v.is_empty() {
                        svc.volumes.push(v);
                    }
                }
            }
            ServiceField::Environment if trimmed.starts_with('-') || trimmed.contains(':') => {
                svc.env_count += 1;
            }
            _ => {}
        }
    }

    if let Some(svc) = current_svc.take() {
        services.push(svc);
    }

    let mut diag = Diagram {
        kind: DiagramKind::Flow,
        direction: Direction::Lr,
        theme: Some("linear-dark".to_string()),
        title: Some("Docker Compose Architecture".to_string()),
        ..Diagram::default()
    };

    // Build network cluster groups
    let mut net_members: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, svc) in services.iter().enumerate() {
        if let Some(primary_net) = svc.networks.first() {
            net_members
                .entry(primary_net.clone())
                .or_default()
                .push(idx);
        }
    }

    let mut net_group_ids: HashMap<String, String> = HashMap::new();
    const NET_TONES: [Tone; 5] = [
        Tone::Info,
        Tone::Primary,
        Tone::Success,
        Tone::Accent,
        Tone::Warning,
    ];
    for (gi, (net_name, _)) in net_members.iter().enumerate() {
        let gid = format!("net_{}", sanitize_id(net_name));
        let mut g = Group::new(gid.clone(), format!("network: {net_name}"), gi);
        g.icon = Some("mesh".to_string());
        g.tone = infer_network_tone(net_name, NET_TONES[gi % NET_TONES.len()]);
        diag.groups.push(g);
        net_group_ids.insert(net_name.clone(), gid);
    }

    // Build service nodes with automatic image/name -> icon/shape/tone mapping
    let mut svc_ids: HashMap<String, String> = HashMap::new();
    let mut svc_kinds: HashMap<String, &'static str> = HashMap::new();

    for (idx, svc) in services.iter().enumerate() {
        let id = sanitize_id(&svc.name);
        svc_ids.insert(svc.name.clone(), id.clone());

        let (shape, icon, tone, role_tag) = classify_service(&svc.name, svc.image.as_deref());
        svc_kinds.insert(svc.name.clone(), role_tag);

        let mut node = Node::new(id, svc.name.clone(), idx);
        node.shape = shape;
        node.icon = Some(icon.to_string());
        node.tone = tone;
        if let Some(first_net) = svc.networks.first() {
            node.parent = net_group_ids.get(first_net).cloned();
        }
        if let Some(badge) = format_ports_badge(&svc.ports) {
            node.badge = Some(badge);
        }
        node.subtitle = build_service_subtitle(svc);
        diag.nodes.push(node);
    }

    // Build dependency edges (`service -> dependency`)
    let mut seen_edges: HashSet<(String, String)> = HashSet::new();
    for svc in &services {
        let Some(from_id) = svc_ids.get(&svc.name) else {
            continue;
        };
        for (dep_name, cond) in &svc.depends_on {
            let Some(to_id) = svc_ids.get(dep_name) else {
                continue;
            };
            if from_id == to_id || !seen_edges.insert((from_id.clone(), to_id.clone())) {
                continue;
            }
            let target_role = svc_kinds.get(dep_name).copied().unwrap_or("service");
            let eid = diag.edges.len();
            let mut edge = Edge::new(eid, from_id.clone(), to_id.clone());
            edge.end_arrow = ArrowKind::Filled;
            if target_role == "queue" || target_role == "metrics" {
                edge.style = EdgeStyle::Dashed;
            }
            edge.label = Some(match cond.as_deref() {
                Some(c) if c.contains("healthy") => format!("{target_role} · healthy"),
                _ => target_role.to_string(),
            });
            diag.edges.push(edge);
        }
    }

    if !services.is_empty() {
        diag.subtitle = Some(format!(
            "{} service(s) · {} network(s) · {} dependency link(s)",
            services.len(),
            diag.groups.len(),
            diag.edges.len()
        ));
    }

    Ok(diag)
}

fn classify_service(
    name: &str,
    image: Option<&str>,
) -> (NodeShape, &'static str, Tone, &'static str) {
    let hint = format!(
        "{} {}",
        image.unwrap_or("").to_ascii_lowercase(),
        name.to_ascii_lowercase()
    );

    if hint.contains("postgres")
        || hint.contains("postgis")
        || hint.contains("mysql")
        || hint.contains("mariadb")
        || hint.contains("mongo")
        || hint.contains("clickhouse")
        || hint.contains("timescale")
        || hint.contains("cockroach")
        || hint.contains("sqlite")
    {
        (NodeShape::Cylinder, "db", Tone::Success, "sql")
    } else if hint.contains("redis")
        || hint.contains("valkey")
        || hint.contains("memcached")
        || hint.contains("dragonfly")
    {
        (NodeShape::Cylinder, "cache", Tone::Warning, "cache")
    } else if hint.contains("minio") || hint.contains("localstack") || hint.contains("s3") {
        (NodeShape::Cylinder, "storage", Tone::Success, "object")
    } else if hint.contains("kafka")
        || hint.contains("redpanda")
        || hint.contains("rabbitmq")
        || hint.contains("nats")
        || hint.contains("pulsar")
    {
        (NodeShape::Queue, "queue", Tone::Warning, "queue")
    } else if hint.contains("nginx")
        || hint.contains("envoy")
        || hint.contains("traefik")
        || hint.contains("caddy")
        || hint.contains("haproxy")
        || hint.contains("kong")
        || hint.contains("gateway")
    {
        (NodeShape::Rounded, "router", Tone::Primary, "proxy")
    } else if hint.contains("prometheus")
        || hint.contains("grafana")
        || hint.contains("jaeger")
        || hint.contains("otel")
        || hint.contains("loki")
        || hint.contains("tempo")
    {
        (NodeShape::Card, "metrics", Tone::Info, "metrics")
    } else if hint.contains("elastic")
        || hint.contains("opensearch")
        || hint.contains("qdrant")
        || hint.contains("meilisearch")
    {
        (NodeShape::Cylinder, "search", Tone::Accent, "search")
    } else if hint.contains("vllm") || hint.contains("ollama") || hint.contains("llm") {
        (NodeShape::Card, "llm", Tone::Accent, "infer")
    } else if hint.contains("node")
        || hint.contains("python")
        || hint.contains("rust")
        || hint.contains("golang")
        || hint.contains("go:")
        || hint.contains("api")
        || hint.contains("worker")
    {
        (NodeShape::Card, "code", Tone::Accent, "rpc")
    } else {
        (NodeShape::Card, "container", Tone::Primary, "service")
    }
}

fn infer_network_tone(name: &str, fallback: Tone) -> Tone {
    let low = name.to_ascii_lowercase();
    if low.contains("edge") || low.contains("front") || low.contains("public") || low.contains("dmz") {
        Tone::Info
    } else if low.contains("data") || low.contains("db") || low.contains("storage") {
        Tone::Success
    } else if low.contains("obs") || low.contains("monitor") || low.contains("metric") {
        Tone::Accent
    } else if low.contains("app") || low.contains("back") || low.contains("core") || low.contains("internal") {
        Tone::Primary
    } else {
        fallback
    }
}

fn format_ports_badge(ports: &[String]) -> Option<String> {
    if ports.is_empty() {
        return None;
    }
    let mut labels = Vec::new();
    for raw in ports.iter().take(2) {
        let clean = raw.split('/').next().unwrap_or(raw).trim();
        // Handle `127.0.0.1:8080:80` or `8080:80` or `8080`
        let parts: Vec<&str> = clean.split(':').collect();
        let host_port = match parts.len() {
            0 => continue,
            1 => parts[0],
            2 => parts[0],
            _ => parts[parts.len() - 2],
        };
        if !host_port.is_empty() {
            labels.push(format!(":{host_port}"));
        }
    }
    if labels.is_empty() {
        None
    } else {
        Some(labels.join(" "))
    }
}

fn build_service_subtitle(svc: &ComposeService) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(ref img) = svc.image {
        // Trim long registry prefixes (`ghcr.io/org/image:tag` -> `image:tag`)
        let short = img.rsplit('/').next().unwrap_or(img);
        parts.push(short.to_string());
    } else if let Some(ref b) = svc.build {
        parts.push(format!("build: {b}"));
    }
    if !svc.volumes.is_empty() {
        parts.push(format!("{} vol", svc.volumes.len()));
    } else if svc.env_count > 0 && parts.is_empty() {
        parts.push(format!("{} env", svc.env_count));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

fn strip_yaml_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b >= 0x80 {
            i += line[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'\'' || b == b'"' {
            quote = Some(b);
        } else if b == b'#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn measure_yaml_indent(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 2 } else { 1 })
        .sum()
}

fn unquote_yaml(s: &str) -> String {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
        || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2)
    {
        t[1..t.len() - 1].trim().to_string()
    } else {
        t.to_string()
    }
}

fn parse_inline_yaml_list(val: &str) -> Vec<String> {
    let t = val.trim();
    if let Some(inner) = t.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        inner
            .split(',')
            .map(unquote_yaml)
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        Vec::new()
    }
}

fn sanitize_id(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "svc".to_string()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_compose_with_list_and_map_depends_networks_ports_and_icons() {
        let yaml = r#"
services:
  envoy:
    image: envoyproxy/envoy:v1.31
    ports:
      - "443:8443"
      - "80:8080"
    networks:
      - edge
    depends_on:
      - api

  api:
    build:
      context: ./services/api
    ports:
      - "8000:8000"
    networks:
      - app
    depends_on:
      postgres:
        condition: service_healthy
      redis:
        condition: service_started
      kafka:
        condition: service_started

  postgres:
    image: postgres:16-alpine
    networks: [data]
    volumes:
      - pgdata:/var/lib/postgresql/data

  redis:
    image: redis:7-alpine
    networks:
      data:

  kafka:
    image: bitnami/kafka:3.8
    networks:
      - data
"#;

        let d = parse_compose(yaml).expect("parse compose");
        assert_eq!(d.kind, DiagramKind::Flow);
        assert_eq!(d.nodes.len(), 5);
        assert_eq!(d.groups.len(), 3);
        assert_eq!(d.edges.len(), 4);

        let envoy = d.find_node("envoy").expect("envoy");
        assert_eq!(envoy.shape, NodeShape::Rounded);
        assert_eq!(envoy.icon.as_deref(), Some("router"));
        assert_eq!(envoy.badge.as_deref(), Some(":443 :80"));

        let pg = d.find_node("postgres").expect("postgres");
        assert_eq!(pg.shape, NodeShape::Cylinder);
        assert_eq!(pg.icon.as_deref(), Some("db"));

        let rd = d.find_node("redis").expect("redis");
        assert_eq!(rd.shape, NodeShape::Cylinder);
        assert_eq!(rd.icon.as_deref(), Some("cache"));

        let kf = d.find_node("kafka").expect("kafka");
        assert_eq!(kf.shape, NodeShape::Queue);
        assert_eq!(kf.icon.as_deref(), Some("queue"));

        let pg_edge = d
            .edges
            .iter()
            .find(|e| e.from == "api" && e.to == "postgres")
            .expect("api->postgres");
        assert!(pg_edge
            .label
            .as_deref()
            .unwrap_or("")
            .contains("healthy"));
        let kf_edge = d
            .edges
            .iter()
            .find(|e| e.from == "api" && e.to == "kafka")
            .expect("api->kafka");
        assert_eq!(kf_edge.style, EdgeStyle::Dashed);
    }

    #[test]
    fn survives_malformed_and_empty_compose_yaml_without_panic() {
        for bad in [
            "",
            "# just comments\nversion: '3.9'\n",
            "services:\n  broken:\n    ports: [unclosed\n    depends_on:\n      - ghost_svc\n  \"unclosed\n",
            "not_yaml_at_all ::: [[[\n\t\t- random\n",
        ] {
            let d = parse_compose(bad).expect("graceful compose parse");
            assert_eq!(d.kind, DiagramKind::Flow);
        }
    }
}
