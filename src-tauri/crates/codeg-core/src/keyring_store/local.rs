//! The private SQLite store used by macOS desktop. Only sealed values enter
//! SQLite, and neither this database nor its key is in the app backup. A
//! separate database also keeps credential changes out of the config sync and
//! lets the short-lived Git credential helper use the same synchronous store.

use std::fs::{self, DirBuilder, File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use rand::{rngs::OsRng, RngCore};
use rusqlite::{params, Connection, ErrorCode, OpenFlags, OptionalExtension, TransactionBehavior};

const DB_NAME: &str = "credentials.sqlite3";
const KEY_NAME: &str = "master.key";
const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;
const FORMAT: u8 = 1;
const SCHEMA_VERSION: i64 = 1;
const CHECK_NAME: &str = "vault-key-check";
const CHECK_TEXT: &str = "codeg-local-credentials";

#[derive(Debug, thiserror::Error)]
pub(super) enum Error {
    #[error("local credential storage I/O: {0}")]
    Io(#[from] io::Error),
    #[error("local credential database: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("local credential storage is not private: {0}")]
    NotPrivate(&'static str),
    #[error("the local credential key is missing or invalid")]
    Key,
    #[error("local credential storage could not generate random bytes")]
    Random,
    #[error("the local credential database uses an unsupported format")]
    Schema,
    #[error("a local credential could not be authenticated with this key")]
    Envelope,
}

type Result<T> = std::result::Result<T, Error>;

pub(super) struct Vault {
    dir: PathBuf,
}

struct OpenVault {
    conn: Connection,
    cipher: Aes256Gcm,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub copied: usize,
    pub unreadable: usize,
}

impl Vault {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn get(&self, name: &str) -> Result<Option<String>> {
        retry_busy(|| {
            let Some(vault) = self.open(false)? else {
                return Ok(None);
            };
            let sealed: Option<Vec<u8>> = vault
                .conn
                .query_row(
                    "SELECT sealed FROM credentials WHERE name = ?1",
                    [name],
                    |row| row.get(0),
                )
                .optional()?;
            sealed
                .map(|sealed| unseal(&vault.cipher, name, &sealed))
                .transpose()
        })
    }

    pub fn set(&self, name: &str, value: &str) -> Result<()> {
        retry_busy(|| {
            let vault = self.open(true)?.expect("create opens the vault");
            let sealed = seal(&vault.cipher, name, value)?;
            vault.conn.execute(
                "INSERT INTO credentials (name, sealed) VALUES (?1, ?2) \
                 ON CONFLICT(name) DO UPDATE SET sealed = excluded.sealed",
                params![name, sealed],
            )?;
            Ok(())
        })
    }

    pub fn delete(&self, name: &str) -> Result<()> {
        retry_busy(|| {
            if let Some(vault) = self.open(false)? {
                vault
                    .conn
                    .execute("DELETE FROM credentials WHERE name = ?1", [name])?;
            }
            Ok(())
        })
    }

    /// Prepare the vault for startup, even if a previous run stopped after
    /// creating the DB file but before its schema transaction committed.
    pub fn prepare_import(&self) -> Result<bool> {
        retry_busy(|| {
            let vault = self.open(true)?.expect("create opens the vault");
            imported(&vault.conn)
        })
    }

    /// The one and only entry point that can use the legacy reader. An absent
    /// or denied item is not retried on normal reads (or the next update).
    /// Original items are never changed. The copied values and completion bit
    /// commit together; a failed write cannot mark an incomplete copy done.
    pub fn import_once(
        &self,
        names: Vec<String>,
        mut read_legacy: impl FnMut(&str) -> std::result::Result<Option<String>, String>,
    ) -> Result<ImportReport> {
        retry_busy(|| {
            let mut vault = self.open(true)?.expect("create opens the vault");
            let tx = vault
                .conn
                .transaction_with_behavior(TransactionBehavior::Immediate)?;
            let mut report = ImportReport::default();
            if imported(&tx)? {
                return Ok(report);
            }
            for name in &names {
                // A local write that preceded this import is authoritative.
                let exists: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM credentials WHERE name = ?1)",
                    [name.as_str()],
                    |row| row.get(0),
                )?;
                if exists {
                    continue;
                }
                match read_legacy(name) {
                    Ok(Some(value)) => {
                        let sealed = seal(&vault.cipher, name, &value)?;
                        tx.execute(
                            "INSERT INTO credentials (name, sealed) VALUES (?1, ?2)",
                            params![name, sealed],
                        )?;
                        report.copied += 1;
                    }
                    Ok(None) => {}
                    Err(_) => report.unreadable += 1,
                }
            }
            tx.execute("UPDATE vault SET legacy_imported = 1 WHERE id = 1", [])?;
            tx.commit()?;
            Ok(report)
        })
    }

    fn open(&self, create: bool) -> Result<Option<OpenVault>> {
        // SQLite's NOFOLLOW rejects symlinks anywhere in the path, including
        // macOS's /var -> /private/var. Resolve the app data directory only:
        // the vault directory and its contents must still be plain files.
        let parent = self
            .dir
            .parent()
            .ok_or(Error::NotPrivate("vault has no parent"))?;
        let name = self
            .dir
            .file_name()
            .ok_or(Error::NotPrivate("invalid vault directory"))?;
        let path = match fs::canonicalize(parent) {
            Ok(parent) => parent.join(name),
            Err(err) if !create && err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        if create {
            match DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => {}
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err.into()),
            }
        }
        let dir = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
            .open(&path)
        {
            Ok(dir) => dir,
            Err(err) if !create && err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        check_private(&dir, true)?;
        let db_path = path.join(DB_NAME);
        let db_exists = private_file(&db_path)?.is_some();
        if !db_exists && !create {
            return Ok(None);
        }
        let key = Self::load_key(&path, &dir, !db_exists)?;
        let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| Error::Key)?;
        if !db_exists {
            // SQLite inherits the database's permissions for its journal. The
            // private directory covers both, even during creation.
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&db_path)
            {
                Ok(file) => {
                    file.set_permissions(fs::Permissions::from_mode(0o600))?;
                    check_private(&file, false)?;
                }
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                    private_file(&db_path)?.ok_or(Error::NotPrivate("database disappeared"))?;
                }
                Err(err) => return Err(err.into()),
            }
        }
        let mut conn = Connection::open_with_flags(
            &db_path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        conn.busy_timeout(Duration::from_secs(30))?;
        if create && conn.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))? == 0
        {
            // Recover from a crash between creating the file and initializing
            // the schema. Initialization and key check are one transaction.
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            if tx.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))? == 0 {
                tx.execute_batch(
                    "CREATE TABLE vault (id INTEGER PRIMARY KEY CHECK (id = 1), key_check BLOB NOT NULL, legacy_imported INTEGER NOT NULL); \
                     CREATE TABLE credentials (name TEXT PRIMARY KEY NOT NULL, sealed BLOB NOT NULL) WITHOUT ROWID; \
                     PRAGMA user_version = 1;",
                )?;
                tx.execute(
                    "INSERT INTO vault VALUES (1, ?1, 0)",
                    [seal(&cipher, CHECK_NAME, CHECK_TEXT)?],
                )?;
            }
            tx.commit()?;
        }
        if conn.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))?
            != SCHEMA_VERSION
        {
            return Err(Error::Schema);
        }
        let check: Vec<u8> =
            conn.query_row("SELECT key_check FROM vault WHERE id = 1", [], |row| {
                row.get(0)
            })?;
        if unseal(&cipher, CHECK_NAME, &check)? != CHECK_TEXT {
            return Err(Error::Key);
        }
        Ok(Some(OpenVault { conn, cipher }))
    }

    fn load_key(vault_dir: &Path, dir: &File, create: bool) -> Result<[u8; KEY_LEN]> {
        let path = vault_dir.join(KEY_NAME);
        if create && private_file(&path)?.is_none() {
            let bytes = random::<KEY_LEN>()?;
            let mut temp = tempfile::Builder::new()
                .prefix(".master-key-")
                .tempfile_in(vault_dir)?;
            temp.as_file()
                .set_permissions(fs::Permissions::from_mode(0o600))?;
            check_private(temp.as_file(), false)?;
            temp.write_all(&bytes)?;
            temp.as_file().sync_all()?;
            match temp.persist_noclobber(&path) {
                Ok(_) => {
                    // Some filesystems reject syncing directories; the key
                    // itself was flushed before publication.
                    let _ = dir.sync_all();
                }
                Err(err) if err.error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err.error.into()),
            }
        }
        let file = private_file(&path)?.ok_or(Error::Key)?;
        let mut bytes = Vec::with_capacity(KEY_LEN + 1);
        file.take((KEY_LEN + 1) as u64).read_to_end(&mut bytes)?;
        bytes.try_into().map_err(|_| Error::Key)
    }
}

fn is_busy(err: &Error) -> bool {
    matches!(
        err,
        Error::Sqlite(rusqlite::Error::SqliteFailure(inner, _))
            if inner.code == ErrorCode::DatabaseBusy
    )
}

fn retry_busy<T>(mut f: impl FnMut() -> Result<T>) -> Result<T> {
    for attempt in 0..16u32 {
        match f() {
            Ok(value) => return Ok(value),
            Err(err) if is_busy(&err) && attempt < 15 => {
                let backoff_ms = 25 * (attempt as u64 + 1).min(8);
                std::thread::sleep(Duration::from_millis(backoff_ms));
            }
            Err(err) => return Err(err),
        }
    }
    unreachable!()
}

fn imported(conn: &Connection) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT legacy_imported FROM vault WHERE id = 1",
        [],
        |row| row.get(0),
    )?)
}

fn private_file(path: &Path) -> Result<Option<File>> {
    match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => {
            check_private(&file, false)?;
            Ok(Some(file))
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.into()),
    }
}

fn check_private(file: &File, directory: bool) -> Result<()> {
    let meta: Metadata = file.metadata()?;
    if !(if directory {
        meta.is_dir()
    } else {
        meta.is_file()
    }) {
        return Err(Error::NotPrivate("not a plain file or directory"));
    }
    // SAFETY: geteuid has no preconditions.
    if meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0 {
        return Err(Error::NotPrivate(
            "wrong owner or mode (require 0700 / 0600)",
        ));
    }
    // Unlike mode bits, a macOS ACL can grant access through a 0700 folder.
    #[cfg(target_os = "macos")]
    {
        use std::os::fd::AsRawFd;
        match codeg_protocol::cli_run::discovery::macos_acl::fd_has_entries(file.as_raw_fd()) {
            Ok(false) => {}
            Ok(true) | Err(_) => return Err(Error::NotPrivate("unexpected macOS access list")),
        }
    }
    Ok(())
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| Error::Random)?;
    Ok(bytes)
}

fn aad(name: &str) -> Vec<u8> {
    [b"codeg/desktop-credential/v1\0".as_slice(), name.as_bytes()].concat()
}

fn seal(cipher: &Aes256Gcm, name: &str, value: &str) -> Result<Vec<u8>> {
    let nonce = random::<NONCE_LEN>()?;
    let encrypted = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: value.as_bytes(),
                aad: &aad(name),
            },
        )
        .map_err(|_| Error::Envelope)?;
    let mut sealed = Vec::with_capacity(1 + NONCE_LEN + encrypted.len());
    sealed.push(FORMAT);
    sealed.extend(nonce);
    sealed.extend(encrypted);
    Ok(sealed)
}

fn unseal(cipher: &Aes256Gcm, name: &str, sealed: &[u8]) -> Result<String> {
    let (version, envelope) = sealed.split_first().ok_or(Error::Envelope)?;
    if *version != FORMAT || envelope.len() < NONCE_LEN {
        return Err(Error::Envelope);
    }
    let (nonce, ciphertext) = envelope.split_at(NONCE_LEN);
    let plain = cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad: &aad(name),
            },
        )
        .map_err(|_| Error::Envelope)?;
    String::from_utf8(plain).map_err(|_| Error::Envelope)
}

#[cfg(test)]
mod tests;
