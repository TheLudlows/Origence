//! Native SQLite open/initialize/check/shutdown; never migrate existing databases.
use super::locking::{acquire_lock, acquire_path_lock};
use super::schema::{admit_schema, check_conn, exec_schema, schema_present};
use super::*;
use std::path::Path;

impl SqliteStore {
    /// Open a fresh database or an existing authority schema, with or without
    /// the complete derived extension. Existing files are admitted read-only.
    pub async fn open(path: impl AsRef<Path>) -> StorageResult<Self> {
        let requested = path.as_ref();
        let parent = requested
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        tokio::fs::create_dir_all(parent).await?;
        let path = if requested.exists() {
            tokio::fs::canonicalize(requested).await?
        } else {
            tokio::fs::canonicalize(parent).await?.join(
                requested
                    .file_name()
                    .ok_or_else(|| StorageError::Conflict("database filename required".into()))?,
            )
        };
        let (lock, opening) = acquire_lock(&path)?;
        let lock = std::sync::Arc::new(lock);
        let _serialized = opening.lock().await;
        let has_derived_schema = if path.exists() && tokio::fs::metadata(&path).await?.len() != 0 {
            let pool = Pool::open_read_only(&path).await.map_err(sqlite_err)?;
            pool.hold_lifetime_guard(lock.clone());
            let outcome = async {
                let mut conn = pool.acquire().await.map_err(sqlite_err)?;
                admit_schema(&mut conn).await
            }
            .await;
            pool.close().await;
            outcome?
        } else {
            true
        };
        let pool = Pool::open(&path).await.map_err(sqlite_err)?;
        pool.hold_lifetime_guard(lock.clone());
        let store = Self {
            pool,
            has_derived_schema,
            last_claimed_scope: Default::default(),
            path,
            _lock: lock,
            #[cfg(feature = "host")]
            archive_dependencies: tokio::sync::Mutex::new(()),
        };
        store.initialize().await?;
        Ok(store)
    }

    /// Inspect a supported authority schema read-only, including identity.
    /// Requires an existing database and an exclusive path lock; never creates or repairs it.
    pub async fn check_memory_identity(path: impl AsRef<Path>) -> StorageResult<()> {
        let path = tokio::fs::canonicalize(path.as_ref()).await?;
        let (lock, opening) = acquire_path_lock(&path, false)?;
        let lock = std::sync::Arc::new(lock);
        let _serialized = opening.lock().await;
        let pool = Pool::open_read_only(&path).await.map_err(sqlite_err)?;
        pool.hold_lifetime_guard(lock);
        let outcome = async {
            let mut conn = pool.acquire().await.map_err(sqlite_err)?;
            admit_schema(&mut conn).await.map(|_| ())
        }
        .await;
        pool.close().await;
        outcome
    }

    /// Native SQLite leases for storage adapters and diagnostic tests. Domain
    /// transactions never expose the pool through the vendor-neutral trait.
    pub fn pool(&self) -> &Pool {
        &self.pool
    }
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[cfg(feature = "host")]
    pub(crate) fn has_derived_schema(&self) -> bool {
        self.has_derived_schema
    }
}

impl Lifecycle for SqliteStore {
    async fn initialize(&self) -> StorageResult<()> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(sqlite_err)?;
        if !schema_present(&mut tx).await? {
            let existing: i64 = sqlite_db::query_scalar(
                "SELECT count(*) FROM sqlite_master WHERE name NOT GLOB 'sqlite_*'",
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(sqlite_err)?;
            if existing != 0 {
                return Err(StorageError::Unavailable(
                    "incompatible database; no migration was attempted".into(),
                ));
            }
            exec_schema(&mut tx).await?;
            sqlite_db::install_format(&mut tx, "authority")
                .await
                .map_err(sqlite_err)?;
        }
        check_conn(&mut tx, self.has_derived_schema).await?;
        tx.commit().await.map_err(sqlite_err)
    }
    async fn check(&self) -> StorageResult<()> {
        let mut conn = self.pool.acquire().await.map_err(sqlite_err)?;
        check_conn(&mut conn, self.has_derived_schema).await
    }
    async fn shutdown(&self) -> StorageResult<()> {
        self.pool.shutdown().await.map_err(sqlite_err)
    }
}
