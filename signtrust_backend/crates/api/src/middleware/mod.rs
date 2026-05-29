use axum::{
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::Response,
    Json,
};
use jsonwebtoken::{decode, DecodingKey, Validation};
use uuid::Uuid;

use crate::handlers::Claims;
use crate::models::ErrorResponse;
use crate::AppState;

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: String,
    pub company_id: String,
    pub role: String,
}

pub async fn auth_middleware(
    State(state): State<AppState>,
    mut req: Request<axum::body::Body>,
    next: Next,
) -> Result<Response, (StatusCode, Json<ErrorResponse>)> {

    let auth_header = req
        .headers()
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or((
            StatusCode::UNAUTHORIZED,
            Json(ErrorResponse { error: "Missing authorization header".to_string() })
        ))?;

    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or((
            StatusCode::UNAUTHORIZED,
            Json(ErrorResponse { error: "Invalid authorization format".to_string() })
        ))?;

    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(state.jwt_secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|_| (
        StatusCode::UNAUTHORIZED,
        Json(ErrorResponse { error: "Invalid or expired token".to_string() })
    ))?;

    // B20 — reject tokens listed in revoked_tokens.
    if let Ok(jti) = Uuid::parse_str(&token_data.claims.jti) {
        let revoked = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM revoked_tokens WHERE jti = $1)",
            jti,
        )
        .fetch_one(&state.db)
        .await
        .map_err(|e| {
            tracing::error!("auth_middleware: revocation check failed: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse { error: "Auth check failed".to_string() }),
            )
        })?
        .unwrap_or(false);
        if revoked {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(ErrorResponse { error: "Token has been revoked".to_string() }),
            ));
        }
    }

    let auth_user = AuthUser {
        user_id: token_data.claims.sub.clone(),
        company_id: token_data.claims.company_id.clone(),
        role: token_data.claims.role.clone(),
    };

    req.extensions_mut().insert(auth_user);
    // Also expose full claims for handlers that need jti/exp (e.g. logout).
    req.extensions_mut().insert(token_data.claims);
    Ok(next.run(req).await)
}

#[allow(dead_code)]
pub fn require_role(auth_user: &AuthUser, allowed_roles: &[&str]) -> Result<(), (StatusCode, Json<ErrorResponse>)> {
    if allowed_roles.contains(&auth_user.role.as_str()) {
        Ok(())
    } else {
        Err((
            StatusCode::FORBIDDEN,
            Json(ErrorResponse { error: "You don't have permission to do this".to_string() })
        ))
    }
}