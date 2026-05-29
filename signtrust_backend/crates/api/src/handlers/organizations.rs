use axum::{
    extract::State,
    extract::Extension,
    extract::Path,
    extract::Query,
    http::StatusCode,
    Json,
};
use argon2::{Argon2, PasswordHasher};
use argon2::password_hash::{rand_core::OsRng, SaltString};
use uuid::Uuid;
use serde_json;

use crate::middleware::{AuthUser, require_role};
use crate::models::{
    CreateOrgRequest, OrgResponse,
    InviteMemberRequest, InviteResponse,
    MemberResponse, MemberOrgRef,
    ErrorResponse, Pagination, PaginatedResponse,
};
use crate::AppState;

pub async fn create_organization(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Json(body): Json<CreateOrgRequest>,
) -> Result<(StatusCode, Json<OrgResponse>), (StatusCode, Json<ErrorResponse>)> {

    require_role(&auth_user, &["top_admin"])?;

    let org_id = Uuid::new_v4();
    let user_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() })
    ))?;
    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;

    let org = sqlx::query!(
        "INSERT INTO organizations (id, company_id, name, description, created_by)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, name, description, created_at",
        org_id,
        company_id,
        body.name,
        body.description,
        user_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("create_organization: insert failed: {}", e);
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Failed to create organization (name may already exist)".to_string() })
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(OrgResponse {
            id: org.id.to_string(),
            name: org.name,
            description: org.description,
            created_at: org.created_at,
        })
    ))
}

pub async fn invite_member(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Json(body): Json<InviteMemberRequest>,
) -> Result<(StatusCode, Json<InviteResponse>), (StatusCode, Json<ErrorResponse>)> {

    require_role(&auth_user, &["top_admin"])?;

    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;
    let org_id = Uuid::parse_str(&body.org_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid org id".to_string() })
    ))?;

    // B5 — verify the org belongs to the caller's company
    let org_exists = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM organizations WHERE id = $1 AND company_id = $2)",
        org_id, company_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("invite_member: org lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .unwrap_or(false);
    if !org_exists {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse { error: "Organization not found".to_string() })
        ));
    }

    if !["admin", "member"].contains(&body.role.as_str()) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Role must be admin or member".to_string() })
        ));
    }

    let user_id = Uuid::new_v4();
    let temp_password = Uuid::new_v4().to_string();
    let salt = SaltString::generate(&mut OsRng);
    let password_hash = Argon2::default()
        .hash_password(temp_password.as_bytes(), &salt)
        .map_err(|_| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: "Failed to hash password".to_string() })
        ))?
        .to_string();

    sqlx::query!(
        "INSERT INTO users (id, company_id, email, full_name, password_hash, role)
         VALUES ($1, $2, $3, $4, $5, $6)",
        user_id,
        company_id,
        body.email,
        body.full_name,
        password_hash,
        body.role,
    )
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("invite_member: insert user failed: {}", e);
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "User already exists".to_string() })
        )
    })?;

    sqlx::query!(
        "INSERT INTO user_organizations (user_id, org_id) VALUES ($1, $2)",
        user_id,
        org_id,
    )
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("invite_member: add to org failed: {}", e);
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Failed to add to org".to_string() })
        )
    })?;

    if body.role == "admin" {
        sqlx::query!(
            "INSERT INTO admin_organizations (user_id, org_id) VALUES ($1, $2)",
            user_id,
            org_id,
        )
        .execute(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("invite_member: assign admin failed: {}", e);
            (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse { error: "Failed to assign admin".to_string() })
            )
        })?;
    }

    Ok((
        StatusCode::CREATED,
        Json(InviteResponse {
            message: format!("User {} invited successfully", body.email),
            user_id: user_id.to_string(),
            temp_password,
        })
    ))
}

pub async fn list_organizations(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Query(page): Query<Pagination>,
) -> Result<(StatusCode, Json<PaginatedResponse<OrgResponse>>), (StatusCode, Json<ErrorResponse>)> {

    require_role(&auth_user, &["top_admin", "admin"])?;

    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;

    let (limit, offset) = page.resolved();

    let total = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM organizations WHERE company_id = $1",
        company_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("list_organizations: count failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to fetch organizations".to_string() }))
    })?
    .unwrap_or(0);

    let orgs = sqlx::query!(
        "SELECT id, name, description, created_at
         FROM organizations WHERE company_id = $1
         ORDER BY created_at DESC
         LIMIT $2 OFFSET $3",
        company_id, limit, offset,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("list_organizations: query failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: "Failed to fetch organizations".to_string() })
        )
    })?;

    let items = orgs.into_iter().map(|o| OrgResponse {
        id: o.id.to_string(),
        name: o.name,
        description: o.description,
        created_at: o.created_at,
    }).collect();

    Ok((StatusCode::OK, Json(PaginatedResponse { items, total, limit, offset })))
}
pub async fn deactivate_member(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Path(user_id): Path<String>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<ErrorResponse>)> {

    require_role(&auth_user, &["top_admin"])?;

    let target_user_id = Uuid::parse_str(&user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() })
    ))?;
    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;
    let acting_user_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid acting user id".to_string() })
    ))?;

    // B4 — disallow self-deactivation outright
    if target_user_id == acting_user_id {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "You cannot deactivate yourself".to_string() })
        ));
    }

    // B4 — make sure we don't strand the company without any active top_admin.
    // Look up the target's role (scoped to this tenant); if they're a top_admin,
    // count remaining active top_admins and refuse if this would leave zero.
    let target = sqlx::query!(
        "SELECT role FROM users WHERE id = $1 AND company_id = $2 AND status = 'active'",
        target_user_id, company_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("deactivate_member: lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .ok_or((
        StatusCode::NOT_FOUND,
        Json(ErrorResponse { error: "Member not found".to_string() })
    ))?;

    if target.role == "top_admin" {
        let remaining = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM users
             WHERE company_id = $1 AND role = 'top_admin'
               AND status = 'active' AND id <> $2",
            company_id, target_user_id,
        )
        .fetch_one(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("deactivate_member: top_admin count failed: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
        })?
        .unwrap_or(0);
        if remaining == 0 {
            return Err((
                StatusCode::CONFLICT,
                Json(ErrorResponse { error: "Cannot deactivate the last top_admin".to_string() })
            ));
        }
    }

    sqlx::query!(
        "UPDATE users SET status = 'deactivated'
         WHERE id = $1 AND company_id = $2",
        target_user_id, company_id,
    )
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("deactivate_member: update failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to deactivate user".to_string() }))
    })?;

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "message": "Member deactivated successfully",
            "user_id": user_id,
        }))
    ))
}
/// GET /members?org_id=&status=&limit=&offset= — list members of the caller's company.
/// Optional `org_id` filter restricts to members of that org.
/// Optional `status` ("active" | "inactive" | "all") defaults to "active".
pub async fn list_members(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Query(params): Query<MemberListParams>,
) -> Result<(StatusCode, Json<PaginatedResponse<MemberResponse>>), (StatusCode, Json<ErrorResponse>)> {
    require_role(&auth_user, &["top_admin", "admin"])?;

    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;

    let org_filter = match params.org_id.as_deref() {
        Some(s) => Some(Uuid::parse_str(s).map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid org id".to_string() })
        ))?),
        None => None,
    };

    if let Some(org_id) = org_filter {
        let in_company = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM organizations WHERE id = $1 AND company_id = $2)",
            org_id, company_id,
        )
        .fetch_one(&state.db).await
        .map_err(|e| {
            tracing::error!("list_members: org check failed: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
        })?
        .unwrap_or(false);
        if !in_company {
            return Err((StatusCode::NOT_FOUND, Json(ErrorResponse { error: "Organization not found".to_string() })));
        }
    }

    let status_filter: Option<&str> = match params.status.as_deref() {
        Some("all") => None,
        Some(s) if s == "active" || s == "inactive" => Some(s),
        Some(_) => return Err((StatusCode::BAD_REQUEST, Json(ErrorResponse { error: "status must be active|inactive|all".to_string() }))),
        None => Some("active"),
    };

    let (limit, offset) = Pagination { limit: params.limit, offset: params.offset }.resolved();

    // Count and fetch with the same filter set, using NULL-as-no-filter trick.
    let total = sqlx::query_scalar!(
        r#"SELECT COUNT(*) FROM users u
           WHERE u.company_id = $1
             AND ($2::text IS NULL OR u.status = $2)
             AND ($3::uuid IS NULL OR EXISTS (
                SELECT 1 FROM user_organizations uo
                WHERE uo.user_id = u.id AND uo.org_id = $3
             ))"#,
        company_id, status_filter, org_filter,
    )
    .fetch_one(&state.db).await
    .map_err(|e| {
        tracing::error!("list_members: count failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .unwrap_or(0);

    let rows = sqlx::query!(
        r#"SELECT u.id, u.email, u.full_name, u.role, u.status, u.created_at
           FROM users u
           WHERE u.company_id = $1
             AND ($2::text IS NULL OR u.status = $2)
             AND ($3::uuid IS NULL OR EXISTS (
                SELECT 1 FROM user_organizations uo
                WHERE uo.user_id = u.id AND uo.org_id = $3
             ))
           ORDER BY u.full_name
           LIMIT $4 OFFSET $5"#,
        company_id, status_filter, org_filter, limit, offset,
    )
    .fetch_all(&state.db).await
    .map_err(|e| {
        tracing::error!("list_members: query failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?;

    let user_ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();

    let memberships = if user_ids.is_empty() {
        Vec::new()
    } else {
        sqlx::query!(
            r#"SELECT uo.user_id, o.id AS org_id, o.name AS org_name
               FROM user_organizations uo
               JOIN organizations o ON o.id = uo.org_id
               WHERE uo.user_id = ANY($1) AND o.company_id = $2
               ORDER BY o.name"#,
            &user_ids, company_id,
        )
        .fetch_all(&state.db).await
        .map_err(|e| {
            tracing::error!("list_members: memberships failed: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
        })?
    };

    let items: Vec<MemberResponse> = rows.into_iter().map(|u| {
        let orgs = memberships.iter()
            .filter(|m| m.user_id == u.id)
            .map(|m| MemberOrgRef { id: m.org_id.to_string(), name: m.org_name.clone() })
            .collect();
        MemberResponse {
            user_id: u.id.to_string(),
            email: u.email,
            full_name: u.full_name,
            role: u.role,
            status: u.status,
            created_at: u.created_at,
            organizations: orgs,
        }
    }).collect();

    Ok((StatusCode::OK, Json(PaginatedResponse { items, total, limit, offset })))
}

#[derive(Debug, serde::Deserialize)]
pub struct MemberListParams {
    pub org_id: Option<String>,
    pub status: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}
pub async fn get_dashboard_stats(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<ErrorResponse>)> {

    require_role(&auth_user, &["top_admin", "admin"])?;

    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;

    // total organizations
    let org_count = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM organizations WHERE company_id = $1",
        company_id,
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(Some(0))
    .unwrap_or(0);

    // total members
    let member_count = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM users WHERE company_id = $1 AND status = 'active'",
        company_id,
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(Some(0))
    .unwrap_or(0);

    // total documents
    let doc_count = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM documents WHERE company_id = $1",
        company_id,
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(Some(0))
    .unwrap_or(0);

    // total signatures
    let sig_count = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM signatures s
         JOIN documents d ON s.document_id = d.id
         WHERE d.company_id = $1",
        company_id,
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(Some(0))
    .unwrap_or(0);

    // pending signing requests
    let pending_count = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM signing_requests sr
         JOIN documents d ON sr.document_id = d.id
         WHERE d.company_id = $1 AND sr.status = 'pending'",
        company_id,
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(Some(0))
    .unwrap_or(0);

    // signed signing requests
    let signed_count = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM signing_requests sr
         JOIN documents d ON sr.document_id = d.id
         WHERE d.company_id = $1 AND sr.status = 'signed'",
        company_id,
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(Some(0))
    .unwrap_or(0);

    // per document signing progress
    let doc_progress = sqlx::query!(
        "SELECT d.id, d.title,
                COUNT(DISTINCT sr.id) as required,
                COUNT(DISTINCT s.id) as signed
         FROM documents d
         LEFT JOIN signing_requests sr ON d.id = sr.document_id
         LEFT JOIN signatures s ON d.id = s.document_id
         WHERE d.company_id = $1
         GROUP BY d.id
         ORDER BY d.created_at DESC
         LIMIT 5",
        company_id,
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let documents: Vec<serde_json::Value> = doc_progress.into_iter().map(|d| {
        let required = d.required.unwrap_or(0);
        let signed = d.signed.unwrap_or(0);
        let percentage = if required > 0 {
            (signed * 100) / required
        } else {
            0
        };
        serde_json::json!({
            "id": d.id.to_string(),
            "title": d.title,
            "required": required,
            "signed": signed,
            "percentage": percentage,
        })
    }).collect();

    Ok((StatusCode::OK, Json(serde_json::json!({
        "org_count": org_count,
        "member_count": member_count,
        "doc_count": doc_count,
        "sig_count": sig_count,
        "pending_count": pending_count,
        "signed_count": signed_count,
        "documents": documents,
    }))))
}
// ── Generate org invite link (top_admin only) ─────────────────

pub async fn generate_org_invite_link(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    axum::extract::Path(org_id): axum::extract::Path<String>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<ErrorResponse>)> {

    require_role(&auth_user, &["top_admin", "admin"])?;

    let org_uuid = Uuid::parse_str(&org_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid org id".to_string() })
    ))?;
    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;
    let user_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() })
    ))?;

    // verify org belongs to this company
    let org_exists = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM organizations WHERE id = $1 AND company_id = $2)",
        org_uuid, company_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("generate_org_invite_link: org lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .unwrap_or(false);

    if !org_exists {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse { error: "Organization not found".to_string() })
        ));
    }

    // generate token
    let token = Uuid::new_v4().to_string() + "-" + &Uuid::new_v4().to_string();
    let expires_at = chrono::Utc::now()
        .checked_add_signed(chrono::Duration::days(7))
        .unwrap();

    // delete any existing unused links for this org
    sqlx::query!(
        "DELETE FROM org_invite_links WHERE org_id = $1",
        org_uuid,
    )
    .execute(&state.db)
    .await
    .ok();

    // insert new link
    sqlx::query!(
        "INSERT INTO org_invite_links (org_id, company_id, token, created_by, expires_at)
         VALUES ($1, $2, $3, $4, $5)",
        org_uuid, company_id, token, user_id, expires_at,
    )
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("generate_org_invite_link: insert failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to create invite link".to_string() }))
    })?;

    let app_url = std::env::var("APP_URL")
        .unwrap_or_else(|_| "http://localhost:5173".to_string());
    let invite_link = format!("{}/join-org?token={}", app_url, token);

    Ok((StatusCode::CREATED, Json(serde_json::json!({
        "invite_link": invite_link,
        "expires_in_days": 7,
        "token": token,
    }))))
}

// ── Join org via invite link (public) ─────────────────────────

pub async fn join_org_via_link(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<ErrorResponse>)> {

    let token = body["token"].as_str().ok_or((
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Token is required".to_string() })
    ))?;

    let email = body["email"].as_str().ok_or((
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Email is required".to_string() })
    ))?;

    let password = body["password"].as_str().ok_or((
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Password is required".to_string() })
    ))?;

    let full_name = body["full_name"].as_str().unwrap_or("New Member");

    // find and validate the invite link
    let invite = sqlx::query!(
        "SELECT id, org_id, company_id, expires_at, use_count, max_uses, role
         FROM org_invite_links WHERE token = $1",
        token,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("join_org_via_link: lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .ok_or((
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid invite link".to_string() })
    ))?;

    // check expiry
    if invite.expires_at < chrono::Utc::now() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invite link has expired".to_string() })
        ));
    }

    // check max uses
    if let Some(max) = invite.max_uses {
        if invite.use_count >= max {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse { error: "Invite link has reached its maximum uses".to_string() })
            ));
        }
    }

    // check if user already exists in this company
    let existing_user = sqlx::query!(
        "SELECT id FROM users WHERE email = $1 AND company_id = $2",
        email, invite.company_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("join_org_via_link: user lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?;

    let user_id = if let Some(existing) = existing_user {
        // user exists — just add to org
        existing.id
    } else {
        // create new user
        if password.len() < 8 || password.len() > 128 {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse { error: "Password must be between 8 and 128 characters".to_string() })
            ));
        }

        let salt = argon2::password_hash::SaltString::generate(
            &mut argon2::password_hash::rand_core::OsRng
        );
        let password_hash = argon2::Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map_err(|_| (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse { error: "Failed to hash password".to_string() })
            ))?
            .to_string();

        let new_user_id = Uuid::new_v4();
        sqlx::query!(
            "INSERT INTO users (id, company_id, email, full_name, password_hash, role)
             VALUES ($1, $2, $3, $4, $5, $6)",
            new_user_id, invite.company_id, email, full_name,
            password_hash, invite.role,
        )
        .execute(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("join_org_via_link: insert user failed: {}", e);
            (StatusCode::BAD_REQUEST, Json(ErrorResponse { error: "Email already exists".to_string() }))
        })?;

        new_user_id
    };

    // add to org — ignore if already a member
    sqlx::query!(
        "INSERT INTO user_organizations (user_id, org_id)
         VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
        user_id, invite.org_id,
    )
    .execute(&state.db)
    .await
    .ok();

    // increment use count
    sqlx::query!(
        "UPDATE org_invite_links SET use_count = use_count + 1 WHERE id = $1",
        invite.id,
    )
    .execute(&state.db)
    .await
    .ok();

    Ok((StatusCode::OK, Json(serde_json::json!({
        "message": "Successfully joined the organization",
        "user_id": user_id.to_string(),
    }))))
}
