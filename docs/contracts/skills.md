# Skill review, publication and distribution

**English** · [简体中文](skills.zh-CN.md)

This contract defines the public-library/SQLite workflow. A reported successful
outcome does not independently establish that a method works. A client supplies a
draft derived from an authorized, exact content item version with its digest. No operation auto-publishes.

## Contract

- `save_skill_candidate(id, expected_revision, input)` creates or appends immutable
  revisions under the caller's stable logical key. Private notes and source
  references remain owner-only through the candidate interface.
- The owner submits an explicit review ID, exact revision, workspace/Skill/version
  target, and selected redacted basis.
  The account administrator opens selected review packets in that workspace. The
  workspace key can submit and read its packet. The packet contains only the selected disclosure.
- `decide_skill_review(review, packet_digest, approve)` requires the current
  administrator for these submissions. The decision is immutable and records the
  deciding actor in the same transaction. Changing the decision requires a new
  review ID. An administrator decision survives key rotation.
- `publish_skill(review, packet_digest)` is a distinct explicit operation. For an
  administrator review, the current administrator or candidate owner can publish.
  Publication rechecks current write access, the approved packet, current candidate
  revision, supporting source authority, and exact generated package. Any candidate
  edit invalidates prior approval, including a source or private-note edit.
- Publication stores provenance, the approved review reference, and the package
  digest in a SQLite transaction. Package bytes live in the immutable review record.
  Distribution verifies the manifest, digest, and sources. Versions increase monotonically.
  The publication transaction needs no external I/O.
- `skill_package(skill, version)` returns only approved manifest and files, with
  fresh source and withdrawal checks. Other workspace members can download it.
  The service checks private sources and dependencies against the approved revision
  and its original logical owner. Recipients gain no access to those sources.
  Review basis, raw source IDs, private notes,
  and approval records are not in the distributed package. Exact historical source
  versions remain usable while their authority and supporting evidence are valid. Retraction or withdrawal fails closed.

`SkillPackage` contains `manifest`, `files` and `digest`. The format-1 manifest has
only tenant/workspace, Skill ID/version, name, description, and artifact hashes.
Files are server-generated `SKILL.md` and at most sixteen bounded
`references/<lowercase-slug>.md|.txt` files. The digest is SHA-256 of the canonical
serde JSON tuple `(manifest, files)`; maps are ordered. `SkillPackage::validate()`
checks the exact generated frontmatter, allowlisted files, and all hashes. It does
not substitute for a live authorized distribution call.

No arbitrary frontmatter, executable/script file, hook, dynamic command,
tool-preauthorization or credential metadata fields exist in this format; unknown
fields and unsupported paths are rejected, including Windows device names.
The validator rejects Claude shell-preprocessing markers in descriptions, body, and
references (inline and fenced forms), per the [client contract](https://code.claude.com/docs/en/skills#inject-dynamic-context).
Natural-language instructions can still suggest actions; they are not execution authorization. This is not a general secret detector: reviewers remain responsible
for ensuring the selected prose/reference contents are authorized and redacted.
Previously downloaded copies cannot be instantly recalled, and approval does not grant
business tool permissions.

## Client boundary

The authorized package endpoint rechecks scope, version, and approved source on each
download. Use [project refresh](../SKILL-CANDIDATE-CLI.md#use-a-published-version-in-a-project)
before each managed Codex or Claude Code session. Only launch on success.
A direct client launch bypasses this check. Callers control exported copies. See
[CLIENTS](../CLIENTS.en.md) for supported client entry points. Current results belong in [VALIDATION](../VALIDATION.md).

## Selected-experience drafting entry point

The independent [Skill CLI](../SKILL-CANDIDATE-CLI.md) deterministically prefills a
private editable candidate from one explicitly selected exact
memory, knowledge, or Learning version plus owner-confirmed disclosed prose. It reuses existing
candidate/review/publication endpoints. Selected basis is revision-bound in a
private notes envelope; submitting a different basis for that envelope conflicts
until the owner appends a candidate revision. No private supports are auto-copied,
no model is required, and saving never submits, approves or publishes.
