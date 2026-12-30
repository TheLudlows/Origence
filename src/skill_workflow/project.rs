//! Project-local pins. Only an online, digest-checked package can enter a native
//! directory. Never use the local copy as a source for installation or recovery.
use super::fetch_package;
use crate::{
    client::HostClient,
    error::{AppError, Result},
    skill::{MAX_REFERENCES, MAX_TEXT, SkillManifest, SkillPackage, digest, slug},
};
use clap::{Args, Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Args)]
pub(super) struct Project {
    client: Client,
    /// Existing, trusted project root. Do not use a shared or concurrently edited tree.
    #[arg(long, default_value = ".")]
    dir: PathBuf,
    #[command(subcommand)]
    action: Action,
}

#[derive(Clone, Copy, ValueEnum)]
enum Client {
    Codex,
    Claude,
}

#[derive(Subcommand)]
enum Action {
    /// Install an exact authorized package. Updating or rolling back requires the old digest.
    Install {
        skill_id: Uuid,
        version: u32,
        digest: String,
        #[arg(long)]
        replace: Option<String>,
    },
    /// Reauthorize all pinned versions before opening the client. Stop on failure.
    Refresh,
    /// Inspect local pins offline. This says nothing about current authorization.
    List,
    /// Remove this managed copy and pin offline, leaving the server publication intact.
    Remove { skill_id: Uuid, digest: String },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pin {
    manifest: SkillManifest,
    digest: String,
}

struct State {
    _lock: File,
    root: PathBuf,
    native: PathBuf,
    pins: Vec<Pin>,
}

fn conflict() -> AppError {
    AppError::Conflict(
        "unexpected or modified local Skill data; inspect the project before retrying".into(),
    )
}

fn io_error(_: io::Error) -> AppError {
    AppError::Unavailable("cannot access project Skill files".into())
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| AppError::Unavailable("project Skill operation interrupted".into()))?
}

impl Project {
    pub(super) async fn run(self, client: Result<HostClient>) -> Result<Value> {
        let (state, action) = blocking(move || {
            let create = matches!(self.action, Action::Install { .. } | Action::Refresh);
            let Some(state) = State::open(&self.dir, self.client, create)? else {
                return Ok((None, self.action));
            };
            // A retry of the same install is also a fresh admission. On an
            // authorization failure the managed copy must not stay active.
            match &self.action {
                Action::Refresh => {
                    if state.pins.is_empty() {
                        return Err(AppError::NotFound);
                    }
                    for pin in &state.pins {
                        state.detach(pin)?;
                    }
                }
                Action::Install {
                    skill_id,
                    version,
                    digest,
                    ..
                } => {
                    if let Some(i) = state.find(*skill_id)
                        && state.pins[i].manifest.version == *version
                        && state.pins[i].digest == *digest
                    {
                        state.detach(&state.pins[i])?;
                    }
                }
                _ => {}
            }
            Ok((Some(state), self.action))
        })
        .await?;
        let Some(mut state) = state else {
            return match action {
                Action::List => Ok(json!({"pins":[]})),
                Action::Remove { .. } => Ok(json!({"removed":false})),
                _ => Err(AppError::NotFound),
            };
        };
        match action {
            Action::List => Ok(json!({"pins":state.pins})),
            Action::Remove { skill_id, digest } => {
                blocking(move || {
                    let Some(index) = state.find(skill_id) else {
                        return Ok(json!({"removed":false}));
                    };
                    if state.pins[index].digest != digest {
                        return Err(conflict());
                    }
                    state.detach(&state.pins[index])?;
                    state.pins.remove(index);
                    state.save(None)?;
                    Ok(json!({"removed":true}))
                })
                .await
            }
            Action::Install {
                skill_id,
                version,
                digest,
                replace,
            } => {
                let package = fetch_package(&client?, skill_id, version).await?;
                if package.digest != digest {
                    return Err(AppError::Conflict("unexpected Skill digest".into()));
                }
                blocking(move || state.install(package, replace.as_deref())).await
            }
            Action::Refresh => {
                let client = client?;
                let mut packages = Vec::new();
                for pin in &state.pins {
                    let m = &pin.manifest;
                    let package = fetch_package(&client, m.skill_id, m.version).await?;
                    if package.digest != pin.digest || package.manifest != *m {
                        return Err(AppError::Conflict("pinned Skill changed".into()));
                    }
                    packages.push(package);
                }
                blocking(move || {
                    for package in packages {
                        state.activate(&package, || Ok(()))?;
                    }
                    Ok(json!({"refreshed":state.pins}))
                })
                .await
            }
        }
    }
}

const MAX_PINS: usize = 16;

impl State {
    fn open(dir: &Path, client: Client, create: bool) -> Result<Option<Self>> {
        let (profile, hidden) = match client {
            Client::Codex => ("codex", ".agents"),
            Client::Claude => ("claude", ".claude"),
        };
        let project = dir.canonicalize().map_err(io_error)?;
        let mut root = project.clone();
        for name in [".origence", "skills", profile] {
            root = directory(&root, name, create)?;
        }
        let lock_path = root.join("lock");
        let path = root.join("pins.json");
        // An installer takes the lock before writing its first pin. Never skip
        // an existing lock or read a pin snapshot before acquiring it.
        if !exists(&lock_path, false)? && !create && !exists(&path, false)? {
            return Ok(None);
        }
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(lock_path)
            .map_err(io_error)?;
        lock.try_lock()
            .map_err(|_| AppError::Conflict("project Skill operation in progress".into()))?;
        let pins: Vec<Pin> = if exists(&path, false)? {
            serde_json::from_slice(&read(&path, 256 * 1024)?).map_err(|_| conflict())?
        } else {
            Vec::new()
        };
        let mut names = BTreeSet::new();
        let mut ids = BTreeSet::new();
        if pins.len() > MAX_PINS
            || pins.iter().any(|pin| {
                let m = &pin.manifest;
                !slug(&m.name)
                    || !digest(&pin.digest)
                    || !names.insert(&m.name)
                    || !ids.insert(m.skill_id)
            })
        {
            return Err(conflict());
        }
        let native = directory(&directory(&project, hidden, create)?, "skills", create)?;
        Ok(Some(Self {
            _lock: lock,
            root,
            native,
            pins,
        }))
    }

    fn find(&self, id: Uuid) -> Option<usize> {
        self.pins.iter().position(|p| p.manifest.skill_id == id)
    }

    fn install(&mut self, package: SkillPackage, replace: Option<&str>) -> Result<Value> {
        let m = &package.manifest;
        let pin = Pin {
            manifest: m.clone(),
            digest: package.digest.clone(),
        };
        if self.pins.iter().any(|p| {
            p.manifest.tenant_id != m.tenant_id || p.manifest.workspace_id != m.workspace_id
        }) {
            return Err(AppError::Conflict(
                "project pins belong to a different workspace".into(),
            ));
        }
        let previous = if let Some(i) = self.find(m.skill_id) {
            let current = &self.pins[i];
            let old = &current.manifest;
            if old.name != m.name
                || (current.digest != pin.digest && replace != Some(current.digest.as_str()))
            {
                return Err(AppError::Conflict(
                    "check the current pin, scope and --replace digest".into(),
                ));
            }
            Some(std::mem::replace(&mut self.pins[i], pin.clone()))
        } else {
            if replace.is_some()
                || self.pins.len() >= MAX_PINS
                || self.pins.iter().any(|p| p.manifest.name == m.name)
                || exists(&self.native.join(&m.name), true)?
            {
                return Err(conflict());
            }
            self.pins.push(pin.clone());
            None
        };
        self.activate(&package, || self.save(previous.as_ref()))?;
        Ok(json!({"installed":pin}))
    }

    fn save(&self, previous: Option<&Pin>) -> Result<()> {
        let temp = self.root.join(Uuid::new_v4().to_string());
        let bytes = serde_json::to_vec(&self.pins).map_err(|_| conflict())?;
        let result = (|| {
            write(&temp, &bytes)?;
            // Finish writing the package and pin before disabling the old
            // version. A later interruption requires an online refresh; never
            // reactivate a detached copy or a leftover staging directory.
            if let Some(pin) = previous {
                self.detach(pin)?;
            }
            fs::rename(&temp, self.root.join("pins.json")).map_err(io_error)?;
            sync(&self.root)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }

    // Callers pass the unmodified package validated by fetch_package. Verify
    // the actual staged files independently before switching the pin.
    fn activate(&self, package: &SkillPackage, commit: impl FnOnce() -> Result<()>) -> Result<()> {
        let stage = self.root.join(Uuid::new_v4().to_string());
        let dest = self.native.join(&package.manifest.name);
        create_dir(&stage).map_err(io_error)?;
        let result = (|| {
            if package.files.len() > 1 {
                let refs = directory(&stage, "references", true)?;
                for (name, content) in &package.files {
                    if name != "SKILL.md" {
                        write(&stage.join(name), content.as_bytes())?;
                    }
                }
                sync(&refs)?;
            }
            write(
                &stage.join("SKILL.md"),
                package.files["SKILL.md"].as_bytes(),
            )?;
            sync(&stage)?;
            let index = self.find(package.manifest.skill_id).ok_or_else(conflict)?;
            Self::verify_files(&stage, &self.pins[index])?;
            commit()?;
            if exists(&dest, true)? {
                return Err(conflict());
            }
            fs::rename(&stage, dest).map_err(io_error)?;
            sync(&self.native)
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(stage);
        }
        result
    }

    fn detach(&self, pin: &Pin) -> Result<()> {
        let path = self.native.join(&pin.manifest.name);
        if !exists(&path, true)? {
            return Ok(());
        }
        Self::verify_files(&path, pin)?;
        let detached = self.root.join(Uuid::new_v4().to_string());
        fs::rename(path, &detached).map_err(io_error)?;
        sync(&self.native)?;
        fs::remove_dir_all(detached).map_err(io_error)
    }

    fn verify_files(path: &Path, pin: &Pin) -> Result<()> {
        // Read only actual regular entries. Never follow paths from local metadata.
        let mut files = BTreeMap::new();
        for entry in fs::read_dir(path).map_err(io_error)? {
            let entry = entry.map_err(io_error)?;
            if entry.file_name() == "SKILL.md" {
                files.insert("SKILL.md".into(), text(&entry.path())?);
            } else if entry.file_name() == "references"
                && exists(&entry.path(), true)?
                && pin.manifest.artifact_sha256.len() > 1
            {
                for file in fs::read_dir(entry.path()).map_err(io_error)? {
                    let file = file.map_err(io_error)?;
                    let key = format!(
                        "references/{}",
                        file.file_name().to_str().ok_or_else(conflict)?
                    );
                    if files.len() > MAX_REFERENCES
                        || !pin.manifest.artifact_sha256.contains_key(&key)
                    {
                        return Err(conflict());
                    }
                    files.insert(key, text(&file.path())?);
                }
            } else {
                return Err(conflict());
            }
        }
        let local = SkillPackage {
            manifest: pin.manifest.clone(),
            digest: pin.digest.clone(),
            files,
        };
        local.validate().map_err(|_| conflict())
    }
}

// A project must be trusted and locally controlled. Reject links/junctions
// and unexpected node types even when a path already exists.
fn exists(path: &Path, dir: bool) -> Result<bool> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(io_error(e)),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes()
            & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT
            != 0
        {
            return Err(conflict());
        }
    }
    if (dir && !meta.is_dir()) || (!dir && !meta.is_file()) {
        return Err(conflict());
    }
    Ok(true)
}

fn create_dir(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

fn directory(root: &Path, name: &str, create: bool) -> Result<PathBuf> {
    let path = root.join(name);
    if !create {
        exists(&path, true)?;
    } else if let Err(e) = create_dir(&path)
        && (e.kind() != io::ErrorKind::AlreadyExists || !exists(&path, true)?)
    {
        return Err(io_error(e));
    }
    Ok(path)
}

fn read(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(io_error)?
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() > limit {
        return Err(conflict());
    }
    Ok(bytes)
}

fn text(path: &Path) -> Result<String> {
    if !exists(path, false)? {
        return Err(conflict());
    }
    // Allow room for generated frontmatter with a JSON-escaped 1 KiB description.
    String::from_utf8(read(path, MAX_TEXT + 8 * 1024)?).map_err(|_| conflict())
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(io_error)?;
    file.write_all(bytes).map_err(io_error)?;
    file.sync_all().map_err(io_error)
}

#[cfg(unix)]
fn sync(path: &Path) -> Result<()> {
    File::open(path)
        .and_then(|dir| dir.sync_all())
        .map_err(io_error)
}

#[cfg(not(unix))]
fn sync(_: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests;
