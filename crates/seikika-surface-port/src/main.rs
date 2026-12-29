//! Read a Seikika catalog using Port's blueprint and entity REST endpoints.

mod projection;
mod search;

use axum::{
    Json, Router,
    extract::{Path, RawQuery, Request, State, rejection::JsonRejection},
    http::{HeaderValue, StatusCode, header},
    middleware::{Next, from_fn},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use projection::{Catalog, Config, hash};
use seikika_surface::{Caller, Surface};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::Arc};

struct App {
    surface: Surface,
    config: Config,
}

struct Error(StatusCode, &'static str);

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let code = match self.0 {
            StatusCode::NOT_FOUND => "not_found",
            StatusCode::UNPROCESSABLE_ENTITY => "invalid_request",
            StatusCode::UNAUTHORIZED => "unauthorized",
            StatusCode::FORBIDDEN => "forbidden",
            StatusCode::NOT_IMPLEMENTED => "not_implemented",
            _ => "catalog_unavailable",
        };
        (
            self.0,
            Json(json!({"ok": false, "error": code, "message": self.1})),
        )
            .into_response()
    }
}

type Answer = Result<Json<Value>, Error>;
const BAD_QUERY: Error = Error(
    StatusCode::UNPROCESSABLE_ENTITY,
    "Invalid or unsupported Port catalog query",
);
const BAD_CORE: Error = Error(
    StatusCode::BAD_GATEWAY,
    "Seikika returned an invalid catalog page",
);
const NOT_FOUND: Error = Error(
    StatusCode::NOT_FOUND,
    "The requested Port resource was not found",
);

impl App {
    async fn catalog(&self, caller: &Caller) -> Result<(String, Catalog), Error> {
        let mut snapshot = None;
        let mut cursor = None;
        let mut seen = BTreeSet::new();
        let mut items = Vec::new();
        for _ in 0..200 {
            let mut url =
                reqwest::Url::parse("http://localhost/v1/entities").expect("constant URL");
            url.query_pairs_mut()
                .append_pair("include", "relations")
                .append_pair("limit", "500");
            if let Some(s) = snapshot.as_deref() {
                url.query_pairs_mut().append_pair("min_snapshot", s);
            }
            if let Some(c) = cursor.as_deref() {
                url.query_pairs_mut().append_pair("cursor", c);
            }
            let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
            let page = self
                .surface
                .get(caller, &path)
                .await
                .map_err(|e| match e.status {
                    401 => Error(
                        StatusCode::UNAUTHORIZED,
                        "Seikika authentication is required",
                    ),
                    403 => Error(
                        StatusCode::FORBIDDEN,
                        "Seikika denied access to the catalog",
                    ),
                    _ => BAD_CORE,
                })?;
            let now = page["snapshot"].as_str().ok_or(BAD_CORE)?;
            if snapshot.as_ref().is_some_and(|before| before != now) {
                return Err(Error(
                    StatusCode::CONFLICT,
                    "Catalog snapshot changed during the read; retry",
                ));
            }
            snapshot = Some(now.to_owned());
            items.extend(page["items"].as_array().ok_or(BAD_CORE)?.iter().cloned());
            match page.get("next_cursor") {
                Some(Value::String(next)) if seen.insert(next.clone()) => {
                    cursor = Some(next.clone())
                }
                None | Some(Value::Null) => {
                    return Ok((now.into(), Catalog::build(&self.config, &items)));
                }
                _ => return Err(BAD_CORE),
            }
        }
        Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Seikika catalog exceeds the surface traversal limit",
        ))
    }
}

async fn blueprints(State(app): State<Arc<App>>, caller: Caller) -> Answer {
    let (_, cat) = app.catalog(&caller).await?;
    Ok(Json(
        json!({"ok": true, "blueprints": cat.blueprints.values().collect::<Vec<_>>()}),
    ))
}

async fn blueprint(State(app): State<Arc<App>>, caller: Caller, Path(id): Path<String>) -> Answer {
    let (_, cat) = app.catalog(&caller).await?;
    Ok(Json(
        json!({"ok": true, "blueprint": cat.blueprints.get(&id).ok_or(NOT_FOUND)?}),
    ))
}

#[derive(Default)]
struct Fields {
    include: Vec<String>,
    exclude: Vec<String>,
}

impl Fields {
    fn query(raw: Option<String>) -> Result<Self, Error> {
        let mut f = Self::default();
        let mut url = reqwest::Url::parse("http://localhost").expect("constant URL");
        url.set_query(raw.as_deref());
        for (key, value) in url.query_pairs() {
            match key.as_ref() {
                "include" => f.include.push(value.into_owned()),
                "exclude" => f.exclude.push(value.into_owned()),
                "allow_partial_results"
                | "exclude_calculated_properties"
                | "attach_title_to_relation"
                | "attach_identifier_to_title_mirror_properties"
                    if value == "false" => {}
                _ => return Err(BAD_QUERY),
            }
        }
        f.validate()?;
        Ok(f)
    }

    fn validate(&self) -> Result<(), Error> {
        if !self.include.is_empty() && !self.exclude.is_empty() {
            return Err(BAD_QUERY);
        }
        Ok(())
    }

    fn project(&self, mut item: Value) -> Value {
        let Some(fields) = item.as_object_mut() else {
            return item;
        };
        fields.retain(|name, value| {
            if matches!(name.as_str(), "properties" | "relations")
                && let Some(children) = value.as_object_mut()
            {
                children.retain(|key, _| self.keeps(&format!("{name}.{key}"), Some(name)));
                return self.keeps(name, None) || !children.is_empty();
            }
            self.keeps(name, None)
        });
        item
    }

    fn keeps(&self, name: &str, parent: Option<&str>) -> bool {
        let contains = |list: &[String]| {
            list.iter()
                .any(|p| p.strip_prefix('$').unwrap_or(p) == name || parent.is_some_and(|n| n == p))
        };
        (self.include.is_empty() || contains(&self.include)) && !contains(&self.exclude)
    }
}

async fn entities(
    State(app): State<Arc<App>>,
    caller: Caller,
    Path(id): Path<String>,
    RawQuery(raw): RawQuery,
) -> Answer {
    let fields = Fields::query(raw)?;
    let (_, cat) = app.catalog(&caller).await?;
    cat.blueprints.get(&id).ok_or(NOT_FOUND)?;
    let entities = cat
        .entities
        .get(&id)
        .into_iter()
        .flat_map(|list| list.values())
        .cloned()
        .map(|e| fields.project(e))
        .collect::<Vec<_>>();
    Ok(Json(json!({"ok": true, "entities": entities})))
}

async fn entity(
    State(app): State<Arc<App>>,
    caller: Caller,
    Path((id, entity)): Path<(String, String)>,
    RawQuery(raw): RawQuery,
) -> Answer {
    named_entity(&app, &caller, &id, &entity, raw).await
}

async fn entity_named_search(
    State(app): State<Arc<App>>,
    caller: Caller,
    Path(id): Path<String>,
    RawQuery(raw): RawQuery,
) -> Answer {
    named_entity(&app, &caller, &id, "search", raw).await
}

async fn named_entity(
    app: &App,
    caller: &Caller,
    blueprint: &str,
    entity: &str,
    raw: Option<String>,
) -> Answer {
    let fields = Fields::query(raw)?;
    let (_, cat) = app.catalog(caller).await?;
    let item = cat
        .entities
        .get(blueprint)
        .and_then(|items| items.get(entity))
        .ok_or(NOT_FOUND)?;
    Ok(Json(
        json!({"ok": true, "entity": fields.project(item.clone())}),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    query: Option<search::Expr>,
    #[serde(default)]
    include: Vec<String>,
    #[serde(default)]
    exclude: Vec<String>,
    limit: Option<usize>,
    from: Option<String>,
}

async fn blueprint_search(
    State(app): State<Arc<App>>,
    caller: Caller,
    Path(id): Path<String>,
    request: Result<Json<Value>, JsonRejection>,
) -> Answer {
    page_search(&app, &caller, &id, request, false).await
}

async fn blueprint_count(
    State(app): State<Arc<App>>,
    caller: Caller,
    Path(id): Path<String>,
    request: Result<Json<Value>, JsonRejection>,
) -> Answer {
    page_search(&app, &caller, &id, request, true).await
}

fn body(request: Result<Json<Value>, JsonRejection>) -> Result<Value, Error> {
    request.map(|Json(v)| v).map_err(|_| BAD_QUERY)
}

async fn page_search(
    app: &App,
    caller: &Caller,
    id: &str,
    request: Result<Json<Value>, JsonRejection>,
    count: bool,
) -> Answer {
    let raw = body(request)?;
    let q: Search = serde_json::from_value(raw.clone()).map_err(|_| BAD_QUERY)?;
    let fields = Fields {
        include: q.include,
        exclude: q.exclude,
    };
    fields.validate()?;
    let limit = q.limit.unwrap_or(200);
    if !(1..=1000).contains(&limit) || q.query.as_ref().is_some_and(|q| !q.verify(&mut 256)) {
        return Err(BAD_QUERY);
    }
    let (snapshot, cat) = app.catalog(caller).await?;
    cat.blueprints.get(id).ok_or(NOT_FOUND)?;
    let matched = cat
        .entities
        .get(id)
        .into_iter()
        .flat_map(|entries| entries.values())
        .filter(|e| q.query.as_ref().is_none_or(|q| q.matches(e)))
        .collect::<Vec<_>>();
    if count {
        return Ok(Json(json!({"ok": true, "count": matched.len()})));
    }
    let visible = matched.iter().map(|e| &e["identifier"]).collect::<Vec<_>>();
    let context = hash(
        &json!([
            caller.user,
            snapshot,
            id,
            raw.get("query"),
            fields.include,
            fields.exclude,
            visible
        ])
        .to_string(),
    );
    let offset = match q.from {
        Some(from) => from
            .split_once('.')
            .filter(|(key, _)| *key == context)
            .and_then(|(_, n)| n.parse::<usize>().ok())
            .filter(|n| *n < matched.len())
            .ok_or(BAD_QUERY)?,
        None => 0,
    };
    let end = (offset + limit).min(matched.len());
    let entities = matched[offset..end]
        .iter()
        .map(|e| fields.project((*e).clone()))
        .collect::<Vec<_>>();
    let mut out = json!({"ok": true, "entities": entities});
    if end < matched.len() {
        out["next"] = json!(format!("{context}.{end}"));
    }
    Ok(Json(out))
}

async fn global_search(
    State(app): State<Arc<App>>,
    caller: Caller,
    RawQuery(raw): RawQuery,
    request: Result<Json<Value>, JsonRejection>,
) -> Answer {
    let fields = Fields::query(raw)?;
    let query: search::Expr = serde_json::from_value(body(request)?).map_err(|_| BAD_QUERY)?;
    if !query.verify(&mut 256) {
        return Err(BAD_QUERY);
    }
    let (_, cat) = app.catalog(&caller).await?;
    let mut blueprints = Vec::new();
    let mut entities = Vec::new();
    for (blueprint, items) in cat.entities {
        let before = entities.len();
        entities.extend(
            items
                .into_values()
                .filter(|e| query.matches(e))
                .map(|e| fields.project(e)),
        );
        if entities.len() > before {
            blueprints.push(blueprint);
        }
    }
    Ok(Json(
        json!({"ok": true, "matchingBlueprints": blueprints, "failedBlueprints": [], "entities": entities}),
    ))
}

async fn unsupported() -> Error {
    Error(
        StatusCode::NOT_IMPLEMENTED,
        "This surface serves Port catalog reads",
    )
}

fn router(app: Arc<App>) -> Router {
    Router::new()
        .route("/v1/blueprints", get(blueprints).fallback(unsupported))
        .route("/v1/blueprints/{id}", get(blueprint).fallback(unsupported))
        .route(
            "/v1/blueprints/{id}/entities",
            get(entities).fallback(unsupported),
        )
        .route(
            "/v1/blueprints/{id}/entities/{entity}",
            get(entity).fallback(unsupported),
        )
        .route(
            "/v1/blueprints/{id}/entities/search",
            get(entity_named_search)
                .post(blueprint_search)
                .fallback(unsupported),
        )
        .route(
            "/v1/blueprints/{id}/entities/search/count",
            post(blueprint_count).fallback(unsupported),
        )
        .route(
            "/v1/entities/search",
            post(global_search).fallback(unsupported),
        )
        .fallback(unsupported)
        .layer(from_fn(|request: Request, next: Next| async move {
            let mut response = next.run(request).await;
            response.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-store"),
            );
            response
        }))
        .with_state(app)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::process::ExitCode {
    let Err(error) = run().await else {
        return std::process::ExitCode::SUCCESS;
    };
    eprintln!("seikika-surface-port: {error}");
    std::process::ExitCode::FAILURE
}

async fn run() -> std::io::Result<()> {
    let surface = Surface::from_env().map_err(std::io::Error::other)?;
    let config = if surface.config().is_null() {
        Config::default()
    } else {
        serde_json::from_value::<Config>(surface.config().clone())
            .map_err(|e| std::io::Error::other(format!("invalid config: {e}")))?
    };
    config.validate().map_err(std::io::Error::other)?;
    let app = Arc::new(App { surface, config });
    app.surface.serve(router(app.clone())).await
}
