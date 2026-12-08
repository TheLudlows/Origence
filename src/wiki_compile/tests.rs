use super::*;
use serde_json::{Value, json};

const SCOPE: WikiScope = WikiScope {
    workspace_id: uuid::Uuid::from_u128(1),
    library_id: uuid::Uuid::from_u128(2),
};

fn from_json(v: Value) -> Proposal {
    serde_json::from_value(v).unwrap()
}
fn cited(p: usize, q: &str) -> Value {
    json!({"passage":p,"start":0,"end":q.len(),"quote":q})
}
fn item(topic: &str, statement: &str, g: Value) -> Value {
    json!({"topic":topic,"statement":statement,"groups":g})
}

#[test]
fn proposal_cannot_move_offsets_invent_a_quote_or_reference_another_passage() {
    let labels = json!({"region":["cn","jp"]});
    let passages = [Passage {
        scope: SCOPE,
        current_publication: true,
        pinned: 1,
        text: "前言：🚀超时 80 毫秒。",
        labels: &labels,
    }];
    let q = "超时 80 毫秒";
    let pos = "前言：🚀".len();
    let candidate = |citation: Value| {
        from_json(json!({"claims":[item("时延","超时 80 毫秒",json!([[citation]]))]}))
    };
    let good = json!({"passage":0,"start":pos,"end":pos+q.len(),"quote":q});
    let p = compile(SCOPE, &passages, candidate(good.clone())).unwrap();
    let claims = p.into_values().next().unwrap().into_frozen_claims();
    let citation = claims["超时 80 毫秒"].first().unwrap().first().unwrap();
    assert_eq!(citation.start, pos);
    assert_eq!(citation.end, pos + q.len());
    assert_eq!(citation.quote, q);
    for (key, bad) in [
        ("start", json!(pos - 1)),
        ("end", json!(1)),
        ("quote", json!("超时 81 毫秒")),
        ("passage", json!(7)),
    ] {
        let mut q = good.clone();
        q[key] = bad;
        assert!(compile(SCOPE, &passages, candidate(q)).is_err());
    }
    assert!(
        compile(
            SCOPE,
            &passages,
            from_json(json!({"claims":[item("T","bad",json!([[]]))]}))
        )
        .is_err()
    );
    assert_eq!(
        model_input(SCOPE, &passages).unwrap()["passages"][0]["labels"],
        labels
    );
    let huge = "x".repeat(MAX_INPUT + 1);
    assert!(
        model_input(
            SCOPE,
            &[Passage {
                scope: SCOPE,
                current_publication: true,
                pinned: 1,
                text: &huge,
                labels: &labels
            }]
        )
        .is_err()
    );
}

#[test]
fn reject_wrong_scope_or_draft_before_any_model_payload() {
    let make = |scope, current_publication, text| Passage {
        scope,
        current_publication,
        text,
        pinned: 1,
        labels: &(),
    };
    let foreign_workspace = WikiScope {
        workspace_id: uuid::Uuid::from_u128(3),
        ..SCOPE
    };
    let other_library = WikiScope {
        library_id: uuid::Uuid::from_u128(4),
        ..SCOPE
    };
    let out = || from_json(json!({"claims":[item("topic","public",json!([[cited(0,"public")]]))]}));
    for (scope, current) in [
        (foreign_workspace, true),
        (other_library, true),
        (SCOPE, false),
    ] {
        let rows = [
            make(SCOPE, true, "public"),
            make(scope, current, "private marker"),
        ];
        assert!(model_input(SCOPE, &rows).is_err());
        assert!(compile(SCOPE, &rows, out()).is_err());
    }
}
