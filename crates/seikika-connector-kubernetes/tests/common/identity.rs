//! Stand-ins for the services that managed clusters sign in through: AWS STS and container
//! credentials, Google's metadata server and Microsoft Entra ID. Each checks the request against
//! the provider's documentation and answers in its documented form. None was recorded from a real
//! cloud account.

#![allow(dead_code)]

use axum::Router;
use axum::body::Bytes;
use axum::extract::RawQuery;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::json;

/// What the pod's projected token file holds.
pub const POD_TOKEN: &str = "eyJ.pod-canary-token.sig";
/// Every secret the stand-ins hand out contains this.
pub const CANARY: &str = "canary";
pub const ACCESS_TOKEN: &str = "ya29.access-canary-token";

fn has(body: &Bytes, fields: &[&str]) -> bool {
    let body = String::from_utf8_lossy(body);
    let sent: Vec<&str> = body.split('&').collect();
    sent.len() == fields.len() && fields.iter().all(|f| sent.contains(f))
}

/// https://docs.aws.amazon.com/STS/latest/APIReference/API_AssumeRoleWithWebIdentity.html
async fn sts(body: Bytes) -> Response {
    let good = has(
        &body,
        &[
            "Action=AssumeRoleWithWebIdentity",
            "Version=2011-06-15",
            "RoleArn=arn%3Aaws%3Aiam%3A%3A123456789012%3Arole%2Fseikika",
            "RoleSessionName=seikika-connector-kubernetes",
            "WebIdentityToken=eyJ.pod-canary-token.sig",
            "DurationSeconds=900",
        ],
    );
    if !good {
        let refusal = "<ErrorResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\"><Error><Type>Sender</Type><Code>AccessDenied</Code><Message>Not authorized to perform sts:AssumeRoleWithWebIdentity</Message></Error></ErrorResponse>";
        return (StatusCode::FORBIDDEN, refusal).into_response();
    }
    "<AssumeRoleWithWebIdentityResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\"><AssumeRoleWithWebIdentityResult><Credentials><SessionToken>session-canary/a+b==</SessionToken><SecretAccessKey>secret-canary/key</SecretAccessKey><Expiration>2026-12-25T10:00:00Z</Expiration><AccessKeyId>ASIASTS</AccessKeyId></Credentials></AssumeRoleWithWebIdentityResult></AssumeRoleWithWebIdentityResponse>".into_response()
}

async fn container(headers: HeaderMap) -> Response {
    let sent = headers.get("authorization").and_then(|h| h.to_str().ok());
    if sent != Some(POD_TOKEN) {
        // A service that repeats the credential it refuses.
        let body = json!({"message": format!("bad token {}", sent.unwrap_or_default())});
        return (StatusCode::UNAUTHORIZED, axum::Json(body)).into_response();
    }
    axum::Json(
        json!({"AccessKeyId": "ASIAPOD", "SecretAccessKey": "secret-canary",
        "Token": "session-canary", "Expiration": "2026-12-25T10:00:00Z"}),
    )
    .into_response()
}

/// The request that google-auth 2.63.7 makes for the scopes of gke-gcloud-auth-plugin.
async fn google(RawQuery(query): RawQuery, headers: HeaderMap) -> Response {
    let scopes = "scopes=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcloud-platform%2Chttps%3A%2F%2Fwww.googleapis.com%2Fauth%2Fuserinfo.email";
    if headers.get("metadata-flavor").is_none_or(|h| h != "Google")
        || query.as_deref() != Some(scopes)
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    axum::Json(json!({"access_token": ACCESS_TOKEN, "expires_in": 3599, "token_type": "Bearer"}))
        .into_response()
}

/// https://learn.microsoft.com/entra/identity-platform/v2-oauth2-client-creds-grant-flow
/// The fields are those that azure-identity sends for a workload identity, and the refusal has the
/// form that login.microsoftonline.com answered on 2026-12-26.
async fn entra(body: Bytes) -> Response {
    let good = has(
        &body,
        &[
            "grant_type=client_credentials",
            "client_id=1111-2222",
            "scope=6dae42f8-4368-4678-94ff-3960e28e3630%2F.default",
            "client_assertion_type=urn%3Aietf%3Aparams%3Aoauth%3Aclient-assertion-type%3Ajwt-bearer",
            "client_assertion=eyJ.pod-canary-token.sig",
        ],
    );
    if !good {
        let body = json!({"error": "invalid_client", "error_description":
            "AADSTS700213: No matching federated identity record found. Trace ID: 0000 Correlation ID: 0000 Timestamp: 2026-12-26 02:08:17Z"});
        return (StatusCode::UNAUTHORIZED, axum::Json(body)).into_response();
    }
    axum::Json(json!({"token_type": "Bearer", "expires_in": 3599, "access_token": ACCESS_TOKEN}))
        .into_response()
}

pub async fn serve() -> String {
    let router = Router::new()
        .route("/", post(sts))
        .route("/v1/credentials", get(container))
        .route(
            "/computeMetadata/v1/instance/service-accounts/default/token",
            get(google),
        )
        .route("/my-tenant/oauth2/v2.0/token", post(entra));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(async move { axum::serve(listener, router).await });
    url
}
