//! Deployment administration. Workspace credentials never enter this path.
use super::*;

impl Service {
    /// Resolve an administrator and the explicitly selected workspace for the
    /// usual business transactions. Each transaction checks the live identity.
    pub async fn authorize_deployment_workspace(
        &self,
        token: &str,
        workspace: Uuid,
    ) -> Result<AuthContext> {
        let auth = self
            .engine
            .relational()
            .authorize_deployment_workspace(token, workspace)
            .await?;
        Ok(AuthContext {
            id: auth.principal_id,
            tenant_id: auth.scope.tenant_id,
            workspace_id: auth.scope.workspace_id,
            role: auth.role,
        })
    }

    pub async fn provision_deployment_workspace(
        &self,
        token: &str,
        workspace: Uuid,
        name: &str,
    ) -> Result<Value> {
        self.engine
            .relational()
            .provision_deployment_workspace(token, workspace, name)
            .await
            .map_err(Into::into)
    }

    pub async fn deployment_workspace_keys(
        &self,
        token: &str,
        workspace: Uuid,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        self.engine
            .relational()
            .deployment_workspace_keys(token, workspace, after, limit)
            .await
            .map_err(Into::into)
    }

    pub async fn issue_deployment_workspace_key(
        &self,
        token: &str,
        workspace: Uuid,
    ) -> Result<Value> {
        let key = self
            .engine
            .relational()
            .issue_deployment_workspace_key(token, workspace)
            .await?;
        Ok(json!(key))
    }

    pub async fn revoke_deployment_workspace_key(
        &self,
        token: &str,
        workspace: Uuid,
        member: Uuid,
    ) -> Result<Value> {
        self.engine
            .relational()
            .revoke_deployment_workspace_key(token, workspace, member)
            .await
            .map_err(Into::into)
    }

    pub async fn authenticate_deployment_admin(&self, token: &str) -> Result<()> {
        self.engine
            .relational()
            .authenticate_deployment_admin(token)
            .await
            .map_err(Into::into)
    }

    pub async fn inspect_workspaces(
        &self,
        token: &str,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        self.engine
            .relational()
            .deployment_workspaces(token, after, limit)
            .await
            .map_err(Into::into)
    }

    pub(super) async fn inspect_workspace(&self, token: &str, workspace: Uuid) -> Result<SqliteTx> {
        self.engine
            .relational()
            .begin_deployment_inspection(token, workspace)
            .await
            .map_err(Into::into)
    }

    pub async fn inspect_sessions(
        &self,
        token: &str,
        workspace: Uuid,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        let mut tx = self.inspect_workspace(token, workspace).await?;
        let result = tx.inspection_sessions(after, limit).await?;
        tx.commit().await?;
        Ok(result)
    }

    pub async fn inspect_turns(
        &self,
        token: &str,
        workspace: Uuid,
        session: Uuid,
        after: i64,
        limit: usize,
    ) -> Result<Value> {
        self.archived_turn_page(
            ReadAccess::Deployment { token, workspace },
            session,
            after,
            limit,
        )
        .await
    }

    pub async fn inspect_assets(
        &self,
        token: &str,
        workspace: Uuid,
        kind: &str,
        after: Uuid,
        limit: usize,
        knowledge_base_id: Option<Uuid>,
    ) -> Result<Value> {
        let mut tx = self.inspect_workspace(token, workspace).await?;
        let result = tx
            .asset_catalog_in_scope(kind, after, limit, knowledge_base_id)
            .await?;
        tx.commit().await?;
        Ok(result)
    }

    pub async fn inspect_asset(
        &self,
        token: &str,
        workspace: Uuid,
        asset: Uuid,
        version: Option<i32>,
    ) -> Result<Value> {
        self.read_asset(ReadAccess::Deployment { token, workspace }, asset, version)
            .await
    }

    pub async fn inspect_content_source(
        &self,
        token: &str,
        workspace: Uuid,
        source: Uuid,
    ) -> Result<Value> {
        let mut tx = self.inspect_workspace(token, workspace).await?;
        let event = tx.scoped_event_view(source).await?;
        if event["kind"] == "session_turn" {
            return Err(AppError::Forbidden);
        }
        tx.commit().await?;
        Ok(event)
    }

    pub async fn inspect_workspace_content(
        &self,
        token: &str,
        workspace: Uuid,
        kind: &str,
        after: Uuid,
        limit: usize,
    ) -> Result<Value> {
        let mut tx = self.inspect_workspace(token, workspace).await?;
        let page = tx.inspection_content(kind, after, limit).await?;
        tx.commit().await?;
        Ok(page)
    }

    pub async fn inspect_skill_draft(
        &self,
        token: &str,
        workspace: Uuid,
        candidate: Uuid,
        revision: Option<u32>,
    ) -> Result<Value> {
        let mut tx = self.inspect_workspace(token, workspace).await?;
        let draft = tx.inspect_skill_candidate(candidate, revision).await?;
        tx.commit().await?;
        Ok(draft)
    }

    pub async fn inspect_job(&self, token: &str, workspace: Uuid, job: Uuid) -> Result<Value> {
        let mut tx = self.inspect_workspace(token, workspace).await?;
        let view = tx.scoped_job_view(job).await?;
        tx.commit().await?;
        Ok(view)
    }

    pub async fn retract_deployment_source(
        &self,
        token: &str,
        workspace: Uuid,
        key: &str,
        source: Uuid,
    ) -> Result<Value> {
        let auth = self
            .authorize_deployment_workspace(token, workspace)
            .await?;
        self.delete(&auth, key, source, "event").await
    }
}
