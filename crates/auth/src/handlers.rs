use crate::error::FirebaseError;
use crate::google_oauth::verify_google_id_token;
use crate::store::{AuthApp, AuthStore, AuthUser, UserProfileUpdate};
use crate::AuthState;
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response},
    Json,
};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};

const ID_TOKEN_TTL_SECS: u64 = 3600;
const REFRESH_TOKEN_TTL_SECS: u64 = 2_592_000;
const OOB_CODE_TTL_SECS: u64 = 3600;

#[derive(Debug, Deserialize)]
pub struct ApiKeyQuery {
    pub key: Option<String>,
}

fn resolve_app_from_query(
    state: &AuthState,
    query: &ApiKeyQuery,
) -> Result<AuthApp, FirebaseError> {
    let key = query
        .key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(FirebaseError::invalid_api_key)?;

    state
        .store
        .resolve_app_by_api_key(key)
        .map_err(|e| FirebaseError::internal(e.to_string()))?
        .ok_or_else(FirebaseError::invalid_api_key)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LookupRequest {
    pub id_token: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderUserInfo {
    pub provider_id: String,
    pub federated_id: Option<String>,
    pub email: Option<String>,
    pub raw_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LookupUserRecord {
    pub local_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    pub email_verified: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo_url: Option<String>,
    pub provider_user_info: Vec<ProviderUserInfo>,
    pub valid_since: String,
    pub disabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_login_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct LookupResponse {
    pub kind: &'static str,
    pub users: Vec<LookupUserRecord>,
}

fn to_lookup_user(user: AuthUser) -> LookupUserRecord {
    let provider_user_info = user
        .providers
        .iter()
        .map(|prov| ProviderUserInfo {
            provider_id: prov.clone(),
            federated_id: user.email.clone().or_else(|| user.phone_number.clone()),
            email: user.email.clone(),
            raw_id: user.email.clone().or_else(|| user.phone_number.clone()),
        })
        .collect();

    LookupUserRecord {
        local_id: user.uid,
        email: user.email,
        email_verified: user.email_verified,
        phone_number: user.phone_number,
        display_name: user.display_name,
        photo_url: user.photo_url,
        provider_user_info,
        valid_since: user.valid_since,
        disabled: user.disabled,
        last_login_at: user.last_login_at,
        created_at: user.created_at,
    }
}

pub async fn accounts_lookup(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<LookupRequest>,
) -> Result<Json<LookupResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let id_token = payload
        .id_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(FirebaseError::invalid_id_token)?;

    let claims = state.jwt.verify_id_token(id_token)?;
    if claims.aud != app.project_id {
        return Err(FirebaseError::invalid_id_token());
    }

    let user = state
        .store
        .get_user(&app.app_id, &claims.sub)
        .map_err(|e| FirebaseError::internal(e.to_string()))?
        .ok_or_else(FirebaseError::user_not_found)?;

    Ok(Json(LookupResponse {
        kind: "identitytoolkit#GetAccountInfoResponse",
        users: vec![to_lookup_user(user)],
    }))
}

#[derive(Debug, Deserialize)]
pub struct TokenRequest {
    pub grant_type: Option<String>,
    pub refresh_token: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub expires_in: String,
    pub token_type: &'static str,
    pub refresh_token: String,
    pub id_token: String,
    pub user_id: String,
    pub project_id: String,
}

fn parse_token_request(headers: &HeaderMap, body: &Bytes) -> Result<TokenRequest, FirebaseError> {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let trimmed = std::str::from_utf8(body)
        .map_err(|_| FirebaseError::bad_request("INVALID_REQUEST"))?
        .trim();

    if content_type.contains("application/x-www-form-urlencoded") || !trimmed.starts_with('{') {
        let mut grant_type = None;
        let mut refresh_token = None;
        for pair in trimmed.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let key = percent_decode(k);
                let val = percent_decode(v);
                match key.as_str() {
                    "grant_type" => grant_type = Some(val),
                    "refresh_token" => refresh_token = Some(val),
                    _ => {}
                }
            }
        }
        return Ok(TokenRequest {
            grant_type,
            refresh_token,
        });
    }

    serde_json::from_slice(body).map_err(|_| FirebaseError::bad_request("INVALID_JSON"))
}

fn percent_decode(input: &str) -> String {
    let mut out = Vec::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((h << 4) | l);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub async fn exchange_token(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<TokenResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let req = parse_token_request(&headers, &body)?;

    match req.grant_type.as_deref() {
        Some("refresh_token") => {}
        _ => return Err(FirebaseError::invalid_grant_type()),
    }

    let refresh_token = req
        .refresh_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(FirebaseError::missing_refresh_token)?;

    let token_record = state
        .store
        .verify_refresh_token(refresh_token)
        .map_err(|e| FirebaseError::internal(e.to_string()))?
        .ok_or_else(FirebaseError::invalid_refresh_token)?;

    if token_record.app_id != app.app_id {
        return Err(FirebaseError::invalid_refresh_token());
    }

    let user = state
        .store
        .get_user(&app.app_id, &token_record.uid)
        .map_err(|e| FirebaseError::internal(e.to_string()))?
        .ok_or_else(FirebaseError::user_not_found)?;

    if user.disabled {
        return Err(FirebaseError::user_disabled());
    }

    let id_token = state
        .jwt
        .issue_id_token(
            &app.project_id,
            &user,
            &token_record.sign_in_provider,
            ID_TOKEN_TTL_SECS,
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

    Ok(Json(TokenResponse {
        access_token: id_token.clone(),
        expires_in: ID_TOKEN_TTL_SECS.to_string(),
        token_type: "Bearer",
        refresh_token: refresh_token.to_string(),
        id_token,
        user_id: user.uid,
        project_id: app.project_id,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokeTokenRequest {
    pub refresh_token: Option<String>,
    pub id_token: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RevokeTokenResponse {
    pub kind: &'static str,
}

pub async fn revoke_token(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<RevokeTokenRequest>,
) -> Result<Json<RevokeTokenResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;

    let mut revoked_any = false;

    if let Some(rt) = payload
        .refresh_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        state
            .store
            .revoke_refresh_token(&app.app_id, rt)
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        revoked_any = true;
    }

    if let Some(id_tok) = payload
        .id_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let claims = state.jwt.verify_id_token(id_tok)?;
        if claims.aud != app.project_id {
            return Err(FirebaseError::invalid_id_token());
        }
        state
            .store
            .revoke_user_refresh_tokens(&app.app_id, &claims.sub)
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        revoked_any = true;
    }

    if !revoked_any {
        return Err(FirebaseError::missing_refresh_token());
    }

    Ok(Json(RevokeTokenResponse {
        kind: "identitytoolkit#RevokeTokenResponse",
    }))
}

fn validate_email(email: &str) -> Result<String, FirebaseError> {
    let trimmed = email.trim().to_lowercase();
    if trimmed.is_empty() {
        return Err(FirebaseError::missing_email());
    }
    let Some((local, domain)) = trimmed.split_once('@') else {
        return Err(FirebaseError::invalid_email());
    };
    if local.is_empty()
        || domain.is_empty()
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
    {
        return Err(FirebaseError::invalid_email());
    }
    Ok(trimmed)
}

fn validate_password(password: &str) -> Result<(), FirebaseError> {
    if password.is_empty() {
        return Err(FirebaseError::missing_password());
    }
    if password.len() < 6 {
        return Err(FirebaseError::weak_password());
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignUpRequest {
    pub email: Option<String>,
    pub password: Option<String>,
    pub display_name: Option<String>,
    #[serde(default)]
    pub return_secure_token: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignUpResponse {
    pub kind: &'static str,
    pub id_token: String,
    pub email: String,
    pub refresh_token: String,
    pub expires_in: String,
    pub local_id: String,
}

pub async fn accounts_sign_up(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<SignUpRequest>,
) -> Result<Json<SignUpResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let email = validate_email(payload.email.as_deref().unwrap_or(""))?;
    let password = payload.password.as_deref().unwrap_or("");
    validate_password(password)?;

    let password_hash =
        AuthStore::hash_password(password).map_err(|e| FirebaseError::internal(e.to_string()))?;

    let user = state.store.create_email_user(
        &app.app_id,
        &email,
        &password_hash,
        payload.display_name.as_deref(),
    )?;

    let id_token = state
        .jwt
        .issue_id_token(&app.project_id, &user, "password", ID_TOKEN_TTL_SECS)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    let refresh_token = state
        .store
        .issue_refresh_token(
            &app.app_id,
            &app.project_id,
            &user.uid,
            "password",
            REFRESH_TOKEN_TTL_SECS,
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

    let _ = payload.return_secure_token;

    Ok(Json(SignUpResponse {
        kind: "identitytoolkit#SignupNewUserResponse",
        id_token,
        email,
        refresh_token,
        expires_in: ID_TOKEN_TTL_SECS.to_string(),
        local_id: user.uid,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInWithPasswordRequest {
    pub email: Option<String>,
    pub password: Option<String>,
    #[serde(default)]
    pub return_secure_token: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInWithPasswordResponse {
    pub kind: &'static str,
    pub local_id: String,
    pub email: String,
    pub display_name: String,
    pub id_token: String,
    pub registered: bool,
    pub refresh_token: String,
    pub expires_in: String,
}

pub async fn accounts_sign_in_with_password(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<SignInWithPasswordRequest>,
) -> Result<Json<SignInWithPasswordResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let email = validate_email(payload.email.as_deref().unwrap_or(""))?;
    let password = payload.password.as_deref().unwrap_or("");
    if password.is_empty() {
        return Err(FirebaseError::missing_password());
    }

    let (user, pw_hash) = state
        .store
        .get_user_by_email_with_password(&app.app_id, &email)
        .map_err(|e| FirebaseError::internal(e.to_string()))?
        .ok_or_else(FirebaseError::email_not_found)?;

    if user.disabled {
        return Err(FirebaseError::user_disabled());
    }

    let Some(hash) = pw_hash else {
        return Err(FirebaseError::invalid_password());
    };
    if !AuthStore::verify_password(password, &hash) {
        return Err(FirebaseError::invalid_password());
    }

    let _ = state.store.touch_last_login(&app.app_id, &user.uid);

    let id_token = state
        .jwt
        .issue_id_token(&app.project_id, &user, "password", ID_TOKEN_TTL_SECS)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    let refresh_token = state
        .store
        .issue_refresh_token(
            &app.app_id,
            &app.project_id,
            &user.uid,
            "password",
            REFRESH_TOKEN_TTL_SECS,
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

    let _ = payload.return_secure_token;

    Ok(Json(SignInWithPasswordResponse {
        kind: "identitytoolkit#VerifyPasswordResponse",
        local_id: user.uid,
        email: user.email.unwrap_or(email),
        display_name: user.display_name.unwrap_or_default(),
        id_token,
        registered: true,
        refresh_token,
        expires_in: ID_TOKEN_TTL_SECS.to_string(),
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendOobCodeRequest {
    pub request_type: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SendOobCodeResponse {
    pub kind: &'static str,
    pub email: String,
}

pub async fn accounts_send_oob_code(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<SendOobCodeRequest>,
) -> Result<Json<SendOobCodeResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let req_type = payload
        .request_type
        .as_deref()
        .map(str::trim)
        .filter(|s| matches!(*s, "PASSWORD_RESET" | "VERIFY_EMAIL"))
        .ok_or_else(|| FirebaseError::bad_request("INVALID_REQUEST_TYPE"))?;

    let email = validate_email(payload.email.as_deref().unwrap_or(""))?;
    let (user, _) = state
        .store
        .get_user_by_email_with_password(&app.app_id, &email)
        .map_err(|e| FirebaseError::internal(e.to_string()))?
        .ok_or_else(FirebaseError::email_not_found)?;

    let oob_code = state
        .store
        .issue_oob_code(&app.app_id, &user.uid, &email, req_type, OOB_CODE_TTL_SECS)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

    tracing::info!(
        project_id = %app.project_id,
        email = %email,
        request_type = %req_type,
        oob_code = %oob_code,
        "Generated OOB verification code (dev mode)"
    );

    Ok(Json(SendOobCodeResponse {
        kind: "identitytoolkit#GetOobConfirmationCodeResponse",
        email,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetPasswordRequest {
    pub oob_code: Option<String>,
    pub new_password: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetPasswordResponse {
    pub kind: &'static str,
    pub email: String,
    pub request_type: String,
}

pub async fn accounts_reset_password(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<ResetPasswordRequest>,
) -> Result<Json<ResetPasswordResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let oob_code = payload
        .oob_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(FirebaseError::invalid_oob_code)?;

    let consume = payload.new_password.is_some();
    let rec = state
        .store
        .verify_and_consume_oob_code(&app.app_id, oob_code, consume)?;

    if let Some(new_pw) = payload.new_password.as_deref() {
        validate_password(new_pw)?;
        let hash =
            AuthStore::hash_password(new_pw).map_err(|e| FirebaseError::internal(e.to_string()))?;
        state
            .store
            .update_user_password(&app.app_id, &rec.uid, &hash)
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        state
            .store
            .revoke_user_refresh_tokens(&app.app_id, &rec.uid)
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
    }

    Ok(Json(ResetPasswordResponse {
        kind: "identitytoolkit#ResetPasswordResponse",
        email: rec.email,
        request_type: rec.request_type,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAccountRequest {
    pub id_token: Option<String>,
    pub display_name: Option<String>,
    pub photo_url: Option<String>,
    pub password: Option<String>,
    pub email: Option<String>,
    pub delete_attribute: Option<Vec<String>>,
    #[serde(default)]
    pub return_secure_token: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAccountResponse {
    pub kind: &'static str,
    pub local_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo_url: Option<String>,
    pub provider_user_info: Vec<ProviderUserInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in: Option<String>,
}

pub async fn accounts_update(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<UpdateAccountRequest>,
) -> Result<Json<UpdateAccountResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let id_token = payload
        .id_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(FirebaseError::invalid_id_token)?;

    let claims = state.jwt.verify_id_token(id_token)?;
    if claims.aud != app.project_id {
        return Err(FirebaseError::invalid_id_token());
    }

    let mut update = UserProfileUpdate::default();
    if let Some(ref email) = payload.email {
        update.email = Some(validate_email(email)?);
    }
    if let Some(ref pw) = payload.password {
        validate_password(pw)?;
        update.password_hash =
            Some(AuthStore::hash_password(pw).map_err(|e| FirebaseError::internal(e.to_string()))?);
    }
    if let Some(ref dn) = payload.display_name {
        let trimmed = dn.trim();
        update.display_name = Some(if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        });
    }
    if let Some(ref pu) = payload.photo_url {
        let trimmed = pu.trim();
        update.photo_url = Some(if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        });
    }
    if let Some(ref attrs) = payload.delete_attribute {
        for attr in attrs {
            match attr.as_str() {
                "DISPLAY_NAME" => update.display_name = Some(None),
                "PHOTO_URL" => update.photo_url = Some(None),
                _ => {}
            }
        }
    }

    let should_rotate_tokens =
        payload.return_secure_token || update.password_hash.is_some() || update.email.is_some();

    let user = state
        .store
        .update_user_profile(&app.app_id, &claims.sub, update)?;

    let (new_id_token, new_refresh_token, expires_in) = if should_rotate_tokens {
        let id_t = state
            .jwt
            .issue_id_token(&app.project_id, &user, "password", ID_TOKEN_TTL_SECS)
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        let rt = state
            .store
            .issue_refresh_token(
                &app.app_id,
                &app.project_id,
                &user.uid,
                "password",
                REFRESH_TOKEN_TTL_SECS,
            )
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        (Some(id_t), Some(rt), Some(ID_TOKEN_TTL_SECS.to_string()))
    } else {
        (None, None, None)
    };

    let provider_user_info = user
        .providers
        .iter()
        .map(|prov| ProviderUserInfo {
            provider_id: prov.clone(),
            federated_id: user.email.clone().or_else(|| user.phone_number.clone()),
            email: user.email.clone(),
            raw_id: user.email.clone().or_else(|| user.phone_number.clone()),
        })
        .collect();

    Ok(Json(UpdateAccountResponse {
        kind: "identitytoolkit#SetAccountInfoResponse",
        local_id: user.uid,
        email: user.email,
        display_name: user.display_name,
        photo_url: user.photo_url,
        provider_user_info,
        id_token: new_id_token,
        refresh_token: new_refresh_token,
        expires_in,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteAccountRequest {
    pub id_token: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DeleteAccountResponse {
    pub kind: &'static str,
}

pub async fn accounts_delete(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<DeleteAccountRequest>,
) -> Result<Json<DeleteAccountResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let id_token = payload
        .id_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(FirebaseError::invalid_id_token)?;

    let claims = state.jwt.verify_id_token(id_token)?;
    if claims.aud != app.project_id {
        return Err(FirebaseError::invalid_id_token());
    }

    let deleted = state
        .store
        .delete_user(&app.app_id, &claims.sub)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    if !deleted {
        return Err(FirebaseError::user_not_found());
    }

    Ok(Json(DeleteAccountResponse {
        kind: "identitytoolkit#DeleteAccountResponse",
    }))
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAuthUriRequest {
    pub identifier: Option<String>,
    pub continue_uri: Option<String>,
    pub provider_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAuthUriResponse {
    pub kind: &'static str,
    pub auth_uri: String,
    pub registered: bool,
    pub provider_id: String,
    pub session_id: String,
}

pub async fn accounts_create_auth_uri(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<CreateAuthUriRequest>,
) -> Result<Json<CreateAuthUriResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let provider_id = payload
        .provider_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("google.com")
        .to_string();

    if provider_id != "google.com" {
        return Err(FirebaseError::operation_not_allowed());
    }

    let google_cfg = state
        .store
        .get_google_oauth_config(&app.app_id)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    if !google_cfg.enabled {
        return Err(FirebaseError::operation_not_allowed());
    }

    let continue_uri = payload
        .continue_uri
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("http://localhost");

    let mut session_bytes = [0u8; 16];
    OsRng.fill_bytes(&mut session_bytes);
    let session_id = hex::encode(session_bytes);

    let registered = if let Some(ident) = payload
        .identifier
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        state
            .store
            .get_user_by_email_with_password(&app.app_id, ident)
            .map_err(|e| FirebaseError::internal(e.to_string()))?
            .is_some()
    } else {
        false
    };

    let auth_uri = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=openid%20email%20profile&state={}",
        percent_encode(&google_cfg.client_id),
        percent_encode(continue_uri),
        percent_encode(&session_id),
    );

    Ok(Json(CreateAuthUriResponse {
        kind: "identitytoolkit#CreateAuthUriResponse",
        auth_uri,
        registered,
        provider_id,
        session_id,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInWithIdpRequest {
    pub request_uri: Option<String>,
    pub post_body: Option<String>,
    #[serde(default)]
    pub return_secure_token: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInWithIdpResponse {
    pub kind: &'static str,
    pub federated_id: String,
    pub provider_id: String,
    pub local_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    pub email_verified: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo_url: Option<String>,
    pub id_token: String,
    pub refresh_token: String,
    pub expires_in: String,
    pub is_new_user: bool,
}

fn parse_form_pairs(raw: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for pair in raw.trim_start_matches('?').split('&') {
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(percent_decode(k), percent_decode(v));
        }
    }
    map
}

pub async fn accounts_sign_in_with_idp(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<SignInWithIdpRequest>,
) -> Result<Json<SignInWithIdpResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let _ = (&payload.request_uri, payload.return_secure_token);

    let google_cfg = state
        .store
        .get_google_oauth_config(&app.app_id)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    if !google_cfg.enabled {
        return Err(FirebaseError::operation_not_allowed());
    }

    let post_body = payload
        .post_body
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FirebaseError::invalid_idp_response("Missing postBody"))?;

    let params = parse_form_pairs(post_body);
    let provider_id = params
        .get("providerId")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("google.com");
    if provider_id != "google.com" {
        return Err(FirebaseError::operation_not_allowed());
    }

    let google_id_token = params
        .get("id_token")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FirebaseError::invalid_idp_response("Missing id_token in postBody"))?;

    let claims = verify_google_id_token(
        google_id_token,
        &google_cfg.client_id,
        &state.google_jwks,
        state.config.allow_mock_oauth,
    )?;

    let email_verified = claims.email_verified.unwrap_or(false);
    let (user, is_new_user) = state.store.upsert_federated_user(
        &app.app_id,
        "google.com",
        &claims.sub,
        claims.email.as_deref(),
        email_verified,
        claims.name.as_deref(),
        claims.picture.as_deref(),
    )?;

    let id_token = state
        .jwt
        .issue_id_token(&app.project_id, &user, "google.com", ID_TOKEN_TTL_SECS)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    let refresh_token = state
        .store
        .issue_refresh_token(
            &app.app_id,
            &app.project_id,
            &user.uid,
            "google.com",
            REFRESH_TOKEN_TTL_SECS,
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

    Ok(Json(SignInWithIdpResponse {
        kind: "identitytoolkit#VerifyAssertionResponse",
        federated_id: format!("https://accounts.google.com/{}", claims.sub),
        provider_id: "google.com".to_string(),
        local_id: user.uid,
        email: user.email,
        email_verified: user.email_verified,
        full_name: user.display_name,
        photo_url: user.photo_url,
        id_token,
        refresh_token,
        expires_in: ID_TOKEN_TTL_SECS.to_string(),
        is_new_user,
    }))
}

#[derive(Debug, Deserialize)]
pub struct OAuthCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub continue_uri: Option<String>,
    pub key: Option<String>,
}

pub async fn oauth_google_callback(
    State(state): State<AuthState>,
    Query(query): Query<OAuthCallbackQuery>,
) -> Result<Response, FirebaseError> {
    if let Some(err) = query.error.as_deref().filter(|s| !s.is_empty()) {
        return Err(FirebaseError::invalid_idp_response(err));
    }

    let code = query
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FirebaseError::bad_request("MISSING_OAUTH_CODE"))?;

    if let Some(ref api_key) = query.key {
        let app = resolve_app_from_query(
            &state,
            &ApiKeyQuery {
                key: Some(api_key.clone()),
            },
        )?;
        let google_cfg = state
            .store
            .get_google_oauth_config(&app.app_id)
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        if !google_cfg.enabled
            || google_cfg.client_id.is_empty()
            || google_cfg.client_secret.is_empty()
        {
            return Err(FirebaseError::operation_not_allowed());
        }
    }

    if let Some(continue_uri) = query
        .continue_uri
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let sep = if continue_uri.contains('?') { '&' } else { '?' };
        let target = format!(
            "{}{}code={}&state={}",
            continue_uri,
            sep,
            percent_encode(code),
            percent_encode(query.state.as_deref().unwrap_or(""))
        );
        return Ok(Redirect::temporary(&target).into_response());
    }

    Ok(Json(serde_json::json!({
        "providerId": "google.com",
        "code": code,
        "state": query.state,
    }))
    .into_response())
}

const PHONE_OTP_TTL_SECS: u64 = 300;

fn validate_e164_phone(raw: &str) -> Result<String, FirebaseError> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '(' | ')'))
        .collect();
    if cleaned.is_empty() {
        return Err(FirebaseError::missing_phone_number());
    }
    let Some(rest) = cleaned.strip_prefix('+') else {
        return Err(FirebaseError::invalid_phone_number());
    };
    if !(7..=15).contains(&rest.len())
        || !rest.chars().all(|c| c.is_ascii_digit())
        || rest.starts_with('0')
    {
        return Err(FirebaseError::invalid_phone_number());
    }
    Ok(cleaned)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignUpWithPhoneRequest {
    pub phone_number: Option<String>,
    pub password: Option<String>,
    pub display_name: Option<String>,
    #[serde(default)]
    pub return_secure_token: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignUpWithPhoneResponse {
    pub kind: &'static str,
    pub id_token: String,
    pub refresh_token: String,
    pub expires_in: String,
    pub local_id: String,
    pub phone_number: String,
}

pub async fn accounts_sign_up_with_phone(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<SignUpWithPhoneRequest>,
) -> Result<Json<SignUpWithPhoneResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let phone_cfg = state
        .store
        .get_phone_auth_config(&app.app_id)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    if !phone_cfg.phone_password_enabled {
        return Err(FirebaseError::operation_not_allowed());
    }

    let phone = validate_e164_phone(payload.phone_number.as_deref().unwrap_or(""))?;
    let password = payload.password.as_deref().unwrap_or("");
    validate_password(password)?;

    let password_hash =
        AuthStore::hash_password(password).map_err(|e| FirebaseError::internal(e.to_string()))?;

    let user = state.store.create_phone_user(
        &app.app_id,
        &phone,
        &password_hash,
        payload.display_name.as_deref(),
    )?;

    let id_token = state
        .jwt
        .issue_id_token(&app.project_id, &user, "phone", ID_TOKEN_TTL_SECS)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    let refresh_token = state
        .store
        .issue_refresh_token(
            &app.app_id,
            &app.project_id,
            &user.uid,
            "phone",
            REFRESH_TOKEN_TTL_SECS,
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

    let _ = payload.return_secure_token;

    Ok(Json(SignUpWithPhoneResponse {
        kind: "identitytoolkit#SignupNewUserResponse",
        id_token,
        refresh_token,
        expires_in: ID_TOKEN_TTL_SECS.to_string(),
        local_id: user.uid,
        phone_number: phone,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInWithPhonePasswordRequest {
    pub phone_number: Option<String>,
    pub password: Option<String>,
    #[serde(default)]
    pub return_secure_token: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInWithPhonePasswordResponse {
    pub kind: &'static str,
    pub local_id: String,
    pub phone_number: String,
    pub display_name: String,
    pub id_token: String,
    pub registered: bool,
    pub refresh_token: String,
    pub expires_in: String,
}

pub async fn accounts_sign_in_with_phone_password(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<SignInWithPhonePasswordRequest>,
) -> Result<Json<SignInWithPhonePasswordResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let phone_cfg = state
        .store
        .get_phone_auth_config(&app.app_id)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    if !phone_cfg.phone_password_enabled {
        return Err(FirebaseError::operation_not_allowed());
    }

    let phone = validate_e164_phone(payload.phone_number.as_deref().unwrap_or(""))?;
    let password = payload.password.as_deref().unwrap_or("");
    if password.is_empty() {
        return Err(FirebaseError::missing_password());
    }

    let (user, pw_hash) = state
        .store
        .get_user_by_phone_with_password(&app.app_id, &phone)
        .map_err(|e| FirebaseError::internal(e.to_string()))?
        .ok_or_else(FirebaseError::phone_not_found)?;

    if user.disabled {
        return Err(FirebaseError::user_disabled());
    }

    let Some(hash) = pw_hash else {
        return Err(FirebaseError::invalid_password());
    };
    if !AuthStore::verify_password(password, &hash) {
        return Err(FirebaseError::invalid_password());
    }

    let _ = state.store.touch_last_login(&app.app_id, &user.uid);

    let id_token = state
        .jwt
        .issue_id_token(&app.project_id, &user, "phone", ID_TOKEN_TTL_SECS)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    let refresh_token = state
        .store
        .issue_refresh_token(
            &app.app_id,
            &app.project_id,
            &user.uid,
            "phone",
            REFRESH_TOKEN_TTL_SECS,
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

    let _ = payload.return_secure_token;

    Ok(Json(SignInWithPhonePasswordResponse {
        kind: "identitytoolkit#VerifyPasswordResponse",
        local_id: user.uid,
        phone_number: user.phone_number.unwrap_or(phone),
        display_name: user.display_name.unwrap_or_default(),
        id_token,
        registered: true,
        refresh_token,
        expires_in: ID_TOKEN_TTL_SECS.to_string(),
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendVerificationCodeRequest {
    pub phone_number: Option<String>,
    pub recaptcha_token: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendVerificationCodeResponse {
    pub session_info: String,
}

pub async fn accounts_send_verification_code(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<SendVerificationCodeRequest>,
) -> Result<Json<SendVerificationCodeResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let phone_cfg = state
        .store
        .get_phone_auth_config(&app.app_id)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    if !phone_cfg.phone_otp_enabled {
        return Err(FirebaseError::operation_not_allowed());
    }

    let _ = &payload.recaptcha_token;
    let phone = validate_e164_phone(payload.phone_number.as_deref().unwrap_or(""))?;
    let (session_info, otp_code) = state
        .store
        .issue_phone_otp_session(&app.app_id, &phone, PHONE_OTP_TTL_SECS)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

    tracing::info!(
        project_id = %app.project_id,
        phone_number = %phone,
        otp_code = %otp_code,
        "Generated phone OTP verification code (dev mode)"
    );

    Ok(Json(SendVerificationCodeResponse { session_info }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInWithPhoneNumberRequest {
    pub session_info: Option<String>,
    pub code: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInWithPhoneNumberResponse {
    pub id_token: String,
    pub refresh_token: String,
    pub expires_in: String,
    pub local_id: String,
    pub phone_number: String,
    pub is_new_user: bool,
}

pub async fn accounts_sign_in_with_phone_number(
    State(state): State<AuthState>,
    Query(query): Query<ApiKeyQuery>,
    Json(payload): Json<SignInWithPhoneNumberRequest>,
) -> Result<Json<SignInWithPhoneNumberResponse>, FirebaseError> {
    let app = resolve_app_from_query(&state, &query)?;
    let phone_cfg = state
        .store
        .get_phone_auth_config(&app.app_id)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    if !phone_cfg.phone_otp_enabled {
        return Err(FirebaseError::operation_not_allowed());
    }

    let session_info = payload
        .session_info
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(FirebaseError::missing_session_info)?;
    let code = payload
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(FirebaseError::missing_code)?;

    let phone = state
        .store
        .verify_and_consume_phone_otp(&app.app_id, session_info, code)?;

    let (user, is_new_user) = state.store.upsert_phone_otp_user(&app.app_id, &phone)?;

    let id_token = state
        .jwt
        .issue_id_token(&app.project_id, &user, "phone", ID_TOKEN_TTL_SECS)
        .map_err(|e| FirebaseError::internal(e.to_string()))?;
    let refresh_token = state
        .store
        .issue_refresh_token(
            &app.app_id,
            &app.project_id,
            &user.uid,
            "phone",
            REFRESH_TOKEN_TTL_SECS,
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

    Ok(Json(SignInWithPhoneNumberResponse {
        id_token,
        refresh_token,
        expires_in: ID_TOKEN_TTL_SECS.to_string(),
        local_id: user.uid,
        phone_number: phone,
        is_new_user,
    }))
}

pub async fn v1_dispatch(
    State(state): State<AuthState>,
    Path(action): Path<String>,
    Query(query): Query<ApiKeyQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, FirebaseError> {
    match action.as_str() {
        "accounts:signUpWithPhone" => {
            let payload: SignUpWithPhoneRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(
                accounts_sign_up_with_phone(State(state), Query(query), Json(payload))
                    .await?
                    .into_response(),
            )
        }
        "accounts:signInWithPhonePassword" => {
            let payload: SignInWithPhonePasswordRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(
                accounts_sign_in_with_phone_password(State(state), Query(query), Json(payload))
                    .await?
                    .into_response(),
            )
        }
        "accounts:sendVerificationCode" => {
            let payload: SendVerificationCodeRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(
                accounts_send_verification_code(State(state), Query(query), Json(payload))
                    .await?
                    .into_response(),
            )
        }
        "accounts:signInWithPhoneNumber" => {
            let payload: SignInWithPhoneNumberRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(
                accounts_sign_in_with_phone_number(State(state), Query(query), Json(payload))
                    .await?
                    .into_response(),
            )
        }
        "accounts:createAuthUri" => {
            let payload: CreateAuthUriRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(
                accounts_create_auth_uri(State(state), Query(query), Json(payload))
                    .await?
                    .into_response(),
            )
        }
        "accounts:signInWithIdp" => {
            let payload: SignInWithIdpRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(
                accounts_sign_in_with_idp(State(state), Query(query), Json(payload))
                    .await?
                    .into_response(),
            )
        }
        "accounts:signUp" => {
            let payload: SignUpRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(accounts_sign_up(State(state), Query(query), Json(payload))
                .await?
                .into_response())
        }
        "accounts:signInWithPassword" => {
            let payload: SignInWithPasswordRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(
                accounts_sign_in_with_password(State(state), Query(query), Json(payload))
                    .await?
                    .into_response(),
            )
        }
        "accounts:sendOobCode" => {
            let payload: SendOobCodeRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(
                accounts_send_oob_code(State(state), Query(query), Json(payload))
                    .await?
                    .into_response(),
            )
        }
        "accounts:resetPassword" => {
            let payload: ResetPasswordRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(
                accounts_reset_password(State(state), Query(query), Json(payload))
                    .await?
                    .into_response(),
            )
        }
        "accounts:update" => {
            let payload: UpdateAccountRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(accounts_update(State(state), Query(query), Json(payload))
                .await?
                .into_response())
        }
        "accounts:delete" => {
            let payload: DeleteAccountRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(accounts_delete(State(state), Query(query), Json(payload))
                .await?
                .into_response())
        }
        "accounts:lookup" => {
            let payload: LookupRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(accounts_lookup(State(state), Query(query), Json(payload))
                .await?
                .into_response())
        }
        "accounts:revokeToken" => {
            let payload: RevokeTokenRequest = serde_json::from_slice(&body)
                .map_err(|_| FirebaseError::bad_request("INVALID_JSON"))?;
            Ok(revoke_token(State(state), Query(query), Json(payload))
                .await?
                .into_response())
        }
        "token" => Ok(exchange_token(State(state), Query(query), headers, body)
            .await?
            .into_response()),
        _ => Err(FirebaseError::new(
            StatusCode::NOT_FOUND,
            "NOT_FOUND",
            "notFound",
        )),
    }
}
