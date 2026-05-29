use argon2::password_hash::{rand_core::OsRng, PasswordHash, SaltString};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use axum::{extract::State, http::StatusCode, Json};
use chrono;
use jsonwebtoken::{encode, EncodingKey, Header};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use axum::extract::Extension;
use crate::middleware::{AuthUser, require_role};
use crate::models::{
    ChangePasswordRequest, ErrorResponse, LoginRequest, LoginResponse,
    MeOrgMembership, MeResponse, RegisterCompanyRequest, RegisterCompanyResponse,
    AcceptInviteRequest, AcceptInviteResponse,
    InviteTokenResponse,
};

use crate::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub company_id: String,
    pub role: String,
    pub exp: usize,
    /// B20 — unique JWT id, used by the revocation table.
    pub jti: String,
}

pub async fn register_company(
    State(state): State<AppState>,
    Json(body): Json<RegisterCompanyRequest>,
) -> Result<(StatusCode, Json<RegisterCompanyResponse>), (StatusCode, Json<ErrorResponse>)> {
    // B15 — basic password policy: min 8, max 128 (Argon2 DoS guard)
    if body.password.len() < 8 || body.password.len() > 128 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Password must be between 8 and 128 characters".to_string(),
            }),
        ));
    }

    let salt = SaltString::generate(&mut OsRng);
    let password_hash = Argon2::default()
        .hash_password(body.password.as_bytes(), &salt)
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "Failed to hash password".to_string(),
                }),
            )
        })?
        .to_string();

    let company_id = Uuid::new_v4();
    let user_id = Uuid::new_v4();

    sqlx::query!(
        "INSERT INTO companies (id, name, domain) VALUES ($1, $2, $3)",
        company_id,
        body.company_name,
        body.domain,
    )
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("register_company: insert company failed: {}", e);
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Company already exists".to_string(),
            }),
        )
    })?;

    sqlx::query!(
        "INSERT INTO users (id, company_id, email, full_name, password_hash, role)
         VALUES ($1, $2, $3, $4, $5, 'top_admin')",
        user_id,
        company_id,
        body.email,
        body.full_name,
        password_hash,
    )
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("register_company: insert user failed: {}", e);
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "User already exists".to_string(),
            }),
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(RegisterCompanyResponse {
            message: "Company registered successfully".to_string(),
            company_id: company_id.to_string(),
            user_id: user_id.to_string(),
        }),
    ))
}

pub async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginRequest>,
) -> Result<(StatusCode, Json<LoginResponse>), (StatusCode, Json<ErrorResponse>)> {
    let user = sqlx::query!(
        "SELECT id, company_id, email, password_hash, role
     FROM users WHERE email = $1 AND status = 'active'",
        body.email,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("login: lookup failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Database error".to_string(),
            }),
        )
    })?
    .ok_or((
        StatusCode::UNAUTHORIZED,
        Json(ErrorResponse {
            error: "Invalid email or password".to_string(),
        }),
    ))?;

    let parsed_hash = PasswordHash::new(&user.password_hash).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Password error".to_string(),
            }),
        )
    })?;

    Argon2::default()
        .verify_password(body.password.as_bytes(), &parsed_hash)
        .map_err(|_| {
            (
                StatusCode::UNAUTHORIZED,
                Json(ErrorResponse {
                    error: "Invalid email or password".to_string(),
                }),
            )
        })?;

    let expiry = chrono::Utc::now()
        .checked_add_signed(chrono::Duration::hours(24))
        .unwrap()
        .timestamp() as usize;

    let claims = Claims {
        sub: user.id.to_string(),
        company_id: user.company_id.to_string(),
        role: user.role.clone(),
        exp: expiry,
        jti: Uuid::new_v4().to_string(),
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.jwt_secret.as_bytes()),
    )
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Failed to create token".to_string(),
            }),
        )
    })?;

    Ok((
        StatusCode::OK,
        Json(LoginResponse {
            message: "Login successful".to_string(),
            token,
            role: user.role,
            user_id: user.id.to_string(),
            company_id: user.company_id.to_string(),
        }),
    ))
}

/// B20 — revoke the caller's current token.
/// `auth_middleware` injects the validated `Claims` into request extensions.
pub async fn logout(
    State(state): State<AppState>,
    axum::Extension(claims): axum::Extension<Claims>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<ErrorResponse>)> {
    let jti = match Uuid::parse_str(&claims.jti) {
        Ok(j) => j,
        Err(_) => {
            // Tokens issued before B20 won't have a parseable jti.
            return Ok((
                StatusCode::OK,
                Json(serde_json::json!({ "message": "Logged out (legacy token)" })),
            ));
        }
    };
    let user_id = Uuid::parse_str(&claims.sub).ok();
    let expires_at = chrono::DateTime::<chrono::Utc>::from_timestamp(claims.exp as i64, 0)
        .unwrap_or_else(chrono::Utc::now);

    sqlx::query!(
        "INSERT INTO revoked_tokens (jti, user_id, expires_at)
         VALUES ($1, $2, $3)
         ON CONFLICT (jti) DO NOTHING",
        jti, user_id, expires_at,
    )
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("logout: insert revoked_tokens failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: "Failed to revoke token".to_string() }),
        )
    })?;

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({ "message": "Logged out" })),
    ))
}

/// POST /auth/change-password — caller verifies their current password and sets a new one.
/// Critical for invited members so they can replace the temp_password from `invite_member`.
pub async fn change_password(
    State(state): State<AppState>,
    axum::Extension(auth_user): axum::Extension<AuthUser>,
    Json(body): Json<ChangePasswordRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<ErrorResponse>)> {
    if body.new_password.len() < 8 || body.new_password.len() > 128 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "New password must be between 8 and 128 characters".to_string() }),
        ));
    }

    let user_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() }),
    ))?;

    let row = sqlx::query!(
        "SELECT password_hash FROM users WHERE id = $1 AND status = 'active'",
        user_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("change_password: lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .ok_or((StatusCode::NOT_FOUND, Json(ErrorResponse { error: "User not found".to_string() })))?;

    let parsed = PasswordHash::new(&row.password_hash).map_err(|_| (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorResponse { error: "Password error".to_string() }),
    ))?;
    Argon2::default()
        .verify_password(body.current_password.as_bytes(), &parsed)
        .map_err(|_| (
            StatusCode::UNAUTHORIZED,
            Json(ErrorResponse { error: "Current password is incorrect".to_string() }),
        ))?;

    let salt = SaltString::generate(&mut OsRng);
    let new_hash = Argon2::default()
        .hash_password(body.new_password.as_bytes(), &salt)
        .map_err(|_| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: "Failed to hash password".to_string() }),
        ))?
        .to_string();

    sqlx::query!(
        "UPDATE users SET password_hash = $1 WHERE id = $2",
        new_hash, user_id,
    )
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("change_password: update failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to update password".to_string() }))
    })?;

    Ok((StatusCode::OK, Json(serde_json::json!({ "message": "Password updated" }))))
}

/// GET /me — current user, company, and org memberships.
pub async fn me(
    State(state): State<AppState>,
    axum::Extension(auth_user): axum::Extension<AuthUser>,
) -> Result<(StatusCode, Json<MeResponse>), (StatusCode, Json<ErrorResponse>)> {
    let user_id = Uuid::parse_str(&auth_user.user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() }),
    ))?;

    let row = sqlx::query!(
        r#"SELECT u.id, u.email, u.full_name, u.role, u.status,
                  c.id AS company_id, c.name AS company_name, c.domain AS company_domain
           FROM users u JOIN companies c ON c.id = u.company_id
           WHERE u.id = $1"#,
        user_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("me: lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .ok_or((StatusCode::NOT_FOUND, Json(ErrorResponse { error: "User not found".to_string() })))?;

    let orgs = sqlx::query!(
        r#"SELECT o.id, o.name,
                  EXISTS(SELECT 1 FROM admin_organizations ao
                         WHERE ao.user_id = uo.user_id AND ao.org_id = uo.org_id) AS "is_admin!"
           FROM user_organizations uo
           JOIN organizations o ON o.id = uo.org_id
           WHERE uo.user_id = $1
           ORDER BY o.name"#,
        user_id,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("me: orgs failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .into_iter()
    .map(|r| MeOrgMembership {
        id: r.id.to_string(),
        name: r.name,
        is_admin: r.is_admin,
    })
    .collect();

    Ok((StatusCode::OK, Json(MeResponse {
        user_id: row.id.to_string(),
        email: row.email,
        full_name: row.full_name,
        role: row.role,
        status: row.status,
        company_id: row.company_id.to_string(),
        company_name: row.company_name,
        company_domain: row.company_domain,
        organizations: orgs,
    })))
}
// ── Generate invitation token ─────────────────────────────────

pub async fn generate_invite_token(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    axum::extract::Path(user_id): axum::extract::Path<String>,
) -> Result<(StatusCode, Json<InviteTokenResponse>), (StatusCode, Json<ErrorResponse>)> {

    require_role(&auth_user, &["top_admin"])?;

    let target_user_id = Uuid::parse_str(&user_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid user id".to_string() })
    ))?;
    let company_id = Uuid::parse_str(&auth_user.company_id).map_err(|_| (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid company id".to_string() })
    ))?;

    // verify user belongs to this company
    let user_exists = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND company_id = $2 AND status = 'active')",
        target_user_id, company_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("generate_invite_token: lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .unwrap_or(false);

    if !user_exists {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse { error: "User not found".to_string() })
        ));
    }

    // generate a secure random token
    let token = Uuid::new_v4().to_string() + "-" + &Uuid::new_v4().to_string();
    let expires_at = chrono::Utc::now()
        .checked_add_signed(chrono::Duration::hours(48))
        .unwrap();

    // invalidate any existing unused tokens for this user
    sqlx::query!(
        "DELETE FROM invitation_tokens WHERE user_id = $1 AND used_at IS NULL",
        target_user_id,
    )
    .execute(&state.db)
    .await
    .ok();

    // store the new token
    sqlx::query!(
        "INSERT INTO invitation_tokens (user_id, token, expires_at)
         VALUES ($1, $2, $3)",
        target_user_id, token, expires_at,
    )
    .execute(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("generate_invite_token: insert failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to create invite token".to_string() }))
    })?;

    let app_url = std::env::var("APP_URL")
        .unwrap_or_else(|_| "http://localhost:5173".to_string());
    let invite_link = format!("{}/accept-invite?token={}", app_url, token);

    Ok((
        StatusCode::CREATED,
        Json(InviteTokenResponse {
            message: "Invitation token generated".to_string(),
            user_id: user_id.to_string(),
            invite_link,
            expires_in_hours: 48,
        })
    ))
}

// ── Accept invitation ─────────────────────────────────────────

pub async fn accept_invite(
    State(state): State<AppState>,
    Json(body): Json<AcceptInviteRequest>,
) -> Result<(StatusCode, Json<AcceptInviteResponse>), (StatusCode, Json<ErrorResponse>)> {

    // password policy
    if body.new_password.len() < 8 || body.new_password.len() > 128 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Password must be between 8 and 128 characters".to_string() })
        ));
    }

    // find and validate the token
    let invite = sqlx::query!(
        "SELECT id, user_id, expires_at, used_at
         FROM invitation_tokens
         WHERE token = $1",
        body.token,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("accept_invite: token lookup failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?
    .ok_or((
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse { error: "Invalid invitation token".to_string() })
    ))?;

    // already used?
    if invite.used_at.is_some() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invitation has already been used".to_string() })
        ));
    }

    // expired?
    if invite.expires_at < chrono::Utc::now() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invitation has expired".to_string() })
        ));
    }

    // hash the new password
    let salt = SaltString::generate(&mut OsRng);
    let password_hash = Argon2::default()
        .hash_password(body.new_password.as_bytes(), &salt)
        .map_err(|_| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: "Failed to hash password".to_string() })
        ))?
        .to_string();

    // transaction — update password and mark token used atomically
    let mut tx = state.db.begin().await.map_err(|e| {
        tracing::error!("accept_invite: begin tx failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?;

    // update user password
    sqlx::query!(
        "UPDATE users SET password_hash = $1 WHERE id = $2",
        password_hash, invite.user_id,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!("accept_invite: update password failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to update password".to_string() }))
    })?;

    // mark token as used
    sqlx::query!(
        "UPDATE invitation_tokens SET used_at = NOW() WHERE id = $1",
        invite.id,
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error!("accept_invite: mark token used failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to mark token used".to_string() }))
    })?;

    tx.commit().await.map_err(|e| {
        tracing::error!("accept_invite: commit failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Failed to commit".to_string() }))
    })?;

    // fetch user info for response
    let user = sqlx::query!(
        "SELECT email, role FROM users WHERE id = $1",
        invite.user_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("accept_invite: fetch user failed: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(ErrorResponse { error: "Database error".to_string() }))
    })?;

    Ok((
        StatusCode::OK,
        Json(AcceptInviteResponse {
            message: "Invitation accepted. You can now log in.".to_string(),
            email: user.email,
            role: user.role,
        })
    ))
}
