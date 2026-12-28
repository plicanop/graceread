use super::*;
use std::collections::VecDeque;
use std::sync::Mutex;

#[derive(Default)]
pub struct ScriptedTransport {
    pub requests: Mutex<Vec<PassRequest>>,
    pub responses: Mutex<VecDeque<Result<String, JobError>>>,
}
impl CompositionTransport for ScriptedTransport {
    fn complete<'a>(
        &'a self,
        _key: &'a str,
        request: PassRequest,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        Box::pin(async move {
            self.requests.lock().unwrap().push(request);
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| Err(JobError::incomplete()))
        })
    }
}

pub struct FakeVerifier(pub Result<(), VerificationError>);
impl BlueprintVerifier for FakeVerifier {
    fn verify(&self, _: &Blueprint, _: &[SourcePage]) -> Result<(), VerificationError> {
        self.0
    }
}
pub struct FakeRenderer(pub Result<String, RenderError>);
impl TopologyRenderer for FakeRenderer {
    fn render(&self, _: &Blueprint) -> Result<String, RenderError> {
        self.0.clone()
    }
}

pub fn sample() -> Blueprint {
    let evidence = Evidence {
        page: 1,
        range: [0, 3],
        quote: "Heat expands metal".into(),
    };
    Blueprint {
        schema_version: BLUEPRINT_VERSION,
        title: "Thermal expansion".into(),
        nodes: ["Heat", "Metal"]
            .map(|label| Node {
                id: label.into(),
                label: label.into(),
                evidence: evidence.clone(),
            })
            .to_vec(),
        edges: vec![Edge {
            from: "Heat".into(),
            to: "Metal".into(),
            label: "expands".into(),
            claim_id: "c".into(),
        }],
        claims: vec![Claim {
            id: "c".into(),
            text: evidence.quote.clone(),
            origin: Origin::Source,
            status: Status::Asserted,
            evidence: vec![evidence.clone()],
        }],
        visuals: vec![Visual {
            id: "v".into(),
            kind: VisualKind::Topology,
            caption: evidence.quote.clone(),
            node_ids: vec!["Heat".into(), "Metal".into()],
            evidence: vec![evidence.clone()],
        }],
        beats: vec![Beat {
            id: "b".into(),
            prose: evidence.quote,
            claim_ids: vec!["c".into()],
            visual_id: Some("v".into()),
            node_ids: vec!["Heat".into()],
        }],
    }
}
