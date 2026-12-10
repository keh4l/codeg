use super::*;

fn vault() -> (tempfile::TempDir, Vault) {
    let tmp = tempfile::tempdir().unwrap();
    let vault = Vault::new(tmp.path().join("local-credentials"));
    (tmp, vault)
}

fn names(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|name| (*name).into()).collect()
}

#[test]
fn a_fresh_install_and_later_launches_do_not_read_the_legacy_store() {
    let (_tmp, vault) = vault();
    assert_eq!(vault.get("missing").unwrap(), None);
    vault.delete("missing").unwrap();
    assert!(
        !vault.dir.exists(),
        "headless lookups do not create a store"
    );
    vault
        .import_once(Vec::new(), |_| panic!("the legacy store was queried"))
        .unwrap();
    let reopened = Vault::new(vault.dir);
    assert!(reopened.prepare_import().unwrap());
    reopened
        .import_once(names(&["old"]), |_| panic!("queried old entry"))
        .unwrap();
}

#[test]
fn startup_recovers_an_interrupted_first_open_without_rekeying() {
    let (_tmp, vault) = vault();
    DirBuilder::new().mode(0o700).create(&vault.dir).unwrap();
    let key = Vault::load_key(&vault.dir, &File::open(&vault.dir).unwrap(), true).unwrap();
    let db = vault.dir.join(DB_NAME);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(db)
        .unwrap();
    assert!(!vault.prepare_import().unwrap());
    assert_eq!(fs::read(vault.dir.join(KEY_NAME)).unwrap(), key);
    vault
        .import_once(Vec::new(), |_| panic!("does not need Keychain"))
        .unwrap();
    assert!(vault.prepare_import().unwrap());
}

#[test]
fn imports_once_even_if_access_to_an_item_was_denied() {
    let (_tmp, vault) = vault();
    vault.set("preserve", "newer-local-value").unwrap();
    let legacy = std::collections::BTreeMap::from([
        ("saved", "legacy-value"),
        ("denied", "still-in-keychain"),
    ]);
    let mut requested = Vec::new();
    let report = vault
        .import_once(names(&["saved", "denied", "missing", "preserve"]), |name| {
            requested.push(name.to_owned());
            if name == "denied" {
                return Err("access denied".into());
            }
            Ok(legacy.get(name).map(|value| (*value).to_owned()))
        })
        .unwrap();
    assert_eq!(
        report,
        ImportReport {
            copied: 1,
            unreadable: 1
        }
    );
    assert_eq!(requested, ["saved", "denied", "missing"]);
    assert_eq!(vault.get("saved").unwrap().as_deref(), Some("legacy-value"));
    assert_eq!(vault.get("denied").unwrap(), None);
    assert_eq!(
        vault.get("preserve").unwrap().as_deref(),
        Some("newer-local-value")
    );
    vault.set("denied", "entered-later").unwrap();
    vault.delete("saved").unwrap();
    let reopened = Vault::new(vault.dir);
    reopened
        .import_once(names(&["saved", "denied"]), |_| {
            panic!("prompt after restart")
        })
        .unwrap();
    assert_eq!(
        reopened.get("saved").unwrap(),
        None,
        "no resurrection from Keychain"
    );
    assert_eq!(
        reopened.get("denied").unwrap().as_deref(),
        Some("entered-later")
    );
}

#[test]
fn a_failed_import_write_rolls_back_both_the_rows_and_completion_bit() {
    let (_tmp, vault) = vault();
    let conn = vault.open(true).unwrap().unwrap().conn;
    conn.execute_batch("CREATE TRIGGER reject_copy BEFORE INSERT ON credentials WHEN NEW.name = 'second' BEGIN SELECT RAISE(ABORT, 'test write failure'); END").unwrap();
    let import = || {
        vault.import_once(names(&["first", "second"]), |_| {
            Ok(Some("old-value".into()))
        })
    };
    assert!(import().is_err());
    assert!(!vault.prepare_import().unwrap());
    assert_eq!(vault.get("first").unwrap(), None);
    conn.execute_batch("DROP TRIGGER reject_copy").unwrap();
    assert_eq!(import().unwrap().copied, 2);
    assert!(vault.prepare_import().unwrap());
}

#[test]
fn only_sealed_values_reach_sqlite_and_the_key_is_irreplaceable() {
    let (_tmp, vault) = vault();
    let token = "secret-value-that-must-not-be-in-sqlite";
    vault.set("account", token).unwrap();
    vault.set("other", "other-value").unwrap();
    let key = vault.dir.join(KEY_NAME);
    let db = vault.dir.join(DB_NAME);
    assert_eq!(fs::metadata(&vault.dir).unwrap().mode() & 0o777, 0o700);
    assert_eq!(fs::metadata(&key).unwrap().mode() & 0o777, 0o600);
    assert_eq!(fs::metadata(&db).unwrap().mode() & 0o777, 0o600);
    assert!(!fs::read(&db)
        .unwrap()
        .windows(token.len())
        .any(|window| window == token.as_bytes()));
    let conn = vault.open(false).unwrap().unwrap().conn;
    conn.execute("UPDATE credentials SET sealed = (SELECT sealed FROM credentials WHERE name = 'account') WHERE name = 'other'", []).unwrap();
    assert!(
        matches!(vault.get("other"), Err(Error::Envelope)),
        "ciphertext is bound to the row"
    );
    let key_bytes = fs::read(&key).unwrap();
    fs::remove_file(&key).unwrap();
    assert!(matches!(
        vault.set("account", "replacement"),
        Err(Error::Key)
    ));
    assert!(
        !key.exists(),
        "an existing vault never makes a replacement key"
    );
    let mut key_file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&key)
        .unwrap();
    key_file.write_all(&[0; KEY_LEN]).unwrap();
    drop(key_file);
    assert!(matches!(
        vault.set("account", "replacement"),
        Err(Error::Envelope)
    ));
    fs::write(&key, key_bytes).unwrap();
    assert_eq!(vault.get("account").unwrap().as_deref(), Some(token));
}

#[test]
fn resolves_a_symlinked_app_data_dir_before_opening_sqlite() {
    let tmp = tempfile::tempdir().unwrap();
    let profile = tmp.path().join("profile");
    let alias = tmp.path().join("aliased-profile");
    fs::create_dir(&profile).unwrap();
    std::os::unix::fs::symlink(&profile, &alias).unwrap();

    let vault = Vault::new(alias.join("local-credentials"));
    assert_eq!(vault.get("account").unwrap(), None);
    assert_eq!(
        vault
            .import_once(names(&["account"]), |_| Ok(Some("imported".into())))
            .unwrap()
            .copied,
        1
    );
    let direct = Vault::new(profile.join("local-credentials"));
    assert!(direct.prepare_import().unwrap());
    assert_eq!(direct.get("account").unwrap().as_deref(), Some("imported"));
    direct.set("account", "updated").unwrap();
    assert_eq!(vault.get("account").unwrap().as_deref(), Some("updated"));
}

#[test]
fn refuses_symlinks_for_the_vault_directory_and_database() {
    let (tmp, vault) = vault();
    vault.set("account", "saved").unwrap();
    let alias = tmp.path().join("aliased-vault");
    std::os::unix::fs::symlink(&vault.dir, &alias).unwrap();
    assert!(Vault::new(alias).get("account").is_err());

    let db = vault.dir.join(DB_NAME);
    let elsewhere = tmp.path().join("elsewhere.sqlite3");
    fs::rename(&db, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &db).unwrap();
    assert!(vault.get("account").is_err());
}

#[test]
fn refuses_a_key_with_a_symlink_or_loose_permissions() {
    let (tmp, vault) = vault();
    vault.set("account", "saved").unwrap();
    let key = vault.dir.join(KEY_NAME);
    fs::set_permissions(&key, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(vault.get("account"), Err(Error::NotPrivate(_))));
    fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).unwrap();
    let elsewhere = tmp.path().join("elsewhere.key");
    fs::rename(&key, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &key).unwrap();
    assert!(vault.get("account").is_err());
}

#[test]
fn concurrent_openers_share_one_key_and_do_not_lose_writes() {
    let (_tmp, vault) = vault();
    std::thread::scope(|scope| {
        for i in 0..8 {
            let vault = &vault;
            scope.spawn(move || {
                vault
                    .set(&format!("account:{i}"), &format!("token:{i}"))
                    .unwrap()
            });
        }
    });
    for i in 0..8 {
        assert_eq!(
            vault.get(&format!("account:{i}")).unwrap(),
            Some(format!("token:{i}"))
        );
    }
}
