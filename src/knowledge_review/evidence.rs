//! Bounded, deterministic evidence. A similar phrase never decides a review.
use super::ReviewSource;
use crate::types::Chunk;
use serde_json::{Value, json};
use std::collections::HashMap;

pub(crate) const CANDIDATES: usize = 8;
const CHANGES: usize = 12;
const MAX_RULE_LINES: usize = 2000;
const MAX_HINTS: usize = 12;
const QUOTE_BYTES: usize = 384;

struct Segment {
    text: String,
    page: Option<u64>,
    line: Option<usize>,
}

fn segments(chunks: &[Chunk]) -> Vec<Segment> {
    let mut pages: Vec<(Option<u64>, String)> = Vec::new();
    for chunk in chunks {
        let page = chunk.locator["page"].as_u64();
        if let Some((previous, text)) = pages.last_mut()
            && *previous == page
        {
            text.push_str(&chunk.content);
        } else {
            pages.push((page, chunk.content.clone()));
        }
    }
    pages
        .into_iter()
        .flat_map(|(page, text)| {
            if page.is_some() {
                vec![Segment {
                    text,
                    page,
                    line: None,
                }]
            } else {
                text.split_inclusive('\n')
                    .enumerate()
                    .map(|(i, line)| Segment {
                        text: line.into(),
                        page: None,
                        line: Some(i + 1),
                    })
                    .collect()
            }
        })
        .collect()
}

fn quote(text: &str) -> &str {
    let mut end = text.len().min(QUOTE_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn preview(changes: &[Segment]) -> Vec<Value> {
    changes.iter().take(CHANGES).map(|part| json!({
        "page":part.page,"line":part.line,"quote":quote(&part.text),"quote_truncated":part.text.len()>QUOTE_BYTES
    })).collect()
}

struct Rule<'a> {
    text: &'a str,
    scope: &'a str,
    date: &'a str,
    page: Option<u64>,
    line: usize,
}

fn rules(parts: &[Segment]) -> (Vec<Rule<'_>>, bool) {
    let mut result = Vec::new();
    let mut scope = "";
    let mut date = "";
    let mut seen = 0;
    for part in parts {
        for (offset, line) in part.text.lines().enumerate() {
            seen += 1;
            if seen > MAX_RULE_LINES {
                return (result, false);
            }
            let line = line.trim();
            if let Some(value) = line
                .strip_prefix("Scope:")
                .or_else(|| line.strip_prefix("范围："))
            {
                scope = value.trim();
                date = "";
            } else if let Some(value) = line
                .strip_prefix("Effective:")
                .or_else(|| line.strip_prefix("生效："))
            {
                date = value.trim();
            } else if (16..=QUOTE_BYTES).contains(&line.len()) {
                result.push(Rule {
                    text: line,
                    scope,
                    date,
                    page: part.page,
                    line: part.line.unwrap_or(offset + 1),
                });
            }
        }
    }
    (result, true)
}

fn numeric_rule(line: &str) -> Option<(&str, &str, &str)> {
    let start = line.find(|c: char| c.is_ascii_digit())?;
    let width = line[start..].bytes().take_while(u8::is_ascii_digit).count();
    let (value, tail) = line[start..].split_at(width);
    // Require a unique numeric operand with an explicit rule and unit.
    let (head, tail) = (&line[..start], tail);
    if head.trim().len() < 5
        || !tail.trim().chars().next().is_some_and(char::is_alphabetic)
        || tail.bytes().any(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some((head, value, tail))
}

fn location(rule: &Rule<'_>) -> Value {
    json!({"quote":rule.text,"page":rule.page,"line":rule.line,
        "scope":(!rule.scope.is_empty()).then_some(rule.scope),"effective":(!rule.date.is_empty()).then_some(rule.date)})
}

pub(crate) fn compare(
    current: &[Chunk],
    previous: Option<(&ReviewSource, &[Chunk])>,
    candidates: &[(ReviewSource, Vec<Chunk>)],
    candidates_complete: bool,
) -> Value {
    let new = segments(current);
    let old = previous
        .map(|(_, chunks)| segments(chunks))
        .unwrap_or_default();
    let prefix = old
        .iter()
        .zip(&new)
        .take_while(|(a, b)| a.text == b.text && a.page == b.page)
        .count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(a, b)| a.text == b.text && a.page == b.page)
        .count();
    let before = &old[prefix..old.len() - suffix];
    let after = &new[prefix..new.len() - suffix];
    let (rules_new, first_complete) = rules(&new);
    let mut complete = first_complete && candidates_complete;
    let mut exact = HashMap::new();
    let mut numeric = HashMap::new();
    let mut hints = Vec::new();
    for rule in &rules_new {
        let signature = (rule.scope, rule.date, rule.text);
        if let Some(earlier) = exact.insert(signature, rule) {
            if hints.len() == MAX_HINTS {
                complete = false;
            } else {
                hints.push(json!({"kind":"repeated_in_draft","draft":location(rule),"other":location(earlier)}));
            }
        }
        if !rule.scope.is_empty()
            && !rule.date.is_empty()
            && let Some((head, value, tail)) = numeric_rule(rule.text)
        {
            let (earlier_value, earlier) = numeric
                .entry((rule.scope, rule.date, head, tail))
                .or_insert((value, rule));
            if *earlier_value != value {
                if hints.len() == MAX_HINTS {
                    complete = false;
                } else {
                    hints.push(json!({"kind":"possible_conflict","draft":location(rule),"other":location(earlier)}));
                }
            }
        }
    }
    for (source, chunks) in candidates {
        let other = segments(chunks);
        let (selected, scanned) = rules(&other);
        complete &= scanned;
        for rule in &selected {
            if hints.len() == MAX_HINTS {
                complete = false;
                break;
            }
            if let Some(draft) = exact.get(&(rule.scope, rule.date, rule.text)) {
                hints.push(json!({"kind":"duplicate","source":source,"draft":location(draft),"other":location(rule)}));
            } else if let Some((head, value, tail)) = numeric_rule(rule.text)
                && let Some((draft_value, draft)) =
                    numeric.get(&(rule.scope, rule.date, head, tail))
                && *draft_value != value
            {
                hints.push(json!({"kind":"possible_conflict","source":source,"draft":location(draft),"other":location(rule)}));
            }
        }
    }
    json!({"diff":{"baseline":previous.map(|(source,_)| source),"removed":preview(before),"added":preview(after),
        "removed_count":before.len(),"added_count":after.len(),"preview_complete":before.len()<=CHANGES && after.len()<=CHANGES
            && before.iter().chain(after).all(|s| s.text.len()<=QUOTE_BYTES)},
        "overlap":{"candidates_checked":candidates.len(),"hints":hints,"complete":complete,
            "method":"exact_text_and_same_explicit_scope_date_numeric_operand_v1"}})
}
