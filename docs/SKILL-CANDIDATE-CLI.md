# Selected-experience Skill CLI (#88)

**English** · [简体中文](SKILL-CANDIDATE-CLI.zh-CN.md)

`origence-skill` is an independent entry point over the existing authenticated HTTP
API. It does not open a database, invoke a model, submit a review, or
publish as a side effect of drafting. The host must already be running. Use the
owner's `OC_API_KEY` and `OC_SERVER_URL`. Keep selection files and owner-only candidate output private.
The normal `origence` CLI remains the default binary.

## Draft from an exact knowledge version

Open a readable knowledge version (including a published experience) with the workspace key and select **从此版本起草 Skill**. Enter the method and redacted basis, confirm disclosure, then save and submit. The deployment administrator reviews the packet; publication remains a separate action.

Candidates bind a specific published content version and digest.

## Select and edit with the CLI

Build with `cargo build --bin origence-skill`; use `target/debug/origence-skill`
(or add `target/debug` to PATH). The examples below use placeholders,
not real task data or credentials. Choose exactly one fixed source:

```sh
origence-skill asset-source LEARNING_ASSET_UUID 1
```

Copy that JSON object into `source` in a private `selection.json`. The
`asset-source` command also accepts authorized exact knowledge or memory versions.
It returns the address and hash. Source prose and private Learning support stay
outside the candidate. Existing source visibility and Learning-support checks apply.
This CLI does not run Improve or extract a private turn. Select an already published version.

```json
{
  "source": {
    "kind": "asset",
    "asset_id": "11111111-1111-4111-8111-111111111111",
    "version": 1,
    "content_sha256": "REPLACE_WITH_EXACT_CONTENT_SHA256"
  },
  "name": "verify-result",
  "description": "Independently verify a result before reuse",
  "steps": "1. Record inputs and assumptions.\n2. Check the output independently.\n3. Record limitations and unresolved failures.",
  "selected_basis": "A redacted observation the owner explicitly permits this reviewer to see; not proof of general reliability.",
  "disclosure_confirmed": true,
  "private_notes": "Private supporting notes, excluded from review and package."
}
```

The owner must confirm disclosure of **both method and selected basis**. The flag
is an explicit user assertion, not a secret detector or independent verification.
A false/missing flag fails before saving. Fields are strict and bounded; files are
read with a 1 MiB actual-read limit. Names and steps use existing text-only package
validation. No executable metadata, dynamic shell expansion, or model is added.

```sh
origence-skill save CANDIDATE_UUID --expected-revision 0 --input selection.json
origence-skill candidate CANDIDATE_UUID
# Edit selection.json manually, then append an exact revision:
origence-skill save CANDIDATE_UUID --expected-revision 1 --input selection.json
```

`SelectedExperience::candidate()` is a public, host-independent deterministic
prefill function. It preserves selected steps as the editable Skill body and binds
one exact source. The existing `save_skill_candidate` service/transaction checks
live permission, logical ownership and source authority before persisting anything.
Calling the prefill function alone grants no access and creates no server object.
Same ID + same expected revision + identical content retries return the same
revision. Changed payloads conflict. A stale editor cannot overwrite newer work.

Selected basis is stored in an owner-only versioned notes envelope. Every step,
basis, source or notes edit appends a revision and invalidates older approvals.
For this envelope, the server rejects a review whose basis differs from the saved
selection; changing basis requires a candidate edit even through a direct HTTP
caller. Existing hand-authored candidates without this envelope retain the existing
explicit review-input contract. Original notes, raw source IDs and private supports
never enter the selected packet or distributed package automatically.

## Review, approve and explicitly publish

Submit the exact saved revision and target to the deployment administrator.

```sh
origence-skill submit CANDIDATE_UUID REVIEW_UUID --revision 2 \
  --tenant-id TENANT_UUID \
  --workspace-id WORKSPACE_UUID --skill-id SKILL_UUID --version 1
origence-skill review REVIEW_UUID
# The candidate owner can also publish after administrator approval.
origence-skill publish REVIEW_UUID EXACT_PACKET_DIGEST
```

Submit rechecks the current revision at the server after reading it; a concurrent
edit fails closed. The packet contains only the generated package, selected basis
and review/target identity. Review does not grant raw archive access. Publish is
separate and rechecks current revision, credential, source and digest authority.
A reviewed method remains a proposal until explicit publication. Its instructions
do not grant tool execution rights or establish that reported outcomes are true.

## Use a published version in a project

Start in the root of a trusted, private project. Set `OC_SERVER_URL` and the
reader's `OC_API_KEY` through your normal secret manager. Use a key authorized for
the publishing workspace. Review the returned scope, instructions, references and
version before installing. Use the **package** `digest` from `package`, distinct
from the review packet digest and the per-file SHA-256 values.

```sh
origence-skill discover "expense review" --limit 5
origence-skill package SKILL_UUID 1
origence-skill project codex install SKILL_UUID 1 PACKAGE_DIGEST
origence-skill project claude install SKILL_UUID 1 PACKAGE_DIGEST
```

Choose the client you use. The CLI installs plain text under
`.agents/skills/NAME/` for [Codex](https://developers.openai.com/codex/skills/)
or `.claude/skills/NAME/` for [Claude Code](https://code.claude.com/docs/en/skills).
Each client keeps up to 16 exact pins from one workspace in
`.origence/skills/CLIENT/`. This stores the manifest and digest without the key.
Exclude these local directories from version control, synchronization and
shared builds before installing. Keep other writers and clients closed during
changes. To operate from elsewhere, put `--dir PATH` after the client name.

**Refresh before each managed session.** From the project root run the matching
line below. Only start the client on success. In the new session explicitly
request `$NAME` in Codex or `/NAME` in Claude Code. The host controls loading,
context limits and execution permissions. Configure any required MCP tools
separately. A successful download or file installation cannot prove invocation.

```sh
origence-skill project codex refresh && codex
origence-skill project claude refresh && claude
```

Refresh disables the managed files first. It downloads every pinned version
through the authorized API and checks the manifest, package and every file
before reactivating them. It never selects a newer version automatically.
An offline server, revoked key, withdrawn version or invalid source blocks
launch. Upgrades and rollbacks stage and verify the target package and write
the new pin to a temporary file before disabling the previous version. If
staging is interrupted, the prior pin and files remain. An interruption during
switching may leave the native directory missing. Check `list`, restore access
and retry `refresh`, or remove a blocked pin offline and refresh the rest.
Never activate staging files by hand. Stop on any error. Inspect
changed files, unexpected entries or links yourself and preserve your work
before retrying. A competing CLI writer fails and can be retried.

```sh
origence-skill project codex list
origence-skill package SKILL_UUID 2
origence-skill project codex install SKILL_UUID 2 NEW_DIGEST --replace PACKAGE_DIGEST
origence-skill project codex remove SKILL_UUID NEW_DIGEST
```

Use the same commands with `claude`. Updates and rollback require the current
pin digest and a still-authorized target. For a renamed Skill, remove the old
pin first. Repeating a successful install rechecks authorization. Local `list`
and `remove` work offline. A listed pin expresses intent only. Removal leaves
the server publication intact. An authorized publisher can separately run
`origence-skill withdraw SKILL_UUID 1` to block further downloads of version 1.

Refresh is explicit. There is no background agent or launch hook. Directly
opening a client can read files left from an earlier session. Server withdrawal
cannot erase existing contexts, independent copies or offline files. Close
old sessions and refresh or remove the pin for **each** project and client.

See the [archived Issue 88 validation](https://github.com/TheLudlows/Origence/blob/a56246406a0688f646a45a85cc2954fb14a8d28a/docs/validation/issue-88-skill.md) for test results and acceptance scope.
