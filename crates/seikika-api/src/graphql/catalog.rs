//! Catalog query roots. The transport supplies the caller once for all fields.
use super::{Context, Entity, Read, account_of, failure};
use crate::{audit, connectors, reads};
use async_graphql::{Object, Result};
use axum::http::StatusCode;
use serde_json::{Value, json};

pub(super) struct Query;

#[Object]
impl Query {
    async fn me(&self, ctx: &Context<'_>) -> Result<Value> {
        let (state, caller) = account_of(ctx)?;
        let mut me = json!({"user":caller.user,"subject":caller.subject,"admin":caller.reader.admin,"method":caller.method});
        if audit::reads::readable(state, caller)
            .await
            .map_err(failure)?
        {
            me["audit"] = json!(true);
        }
        Ok(me)
    }
    async fn snapshot_info(&self, ctx: &Context<'_>) -> Result<Value> {
        let Read {
            state: s,
            caller,
            snapshot: p,
            ..
        } = ctx.data::<Read>()?;
        let mut body = json!({"snapshot":p.snapshot_id,"input_version":p.input_version,
            "manifest_hash":s.manifest_hash,"reading":connectors::reading(s,p.input_version)});
        if caller.reader.admin {
            body["unreadable"] = json!(connectors::unreadable(s));
            body["recompute_ms"] = json!(p.recompute.as_millis() as u64);
            body["entities"] = json!(p.derived.entities.len());
            body["tuples"] = json!(p.derived.tuples.len());
            body["orphans"] = json!(p.derived.orphans);
            body["diagnostics"] = json!(p.derived.diagnostics);
        }
        Ok(body)
    }
    async fn entity(&self, ctx: &Context<'_>, id: String) -> Result<Option<Entity>> {
        let read = ctx.data::<Read>()?;
        match read.entity(id).await {
            Ok(e) => Ok(Some(e)),
            Err(r) if !read.rest && r.status() == StatusCode::NOT_FOUND => {
                audit::refused_within(None, &r);
                Ok(None)
            }
            Err(r) => Err(failure(r)),
        }
    }
    async fn entity_view(&self, ctx: &Context<'_>, id: String) -> Result<Value> {
        ctx.data::<Read>()?
            .entity(id)
            .await
            .map_err(failure)?
            .view()
            .await
    }
    async fn graph(
        &self,
        ctx: &Context<'_>,
        id: String,
        relation: Option<String>,
        direction: Option<String>,
        depth: Option<usize>,
    ) -> Result<reads::Graph> {
        let entity = ctx.data::<Read>()?.entity(id).await.map_err(failure)?;
        reads::graph_data(
            entity,
            reads::GraphQuery {
                relation,
                direction,
                depth,
            },
        )
        .await
        .map_err(failure)
    }
    async fn explain(
        &self,
        ctx: &Context<'_>,
        id: String,
        field: Option<String>,
        rule: Option<String>,
    ) -> Result<Value> {
        let entity = ctx.data::<Read>()?.entity(id).await.map_err(failure)?;
        reads::explanation(&entity, reads::ExplainQuery { field, rule }).map_err(failure)
    }
    async fn entities(
        &self,
        ctx: &Context<'_>,
        filter: crate::routes::ListQuery,
    ) -> Result<crate::routes::ListPage> {
        crate::routes::list_authenticated_entities(ctx.data()?, filter)
            .await
            .map_err(failure)
    }
    async fn home(&self, ctx: &Context<'_>) -> Result<reads::Home> {
        reads::home_data(ctx.data()?, ctx.look_ahead())
            .await
            .map_err(failure)
    }
    async fn operations(&self, ctx: &Context<'_>) -> Result<Value> {
        reads::view_ops_data(ctx.data()?).await.map_err(failure)
    }
    async fn action_options(
        &self,
        ctx: &Context<'_>,
        name: String,
        input: String,
        entity: String,
        q: Option<String>,
    ) -> Result<Value> {
        reads::options_data(ctx.data()?, name, input, reads::OptionsQuery { entity, q })
            .await
            .map_err(failure)
    }
    async fn scorecards(&self, ctx: &Context<'_>) -> Result<Value> {
        reads::scorecards_data(ctx.data()?).await.map_err(failure)
    }
    async fn scorecard_view(&self, ctx: &Context<'_>, name: String) -> Result<Value> {
        reads::view_scorecard_data(ctx.data()?, name)
            .await
            .map_err(failure)
    }
    #[allow(clippy::too_many_arguments)]
    async fn scorecard(
        &self,
        ctx: &Context<'_>,
        name: String,
        entity: Option<String>,
        rule: Option<String>,
        outcome: Option<String>,
        level: Option<String>,
    ) -> Result<Value> {
        reads::scorecard_results_data(
            ctx.data()?,
            name,
            reads::ResultsQuery {
                entity,
                rule,
                outcome,
                level,
            },
        )
        .await
        .map_err(failure)
    }
    async fn campaigns(&self, ctx: &Context<'_>) -> Result<Value> {
        reads::campaigns_data(ctx.data()?).await.map_err(failure)
    }
    async fn campaign(&self, ctx: &Context<'_>, name: String) -> Result<Value> {
        reads::campaign_results_data(ctx.data()?, name)
            .await
            .map_err(failure)
    }
    async fn entity_history(
        &self,
        ctx: &Context<'_>,
        id: String,
        options: crate::history::HistoryQuery,
    ) -> Result<Value> {
        crate::history::entity_data(ctx.data()?, id, options)
            .await
            .map_err(failure)
    }
    async fn scorecard_history(
        &self,
        ctx: &Context<'_>,
        id: String,
        options: crate::history::HistoryQuery,
    ) -> Result<Value> {
        crate::history::scorecard_data(ctx.data()?, id, options)
            .await
            .map_err(failure)
    }
    async fn campaign_history(
        &self,
        ctx: &Context<'_>,
        id: String,
        options: crate::history::HistoryQuery,
    ) -> Result<Value> {
        crate::history::campaign_data(ctx.data()?, id, options)
            .await
            .map_err(failure)
    }
    async fn collections(&self, ctx: &Context<'_>) -> Result<Value> {
        crate::report::collection_reads::read(ctx.data()?, None, Default::default())
            .await
            .map_err(failure)
    }
    async fn collection(
        &self,
        ctx: &Context<'_>,
        name: String,
        page: crate::report::collection_reads::Page,
    ) -> Result<Value> {
        crate::report::collection_reads::read(ctx.data()?, Some(&name), page)
            .await
            .map_err(failure)
    }
    async fn decisions(&self, ctx: &Context<'_>) -> Result<Value> {
        crate::rebellion::list_data(ctx.data()?)
            .await
            .map_err(failure)
    }
    async fn decision_history(&self, ctx: &Context<'_>, id: String) -> Result<Value> {
        crate::rebellion::history_data(ctx.data()?, id)
            .await
            .map_err(failure)
    }
    async fn report(
        &self,
        ctx: &Context<'_>,
        partial: bool,
        children: Option<String>,
    ) -> Result<Value> {
        let (tag, body) = crate::report::report_data(ctx.data()?, partial, children)
            .await
            .map_err(failure)?;
        ctx.insert_http_header("etag", tag);
        Ok(body)
    }
    async fn report_child(&self, ctx: &Context<'_>, key: String) -> Result<Value> {
        let (tag, body) = crate::report::child_data(ctx.data()?, key)
            .await
            .map_err(failure)?;
        ctx.insert_http_header("etag", tag);
        Ok(body)
    }
    async fn derived(&self, ctx: &Context<'_>) -> Result<Value> {
        let read = ctx.data::<Read>()?;
        if !read.caller.reader.admin {
            return Err(failure(crate::routes::problem(
                StatusCode::FORBIDDEN,
                "forbidden",
                format!("{} is not a portal admin", read.caller.user),
            )));
        }
        let p = &read.snapshot;
        let files: serde_json::Map<String, Value> = p
            .derived
            .reference_files()
            .into_iter()
            .map(|(k, v)| (k.to_owned(), Value::String(v)))
            .collect();
        Ok(json!({"snapshot":p.snapshot_id, "files":files}))
    }
    async fn actions(&self, ctx: &Context<'_>, entity: Option<String>) -> Result<Value> {
        crate::actions::list_data(ctx.data()?, entity)
            .await
            .map_err(failure)
    }
    async fn runs(
        &self,
        ctx: &Context<'_>,
        entity: Option<String>,
        state: Option<String>,
    ) -> Result<Value> {
        let (s, caller) = account_of(ctx)?;
        crate::actions::runs_data(s, caller, entity, state)
            .await
            .map_err(failure)
    }
    async fn run(&self, ctx: &Context<'_>, id: String) -> Result<Value> {
        let (s, caller) = account_of(ctx)?;
        crate::actions::run_data(s, caller, &id)
            .await
            .map_err(failure)
    }
    async fn connectors(&self, ctx: &Context<'_>) -> Result<Value> {
        let (s, caller) = account_of(ctx)?;
        connectors::list_data(s, caller).await.map_err(failure)
    }
    async fn notifications(
        &self,
        ctx: &Context<'_>,
        unread: bool,
        before: Option<i64>,
        limit: Option<usize>,
    ) -> Result<Value> {
        crate::notifications::list_data(ctx.data()?, unread, before, limit)
            .await
            .map_err(failure)
    }
    async fn unread(&self, ctx: &Context<'_>) -> Result<Value> {
        crate::notifications::unread_data(ctx.data()?)
            .await
            .map_err(failure)
    }
    async fn notification_settings(&self, ctx: &Context<'_>) -> Result<Value> {
        let (s, caller) = account_of(ctx)?;
        crate::notifications::settings::settings_data(s, &caller.user)
            .await
            .map_err(failure)
    }
    async fn portal_status(&self, ctx: &Context<'_>) -> Result<PortalStatus> {
        let read = ctx.data::<Read>()?;
        let admin = read.caller.reader.admin;
        Ok(PortalStatus {
            snapshot: read.snapshot.snapshot_id.clone(),
            admin,
            // Without an answer the log is not offered, and the rest of the page goes on.
            audit: matches!(
                audit::reads::readable(&read.state, &read.caller).await,
                Ok(true)
            ),
            reading: connectors::reading(&read.state, read.snapshot.input_version),
            unreadable: admin.then(|| connectors::unreadable(&read.state)),
            has_assigned_standards: crate::rebellion::any_assignment(&read.state, &read.caller)
                .await,
        })
    }
}
#[derive(async_graphql::SimpleObject)]
struct PortalStatus {
    snapshot: String,
    admin: bool,
    audit: bool,
    reading: usize,
    unreadable: Option<usize>,
    /// Whether the menu has decisions to lead to.
    has_assigned_standards: bool,
}
