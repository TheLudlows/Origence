//! Immutable AnySeek content reads. All network IO occurs between authority
//! snapshots; callers recheck visibility before publishing or returning bytes.
use super::*;
use crate::storage::sqlite::retrieval::{NativePublicationProof, NativeRankedCandidate};

fn checked_chunk(reference: &ChunkRef, payload: &ChunkPayload) -> Result<Chunk> {
    if hash(&payload.content) != reference.content_hash || payload.locator != reference.locator {
        return Err(AppError::Unavailable(
            "document content does not match its publication".into(),
        ));
    }
    Ok(Chunk {
        content: payload.content.clone(),
        locator: payload.locator.clone(),
    })
}

impl Service {
    pub(crate) async fn read_chunk_content(
        &self,
        scope: Scope,
        references: &[ChunkRef],
    ) -> Result<Vec<Chunk>> {
        let ids: Vec<_> = references.iter().map(|reference| reference.id).collect();
        let payloads = self.engine.vector().read_payloads(scope, &ids).await?;
        references
            .iter()
            .map(|reference| {
                let payload = payloads
                    .get(&reference.id)
                    .ok_or_else(|| AppError::Unavailable("document content unavailable".into()))?;
                checked_chunk(reference, payload)
            })
            .collect()
    }

    pub(crate) async fn read_ranked_chunk_content(
        &self,
        scope: Scope,
        references: &[ChunkRef],
        ranked_native: &[NativeRankedCandidate],
    ) -> Result<Vec<Chunk>> {
        if let [reference] = references {
            let mut publications = ranked_native
                .iter()
                .filter(|candidate| candidate.hit.chunk_id == reference.id)
                .map(|candidate| match candidate.proof {
                    NativePublicationProof::FullText { source, generation }
                    | NativePublicationProof::Vector {
                        source, generation, ..
                    } => (source, generation),
                });
            // A graph-only chunk has no native rank proof. A point read also
            // requires agreement when more than one branch ranked the chunk.
            if let Some((source, generation)) = publications.next()
                && publications.all(|other| other == (source, generation))
            {
                let payload = self
                    .engine
                    .vector()
                    .read_payload(scope, reference.id, source, generation)
                    .await?;
                return Ok(vec![checked_chunk(reference, &payload)?]);
            }
        }
        self.read_chunk_content(scope, references).await
    }

    pub(crate) async fn hydrate_hits(
        &self,
        scope: Scope,
        hits: &mut [SearchHit],
        ranked_native: &[NativeRankedCandidate],
    ) -> Result<()> {
        let references: Vec<_> = hits
            .iter()
            .map(|hit| ChunkRef {
                id: hit.chunk_id,
                content_hash: hit.content_hash.clone(),
                locator: hit.locator.clone(),
            })
            .collect();
        for (hit, chunk) in hits.iter_mut().zip(
            self.read_ranked_chunk_content(scope, &references, ranked_native)
                .await?,
        ) {
            hit.content = chunk.content;
            hit.locator = chunk.locator;
        }
        Ok(())
    }
}
