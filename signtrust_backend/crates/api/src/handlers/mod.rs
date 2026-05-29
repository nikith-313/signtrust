pub mod auth;
pub mod organizations;
pub mod documents;
pub mod signatures;
pub mod signing_requests;

pub use auth::register_company;
pub use auth::login;
pub use auth::logout;
pub use auth::change_password;
pub use auth::me;
pub use auth::Claims;
pub use organizations::create_organization;
pub use organizations::invite_member;
pub use organizations::list_organizations;
pub use organizations::list_members;
pub use documents::upload_document;
pub use documents::assign_document;
pub use documents::list_my_documents;
pub use documents::get_document;
pub use documents::download_document;
pub use signatures::submit_signature;
pub use signatures::verify_signature;
pub use signing_requests::create_signing_request;
pub use signing_requests::my_signing_requests;
pub use organizations::deactivate_member;
pub use auth::generate_invite_token;
pub use auth::accept_invite;
pub use documents::list_company_documents;
pub use organizations::get_dashboard_stats;
pub use organizations::generate_org_invite_link;
pub use organizations::join_org_via_link;

use axum::{extract::Extension, Json};
use crate::middleware::AuthUser;

pub async fn dashboard(
    Extension(auth_user): Extension<AuthUser>,
) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "message": "Welcome to your dashboard",
        "user_id": auth_user.user_id,
        "company_id": auth_user.company_id,
        "role": auth_user.role,
    }))
}