use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::{Deserialize, Serialize};

use crate::cli::{ActivityArgs, ActivityCommands, GlobalArgs, OutputFormat};

const ACTIVITY_DIR_NAME: &str = "activity";
const EVENTS_FILE_NAME: &str = "events.jsonl";
const PAYLOAD_CAPTURE_DISABLED: &str =
    "Full payload capture is not implemented and is disabled by default.";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct ActivityEvent {
    pub(crate) event_id: String,
    pub(crate) timestamp_unix: u64,
    pub(crate) command: String,
    pub(crate) repo: String,
    pub(crate) cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) task_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) task_summary: Option<String>,
    pub(crate) file_count: u32,
    pub(crate) risk_flag_count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bundle_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) policy_version: Option<String>,
    pub(crate) instruction_count: u32,
    pub(crate) required_check_count: u32,
    pub(crate) blocked_action_count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) agent_adapter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mode: Option<String>,
    pub(crate) request_summary: String,
    pub(crate) response_summary: String,
    pub(crate) status: ActivityStatus,
    pub(crate) warnings: u32,
    pub(crate) redaction_status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) payload_ref: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ActivityStatus {
    Ok,
    Error,
}

pub(crate) trait ActivityStore {
    fn list_events(&self) -> anyhow::Result<Vec<ActivityEvent>>;
    fn append_event(&self, event: &ActivityEvent) -> anyhow::Result<()>;

    fn show_event(&self, event_id: &str) -> anyhow::Result<Option<ActivityEvent>> {
        Ok(self
            .list_events()?
            .into_iter()
            .find(|event| event.event_id == event_id))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct LocalActivityStore {
    root: PathBuf,
}

impl LocalActivityStore {
    pub(crate) fn from_default_cache() -> anyhow::Result<Self> {
        Ok(Self::new(default_activity_root()?))
    }

    pub(crate) fn new(root: PathBuf) -> Self {
        Self { root }
    }

    #[cfg(test)]
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    fn events_path(&self) -> PathBuf {
        self.root.join(EVENTS_FILE_NAME)
    }

    #[allow(dead_code)]
    pub(crate) fn ensure_private_store(&self) -> anyhow::Result<()> {
        create_private_dir(&self.root)
    }
}

impl ActivityStore for LocalActivityStore {
    fn list_events(&self) -> anyhow::Result<Vec<ActivityEvent>> {
        let events_path = self.events_path();
        if !events_path.exists() {
            return Ok(Vec::new());
        }

        let file = OpenOptions::new()
            .read(true)
            .open(&events_path)
            .with_context(|| format!("failed to open {}", events_path.display()))?;
        let reader = BufReader::new(file);
        let mut events = Vec::new();
        for (line_number, line) in reader.lines().enumerate() {
            let line = line.with_context(|| format!("failed to read {}", events_path.display()))?;
            if line.trim().is_empty() {
                continue;
            }
            let event = serde_json::from_str::<ActivityEvent>(&line).with_context(|| {
                format!(
                    "failed to parse activity event at {}:{}",
                    events_path.display(),
                    line_number + 1
                )
            })?;
            events.push(event);
        }
        events.sort_by(|left, right| {
            left.timestamp_unix
                .cmp(&right.timestamp_unix)
                .then_with(|| left.event_id.cmp(&right.event_id))
        });
        Ok(events)
    }

    fn append_event(&self, event: &ActivityEvent) -> anyhow::Result<()> {
        self.ensure_private_store()?;
        let events_path = self.events_path();
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&events_path)
            .with_context(|| format!("failed to open {}", events_path.display()))?;
        writeln!(
            file,
            "{}",
            serde_json::to_string(event).context("failed to serialize activity event")?
        )
        .with_context(|| format!("failed to write {}", events_path.display()))?;
        secure_private_file(&events_path)?;
        Ok(())
    }
}

pub(crate) fn run(global: &GlobalArgs, args: ActivityArgs) -> anyhow::Result<()> {
    let store = LocalActivityStore::from_default_cache()?;
    match args.command {
        ActivityCommands::List => run_list(global, &store),
        ActivityCommands::Show(show) => run_show(&store, &show.event_id),
        ActivityCommands::Tail => run_tail(global, &store),
        ActivityCommands::Export => run_export(global, &store),
    }
}

pub(crate) fn run_list(global: &GlobalArgs, store: &impl ActivityStore) -> anyhow::Result<()> {
    let events = store.list_events()?;
    match global.format.clone().unwrap_or(OutputFormat::Json) {
        OutputFormat::Json => println!("{}", render_activity_events_json(&events)),
        OutputFormat::Markdown => print!("{}", render_activity_events_markdown(&events)),
    }
    Ok(())
}

pub(crate) fn run_show(store: &impl ActivityStore, event_id: &str) -> anyhow::Result<()> {
    let Some(event) = store.show_event(event_id)? else {
        anyhow::bail!("activity event `{event_id}` was not found");
    };
    println!("{}", render_activity_event_json(&event));
    Ok(())
}

pub(crate) fn run_tail(global: &GlobalArgs, store: &impl ActivityStore) -> anyhow::Result<()> {
    let events = store.list_events()?;
    match global.format.clone().unwrap_or(OutputFormat::Json) {
        OutputFormat::Json => println!("{}", render_activity_events_json(&events)),
        OutputFormat::Markdown => {
            print!("{}", render_activity_events_markdown(&events));
            println!();
            println!("Tail is currently bounded and returns the current local metadata snapshot.");
        }
    }
    Ok(())
}

pub(crate) fn run_export(global: &GlobalArgs, store: &impl ActivityStore) -> anyhow::Result<()> {
    match global.format.clone().unwrap_or(OutputFormat::Json) {
        OutputFormat::Json => println!("{}", render_activity_events_json(&store.list_events()?)),
        OutputFormat::Markdown => anyhow::bail!("activity export currently supports only JSON"),
    }
    Ok(())
}

pub(crate) fn render_activity_events_json(events: &[ActivityEvent]) -> String {
    serde_json::to_string(events).expect("activity events serialize")
}

pub(crate) fn render_activity_event_json(event: &ActivityEvent) -> String {
    serde_json::to_string(event).expect("activity event serializes")
}

pub(crate) fn current_timestamp_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system time is after Unix epoch")
        .as_secs()
}

pub(crate) fn new_event_id(command: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system time is after Unix epoch")
        .as_nanos();
    format!("evt_{command}_{nanos}_{}", std::process::id())
}

fn render_activity_events_markdown(events: &[ActivityEvent]) -> String {
    if events.is_empty() {
        return format!(
            "\
# Activity

No activity events found.

Activity capture is local-first and metadata-only. {PAYLOAD_CAPTURE_DISABLED}
"
        );
    }

    let mut out = String::from("# Activity\n\n");
    out.push_str(&format!(
        "Activity capture is local-first and metadata-only. {PAYLOAD_CAPTURE_DISABLED}\n\n"
    ));
    for event in events {
        out.push_str(&format!(
            "- `{}` {} {} warnings={}\n",
            event.event_id,
            event.command,
            event.status.as_str(),
            event.warnings
        ));
    }
    out
}

impl ActivityStatus {
    fn as_str(&self) -> &'static str {
        match self {
            ActivityStatus::Ok => "ok",
            ActivityStatus::Error => "error",
        }
    }
}

fn default_activity_root() -> anyhow::Result<PathBuf> {
    let cache_root = if let Some(path) = std::env::var_os("XDG_CACHE_HOME") {
        PathBuf::from(path)
    } else {
        let home = std::env::var_os("HOME").context("HOME is not set")?;
        PathBuf::from(home).join(".cache")
    };
    Ok(cache_root.join("agent-policy").join(ACTIVITY_DIR_NAME))
}

#[allow(dead_code)]
fn create_private_dir(path: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(path)
        .with_context(|| format!("failed to create activity store {}", path.display()))?;
    secure_private_dir(path)
}

#[cfg(unix)]
#[allow(dead_code)]
fn secure_private_dir(path: &Path) -> anyhow::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .with_context(|| format!("failed to set permissions on {}", path.display()))
}

#[cfg(not(unix))]
fn secure_private_dir(_path: &Path) -> anyhow::Result<()> {
    Ok(())
}

#[cfg(unix)]
#[allow(dead_code)]
fn secure_private_file(path: &Path) -> anyhow::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .with_context(|| format!("failed to set permissions on {}", path.display()))
}

#[cfg(not(unix))]
fn secure_private_file(_path: &Path) -> anyhow::Result<()> {
    Ok(())
}
