//! Entity fields share one visibility decision. Resolve expensive siblings only on selection.
use super::{AppState, Caller, Published, Read, failure, routes};
use crate::{
    access::{Guard, Visibility, redacted},
    reads,
    reads::Incoming,
    rebellion,
};
use async_graphql::{Object, Result};
use serde_json::{Map, Value, json};
use std::sync::Arc;
use tokio::sync::OnceCell;

pub(crate) struct Entity {
    pub state: Arc<AppState>,
    pub id: String,
    pub caller: Caller,
    pub snapshot: Arc<Published>,
    pub visibility: Visibility,
    links: OnceCell<Value>,
}

impl Read {
    pub(crate) async fn entity(
        &self,
        id: String,
    ) -> std::result::Result<Entity, axum::response::Response> {
        let visibility = self.state.visibility(&self.caller, &[&id]).await?[0];
        if !visibility.view || !self.snapshot.derived.entities.contains_key(&id) {
            return Err(routes::missing_entity(&id));
        }
        Ok(Entity {
            state: self.state.clone(),
            id,
            caller: self.caller.clone(),
            snapshot: self.snapshot.clone(),
            visibility,
            links: OnceCell::new(),
        })
    }
}

impl Entity {
    pub(crate) fn shaped(&self, fields: Option<&[&str]>) -> Option<Value> {
        self.state.shape_entity(
            &self.snapshot,
            &self.caller,
            &self.id,
            self.visibility,
            fields,
        )
    }

    pub(crate) fn scores(&self) -> Map<String, Value> {
        self.state
            .shape_scores(&self.snapshot, &self.caller, &self.id, self.visibility)
    }

    async fn links(&self) -> Result<&Value> {
        self.links
            .get_or_try_init(|| async {
                let mut item = json!({"id":self.id});
                routes::with_relations(
                    &self.state,
                    &self.snapshot,
                    &self.caller,
                    std::slice::from_mut(&mut item),
                )
                .await
                .map_err(failure)?;
                Ok(item)
            })
            .await
    }

    pub(super) async fn view(&self) -> Result<Value> {
        let entity = self
            .shaped(None)
            .ok_or_else(|| failure(routes::missing_entity(&self.id)))?;
        let (outbound, inbound) = reads::relation_arrays(
            &self.state,
            &self.snapshot,
            &self.caller,
            &self.id,
            Incoming::Declared,
            None,
        )
        .await
        .map_err(failure)?;
        let mut relations = json!({"in":inbound,"out":outbound});
        let through = reads::through_arrays(&self.state, &self.snapshot, &self.caller, &self.id)
            .await
            .map_err(failure)?;
        if !through.is_empty() {
            relations["through"] = through.into();
        }
        let mut body =
            crate::view::entity_view(&self.state.manifest, &entity, &self.scores(), relations);
        body["snapshot"] = json!(self.snapshot.snapshot_id);
        Ok(body)
    }
}

#[Object]
impl Entity {
    async fn id(&self) -> &str {
        &self.id
    }
    async fn kind(&self) -> &str {
        &self.snapshot.derived.entities[&self.id].kind
    }
    async fn snapshot(&self) -> &str {
        &self.snapshot.snapshot_id
    }

    async fn record(&self) -> Result<Value> {
        self.shaped(None)
            .ok_or_else(|| failure(routes::missing_entity(&self.id)))
    }

    async fn fields(&self, select: Option<String>) -> Result<Value> {
        let names = select
            .as_deref()
            .map(|s| s.split(',').map(str::trim).collect::<Vec<_>>());
        self.state
            .visible_fields(
                &self.snapshot,
                &self.caller,
                &self.id,
                self.visibility,
                names.as_deref(),
            )
            .map(Value::Object)
            .ok_or_else(|| failure(routes::missing_entity(&self.id)))
    }

    async fn provenance(&self) -> Value {
        json!(self.snapshot.derived.entities[&self.id].provenance)
    }
    async fn inbound(&self) -> Result<&Value> {
        Ok(&self.links().await?["inbound"])
    }
    async fn outbound(&self) -> Result<&Value> {
        Ok(&self.links().await?["outbound"])
    }
    async fn caller(&self) -> Value {
        json!({"seesOwnerFacet":self.visibility.allows(&self.caller.reader,Guard::rule(Some("owner")))})
    }
    async fn viewer(&self) -> Value {
        reads::viewer(&self.caller)
    }
    async fn scorecards(&self) -> Value {
        Value::Object(self.scores())
    }
    async fn fixes(&self) -> Value {
        Value::Object(
            self.state
                .manifest
                .scorecards
                .iter()
                .map(|sc| {
                    let rules = sc
                        .rules
                        .iter()
                        .map(|r| (r.name.clone(), json!(r.fix)))
                        .collect();
                    (sc.name.clone(), Value::Object(rules))
                })
                .collect(),
        )
    }
    async fn relations(&self) -> Result<Value> {
        let (mut out, incoming) = reads::relation_arrays(
            &self.state,
            &self.snapshot,
            &self.caller,
            &self.id,
            Incoming::WithFields,
            Some(50),
        )
        .await
        .map_err(failure)?;
        out.sort_by_key(|v| v.to_string());
        Ok(json!({"out":out,"in":incoming}))
    }
    async fn actions(&self) -> Vec<reads::ActionOffer> {
        let kind = &self.snapshot.derived.entities[&self.id].kind;
        reads::action_offers(&self.state, &self.caller, &self.id, kind).await
    }

    async fn freshness(&self) -> Vec<reads::Freshness> {
        reads::connector_freshness(&self.state, &self.snapshot, &self.id)
    }

    async fn refreshable(&self) -> async_graphql::Result<bool> {
        reads::can_refresh(
            &self.state,
            &self.snapshot,
            &self.caller,
            &self.id,
            self.visibility,
        )
        .await
        .map_err(failure)
    }

    async fn assigned(&self) -> bool {
        let kind = &self.snapshot.derived.entities[&self.id].kind;
        rebellion::has_assignment(&self.state, &self.caller, &self.id, kind, self.visibility).await
    }

    // Preserve the portal's dynamic scorecard names without materializing rule details.
    async fn restricted(&self) -> Value {
        let derived = &self.snapshot.derived;
        let mut notices = Map::new();
        for card in &self.state.manifest.scorecards {
            let Some(score) = derived
                .scores
                .get(&card.name)
                .and_then(|rows| rows.get(&self.id))
            else {
                continue;
            };
            if self
                .visibility
                .score_level(&self.caller.reader, card, score)
                .is_none()
            {
                let marker = redacted(derived, &self.id, Guard::score(card, "summary"));
                notices.insert(card.name.clone(), marker);
            }
        }
        Value::Object(notices)
    }
}
