use super::*;
use serde_json::{Value, json};

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
struct Pin(&'static str, u32, &'static str);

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
fn withdrawal_without_compilation_only_removes_unsupported_statements() {
    let raw = [
        "工单上限 80。",
        "队列允许重试。",
        "工单上限 80。",
        "工单上限 65。",
    ];
    let ids = [
        Pin("manual", 2, "e2"),
        Pin("queue", 1, "e3"),
        Pin("backup", 3, "e4"),
        Pin("regional", 1, "e5"),
    ];
    let labels = json!({"env":["prod"]});
    let passages: Vec<_> = ids
        .iter()
        .zip(raw)
        .map(|(id, text)| Passage {
            scope: SCOPE,
            current_publication: true,
            pinned: id.clone(),
            text,
            labels: &labels,
        })
        .collect();
    let p = compile(
        SCOPE,
        &passages,
        from_json(json!({"claims":[
            item("工单","上限 80",json!([[cited(0,raw[0])],[cited(2,raw[2])]])),
            item("工单","上限 65",json!([[cited(3,raw[3])]])),
            item("工单","上限 80 且允许重试",json!([[cited(0,raw[0]),cited(1,raw[1])]])),
            item("重试","允许重试",json!([[cited(1,raw[1])]]))
        ]})),
    )
    .unwrap();
    let page = &p["工单"];
    // A and B are conflicting variants; neither's text is replaced by the other.
    assert_eq!(page.resolve(SCOPE, |_| true).len(), 3);
    assert_eq!(page.dependencies().len(), 4);
    // Same built page, no new worker job. No stale/partial citation appears.
    let visible = page.resolve(SCOPE, |c| c.pinned != ids[0]);
    assert_eq!(
        visible.iter().map(|(s, _)| *s).collect::<Vec<_>>(),
        ["上限 65", "上限 80"]
    );
    assert_eq!(visible[1].1.len(), 1);
    assert_eq!(visible[1].1[0][0].pinned, ids[2]);
    assert_eq!(visible[1].1[0][0].quote, "工单上限 80。");
    assert_eq!(
        p["重试"].resolve(SCOPE, |c| c.pinned == ids[1])[0].0,
        "允许重试"
    );
    assert!(page.resolve(SCOPE, |_| false).is_empty());
    // An updated publication with same asset and identical quote is not old v2.
    assert!(
        page.resolve(SCOPE, |c| c.pinned == Pin("manual", 3, "e6"))
            .is_empty()
    );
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
    assert_eq!(p["时延"].resolve(SCOPE, |_| true)[0].1[0][0].start, pos);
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
fn source_change_touches_only_previous_and_discovered_topics() {
    let a = Pin("manual", 1, "old");
    let pinned = [Passage {
        scope: SCOPE,
        current_publication: true,
        pinned: a,
        text: "工单上限。",
        labels: &(),
    }];
    let grouped = compile(
        SCOPE,
        &pinned,
        from_json(json!({"claims":[item("工单","有上限",json!([[cited(0,"工单上限。")]]))]})),
    )
    .unwrap();
    let old = grouped.keys().map(String::as_str);
    assert_eq!(
        affected_topics(old.clone(), ["连接池", "工单"]),
        BTreeSet::from(["工单", "连接池"])
    );
    assert_eq!(affected_topics(old, []), BTreeSet::from(["工单"]));
}

#[test]
fn reject_wrong_scope_or_draft_before_any_model_payload_and_before_delivery() {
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
    let rows = [make(SCOPE, true, "public")];
    let p = compile(SCOPE, &rows, out()).unwrap();
    assert!(
        p["topic"]
            .resolve(other_library, |_| panic!("must not open foreign sources"))
            .is_empty()
    );
    assert!(
        p["topic"]
            .resolve(foreign_workspace, |_| panic!(
                "must not open foreign sources"
            ))
            .is_empty()
    );
}
