use super::*;
use crate::{
    skill::{SkillDraft, SkillTarget},
    storage::Scope,
};
use tempfile::tempdir;

fn package() -> SkillPackage {
    let scope = Scope {
        tenant_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
    };
    let target = SkillTarget {
        tenant_id: scope.tenant_id,
        workspace_id: scope.workspace_id,
        skill_id: Uuid::new_v4(),
        version: 7,
    };
    SkillDraft {
        name: "audit".into(),
        description: "Review a claim".into(),
        body: "Check the receipt against references/limits.md.".into(),
        references: BTreeMap::from([("references/limits.md".into(), "核验报销日期".into())]),
    }
    .package(&target, scope)
    .unwrap()
}

#[test]
fn serialize_writers_and_recover_pin_without_trusting_local_bytes() {
    let dir = tempdir().unwrap();
    let open = || State::open(dir.path(), Client::Claude, true);
    let mut state = open().unwrap().unwrap();
    assert!(matches!(open(), Err(AppError::Conflict(_))));
    assert!(matches!(
        State::open(dir.path(), Client::Claude, false),
        Err(AppError::Conflict(_))
    ));
    assert!(
        State::open(dir.path(), Client::Codex, false)
            .unwrap()
            .is_none()
    );
    assert!(!dir.path().join(".agents").exists());
    let other = State::open(dir.path(), Client::Codex, true)
        .unwrap()
        .unwrap();
    assert!(other.pins.is_empty());

    let approved = package();
    let folder = state.native.join("audit");
    fs::create_dir(&folder).unwrap();
    assert!(state.install(approved.clone(), None).is_err());
    fs::remove_dir(&folder).unwrap();
    state.install(approved.clone(), None).unwrap();
    assert!(state.install(package(), None).is_err());
    let file = folder.join("references/limits.md");
    let reference = &approved.files["references/limits.md"];
    assert_eq!(&fs::read_to_string(&file).unwrap(), reference);
    fs::write(&file, "manual edit").unwrap();
    assert!(state.detach(&state.pins[0]).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "manual edit");
    fs::write(&file, reference).unwrap();
    let extra = folder.join("my-notes.txt");
    fs::write(&extra, "private").unwrap();
    assert!(state.detach(&state.pins[0]).is_err());
    assert!(extra.exists());
    fs::remove_file(extra).unwrap();
    state.detach(&state.pins[0]).unwrap();
    drop(state); // interrupted after disabling, before reinstall

    let state = open().unwrap().unwrap();
    assert_eq!(state.pins[0].digest, approved.digest);
    assert!(!folder.exists());
    state.activate(&approved, || Ok(())).unwrap();
    assert_eq!(&fs::read_to_string(file).unwrap(), reference);
    fs::write(state.root.join("pins.json"), b"[").unwrap();
    drop(state);
    assert!(matches!(open(), Err(AppError::Conflict(_))));
    assert!(folder.join("SKILL.md").exists());
}

#[cfg(unix)]
#[test]
fn never_follow_project_or_file_links() {
    use std::os::unix::fs::symlink;
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    symlink(outside.path(), dir.path().join(".agents")).unwrap();
    assert!(State::open(dir.path(), Client::Codex, true).is_err());
    assert!(!outside.path().join("skills").exists());

    let mut state = State::open(dir.path(), Client::Claude, true)
        .unwrap()
        .unwrap();
    state.install(package(), None).unwrap();
    let file = state.native.join("audit/SKILL.md");
    let target = outside.path().join("manual.md");
    fs::rename(&file, &target).unwrap();
    symlink(&target, &file).unwrap();
    assert!(state.detach(&state.pins[0]).is_err());
    assert!(target.exists() && file.is_symlink());
}
