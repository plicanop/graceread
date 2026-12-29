// Synthetic chapter responses for the native desktop test only.
use crate::composition::{CompositionTransport, Pass, PassRequest};
use crate::jobs::{BoxFuture, JobError};
use serde_json::json;

pub struct Offline;

impl CompositionTransport for Offline {
    fn complete<'a>(
        &'a self,
        _: &'a str,
        request: PassRequest,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        Box::pin(async move {
            let quote = "Rain feeds streams and streams supply reservoirs.";
            if !request
                .prefix
                .contains("chapter: 1\npages: 2-2\nintention: Trace the flow")
                || !request.prefix.contains(quote)
                || ["UPSTREAM", "DOWNSTREAM"]
                    .iter()
                    .any(|s| request.prefix.contains(s) || request.prompt.contains(s))
            {
                return Err(JobError::invalid_scope());
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            let evidence = json!({"page":2,"range":[1,8],"quote":quote});
            let response = match request.pass {
                Pass::Structure => json!({"title":"Water pathways","nodes":
                    (["Rain","Streams","Reservoirs"].map(|label| json!({"id":label,"label":label,"evidence":evidence})))}),
                Pass::Dependencies => json!({"edges":[
                    {"from":"Rain","to":"Streams","label":"feeds","claimId":"flow"},
                    {"from":"Streams","to":"Reservoirs","label":"supply","claimId":"flow"}]}),
                Pass::Evidence => {
                    json!({"claims":[{"id":"flow","text":quote,"origin":"source","status":"asserted","evidence":[evidence]}]})
                }
                Pass::Visuals => json!({"visuals":[{"id":"outlet","kind":"topology",
                    "caption":"Streams supply reservoirs.","nodeIds":["Reservoirs"],"evidence":[evidence]}]}),
                Pass::Narrative => {
                    json!({"beats":[
                        {"id":"route","prose":quote,"claimIds":["flow"],"nodeIds":["Rain","Streams","Reservoirs"],"visualId":null},
                        {"id":"inflow","prose":"Rain feeds streams.","claimIds":["flow"],"nodeIds":["Rain","Streams"],"visualId":null},
                        {"id":"outflow","prose":"Streams supply reservoirs.","claimIds":["flow"],"nodeIds":["Streams"],"visualId":"outlet"}
                    ]})
                }
                Pass::Verification => json!({"verified":true}),
            };
            Ok(response.to_string())
        })
    }
}
