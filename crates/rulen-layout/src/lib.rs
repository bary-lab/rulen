//! Layout engine and quantitative evaluator for `rulen`.

use rulen_ast::{Diagram, LayoutScene};

pub fn layout(diagram: &Diagram, seed: u64) -> LayoutScene {
    LayoutScene {
        kind: diagram.kind,
        title: diagram.title.clone(),
        subtitle: diagram.subtitle.clone(),
        seed_used: seed,
        ..LayoutScene::default()
    }
}
