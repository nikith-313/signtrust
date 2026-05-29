use axum::{routing::{post, get}, Router};
use crate::AppState;
use crate::handlers::{
    register_company, login, logout, change_password, me, dashboard,
    create_organization, invite_member, list_organizations, list_members, deactivate_member,
    upload_document, assign_document, list_my_documents, get_document, download_document,
    submit_signature, verify_signature, list_company_documents,
    create_signing_request, my_signing_requests,generate_invite_token, accept_invite,
    get_dashboard_stats,generate_org_invite_link, join_org_via_link,
};

pub fn app_router() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register_company))
        .route("/auth/accept-invite", post(accept_invite))
        .route("/join-org", post(join_org_via_link))
        
}

/// B16 — login is exposed as its own router so a per-IP rate-limit layer can
/// be attached to it without affecting other public routes.
pub fn login_router() -> Router<AppState> {
    Router::new().route("/auth/login", post(login))
}

pub fn protected_router() -> Router<AppState> {
    Router::new()
        .route("/auth/logout", post(logout))
        .route("/auth/change-password", post(change_password))
        .route("/me", get(me))
        .route("/dashboard", get(dashboard))
        .route("/organizations", post(create_organization))
        .route("/organizations", get(list_organizations))
        .route("/organizations/invite", post(invite_member))
        .route("/members", get(list_members))
        .route("/members/:id/deactivate", post(deactivate_member))
        .route("/documents", post(upload_document))
        .route("/documents/mine", get(list_my_documents))
        .route("/documents/:id", get(get_document))
        .route("/documents/:id/file", get(download_document))
        .route("/documents/:id/assign", post(assign_document))
        .route("/documents/:id/sign", post(submit_signature))
        .route("/documents/:id/verify", get(verify_signature))
        .route("/signing-requests", post(create_signing_request))
        .route("/signing-requests/mine", get(my_signing_requests))
        .route("/members/:id/invite-token", post(generate_invite_token))
        .route("/documents/company", get(list_company_documents))
        .route("/stats", get(get_dashboard_stats))
        .route("/organizations/:id/invite-link", post(generate_org_invite_link))
}