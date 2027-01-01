//! Part of `routes.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Hands the request to the oauth-as service and converts its response.
pub(crate) async fn passthrough(
    State(app): State<crate::http::SharedState>,
    request: axum::http::Request<axum::body::Body>,
) -> Response {
    let state = app.oauth.clone();
    let (parts, body) = request.into_parts();
    // The library answers an anonymous /authorize with 403; the host sends
    // the browser to its login page first and returns it to the same URI.
    let path = parts.uri.path().to_string();
    if path == "/authorize" && session_subject(&state, &parts.headers).is_none() {
        let next = percent_encode(&parts.uri.to_string());
        return redirect(&format!("/oauth/login?next={next}"));
    }
    if path == "/register" {
        let ip = client_ip(&parts.headers);
        let mut hits = state
            .register_hits
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let now = std::time::Instant::now();
        // Entries older than a minute go, together with their empty keys.
        hits.retain(|_, window| {
            window.retain(|t| now.duration_since(*t) < std::time::Duration::from_secs(60));
            !window.is_empty()
        });
        let window = hits.entry(ip).or_default();
        if window.len() >= 30 {
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }
        window.push(now);
    }
    // The consent page names the client by its registered name. The
    // approval resolver of the library is synchronous, so the name is read
    // from the store here, on the request that will show the page, and kept
    // for a few minutes in a bounded memo.
    if path == "/authorize" {
        cache_client_name(&state, &parts.uri).await;
    }
    let bytes = axum::body::to_bytes(body, 1024 * 1024)
        .await
        .unwrap_or_default();
    let mut builder = http::Request::builder().method(parts.method).uri(parts.uri);
    for (name, value) in parts.headers.iter() {
        builder = builder.header(name, value);
    }
    let request = match builder.body(oauth_as::http::Body::from(bytes)) {
        Ok(request) => request,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    let response = state.service.handle(request).await;
    convert(response)
}
pub(crate) async fn login_submit(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    axum::extract::Form(form): axum::extract::Form<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    let lang = Lang::from_headers(&headers);
    let next = sanitize_next(form.get("next").map(String::as_str));
    let email = form.get("email").cloned().unwrap_or_default();
    let password = form.get("password").cloned().unwrap_or_default();
    let mut registered = false;
    if form.get("action").map(String::as_str) == Some("register") {
        // Password sign-up, proxied into TrailBase; the account is created
        // here, inside the connection (MCP-3165-1).
        if let Err(e) = state.trailbase.register_password(&email, &password).await {
            return html(login_page(lang, &next, Some(register_failed_key(&e))));
        }
        registered = true;
    }
    match state.trailbase.login_password(&email, &password).await {
        Ok(session) => {
            if let Err(e) = state.session_store.save(&session).await {
                tracing::warn!(error = %e, "storing the TrailBase session failed");
                return html(login_page(lang, &next, Some("login_failed")));
            }
            let sid = state.sessions.create(session.claims.sub.clone());
            let mut response = redirect(&next);
            response.headers_mut().insert(
                axum::http::header::SET_COOKIE,
                cookie_header(&state.issuer, SESSION_COOKIE, &sid),
            );
            response
        },
        Err(TrailBaseError::Status { status: 401, .. }) => {
            // A fresh sign-up that cannot log in yet: the upstream wants the
            // email confirmed first, the password is not to blame. A plain
            // sign-in failure cannot tell a wrong password from an
            // unconfirmed email (the upstream answers both with the same
            // empty 401), so the page names both.
            let key = if registered {
                "register_confirm_email"
            } else {
                "login_failed_or_unconfirmed"
            };
            html(login_page(lang, &next, Some(key)))
        },
        Err(e) => {
            tracing::warn!(error = %e, "TrailBase password login failed");
            html(login_page(lang, &next, Some("login_failed")))
        },
    }
}
pub(crate) async fn trailbase_callback(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let state = app.oauth.clone();
    let lang = Lang::from_headers(&headers);
    if let Some(error) = query.get("error").filter(|e| !e.is_empty()) {
        tracing::warn!(error, "provider login refused");
        let next = sanitize_next(None);
        return html(login_page(lang, &next, Some("provider_refused")));
    }
    let Some(code) = query.get("code").cloned() else {
        let next = sanitize_next(None);
        return html(login_page(lang, &next, Some("provider_no_code")));
    };
    let Some(pending) =
        cookie(&headers, PENDING_COOKIE).and_then(|id| state.sessions.take_pending(&id))
    else {
        let next = sanitize_next(None);
        return html(login_page(lang, &next, Some("login_expired")));
    };
    match state
        .trailbase
        .exchange_code(&code, &pending.verifier)
        .await
    {
        Ok(session) => {
            if let Err(e) = state.session_store.save(&session).await {
                tracing::warn!(error = %e, "storing the TrailBase session failed");
                return html(login_page(lang, &pending.next, Some("login_failed")));
            }
            let sid = state.sessions.create(session.claims.sub.clone());
            let mut response = redirect(&pending.next);
            response.headers_mut().insert(
                axum::http::header::SET_COOKIE,
                cookie_header(&state.issuer, SESSION_COOKIE, &sid),
            );
            response
        },
        Err(e) => {
            tracing::warn!(error = %e, "TrailBase code exchange failed");
            html(login_page(lang, &pending.next, Some("login_failed")))
        },
    }
}
/// The consent decision: a one-shot approval recorded by the consent page
/// wins; a remembered consent that already covers the request approves;
/// anything else renders the consent page.
pub fn approval_decision(host: &Arc<HostState>, req: &ApprovalRequest<'_>) -> ApprovalDecision {
    let sessions: &Sessions = &host.sessions;
    let key = approval_key(req.client_id.as_str(), &req.scope.to_string());
    let Some(sid) = cookie(req.headers, SESSION_COOKIE) else {
        return ApprovalDecision::Deny;
    };
    if let Some(decision) = sessions.take_approval(&sid, &key) {
        return match decision {
            Decision::Deny => ApprovalDecision::Deny,
            Decision::Approve => ApprovalDecision::Approve,
            Decision::Remember => ApprovalDecision::ApproveAndRemember,
        };
    }
    if let Some(remembered) = req.remembered {
        if remembered.covers(
            req.scope,
            req.resource,
            oauth_as::consent::RequestedDetails::none(),
        ) {
            return ApprovalDecision::Approve;
        }
    }
    let csrf = sessions.csrf(&sid).unwrap_or_default();
    let lang = Lang::from_headers(req.headers);
    // The client is shown by its registered name (read from the store on
    // this request), the id stays for reference.
    let client_id = req.client_id.as_str().to_string();
    let client_name = host
        .client_names
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&client_id)
        .filter(|(at, _)| at.elapsed() < CLIENT_NAME_TTL)
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| client_id.clone());
    let page = consent_page(
        lang,
        req.client_id.as_str(),
        &client_name,
        &req.scope.to_string(),
        &req.uri.to_string(),
        &csrf,
    );
    let response = http::Response::builder()
        .header(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(oauth_as::http::Body::from(page.into_bytes()))
        .unwrap_or_else(|_| http::Response::new(oauth_as::http::Body::empty()));
    ApprovalDecision::Respond(Box::new(response))
}
pub(crate) async fn connections(
    State(app): State<crate::http::SharedState>,
    headers: HeaderMap,
) -> Response {
    let state = app.oauth.clone();
    let lang = Lang::from_headers(&headers);
    let Some(sid) = cookie(&headers, SESSION_COOKIE) else {
        return redirect("/oauth/login?next=/oauth/connections");
    };
    let Some(subject) = state.sessions.subject(&sid) else {
        return redirect("/oauth/login?next=/oauth/connections");
    };
    let csrf = state.sessions.csrf(&sid).unwrap_or_default();
    let consents = match state.server.store().consents_for_subject(&subject).await {
        Ok(consents) => consents,
        Err(e) => {
            tracing::warn!(error = %e, "listing consents failed");
            Vec::new()
        },
    };
    let mut rows = Vec::new();
    for consent in &consents {
        let name = match state.server.store().get_client(&consent.client_id).await {
            Ok(Some(client)) => client
                .name
                .clone()
                .unwrap_or_else(|| consent.client_id.as_str().to_string()),
            _ => consent.client_id.as_str().to_string(),
        };
        rows.push(super::super::pages::ConnectionRow {
            client_name: name,
            scope: consent.scope.to_string(),
            consent_id: consent.consent_id.to_string(),
            granted_at: chrono::DateTime::<chrono::Utc>::from(consent.granted_at)
                .date_naive()
                .to_string(),
        });
    }
    html(connections_page(lang, &rows, &csrf, None))
}
