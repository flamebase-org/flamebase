use crate::error::FirebaseError;
use argon2::{
    password_hash::{
        rand_core::OsRng as ArgonOsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
    },
    Argon2,
};
use rand::{rngs::OsRng, RngCore};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthApp {
    pub app_id: String,
    pub project_id: String,
    pub api_key: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub uid: String,
    pub app_id: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub phone_number: Option<String>,
    pub display_name: Option<String>,
    pub photo_url: Option<String>,
    pub providers: Vec<String>,
    pub disabled: bool,
    pub valid_since: String,
    pub created_at: String,
    pub last_login_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RefreshTokenRecord {
    pub token_hash: String,
    pub app_id: String,
    pub project_id: String,
    pub uid: String,
    pub sign_in_provider: String,
    pub revoked: bool,
    pub expires_at: u64,
}

#[derive(Debug, Clone)]
pub struct OobCodeRecord {
    pub code_hash: String,
    pub app_id: String,
    pub uid: String,
    pub email: String,
    pub request_type: String,
}

#[derive(Debug, Default)]
pub struct UserProfileUpdate {
    pub email: Option<String>,
    pub display_name: Option<Option<String>>,
    pub photo_url: Option<Option<String>>,
    pub password_hash: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GoogleOAuthConfig {
    pub enabled: bool,
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhoneAuthConfig {
    pub phone_password_enabled: bool,
    pub phone_otp_enabled: bool,
}

#[derive(Clone)]
pub struct AuthStore {
    conn: Arc<Mutex<Connection>>,
    admin_db_path: PathBuf,
}

impl AuthStore {
    fn get_conn(&self) -> anyhow::Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|e| anyhow::anyhow!("Auth database lock poisoned: {}", e))
    }

    pub fn new(data_dir: &Path) -> anyhow::Result<Self> {
        std::fs::create_dir_all(data_dir)?;
        let db_path = data_dir.join("auth.db");
        let admin_db_path = data_dir.join("admin.db");

        let conn = Connection::open(&db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;

        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
            admin_db_path,
        };
        store.run_migrations()?;
        Ok(store)
    }

    fn run_migrations(&self) -> anyhow::Result<()> {
        let conn = self.get_conn()?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS schema_version (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL
            );",
            [],
        )?;

        let version: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_version", [], |row| {
                row.get::<_, Option<i64>>(0)
            })
            .unwrap_or(None)
            .unwrap_or(0);

        if version < 1 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS auth_config (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS apps (
                    app_id TEXT PRIMARY KEY,
                    project_id TEXT UNIQUE NOT NULL,
                    api_key TEXT UNIQUE NOT NULL,
                    name TEXT NOT NULL,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS users (
                    uid TEXT PRIMARY KEY,
                    app_id TEXT NOT NULL,
                    email TEXT,
                    email_verified INTEGER NOT NULL DEFAULT 0,
                    phone_number TEXT,
                    display_name TEXT,
                    photo_url TEXT,
                    providers TEXT NOT NULL DEFAULT '[]',
                    disabled INTEGER NOT NULL DEFAULT 0,
                    valid_since TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    last_login_at TEXT
                );

                CREATE INDEX IF NOT EXISTS idx_users_app_id ON users(app_id);

                CREATE TABLE IF NOT EXISTS refresh_tokens (
                    token_hash TEXT PRIMARY KEY,
                    app_id TEXT NOT NULL,
                    project_id TEXT NOT NULL,
                    uid TEXT NOT NULL,
                    sign_in_provider TEXT NOT NULL,
                    revoked INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL,
                    expires_at INTEGER NOT NULL
                );

                CREATE INDEX IF NOT EXISTS idx_refresh_tokens_uid ON refresh_tokens(app_id, uid);

                INSERT INTO schema_version (version, applied_at)
                VALUES (1, datetime('now'));",
            )?;
        }

        if version < 2 {
            conn.execute_batch(
                "ALTER TABLE users ADD COLUMN password_hash TEXT;

                CREATE UNIQUE INDEX IF NOT EXISTS idx_users_app_email
                    ON users(app_id, email) WHERE email IS NOT NULL;

                CREATE TABLE IF NOT EXISTS oob_codes (
                    code_hash TEXT PRIMARY KEY,
                    app_id TEXT NOT NULL,
                    uid TEXT NOT NULL,
                    email TEXT NOT NULL,
                    request_type TEXT NOT NULL,
                    used INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL,
                    expires_at INTEGER NOT NULL
                );

                CREATE INDEX IF NOT EXISTS idx_oob_codes_app_email
                    ON oob_codes(app_id, email);

                INSERT INTO schema_version (version, applied_at)
                VALUES (2, datetime('now'));",
            )?;
        }

        if version < 3 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS app_oauth_configs (
                    app_id TEXT PRIMARY KEY,
                    google_enabled INTEGER NOT NULL DEFAULT 0,
                    google_client_id TEXT NOT NULL DEFAULT '',
                    google_client_secret TEXT NOT NULL DEFAULT '',
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS federated_identities (
                    app_id TEXT NOT NULL,
                    provider_id TEXT NOT NULL,
                    raw_id TEXT NOT NULL,
                    uid TEXT NOT NULL,
                    email TEXT,
                    PRIMARY KEY (app_id, provider_id, raw_id)
                );

                CREATE INDEX IF NOT EXISTS idx_federated_uid
                    ON federated_identities(app_id, uid);

                INSERT INTO schema_version (version, applied_at)
                VALUES (3, datetime('now'));",
            )?;
        }

        if version < 4 {
            conn.execute_batch(
                "CREATE UNIQUE INDEX IF NOT EXISTS idx_users_app_phone
                    ON users(app_id, phone_number) WHERE phone_number IS NOT NULL;

                ALTER TABLE app_oauth_configs ADD COLUMN phone_password_enabled INTEGER NOT NULL DEFAULT 0;
                ALTER TABLE app_oauth_configs ADD COLUMN phone_otp_enabled INTEGER NOT NULL DEFAULT 0;

                CREATE TABLE IF NOT EXISTS phone_otp_sessions (
                    session_info TEXT PRIMARY KEY,
                    app_id TEXT NOT NULL,
                    phone_number TEXT NOT NULL,
                    code_hash TEXT NOT NULL,
                    used INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL,
                    expires_at INTEGER NOT NULL
                );

                INSERT INTO schema_version (version, applied_at)
                VALUES (4, datetime('now'));",
            )?;
        }

        Ok(())
    }

    pub fn hash_password(password: &str) -> anyhow::Result<String> {
        let salt = SaltString::generate(&mut ArgonOsRng);
        let argon2 = Argon2::default();
        let hash = argon2
            .hash_password(password.as_bytes(), &salt)
            .map_err(|e| anyhow::anyhow!("Password hashing failed: {}", e))?;
        Ok(hash.to_string())
    }

    pub fn verify_password(password: &str, hash: &str) -> bool {
        let Ok(parsed) = PasswordHash::new(hash) else {
            return false;
        };
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    }

    pub fn get_or_create_jwt_secret(&self) -> anyhow::Result<Vec<u8>> {
        let conn = self.get_conn()?;
        let existing: Option<String> = conn
            .query_row(
                "SELECT value FROM auth_config WHERE key = 'jwt_secret'",
                [],
                |row| row.get(0),
            )
            .optional()?;

        if let Some(hex_secret) = existing {
            return Ok(hex::decode(hex_secret)?);
        }

        let mut secret = vec![0u8; 32];
        OsRng.fill_bytes(&mut secret);
        let hex_secret = hex::encode(&secret);
        conn.execute(
            "INSERT INTO auth_config (key, value) VALUES ('jwt_secret', ?1)",
            params![hex_secret],
        )?;
        Ok(secret)
    }

    pub fn register_app(
        &self,
        app_id: &str,
        project_id: &str,
        api_key: &str,
        name: &str,
    ) -> anyhow::Result<AuthApp> {
        let conn = self.get_conn()?;
        let now = now_secs().to_string();
        conn.execute(
            "INSERT INTO apps (app_id, project_id, api_key, name, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(app_id) DO UPDATE SET
                project_id = excluded.project_id,
                api_key = excluded.api_key,
                name = excluded.name",
            params![app_id, project_id, api_key, name, now],
        )?;

        Ok(AuthApp {
            app_id: app_id.to_string(),
            project_id: project_id.to_string(),
            api_key: api_key.to_string(),
            name: name.to_string(),
        })
    }

    pub fn resolve_app_by_api_key(&self, api_key: &str) -> anyhow::Result<Option<AuthApp>> {
        {
            let conn = self.get_conn()?;
            let found = conn
                .query_row(
                    "SELECT app_id, project_id, api_key, name FROM apps WHERE api_key = ?1",
                    params![api_key],
                    |row| {
                        Ok(AuthApp {
                            app_id: row.get(0)?,
                            project_id: row.get(1)?,
                            api_key: row.get(2)?,
                            name: row.get(3)?,
                        })
                    },
                )
                .optional()?;
            if found.is_some() {
                return Ok(found);
            }
        }

        // Fallback: check Console's admin.db if present in the same data_dir.
        if self.admin_db_path.exists() {
            if let Ok(admin_conn) = Connection::open(&self.admin_db_path) {
                let found = admin_conn
                    .query_row(
                        "SELECT id, project_id, api_key, name FROM apps WHERE api_key = ?1",
                        params![api_key],
                        |row| {
                            Ok(AuthApp {
                                app_id: row.get(0)?,
                                project_id: row.get(1)?,
                                api_key: row.get(2)?,
                                name: row.get(3)?,
                            })
                        },
                    )
                    .optional()?;
                if found.is_some() {
                    return Ok(found);
                }
            }
        }

        Ok(None)
    }

    pub fn upsert_user(&self, user: &AuthUser) -> anyhow::Result<()> {
        let conn = self.get_conn()?;
        let providers_json = serde_json::to_string(&user.providers)?;
        conn.execute(
            "INSERT INTO users (
                uid, app_id, email, email_verified, phone_number, display_name,
                photo_url, providers, disabled, valid_since, created_at, last_login_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(uid) DO UPDATE SET
                email = excluded.email,
                email_verified = excluded.email_verified,
                phone_number = excluded.phone_number,
                display_name = excluded.display_name,
                photo_url = excluded.photo_url,
                providers = excluded.providers,
                disabled = excluded.disabled,
                valid_since = excluded.valid_since,
                last_login_at = excluded.last_login_at",
            params![
                user.uid,
                user.app_id,
                user.email,
                user.email_verified as i64,
                user.phone_number,
                user.display_name,
                user.photo_url,
                providers_json,
                user.disabled as i64,
                user.valid_since,
                user.created_at,
                user.last_login_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_user(&self, app_id: &str, uid: &str) -> anyhow::Result<Option<AuthUser>> {
        {
            let conn = self.get_conn()?;
            let found = conn
                .query_row(
                    "SELECT uid, app_id, email, email_verified, phone_number, display_name,
                            photo_url, providers, disabled, valid_since, created_at, last_login_at
                     FROM users WHERE app_id = ?1 AND uid = ?2",
                    params![app_id, uid],
                    |row| {
                        let providers_raw: String = row.get(7)?;
                        let providers: Vec<String> =
                            serde_json::from_str(&providers_raw).unwrap_or_default();
                        Ok(AuthUser {
                            uid: row.get(0)?,
                            app_id: row.get(1)?,
                            email: row.get(2)?,
                            email_verified: row.get::<_, i64>(3)? != 0,
                            phone_number: row.get(4)?,
                            display_name: row.get(5)?,
                            photo_url: row.get(6)?,
                            providers,
                            disabled: row.get::<_, i64>(8)? != 0,
                            valid_since: row.get(9)?,
                            created_at: row.get(10)?,
                            last_login_at: row.get(11)?,
                        })
                    },
                )
                .optional()?;
            if found.is_some() {
                return Ok(found);
            }
        }

        // Fallback: check Console's admin.db app_users if present.
        if self.admin_db_path.exists() {
            if let Ok(admin_conn) = Connection::open(&self.admin_db_path) {
                let found = admin_conn
                    .query_row(
                        "SELECT uid, app_id, email, phone, display_name, providers, disabled, created_at, last_sign_in_at
                         FROM app_users WHERE app_id = ?1 AND uid = ?2",
                        params![app_id, uid],
                        |row| {
                            let providers_raw: String = row.get(5)?;
                            let providers: Vec<String> =
                                serde_json::from_str(&providers_raw).unwrap_or_default();
                            let created_at: String = row.get(7)?;
                            Ok(AuthUser {
                                uid: row.get(0)?,
                                app_id: row.get(1)?,
                                email: row.get(2)?,
                                email_verified: false,
                                phone_number: row.get(3)?,
                                display_name: row.get(4)?,
                                photo_url: None,
                                providers,
                                disabled: row.get::<_, i64>(6)? != 0,
                                valid_since: created_at.clone(),
                                created_at,
                                last_login_at: row.get(8)?,
                            })
                        },
                    )
                    .optional()?;
                if found.is_some() {
                    return Ok(found);
                }
            }
        }

        Ok(None)
    }

    pub fn issue_refresh_token(
        &self,
        app_id: &str,
        project_id: &str,
        uid: &str,
        sign_in_provider: &str,
        ttl_secs: u64,
    ) -> anyhow::Result<String> {
        let mut raw_bytes = [0u8; 32];
        OsRng.fill_bytes(&mut raw_bytes);
        let raw_token = hex::encode(raw_bytes);
        let token_hash = hash_token(&raw_token);
        let now = now_secs();
        let expires_at = now + ttl_secs;

        let conn = self.get_conn()?;
        conn.execute(
            "INSERT INTO refresh_tokens (
                token_hash, app_id, project_id, uid, sign_in_provider, revoked, created_at, expires_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)",
            params![
                token_hash,
                app_id,
                project_id,
                uid,
                sign_in_provider,
                now.to_string(),
                expires_at as i64,
            ],
        )?;

        Ok(raw_token)
    }

    pub fn verify_refresh_token(
        &self,
        raw_token: &str,
    ) -> anyhow::Result<Option<RefreshTokenRecord>> {
        let token_hash = hash_token(raw_token);
        let conn = self.get_conn()?;
        let rec = conn
            .query_row(
                "SELECT token_hash, app_id, project_id, uid, sign_in_provider, revoked, expires_at
                 FROM refresh_tokens WHERE token_hash = ?1",
                params![token_hash],
                |row| {
                    Ok(RefreshTokenRecord {
                        token_hash: row.get(0)?,
                        app_id: row.get(1)?,
                        project_id: row.get(2)?,
                        uid: row.get(3)?,
                        sign_in_provider: row.get(4)?,
                        revoked: row.get::<_, i64>(5)? != 0,
                        expires_at: row.get::<_, i64>(6)? as u64,
                    })
                },
            )
            .optional()?;

        Ok(rec.filter(|r| !r.revoked && r.expires_at > now_secs()))
    }

    pub fn revoke_refresh_token(&self, app_id: &str, raw_token: &str) -> anyhow::Result<bool> {
        let token_hash = hash_token(raw_token);
        let conn = self.get_conn()?;
        let updated = conn.execute(
            "UPDATE refresh_tokens SET revoked = 1 WHERE app_id = ?1 AND token_hash = ?2",
            params![app_id, token_hash],
        )?;
        Ok(updated > 0)
    }

    pub fn revoke_user_refresh_tokens(&self, app_id: &str, uid: &str) -> anyhow::Result<usize> {
        let conn = self.get_conn()?;
        let updated = conn.execute(
            "UPDATE refresh_tokens SET revoked = 1 WHERE app_id = ?1 AND uid = ?2",
            params![app_id, uid],
        )?;
        Ok(updated)
    }

    pub fn create_email_user(
        &self,
        app_id: &str,
        email: &str,
        password_hash: &str,
        display_name: Option<&str>,
    ) -> Result<AuthUser, FirebaseError> {
        let normalized = email.trim().to_lowercase();
        if self
            .get_user_by_email_with_password(app_id, &normalized)
            .map_err(|e| FirebaseError::internal(e.to_string()))?
            .is_some()
        {
            return Err(FirebaseError::email_exists());
        }

        let mut rand_bytes = [0u8; 14];
        OsRng.fill_bytes(&mut rand_bytes);
        let uid = hex::encode(rand_bytes);
        let now = now_secs().to_string();
        let providers = vec!["password".to_string()];
        let providers_json = serde_json::to_string(&providers)
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        let display_name = display_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let conn = self
            .get_conn()
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        conn.execute(
            "INSERT INTO users (
                uid, app_id, email, email_verified, phone_number, display_name,
                photo_url, providers, disabled, valid_since, created_at, last_login_at, password_hash
             ) VALUES (?1, ?2, ?3, 0, NULL, ?4, NULL, ?5, 0, ?6, ?6, ?6, ?7)",
            params![
                uid,
                app_id,
                normalized,
                display_name,
                providers_json,
                now,
                password_hash,
            ],
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

        Ok(AuthUser {
            uid,
            app_id: app_id.to_string(),
            email: Some(normalized),
            email_verified: false,
            phone_number: None,
            display_name,
            photo_url: None,
            providers,
            disabled: false,
            valid_since: now.clone(),
            created_at: now.clone(),
            last_login_at: Some(now),
        })
    }

    pub fn get_user_by_email_with_password(
        &self,
        app_id: &str,
        email: &str,
    ) -> anyhow::Result<Option<(AuthUser, Option<String>)>> {
        let normalized = email.trim().to_lowercase();
        {
            let conn = self.get_conn()?;
            let found = conn
                .query_row(
                    "SELECT uid, app_id, email, email_verified, phone_number, display_name,
                            photo_url, providers, disabled, valid_since, created_at, last_login_at, password_hash
                     FROM users WHERE app_id = ?1 AND lower(email) = ?2",
                    params![app_id, normalized],
                    |row| {
                        let providers_raw: String = row.get(7)?;
                        let providers: Vec<String> =
                            serde_json::from_str(&providers_raw).unwrap_or_default();
                        let user = AuthUser {
                            uid: row.get(0)?,
                            app_id: row.get(1)?,
                            email: row.get(2)?,
                            email_verified: row.get::<_, i64>(3)? != 0,
                            phone_number: row.get(4)?,
                            display_name: row.get(5)?,
                            photo_url: row.get(6)?,
                            providers,
                            disabled: row.get::<_, i64>(8)? != 0,
                            valid_since: row.get(9)?,
                            created_at: row.get(10)?,
                            last_login_at: row.get(11)?,
                        };
                        let pw_hash: Option<String> = row.get(12)?;
                        Ok((user, pw_hash))
                    },
                )
                .optional()?;
            if found.is_some() {
                return Ok(found);
            }
        }

        // Fallback: check Console's admin.db app_users if present.
        if self.admin_db_path.exists() {
            if let Ok(admin_conn) = Connection::open(&self.admin_db_path) {
                let found = admin_conn
                    .query_row(
                        "SELECT uid, app_id, email, phone, display_name, providers, disabled, created_at, last_sign_in_at, password_hash
                         FROM app_users WHERE app_id = ?1 AND lower(email) = ?2",
                        params![app_id, normalized],
                        |row| {
                            let providers_raw: String = row.get(5)?;
                            let providers: Vec<String> =
                                serde_json::from_str(&providers_raw).unwrap_or_default();
                            let created_at: String = row.get(7)?;
                            let user = AuthUser {
                                uid: row.get(0)?,
                                app_id: row.get(1)?,
                                email: row.get(2)?,
                                email_verified: false,
                                phone_number: row.get(3)?,
                                display_name: row.get(4)?,
                                photo_url: None,
                                providers,
                                disabled: row.get::<_, i64>(6)? != 0,
                                valid_since: created_at.clone(),
                                created_at,
                                last_login_at: row.get(8)?,
                            };
                            let pw_hash: Option<String> = row.get(9)?;
                            Ok((user, pw_hash))
                        },
                    )
                    .optional()?;
                if found.is_some() {
                    return Ok(found);
                }
            }
        }

        Ok(None)
    }

    pub fn touch_last_login(&self, app_id: &str, uid: &str) -> anyhow::Result<()> {
        let now = now_secs().to_string();
        let conn = self.get_conn()?;
        conn.execute(
            "UPDATE users SET last_login_at = ?1 WHERE app_id = ?2 AND uid = ?3",
            params![now, app_id, uid],
        )?;
        Ok(())
    }

    pub fn issue_oob_code(
        &self,
        app_id: &str,
        uid: &str,
        email: &str,
        request_type: &str,
        ttl_secs: u64,
    ) -> anyhow::Result<String> {
        let mut raw_bytes = [0u8; 24];
        OsRng.fill_bytes(&mut raw_bytes);
        let raw_code = hex::encode(raw_bytes);
        let code_hash = hash_token(&raw_code);
        let now = now_secs();
        let expires_at = now + ttl_secs;

        let conn = self.get_conn()?;
        conn.execute(
            "INSERT INTO oob_codes (code_hash, app_id, uid, email, request_type, used, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)",
            params![
                code_hash,
                app_id,
                uid,
                email.trim().to_lowercase(),
                request_type,
                now.to_string(),
                expires_at as i64,
            ],
        )?;

        Ok(raw_code)
    }

    pub fn verify_and_consume_oob_code(
        &self,
        app_id: &str,
        raw_code: &str,
        consume: bool,
    ) -> Result<OobCodeRecord, FirebaseError> {
        let code_hash = hash_token(raw_code);
        let conn = self
            .get_conn()
            .map_err(|e| FirebaseError::internal(e.to_string()))?;

        let row = conn
            .query_row(
                "SELECT code_hash, app_id, uid, email, request_type, used, expires_at
                 FROM oob_codes WHERE app_id = ?1 AND code_hash = ?2",
                params![app_id, code_hash],
                |row| {
                    Ok((
                        OobCodeRecord {
                            code_hash: row.get(0)?,
                            app_id: row.get(1)?,
                            uid: row.get(2)?,
                            email: row.get(3)?,
                            request_type: row.get(4)?,
                        },
                        row.get::<_, i64>(5)? != 0,
                        row.get::<_, i64>(6)? as u64,
                    ))
                },
            )
            .optional()
            .map_err(|e| FirebaseError::internal(e.to_string()))?
            .ok_or_else(FirebaseError::invalid_oob_code)?;

        let (rec, used, expires_at) = row;
        if used {
            return Err(FirebaseError::invalid_oob_code());
        }
        if expires_at <= now_secs() {
            return Err(FirebaseError::expired_oob_code());
        }

        if consume {
            conn.execute(
                "UPDATE oob_codes SET used = 1 WHERE code_hash = ?1",
                params![rec.code_hash],
            )
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        }

        Ok(rec)
    }

    pub fn update_user_password(
        &self,
        app_id: &str,
        uid: &str,
        password_hash: &str,
    ) -> anyhow::Result<()> {
        let now = now_secs().to_string();
        let conn = self.get_conn()?;
        conn.execute(
            "UPDATE users SET password_hash = ?1, valid_since = ?2 WHERE app_id = ?3 AND uid = ?4",
            params![password_hash, now, app_id, uid],
        )?;
        Ok(())
    }

    pub fn update_user_profile(
        &self,
        app_id: &str,
        uid: &str,
        update: UserProfileUpdate,
    ) -> Result<AuthUser, FirebaseError> {
        let mut user = self
            .get_user(app_id, uid)
            .map_err(|e| FirebaseError::internal(e.to_string()))?
            .ok_or_else(FirebaseError::user_not_found)?;

        if let Some(ref new_email) = update.email {
            let normalized = new_email.trim().to_lowercase();
            if let Some((existing, _)) = self
                .get_user_by_email_with_password(app_id, &normalized)
                .map_err(|e| FirebaseError::internal(e.to_string()))?
            {
                if existing.uid != uid {
                    return Err(FirebaseError::email_exists());
                }
            }
            user.email = Some(normalized);
            user.email_verified = false;
        }

        if let Some(dn) = update.display_name {
            user.display_name = dn;
        }
        if let Some(pu) = update.photo_url {
            user.photo_url = pu;
        }

        let conn = self
            .get_conn()
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        let now = now_secs().to_string();
        if update.password_hash.is_some() {
            user.valid_since = now.clone();
        }

        conn.execute(
            "UPDATE users SET email = ?1, email_verified = ?2, display_name = ?3, photo_url = ?4, valid_since = ?5
             WHERE app_id = ?6 AND uid = ?7",
            params![
                user.email,
                user.email_verified as i64,
                user.display_name,
                user.photo_url,
                user.valid_since,
                app_id,
                uid,
            ],
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

        if let Some(pw_hash) = update.password_hash {
            conn.execute(
                "UPDATE users SET password_hash = ?1 WHERE app_id = ?2 AND uid = ?3",
                params![pw_hash, app_id, uid],
            )
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        }

        Ok(user)
    }

    pub fn delete_user(&self, app_id: &str, uid: &str) -> anyhow::Result<bool> {
        let conn = self.get_conn()?;
        conn.execute(
            "DELETE FROM federated_identities WHERE app_id = ?1 AND uid = ?2",
            params![app_id, uid],
        )?;
        conn.execute(
            "DELETE FROM refresh_tokens WHERE app_id = ?1 AND uid = ?2",
            params![app_id, uid],
        )?;
        let deleted = conn.execute(
            "DELETE FROM users WHERE app_id = ?1 AND uid = ?2",
            params![app_id, uid],
        )?;
        Ok(deleted > 0)
    }

    pub fn set_google_oauth_config(
        &self,
        app_id: &str,
        enabled: bool,
        client_id: &str,
        client_secret: &str,
    ) -> anyhow::Result<GoogleOAuthConfig> {
        let now = now_secs().to_string();
        let conn = self.get_conn()?;
        conn.execute(
            "INSERT INTO app_oauth_configs (app_id, google_enabled, google_client_id, google_client_secret, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(app_id) DO UPDATE SET
                google_enabled = excluded.google_enabled,
                google_client_id = excluded.google_client_id,
                google_client_secret = excluded.google_client_secret,
                updated_at = excluded.updated_at",
            params![
                app_id,
                enabled as i64,
                client_id.trim(),
                client_secret.trim(),
                now
            ],
        )?;
        Ok(GoogleOAuthConfig {
            enabled,
            client_id: client_id.trim().to_string(),
            client_secret: client_secret.trim().to_string(),
        })
    }

    pub fn get_google_oauth_config(&self, app_id: &str) -> anyhow::Result<GoogleOAuthConfig> {
        {
            let conn = self.get_conn()?;
            let found = conn
                .query_row(
                    "SELECT google_enabled, google_client_id, google_client_secret
                     FROM app_oauth_configs WHERE app_id = ?1",
                    params![app_id],
                    |row| {
                        Ok(GoogleOAuthConfig {
                            enabled: row.get::<_, i64>(0)? != 0,
                            client_id: row.get(1)?,
                            client_secret: row.get(2)?,
                        })
                    },
                )
                .optional()?;
            if let Some(cfg) = found {
                return Ok(cfg);
            }
        }

        // Fallback: check Console's admin.db app_auth_providers if present.
        if self.admin_db_path.exists() {
            if let Ok(admin_conn) = Connection::open(&self.admin_db_path) {
                let found = admin_conn
                    .query_row(
                        "SELECT google_enabled, google_client_id, google_client_secret
                         FROM app_auth_providers WHERE app_id = ?1",
                        params![app_id],
                        |row| {
                            Ok(GoogleOAuthConfig {
                                enabled: row.get::<_, i64>(0)? != 0,
                                client_id: row.get(1)?,
                                client_secret: row.get(2)?,
                            })
                        },
                    )
                    .optional()?;
                if let Some(cfg) = found {
                    return Ok(cfg);
                }
            }
        }

        Ok(GoogleOAuthConfig::default())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_federated_user(
        &self,
        app_id: &str,
        provider_id: &str,
        raw_id: &str,
        email: Option<&str>,
        email_verified: bool,
        full_name: Option<&str>,
        photo_url: Option<&str>,
    ) -> Result<(AuthUser, bool), FirebaseError> {
        let normalized_email = email
            .map(|e| e.trim().to_lowercase())
            .filter(|e| !e.is_empty());
        let display_name = full_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let photo = photo_url
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        // 1. Check existing federated identity by (app_id, provider_id, raw_id).
        let existing_uid: Option<String> = {
            let conn = self
                .get_conn()
                .map_err(|e| FirebaseError::internal(e.to_string()))?;
            conn.query_row(
                "SELECT uid FROM federated_identities
                 WHERE app_id = ?1 AND provider_id = ?2 AND raw_id = ?3",
                params![app_id, provider_id, raw_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| FirebaseError::internal(e.to_string()))?
        };

        if let Some(uid) = existing_uid {
            if let Some(mut user) = self
                .get_user(app_id, &uid)
                .map_err(|e| FirebaseError::internal(e.to_string()))?
            {
                if user.disabled {
                    return Err(FirebaseError::user_disabled());
                }
                user.last_login_at = Some(now_secs().to_string());
                if display_name.is_some() {
                    user.display_name = display_name;
                }
                if photo.is_some() {
                    user.photo_url = photo;
                }
                if email_verified {
                    user.email_verified = true;
                }
                self.upsert_user(&user)
                    .map_err(|e| FirebaseError::internal(e.to_string()))?;
                return Ok((user, false));
            }
        }

        // 2. Link by verified email if an account already exists with that email.
        if email_verified {
            if let Some(ref email_addr) = normalized_email {
                if let Some((mut user, _)) = self
                    .get_user_by_email_with_password(app_id, email_addr)
                    .map_err(|e| FirebaseError::internal(e.to_string()))?
                {
                    if user.disabled {
                        return Err(FirebaseError::user_disabled());
                    }
                    if !user.providers.iter().any(|p| p == provider_id) {
                        user.providers.push(provider_id.to_string());
                    }
                    user.email_verified = true;
                    user.last_login_at = Some(now_secs().to_string());
                    if user.display_name.is_none() {
                        user.display_name = display_name;
                    }
                    if user.photo_url.is_none() {
                        user.photo_url = photo;
                    }
                    self.upsert_user(&user)
                        .map_err(|e| FirebaseError::internal(e.to_string()))?;

                    let conn = self
                        .get_conn()
                        .map_err(|e| FirebaseError::internal(e.to_string()))?;
                    conn.execute(
                        "INSERT OR REPLACE INTO federated_identities (app_id, provider_id, raw_id, uid, email)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![app_id, provider_id, raw_id, user.uid, email_addr],
                    )
                    .map_err(|e| FirebaseError::internal(e.to_string()))?;

                    return Ok((user, false));
                }
            }
        }

        // 3. Create new user + federated identity.
        let mut rand_bytes = [0u8; 14];
        OsRng.fill_bytes(&mut rand_bytes);
        let uid = hex::encode(rand_bytes);
        let now = now_secs().to_string();

        let user = AuthUser {
            uid: uid.clone(),
            app_id: app_id.to_string(),
            email: normalized_email.clone(),
            email_verified,
            phone_number: None,
            display_name,
            photo_url: photo,
            providers: vec![provider_id.to_string()],
            disabled: false,
            valid_since: now.clone(),
            created_at: now.clone(),
            last_login_at: Some(now),
        };
        self.upsert_user(&user)
            .map_err(|e| FirebaseError::internal(e.to_string()))?;

        let conn = self
            .get_conn()
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        conn.execute(
            "INSERT INTO federated_identities (app_id, provider_id, raw_id, uid, email)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![app_id, provider_id, raw_id, uid, normalized_email],
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

        Ok((user, true))
    }

    pub fn set_phone_auth_config(
        &self,
        app_id: &str,
        phone_password_enabled: bool,
        phone_otp_enabled: bool,
    ) -> anyhow::Result<PhoneAuthConfig> {
        let now = now_secs().to_string();
        let conn = self.get_conn()?;
        conn.execute(
            "INSERT INTO app_oauth_configs (app_id, phone_password_enabled, phone_otp_enabled, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(app_id) DO UPDATE SET
                phone_password_enabled = excluded.phone_password_enabled,
                phone_otp_enabled = excluded.phone_otp_enabled,
                updated_at = excluded.updated_at",
            params![
                app_id,
                phone_password_enabled as i64,
                phone_otp_enabled as i64,
                now
            ],
        )?;
        Ok(PhoneAuthConfig {
            phone_password_enabled,
            phone_otp_enabled,
        })
    }

    pub fn get_phone_auth_config(&self, app_id: &str) -> anyhow::Result<PhoneAuthConfig> {
        {
            let conn = self.get_conn()?;
            let found = conn
                .query_row(
                    "SELECT phone_password_enabled, phone_otp_enabled
                     FROM app_oauth_configs WHERE app_id = ?1",
                    params![app_id],
                    |row| {
                        Ok(PhoneAuthConfig {
                            phone_password_enabled: row.get::<_, i64>(0)? != 0,
                            phone_otp_enabled: row.get::<_, i64>(1)? != 0,
                        })
                    },
                )
                .optional()?;
            if let Some(cfg) = found {
                return Ok(cfg);
            }
        }

        if self.admin_db_path.exists() {
            if let Ok(admin_conn) = Connection::open(&self.admin_db_path) {
                let found = admin_conn
                    .query_row(
                        "SELECT phone_password_enabled, phone_otp_enabled
                         FROM app_auth_providers WHERE app_id = ?1",
                        params![app_id],
                        |row| {
                            Ok(PhoneAuthConfig {
                                phone_password_enabled: row.get::<_, i64>(0)? != 0,
                                phone_otp_enabled: row.get::<_, i64>(1)? != 0,
                            })
                        },
                    )
                    .optional()?;
                if let Some(cfg) = found {
                    return Ok(cfg);
                }
            }
        }

        Ok(PhoneAuthConfig::default())
    }

    pub fn get_user_by_phone_with_password(
        &self,
        app_id: &str,
        phone: &str,
    ) -> anyhow::Result<Option<(AuthUser, Option<String>)>> {
        {
            let conn = self.get_conn()?;
            let found = conn
                .query_row(
                    "SELECT uid, app_id, email, email_verified, phone_number, display_name,
                            photo_url, providers, disabled, valid_since, created_at, last_login_at, password_hash
                     FROM users WHERE app_id = ?1 AND phone_number = ?2",
                    params![app_id, phone],
                    |row| {
                        let providers_raw: String = row.get(7)?;
                        let providers: Vec<String> =
                            serde_json::from_str(&providers_raw).unwrap_or_default();
                        let user = AuthUser {
                            uid: row.get(0)?,
                            app_id: row.get(1)?,
                            email: row.get(2)?,
                            email_verified: row.get::<_, i64>(3)? != 0,
                            phone_number: row.get(4)?,
                            display_name: row.get(5)?,
                            photo_url: row.get(6)?,
                            providers,
                            disabled: row.get::<_, i64>(8)? != 0,
                            valid_since: row.get(9)?,
                            created_at: row.get(10)?,
                            last_login_at: row.get(11)?,
                        };
                        let pw_hash: Option<String> = row.get(12)?;
                        Ok((user, pw_hash))
                    },
                )
                .optional()?;
            if found.is_some() {
                return Ok(found);
            }
        }

        if self.admin_db_path.exists() {
            if let Ok(admin_conn) = Connection::open(&self.admin_db_path) {
                let found = admin_conn
                    .query_row(
                        "SELECT uid, app_id, email, phone, display_name, providers, disabled, created_at, last_sign_in_at, password_hash
                         FROM app_users WHERE app_id = ?1 AND phone = ?2",
                        params![app_id, phone],
                        |row| {
                            let providers_raw: String = row.get(5)?;
                            let providers: Vec<String> =
                                serde_json::from_str(&providers_raw).unwrap_or_default();
                            let created_at: String = row.get(7)?;
                            let user = AuthUser {
                                uid: row.get(0)?,
                                app_id: row.get(1)?,
                                email: row.get(2)?,
                                email_verified: false,
                                phone_number: row.get(3)?,
                                display_name: row.get(4)?,
                                photo_url: None,
                                providers,
                                disabled: row.get::<_, i64>(6)? != 0,
                                valid_since: created_at.clone(),
                                created_at,
                                last_login_at: row.get(8)?,
                            };
                            let pw_hash: Option<String> = row.get(9)?;
                            Ok((user, pw_hash))
                        },
                    )
                    .optional()?;
                if found.is_some() {
                    return Ok(found);
                }
            }
        }

        Ok(None)
    }

    pub fn create_phone_user(
        &self,
        app_id: &str,
        phone: &str,
        password_hash: &str,
        display_name: Option<&str>,
    ) -> Result<AuthUser, FirebaseError> {
        if self
            .get_user_by_phone_with_password(app_id, phone)
            .map_err(|e| FirebaseError::internal(e.to_string()))?
            .is_some()
        {
            return Err(FirebaseError::phone_exists());
        }

        let mut rand_bytes = [0u8; 14];
        OsRng.fill_bytes(&mut rand_bytes);
        let uid = hex::encode(rand_bytes);
        let now = now_secs().to_string();
        let providers = vec!["phone".to_string()];
        let providers_json = serde_json::to_string(&providers)
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        let display_name = display_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let conn = self
            .get_conn()
            .map_err(|e| FirebaseError::internal(e.to_string()))?;
        conn.execute(
            "INSERT INTO users (
                uid, app_id, email, email_verified, phone_number, display_name,
                photo_url, providers, disabled, valid_since, created_at, last_login_at, password_hash
             ) VALUES (?1, ?2, NULL, 0, ?3, ?4, NULL, ?5, 0, ?6, ?6, ?6, ?7)",
            params![
                uid,
                app_id,
                phone,
                display_name,
                providers_json,
                now,
                password_hash,
            ],
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

        Ok(AuthUser {
            uid,
            app_id: app_id.to_string(),
            email: None,
            email_verified: false,
            phone_number: Some(phone.to_string()),
            display_name,
            photo_url: None,
            providers,
            disabled: false,
            valid_since: now.clone(),
            created_at: now.clone(),
            last_login_at: Some(now),
        })
    }

    pub fn upsert_phone_otp_user(
        &self,
        app_id: &str,
        phone: &str,
    ) -> Result<(AuthUser, bool), FirebaseError> {
        if let Some((mut user, _)) = self
            .get_user_by_phone_with_password(app_id, phone)
            .map_err(|e| FirebaseError::internal(e.to_string()))?
        {
            if user.disabled {
                return Err(FirebaseError::user_disabled());
            }
            if !user.providers.iter().any(|p| p == "phone") {
                user.providers.push("phone".to_string());
            }
            user.last_login_at = Some(now_secs().to_string());
            self.upsert_user(&user)
                .map_err(|e| FirebaseError::internal(e.to_string()))?;
            return Ok((user, false));
        }

        let mut rand_bytes = [0u8; 14];
        OsRng.fill_bytes(&mut rand_bytes);
        let uid = hex::encode(rand_bytes);
        let now = now_secs().to_string();

        let user = AuthUser {
            uid,
            app_id: app_id.to_string(),
            email: None,
            email_verified: false,
            phone_number: Some(phone.to_string()),
            display_name: None,
            photo_url: None,
            providers: vec!["phone".to_string()],
            disabled: false,
            valid_since: now.clone(),
            created_at: now.clone(),
            last_login_at: Some(now),
        };
        self.upsert_user(&user)
            .map_err(|e| FirebaseError::internal(e.to_string()))?;

        Ok((user, true))
    }

    pub fn issue_phone_otp_session(
        &self,
        app_id: &str,
        phone: &str,
        ttl_secs: u64,
    ) -> anyhow::Result<(String, String)> {
        let mut sess_bytes = [0u8; 24];
        OsRng.fill_bytes(&mut sess_bytes);
        let session_info = hex::encode(sess_bytes);

        let mut code_bytes = [0u8; 4];
        OsRng.fill_bytes(&mut code_bytes);
        let num = u32::from_be_bytes(code_bytes) % 1_000_000;
        let code = format!("{:06}", num);
        let code_hash = hash_token(&code);

        let now = now_secs();
        let expires_at = now + ttl_secs;

        let conn = self.get_conn()?;
        conn.execute(
            "INSERT INTO phone_otp_sessions (session_info, app_id, phone_number, code_hash, used, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6)",
            params![
                session_info,
                app_id,
                phone,
                code_hash,
                now.to_string(),
                expires_at as i64,
            ],
        )?;

        Ok((session_info, code))
    }

    pub fn verify_and_consume_phone_otp(
        &self,
        app_id: &str,
        session_info: &str,
        code: &str,
    ) -> Result<String, FirebaseError> {
        let conn = self
            .get_conn()
            .map_err(|e| FirebaseError::internal(e.to_string()))?;

        let row = conn
            .query_row(
                "SELECT phone_number, code_hash, used, expires_at
                 FROM phone_otp_sessions WHERE app_id = ?1 AND session_info = ?2",
                params![app_id, session_info],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)? != 0,
                        row.get::<_, i64>(3)? as u64,
                    ))
                },
            )
            .optional()
            .map_err(|e| FirebaseError::internal(e.to_string()))?
            .ok_or_else(FirebaseError::invalid_code)?;

        let (phone_number, expected_hash, used, expires_at) = row;
        if used || expires_at <= now_secs() {
            return Err(FirebaseError::session_expired());
        }
        if hash_token(code.trim()) != expected_hash {
            return Err(FirebaseError::invalid_code());
        }

        conn.execute(
            "UPDATE phone_otp_sessions SET used = 1 WHERE session_info = ?1",
            params![session_info],
        )
        .map_err(|e| FirebaseError::internal(e.to_string()))?;

        Ok(phone_number)
    }
}

fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
