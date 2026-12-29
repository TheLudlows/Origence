//! Explicit, finite, per-member permission to derive a private preference.
//! The model classifies the assertion. It cannot grant itself a target or value.
use super::*;
use crate::{
    memory_identity::SubjectKind,
    memory_semantics::{Cardinality, MemoryProperty, SemanticOperation},
    semantic_capture::{CaptureTarget, Extraction, SemanticCaptureInput},
};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preference {
    pub identity: MemoryIdentity,
    /// A literal name for the property in the speaker's language.
    pub label: String,
    pub values: Vec<String>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrivatePreferences {
    pub version: i32,
    pub preferences: Vec<Preference>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetPreferences {
    pub expected_version: i32,
    pub preferences: Vec<Preference>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ArchivePlan {
    pub owner: Uuid,
    pub request_hash: String,
    pub policy_version: i32,
    pub target: usize,
    pub expected_version: Option<i32>,
    pub extraction_profile: String,
    // A validated decision can survive a publication fault without storing
    // another copy of the private message in the job or calling the model twice.
    pub accepted_value: Option<usize>,
}

pub(crate) struct PreferenceClaim {
    pub fact: GroundedFact,
    pub previous: Option<String>,
}

impl Service {
    pub async fn private_preferences(&self, auth: &AuthContext) -> Result<PrivatePreferences> {
        let mut tx = self.read(auth, Permission::Read).await?;
        let policy = tx.private_preferences().await?;
        tx.commit().await?;
        Ok(policy)
    }

    pub async fn set_private_preferences(
        &self,
        auth: &AuthContext,
        key: &str,
        input: SetPreferences,
    ) -> Result<Value> {
        if !(0..i32::MAX).contains(&input.expected_version) || input.preferences.len() > 16 {
            return Err(AppError::Invalid(
                "invalid preference version or count".into(),
            ));
        }
        for preference in &input.preferences {
            preference.validate()?;
        }
        let (mut tx, replay) = self
            .command(
                auth,
                Permission::Write,
                "memory.private_preferences",
                key,
                &json!(input),
            )
            .await?;
        if let Some(receipt) = replay {
            return Ok(receipt);
        }
        if !input.preferences.is_empty() && !self.models.extraction_enabled() {
            return Err(AppError::Unavailable(
                "preference extraction is not configured".into(),
            ));
        }
        let mut seen = BTreeSet::new();
        for preference in &input.preferences {
            let identity = &preference.identity;
            if !seen.insert(json!(identity).to_string())
                || tx.memory_property(&identity.predicate).await? != Some(preference.property())
            {
                return Err(AppError::Invalid(
                    "expected unique registered single preferences with exact conditions".into(),
                ));
            }
        }
        if tx.private_preferences().await?.version != input.expected_version {
            return Err(AppError::Conflict("private preferences changed".into()));
        }
        let policy = PrivatePreferences {
            version: input.expected_version + 1,
            preferences: input.preferences,
        };
        tx.save_private_preferences(&policy).await?;
        Self::finish(tx, json!(policy)).await
    }
}

impl PrivatePreferences {
    /// Ambiguous targets fall back to ordinary manual candidates.
    pub(crate) fn matching(&self, question: &str) -> Option<(usize, &Preference)> {
        // A second clause can contain unrelated facts. Keep the whole turn
        // on the ordinary candidate path. Allow periods inside approved terms.
        static MULTIPLE_CLAUSES: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"[,，;；\r\n]|(?:[。！？!?]\s*|\.\s+)\S")
                .expect("preference clause boundary")
        });
        if self.preferences.is_empty()
            || question.len() > 512
            || MULTIPLE_CLAUSES.is_match(question)
            || TIME_QUALIFIER.is_match(question)
            || BOUNDED_POLICY.is_match(question)
        {
            return None;
        }
        let mut hits = self
            .preferences
            .iter()
            .enumerate()
            .filter(|(_, p)| p.matches_source(question));
        let one = hits.next()?;
        hits.next().is_none().then_some(one)
    }
}

impl Preference {
    fn validate(&self) -> Result<()> {
        let identity = &self.identity;
        let valid = |s: &str| {
            !s.is_empty()
                && s.len() <= 64
                && s.trim() == s
                && s.chars()
                    .all(|c| c.is_alphanumeric() || " +._-".contains(c))
                && s.chars().any(char::is_alphabetic)
        };
        // Only a bounded set of explicit, non-sensitive choices may be
        // promoted. Configuration must not turn a secret into a legal value.
        static RESTRICTED: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"(?i)api[\s_-]?key|secret|token|password|credential|private[\s_-]?key|salary|diagnosis|medical|passport|national_id|phone|health|address|email|疾病|病情|收入|账号|证件|地址|电话|邮箱|bank[\s_-]?account|social[\s_-]?security|[0-9]{7,}")
                .expect("restricted preference vocabulary")
        });
        let restricted = |term: &str| sensitive(term) || RESTRICTED.is_match(term);
        let mut terms = BTreeSet::new();
        if identity.validate().is_err()
            || identity.subject.kind != SubjectKind::User
            || !matches!(identity.subject.stable_id.as_str(), "我" | "I")
            || !identity.predicate.starts_with("preference.")
            || identity.context.len() > 2
            || !(2..=16).contains(&self.values.len())
            || std::iter::once(&self.label)
                .chain(identity.context.values())
                .chain(&self.values)
                .any(|s| !valid(s) || restricted(s) || !terms.insert(s.to_lowercase()))
            || restricted(&identity.predicate)
            || identity.context.keys().any(|key| restricted(key))
        {
            return Err(AppError::Invalid(
                "expected a non-sensitive personal preference with distinct, bounded choices"
                    .into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn property(&self) -> MemoryProperty {
        MemoryProperty {
            predicate: self.identity.predicate.clone(),
            cardinality: Cardinality::Single,
            required_context: self.identity.context.keys().cloned().collect(),
        }
    }

    pub(crate) fn request(&self, question: &str) -> SemanticCaptureInput {
        SemanticCaptureInput {
            content: question.into(),
            targets: vec![CaptureTarget {
                identity: self.identity.clone(),
                expected_version: None,
            }],
        }
    }

    /// Admission only checks whether this can be about a configured preference.
    /// Speech act, relation and evidence are extracted from the question alone.
    fn matches_source(&self, text: &str) -> bool {
        static INTENT: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"偏好|喜欢|习惯|更正为|改成|改为|换成|\b(?:prefer|like|changed|switched|updated)\b")
                .expect("preference intent")
        });
        let self_start = match self.identity.subject.stable_id.as_str() {
            "我" => text.starts_with('我') && !text.starts_with("我们"),
            "I" => text.starts_with("I "),
            _ => false,
        };
        self_start
            && INTENT.is_match(text)
            && text.contains(&self.label)
            && self.identity.context.values().all(|v| text.contains(v))
            && self.values.iter().any(|v| text.contains(v))
    }

    pub(crate) fn decision(&self, question: &str, extraction: &Extraction) -> Option<usize> {
        let [candidate] = extraction.candidates.as_slice() else {
            return None;
        };
        let [statement] = candidate.statements.as_slice() else {
            return None;
        };
        if candidate.target != Some(0)
            || candidate.operation != SemanticOperation::Assert
            || statement.byte_start != 0
            || statement.byte_end != question.len()
            || statement.quote != question
        {
            return None;
        }
        let value = self.values.iter().position(|v| v == &statement.value)?;
        self.claim(question, value).map(|_| value)
    }

    /// Only the user's own single clause may supply evidence. After accounting
    /// for approved literals, reject all other words except positive preference
    /// language. Extra conditions, attribution, uncertainty and instructions
    /// cannot be hidden by a short model quote or a fabricated assert.
    pub(crate) fn claim(&self, text: &str, selected: usize) -> Option<PreferenceClaim> {
        let value = self.values.get(selected)?;
        let fact = GroundedFact {
            identity: self.identity.clone(),
            statement: Statement {
                value: value.clone(),
                quote: text.into(),
                byte_start: 0,
                byte_end: text.len(),
            },
            effective_at_ms: None,
        };
        fact.validate_grounding(text).ok()?;
        let mut words = text
            .strip_prefix(&self.identity.subject.stable_id)?
            .trim_end_matches(['。', '.', '！', '!'])
            .to_owned();
        for literal in std::iter::once(&self.label).chain(self.identity.context.values()) {
            if words.matches(literal).count() != 1 {
                return None;
            }
            words = words.replacen(literal, " ", 1);
        }
        // An explicit change must name the old choice before the new one.
        // Never infer replacement from order of arrival or a model operation.
        let (before, after) = words.split_once(value)?;
        if before.contains("from ")
            && !["changed ", "switched ", "updated "]
                .iter()
                .any(|op| before.trim_start().starts_with(op))
        {
            return None;
        }
        let previous = if let Some((prefix, old)) = before
            .rsplit_once("从")
            .or_else(|| before.rsplit_once("from "))
        {
            let old = ["更正为", "改成", "改为", "换成", " to"]
                .iter()
                .find_map(|change| old.trim_end().strip_suffix(change))?
                .trim();
            if old == value || !self.values.iter().any(|v| v == old) || !change_words(prefix, after)
            {
                return None;
            }
            Some(old.to_owned())
        } else {
            if !preference_words(before, after) {
                return None;
            }
            None
        };
        Some(PreferenceClaim { fact, previous })
    }
}

fn preference_words(before: &str, after: &str) -> bool {
    static CONNECTORS: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"(?x)^
            (?:\x20|写|在|中|时|对|的|用|使用|默认|更|最|(?:for|my|in|the)\b)*
            (?:偏好|喜欢|习惯|prefer\b|like\b)
            (?:\x20|用|使用|的|默认|设为|设置为|为|是|(?:to|use|using|my|the|for|in|with)\b)*
            $",
        )
        .expect("preference language")
    });
    CONNECTORS.is_match(&format!("{before} {after}"))
}

fn change_words(before: &str, after: &str) -> bool {
    static CHANGE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?x)^
            (?:\x20|写|在|中|时|的|把|将|偏好|默认|已经|已|(?:changed|switched|updated|my|the|for|in)\b)*
            $").expect("preference change language")
    });
    CHANGE.is_match(before) && CHANGE.is_match(after)
}

// Match the archive hook's private markers and common credential shapes
// here as well. Direct HTTP callers and model outputs bypass the hook.
pub(crate) fn sensitive(text: &str) -> bool {
    static MARKERS: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r#"(?ix)
            </?private(?:>|\s)|\[redacted\]|-----begin\s+[^\n]*private\s+key-----
            |bearer\s+|authorization:\s*basic\s+|://[^/\s@]*:[^/\s@]*@
            |(?:sk-|ghp_|gho_|github_pat_|akia|xoxb-)[a-z0-9_-]{12,}|oc_(?:admin_)?[0-9a-f]{64}
            |(?:api[\s_-]?key|access[\s_-]?token|token|password|secret)[\s"'`]*(?:[=:：]|is\s|是|为)
            |密码|密钥|私钥|验证码|身份证|银行卡|住址|病史|诊断|病历|薪资|工资|手机号|社保号
            |(?:passport|bank[\s_-]?account|social[\s_-]?security|diagnosis|salary)\s*(?:[=:：]|is\s)
        "#,
        )
        .expect("archive privacy markers")
    });
    MARKERS.is_match(text)
}
