//! Wiki-specific output on the existing extraction client; no new transport.
use super::Models;
use crate::{
    error::{AppError, Result},
    types::ApplicabilityLabels,
    wiki_compile::{self, Passage, WikiPage, WikiScope},
};
use std::collections::BTreeMap;

impl Models {
    /// Only supply current, published chunks frozen by the authoritative build worker.
    pub(crate) async fn compile_wiki<K: Clone + Ord>(
        &self,
        scope: WikiScope,
        passages: &[Passage<'_, K, ApplicabilityLabels>],
    ) -> Result<BTreeMap<String, WikiPage<K>>> {
        let input =
            wiki_compile::model_input(scope, passages).map_err(|e| AppError::Invalid(e.into()))?;
        let response = self
            .structured_extraction_response(
                wiki_compile::PROMPT,
                input,
                "wiki compilation",
                wiki_compile::MAX_INPUT,
            )
            .await?;
        let proposal = serde_json::from_value(response)
            .map_err(|_| AppError::Unavailable("invalid wiki proposal".into()))?;
        wiki_compile::compile(scope, passages, proposal)
            .map_err(|e| AppError::Unavailable(e.into()))
    }
}
