//! The world model's causal graph, handed to the shared-cause producer as data
//! (R12-CAPITAL-7204).
//!
//! `crate::shared_cause` reads a [`CausalGraphData`] and names neither the
//! world model nor the agent runtime that holds it, so the producer can move
//! with the Hedge Brain to a crate that reaches neither. This module is the one
//! place that reads the graph's own types: it copies each edge's cause, effect,
//! transmission and record time, taking the graph's transmission whole.

use crate::shared_cause::{CausalGraphData, CausalLink};
use qip_agents::runtime::Upstream;
use qip_world_model::WorldModel;
use qip_world_model::causal::CausalGraph;

/// The graph as data: every edge, and the instant the graph last absorbed
/// anything.
pub(crate) fn graph_data(graph: &CausalGraph) -> CausalGraphData {
    CausalGraphData {
        known_at: graph.last_updated(),
        links: graph
            .edges()
            .iter()
            .map(|edge| CausalLink {
                cause: edge.cause.clone(),
                effect: edge.effect.clone(),
                transmission: edge.transmission(),
                recorded_at: edge.recorded_at,
            })
            .collect(),
    }
}

/// [`graph_data`] over the platform's world model, read once.
pub(crate) fn world_graph_data(world: &Upstream<WorldModel>) -> CausalGraphData {
    graph_data(world.read().causal())
}

#[cfg(test)]
mod tests {
    use super::*;
    use qip_core::{Duration, Timestamp};
    use qip_world_model::causal::{CausalEdge, Mechanism};
    use qip_world_model::granger::TEMPORAL_PRECEDENCE_CONFIDENCE_CEILING;

    fn at() -> Timestamp {
        Timestamp::from_secs(1_760_000_000)
    }

    fn edge(effect: &str, strength: f64, confidence: f64) -> CausalEdge {
        CausalEdge::new(
            "rates",
            effect,
            Mechanism::DiscountRate,
            strength,
            Duration::from_days(1),
            at(),
        )
        .expect("a strength in [0, 1] is admitted")
        .with_confidence(confidence)
        .expect("a confidence in [0, 1] is admitted")
    }

    /// The data is the graph's edges and its own transmission, and nothing
    /// else: an empty graph is no known instant and no links; an edge carries
    /// its own `transmission()` whole; and a full-strength edge at the
    /// discovery ceiling transmits exactly the 0.5 `shared_cause`'s ceiling
    /// test uses as a literal.
    ///
    /// Mutations: copy `strength` instead of `transmission()` and the
    /// ceiling-edge assertion fails (1.0 against 0.5); drop `known_at` and
    /// the instant assertion fails.
    #[test]
    fn the_graph_is_handed_over_edge_for_edge_with_its_own_transmission() {
        let empty = graph_data(&CausalGraph::new());
        assert_eq!(empty.known_at, None);
        assert!(empty.links.is_empty());

        let mut graph = CausalGraph::new();
        graph.add(edge("AAA", 1.0, TEMPORAL_PRECEDENCE_CONFIDENCE_CEILING));
        graph.add(edge("BBB", 0.4, 1.0));
        let data = graph_data(&graph);
        assert_eq!(data.known_at, graph.last_updated());
        assert!(data.known_at.is_some(), "premise: the graph absorbed edges");
        assert_eq!(data.links.len(), 2);
        let aaa = data.links.iter().find(|l| l.effect == "AAA").expect("AAA");
        assert!(
            (aaa.transmission - 0.5).abs() < 1e-12,
            "a ceiling edge transmits {} and shared_cause's ceiling test assumes 0.5",
            aaa.transmission
        );
        assert!((TEMPORAL_PRECEDENCE_CONFIDENCE_CEILING - 0.5).abs() < 1e-12);
        let bbb = data.links.iter().find(|l| l.effect == "BBB").expect("BBB");
        assert!((bbb.transmission - 0.4).abs() < 1e-12);
        assert_eq!(bbb.cause, "rates");
        assert_eq!(bbb.recorded_at, at());
    }

    /// `shared_cause.rs` names neither the world model nor the agent runtime
    /// above its test module: the whole point of the data seam. Read from the
    /// file itself, with doc and line comments left out.
    ///
    /// Mutation: re-add `use qip_world_model::causal::CausalGraph;` above the
    /// tests in `shared_cause.rs` and this fails naming it.
    #[test]
    fn the_shared_cause_producer_names_no_world_model_or_agent_runtime_type() {
        let source = include_str!("shared_cause.rs");
        let shipped = source.split("#[cfg(test)]").next().unwrap_or(source);
        for line in shipped.lines() {
            let code = line.split("//").next().unwrap_or("");
            for forbidden in ["qip_world_model", "qip_agents", "Upstream<", "WorldModel"] {
                assert!(
                    !code.contains(forbidden),
                    "shared_cause.rs names {forbidden} outside its tests: {line}"
                );
            }
        }
    }
}
