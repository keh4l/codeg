//! The Antigravity CLI's v1 SQLite trajectory format. Verified by resuming
//! these user/planner steps with the native CLI and inspecting the next turn.

use std::{fs, path::Path};

use prost::Message as _;
use rusqlite::{params, Connection, OpenFlags};
use tempfile::NamedTempFile;
use uuid::Uuid;

use base64::{engine::general_purpose::STANDARD, Engine};

use super::{seed::SeedMessage, NativeForkError, Written};
use crate::parsers::antigravity::{TextOrScopeItem, Timestamp, UserInput, UserMedia};

const USER_INPUT: i32 = 14;
const PLANNER_RESPONSE: i32 = 15;
const DONE: i32 = 3;

const SCHEMA: &str = "
PRAGMA user_version = 1;
CREATE TABLE trajectory_meta (
    trajectory_id TEXT PRIMARY KEY, cascade_id TEXT, trajectory_type INTEGER, source INTEGER
);
CREATE TABLE steps (
    idx INTEGER PRIMARY KEY, step_type INTEGER NOT NULL DEFAULT 0,
    status INTEGER NOT NULL DEFAULT 0, has_subtrajectory NUMERIC NOT NULL DEFAULT false,
    metadata BLOB, error_details BLOB, permissions BLOB, task_details BLOB, render_info BLOB,
    step_payload BLOB, step_format INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX idx_steps_status ON steps(status);
CREATE INDEX idx_steps_step_type ON steps(step_type);
CREATE TABLE gen_metadata (idx INTEGER PRIMARY KEY, data BLOB, size INTEGER NOT NULL DEFAULT 0);
CREATE TABLE executor_metadata (idx INTEGER PRIMARY KEY, data BLOB);
CREATE TABLE parent_references (idx INTEGER PRIMARY KEY, data BLOB);
CREATE TABLE trajectory_metadata_blob (id TEXT PRIMARY KEY DEFAULT 'main', data BLOB);
CREATE TABLE battle_mode_infos (idx INTEGER PRIMARY KEY, data BLOB);
";

#[derive(prost::Message)]
struct Workspaces {
    #[prost(string, tag = "1")]
    primary: String,
    #[prost(message, optional, tag = "3")]
    extra: Option<Empty>,
}

#[derive(prost::Message)]
struct Empty {}

#[derive(prost::Message)]
struct TrajectoryMetadata {
    #[prost(message, optional, tag = "1")]
    workspaces: Option<Workspaces>,
    #[prost(message, optional, tag = "2")]
    created: Option<Timestamp>,
    #[prost(string, tag = "3")]
    key: String,
    #[prost(string, tag = "6")]
    session: String,
    #[prost(string, repeated, tag = "7")]
    workspace_uris: Vec<String>,
    #[prost(bool, tag = "25")]
    initialized: bool,
}

#[derive(prost::Message)]
struct Reference {
    #[prost(string, tag = "1")]
    trajectory: String,
    #[prost(int32, tag = "2")]
    index: i32,
    #[prost(string, tag = "4")]
    session: String,
}

#[derive(prost::Message)]
struct StepMetadata {
    #[prost(message, optional, tag = "1")]
    at: Option<Timestamp>,
    #[prost(int32, tag = "3")]
    source: i32,
    #[prost(string, tag = "12")]
    execution_id: String,
    #[prost(message, optional, tag = "20")]
    reference: Option<Reference>,
}

#[derive(prost::Message)]
struct Reply {
    #[prost(string, tag = "1")]
    text: String,
    #[prost(string, tag = "8")]
    displayed: String,
    #[prost(int32, tag = "12")]
    state: i32,
}

#[derive(prost::Message)]
struct Step {
    #[prost(int32, tag = "1")]
    kind: i32,
    #[prost(int32, tag = "4")]
    status: i32,
    #[prost(message, optional, tag = "5")]
    metadata: Option<StepMetadata>,
    #[prost(message, optional, tag = "19")]
    user: Option<UserInput>,
    #[prost(message, optional, tag = "20")]
    assistant: Option<Reply>,
}

fn proto_time(at: chrono::DateTime<chrono::Utc>) -> Timestamp {
    Timestamp {
        seconds: at.timestamp(),
        nanos: at.timestamp_subsec_nanos() as i32,
    }
}

pub(super) fn write_trajectory(
    root: &Path,
    cwd: &Path,
    session: &str,
    history: impl Iterator<Item = Result<SeedMessage, NativeForkError>>,
) -> Result<Written, NativeForkError> {
    let mut count = 0u32;
    let uri = url::Url::from_file_path(cwd)
        .map_err(|_| NativeForkError::InvalidWorkspace)?
        .to_string();
    fs::create_dir_all(root)?;
    let file = NamedTempFile::new_in(root)?;
    let mut conn = Connection::open_with_flags(file.path(), OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.execute_batch("PRAGMA journal_mode=OFF; PRAGMA cache_size=-8192;")?;
    let txn = conn.transaction()?;
    txn.execute_batch(SCHEMA)?;
    let trajectory = Uuid::new_v4().to_string();
    // CLI root trajectory kind and source.
    txn.execute(
        "INSERT INTO trajectory_meta VALUES (?1, ?2, 4, 17)",
        params![trajectory, session],
    )?;
    let metadata = TrajectoryMetadata {
        workspaces: Some(Workspaces {
            primary: uri.clone(),
            extra: Some(Empty {}),
        }),
        created: Some(proto_time(chrono::Utc::now())),
        key: Uuid::new_v4().to_string(),
        session: session.to_owned(),
        workspace_uris: vec![uri],
        initialized: true,
    };
    txn.execute(
        "INSERT INTO trajectory_metadata_blob VALUES ('main', ?1)",
        [metadata.encode_to_vec()],
    )?;
    {
        let mut insert = txn.prepare(
            "INSERT INTO steps (idx, step_type, status, metadata, step_payload) VALUES (?1, ?2, ?3, ?4, ?5)"
        )?;
        let mut execution_id = Uuid::new_v4().to_string();
        for message in history {
            let message = message?;
            let index = i32::try_from(count)
                .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
            count += 1;
            let kind = if message.user {
                USER_INPUT
            } else {
                PLANNER_RESPONSE
            };
            if message.user {
                execution_id = Uuid::new_v4().to_string();
            }
            let metadata = StepMetadata {
                at: Some(proto_time(message.at)),
                source: if message.user { 4 } else { 2 },
                execution_id: execution_id.clone(),
                reference: Some(Reference {
                    trajectory: trajectory.clone(),
                    index,
                    session: session.to_owned(),
                }),
            };
            let text = message.text();
            let user = message.user.then(|| UserInput {
                // A CLI submit writes both the user-response form and items.
                user_response: text.clone(),
                items: vec![TextOrScopeItem {
                    text: text.clone(),
                    item: None,
                }],
                media: message
                    .images()
                    .filter_map(|(mime, data)| {
                        // Inline, as agy before 1.5.32 wrote them; with no
                        // saved file to name, `uri` stays empty.
                        Some(UserMedia {
                            mime_type: mime.to_owned(),
                            data: STANDARD.decode(data).ok()?,
                            uri: String::new(),
                        })
                    })
                    .collect(),
                ..Default::default()
            });
            let assistant = (!message.user).then(|| Reply {
                text: text.clone(),
                displayed: text,
                state: 2,
            });
            let wire_meta = metadata.encode_to_vec();
            let step = Step {
                kind,
                status: DONE,
                metadata: Some(metadata),
                user,
                assistant,
            };
            insert.execute(params![index, kind, DONE, wire_meta, step.encode_to_vec()])?;
        }
    }
    txn.commit()?;
    conn.close().map_err(|(_, err)| err)?;
    file.as_file().sync_all()?;
    let path = root.join(format!("{session}.db"));
    file.persist_noclobber(&path).map_err(|err| err.error)?;
    // The next step the agent appends.
    Ok(Written {
        path,
        extra: Vec::new(),
        count,
        cursor: u64::from(count),
    })
}
