//! The default desktop backend on macOS. Normal reads and writes never go to
//! the Keychain. Startup alone can copy the app's old credentials.

use std::path::{Path, PathBuf};

use sea_orm::DatabaseConnection;

use super::local::Vault;
use super::{channel_token_key, secret_key, token_key};

pub use super::local::ImportReport;

pub(crate) const VAULT_DIR: &str = "local-credentials";
pub(crate) const DEV_VAULT_DIR: &str = "local-credentials-dev";

fn at(data_dir: &Path) -> Vault {
    Vault::new(data_dir.join(if crate::db::DEV_DATA {
        DEV_VAULT_DIR
    } else {
        VAULT_DIR
    }))
}

#[cfg(all(feature = "tauri-runtime", target_os = "macos"))]
fn current() -> Result<Vault, String> {
    let root = crate::paths::desktop_data_dir(
        std::env::var_os("CODEG_DATA_DIR").as_deref(),
        dirs::data_dir().as_deref(),
        "app.codeg",
    )
    .ok_or_else(|| "cannot find the Codeg data directory".to_string())?;
    Ok(at(&root))
}

#[cfg(all(feature = "tauri-runtime", target_os = "macos"))]
pub(super) fn get(name: &str) -> Result<Option<String>, String> {
    current()?.get(name).map_err(|error| error.to_string())
}

#[cfg(all(feature = "tauri-runtime", target_os = "macos"))]
pub(super) fn set(name: &str, value: &str) -> Result<(), String> {
    current()?
        .set(name, value)
        .map_err(|error| error.to_string())
}

#[cfg(all(feature = "tauri-runtime", target_os = "macos"))]
pub(super) fn delete(name: &str) -> Result<(), String> {
    current()?.delete(name).map_err(|error| error.to_string())
}

/// The Git helper gets the runtime's effective data directory explicitly.
/// In particular a helper launched from another cwd must not read another
/// profile's credentials or perform a legacy import of its own.
pub(crate) fn git_token_at(data_dir: &Path, account_id: &str) -> Result<Option<String>, String> {
    at(data_dir)
        .get(&token_key(account_id))
        .map_err(|error| error.to_string())
}

/// Called before starting any desktop service that might use a credential.
/// A fresh installation does not query the Keychain at all. On upgrades only
/// known Codeg secrets and tokens belonging to configured accounts/channels
/// are considered; no enumeration of the user's Keychain is needed. The
/// application supplies its feature-owned secret names (without `secret:`),
/// so the storage layer need not depend on those features.
#[cfg(all(feature = "tauri-runtime", target_os = "macos"))]
pub async fn import_legacy_on_startup(
    data_dir: PathBuf,
    has_legacy_database: bool,
    conn: &DatabaseConnection,
    known_secrets: &[&str],
) -> Result<ImportReport, String> {
    import_with_reader(
        data_dir,
        has_legacy_database,
        conn,
        known_secrets,
        super::native::get,
    )
    .await
}

async fn import_with_reader(
    data_dir: PathBuf,
    has_legacy_database: bool,
    conn: &DatabaseConnection,
    known_secrets: &[&str],
    read_legacy: impl FnMut(&str) -> Result<Option<String>, String> + Send + 'static,
) -> Result<ImportReport, String> {
    let vault = at(&data_dir);
    let (vault, complete) = tokio::task::spawn_blocking(move || {
        let complete = vault.prepare_import().map_err(|error| error.to_string())?;
        Ok::<_, String>((vault, complete))
    })
    .await
    .map_err(|error| error.to_string())??;
    if complete {
        return Ok(ImportReport::default());
    }

    let names = if has_legacy_database {
        legacy_names(conn, known_secrets).await?
    } else {
        Vec::new()
    };
    tokio::task::spawn_blocking(move || {
        vault
            .import_once(names, read_legacy)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

async fn legacy_names(
    conn: &DatabaseConnection,
    known_secrets: &[&str],
) -> Result<Vec<String>, String> {
    use crate::db::service::chat_channel_service;
    let accounts = crate::git_credential::read_github_accounts(conn).await?;
    let channels = chat_channel_service::list_all(conn)
        .await
        .map_err(|error| error.to_string())?;
    let mut names: Vec<_> = known_secrets.iter().map(|name| secret_key(name)).collect();
    if let Some(accounts) = accounts {
        names.extend(
            accounts
                .accounts
                .iter()
                .map(|account| token_key(&account.id)),
        );
    }
    names.extend(channels.iter().map(|channel| channel_token_key(channel.id)));
    names.sort_unstable();
    names.dedup();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{
        service::{app_metadata_service, chat_channel_service},
        test_helpers::fresh_in_memory_db,
    };

    // Model the feature-owned secret names supplied by desktop startup.
    const KNOWN_SECRETS: [&str; 7] = [
        "translation-dashscope-api-key",
        "translation-tokenhub-api-key",
        "image-gen-api-keys",
        "config-sync-webdav-password",
        "config-sync-snapshot-passphrase",
        "srn-example",
        "srn-web-key",
    ];

    #[tokio::test]
    async fn copies_active_keychain_names_and_the_git_helper_reads_the_same_profile() {
        let db = fresh_in_memory_db().await;
        let tmp = tempfile::tempdir().unwrap();
        let other_profile = tempfile::tempdir().unwrap();
        app_metadata_service::upsert_value(&db.conn, "github_accounts", &serde_json::json!({"accounts": [{
            "id": "example-account", "server_url": "https://example.test", "username": "example",
            "scopes": [], "is_default": true, "created_at": "2026-01-01"
        }]}).to_string()).await.unwrap();
        let channel = chat_channel_service::create(
            &db.conn,
            "example".into(),
            "telegram".into(),
            "{}".into(),
            false,
            false,
            None,
        )
        .await
        .unwrap();
        let mut candidates = KNOWN_SECRETS.map(secret_key).to_vec();
        candidates.push(token_key("example-account"));
        candidates.push(channel_token_key(channel.id));
        let total = candidates.len();
        let report = import_with_reader(
            tmp.path().to_path_buf(),
            true,
            &db.conn,
            &KNOWN_SECRETS,
            move |entry| {
                assert!(
                    candidates.iter().any(|name| name == entry),
                    "must not look up unrelated Keychain entries"
                );
                Ok(Some(format!("saved:{entry}")))
            },
        )
        .await
        .unwrap();
        assert_eq!(report.copied, total);
        assert_eq!(
            git_token_at(tmp.path(), "example-account")
                .unwrap()
                .as_deref(),
            Some("saved:github-token:example-account")
        );
        assert_eq!(
            git_token_at(other_profile.path(), "example-account").unwrap(),
            None
        );
        assert_eq!(
            at(tmp.path())
                .get(&secret_key("srn-web-key"))
                .unwrap()
                .as_deref(),
            Some("saved:secret:srn-web-key")
        );
        import_with_reader(
            tmp.path().to_path_buf(),
            true,
            &db.conn,
            &KNOWN_SECRETS,
            |_| panic!("later launch accessed the old store"),
        )
        .await
        .unwrap();
    }
}
