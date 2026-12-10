//! Authenticate credentials for their bound workspace.
use super::*;
use crate::storage::WorkspaceAccess;

fn authentication_error(error: StorageError) -> AppError {
    match error {
        StorageError::Forbidden => AppError::Unauthorized,
        other => other.into(),
    }
}

fn context(auth: AuthorizedScope) -> AuthContext {
    AuthContext {
        id: auth.principal_id,
        tenant_id: auth.scope.tenant_id,
        workspace_id: auth.scope.workspace_id,
        role: auth.role,
    }
}

impl Service {
    /// Authenticate a key and resolve an explicit workspace or its default.
    pub async fn auth_workspace(
        &self,
        token: &str,
        workspace: Option<Uuid>,
    ) -> Result<AuthContext> {
        self.engine
            .relational()
            .authenticate_workspace(token, workspace)
            .await
            .map_err(authentication_error)?
            .map(context)
            .ok_or_else(|| {
                if workspace.is_some() {
                    AppError::Forbidden
                } else {
                    AppError::Invalid("select an authorized workspace".into())
                }
            })
    }

    pub async fn workspace_access(&self, token: &str) -> Result<Vec<WorkspaceAccess>> {
        self.engine
            .relational()
            .workspace_access(token)
            .await
            .map_err(authentication_error)
    }

    pub async fn rotate_member_key(&self, auth: &AuthContext) -> Result<crate::storage::IssuedKey> {
        self.engine
            .relational()
            .rotate_workspace_key(scope(auth), auth.id)
            .await
            .map_err(Into::into)
    }
}
