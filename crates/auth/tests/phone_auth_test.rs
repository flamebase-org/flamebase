use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
};
use flamebaze_auth::{
    create_router, store::AuthStore, AuthConfig, AuthState, GoogleJwksCache, JwtManager,
};
use tempfile::tempdir;
use tower::ServiceExt;

async fn setup_phone_app() -> (axum::Router, AuthStore, tempfile::TempDir) {
    let dir = tempdir().expect("tempdir");
    let store = AuthStore::new(dir.path()).expect("auth store");
    let secret = store.get_or_create_jwt_secret().expect("jwt secret");
    let jwt = JwtManager::new(secret);

    store
        .register_app("1:100:web:abc", "demo-project", "fb_key_demo", "Demo App")
        .expect("register app");

    let state = AuthState {
        config: AuthConfig::default(),
        store: store.clone(),
        jwt,
        google_jwks: GoogleJwksCache::new(),
    };

    (create_router(state), store, dir)
}

async fn post_json(
    app: &axum::Router,
    uri: &str,
    body: serde_json::Value,
) -> (StatusCode, serde_json::Value) {
    let req = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn test_phone_password_signup_signin_duplicate_and_lookup() {
    let (app, store, _dir) = setup_phone_app().await;

    // 1. Disabled by default -> OPERATION_NOT_ALLOWED
    let (status, body) = post_json(
        &app,
        "/v1/accounts:signUpWithPhone?key=fb_key_demo",
        serde_json::json!({
            "phoneNumber": "+15555550100",
            "password": "password123",
            "returnSecureToken": true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["message"], "OPERATION_NOT_ALLOWED");

    // Enable phone+password
    store
        .set_phone_auth_config("1:100:web:abc", true, false)
        .expect("enable phone password");

    // 2. Invalid E.164 phone number
    let (status, body) = post_json(
        &app,
        "/v1/accounts:signUpWithPhone?key=fb_key_demo",
        serde_json::json!({
            "phoneNumber": "555-0100",
            "password": "password123",
            "returnSecureToken": true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["message"], "INVALID_PHONE_NUMBER");

    // 3. Valid signup with normalization on /identitytoolkit.googleapis.com/v1/...
    let (status, signup) = post_json(
        &app,
        "/identitytoolkit.googleapis.com/v1/accounts:signUpWithPhone?key=fb_key_demo",
        serde_json::json!({
            "phoneNumber": "+1 (555) 555-0100",
            "password": "password123",
            "displayName": "Phone User",
            "returnSecureToken": true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(signup["phoneNumber"], "+15555550100");
    assert!(signup["idToken"].as_str().unwrap().contains('.'));
    assert!(!signup["refreshToken"].as_str().unwrap().is_empty());

    // 4. Duplicate phone -> PHONE_EXISTS
    let (status, dup) = post_json(
        &app,
        "/v1/accounts:signUpWithPhone?key=fb_key_demo",
        serde_json::json!({
            "phoneNumber": "+15555550100",
            "password": "password123",
            "returnSecureToken": true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(dup["error"]["message"], "PHONE_EXISTS");

    // 5. Wrong password -> INVALID_PASSWORD
    let (status, wrong) = post_json(
        &app,
        "/v1/accounts:signInWithPhonePassword?key=fb_key_demo",
        serde_json::json!({
            "phoneNumber": "+15555550100",
            "password": "wrong",
            "returnSecureToken": true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(wrong["error"]["message"], "INVALID_PASSWORD");

    // 6. Unknown phone -> PHONE_NOT_FOUND
    let (status, missing) = post_json(
        &app,
        "/v1/accounts:signInWithPhonePassword?key=fb_key_demo",
        serde_json::json!({
            "phoneNumber": "+15555550199",
            "password": "password123",
            "returnSecureToken": true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(missing["error"]["message"], "PHONE_NOT_FOUND");

    // 7. Valid sign-in
    let (status, signin) = post_json(
        &app,
        "/v1/accounts:signInWithPhonePassword?key=fb_key_demo",
        serde_json::json!({
            "phoneNumber": "+15555550100",
            "password": "password123",
            "returnSecureToken": true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(signin["phoneNumber"], "+15555550100");
    assert_eq!(signin["registered"], true);
    let id_token = signin["idToken"].as_str().unwrap().to_string();

    // 8. Token lookup includes phoneNumber
    let (status, lookup) = post_json(
        &app,
        "/v1/accounts:lookup?key=fb_key_demo",
        serde_json::json!({ "idToken": id_token }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(lookup["users"][0]["phoneNumber"], "+15555550100");

    // 9. Update password via accounts:update and sign in with new password
    let (status, _) = post_json(
        &app,
        "/v1/accounts:update?key=fb_key_demo",
        serde_json::json!({
            "idToken": id_token,
            "password": "newPassword456",
            "returnSecureToken": true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = post_json(
        &app,
        "/v1/accounts:signInWithPhonePassword?key=fb_key_demo",
        serde_json::json!({
            "phoneNumber": "+15555550100",
            "password": "newPassword456",
            "returnSecureToken": true
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn test_phone_otp_send_and_signin() {
    let (app, store, _dir) = setup_phone_app().await;

    // OTP disabled -> OPERATION_NOT_ALLOWED
    let (status, body) = post_json(
        &app,
        "/v1/accounts:sendVerificationCode?key=fb_key_demo",
        serde_json::json!({
            "phoneNumber": "+15555550200",
            "recaptchaToken": "test-recaptcha"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["message"], "OPERATION_NOT_ALLOWED");

    store
        .set_phone_auth_config("1:100:web:abc", false, true)
        .expect("enable phone otp");

    // sendVerificationCode succeeds
    let (status, send_res) = post_json(
        &app,
        "/v1/accounts:sendVerificationCode?key=fb_key_demo",
        serde_json::json!({
            "phoneNumber": "+15555550200",
            "recaptchaToken": "test-recaptcha"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(!send_res["sessionInfo"].as_str().unwrap().is_empty());

    // Issue a testable OTP session via store
    let (session_info, otp_code) = store
        .issue_phone_otp_session("1:100:web:abc", "+15555550200", 300)
        .expect("issue otp");

    // Wrong code -> INVALID_CODE
    let (status, bad_code) = post_json(
        &app,
        "/v1/accounts:signInWithPhoneNumber?key=fb_key_demo",
        serde_json::json!({
            "sessionInfo": session_info,
            "code": "000000"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_code["error"]["message"], "INVALID_CODE");

    // Valid code -> signs in and creates user
    let (status, ok_res) = post_json(
        &app,
        "/identitytoolkit.googleapis.com/v1/accounts:signInWithPhoneNumber?key=fb_key_demo",
        serde_json::json!({
            "sessionInfo": session_info,
            "code": otp_code
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ok_res["phoneNumber"], "+15555550200");
    assert_eq!(ok_res["isNewUser"], true);
    assert!(ok_res["idToken"].as_str().unwrap().contains('.'));
}
