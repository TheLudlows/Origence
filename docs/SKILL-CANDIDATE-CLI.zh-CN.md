# 从选定经历生成 Skill 的 CLI（#88）

**简体中文** · [English](SKILL-CANDIDATE-CLI.md)

`origence-skill` 是基于认证 HTTP API 的独立入口。起草不会打开数据库、调用模型、提交审阅或自动发布。宿主须已运行。使用所有者的 `OC_API_KEY` 与 `OC_SERVER_URL`。选定输入文件和仅所有者可读的候选输出须保密。默认二进制仍为常规 `origence` CLI。

## 从固定知识版本起草

用工作区 Key 在控制台打开获准读取的知识版本（也可以是已发布经验），点击 **从此版本起草 Skill**。填写方法和脱敏依据并确认披露，再保存候选、提交管理员审核。审批和发布仍是两个独立动作。

候选绑定精确的已发布内容版本和摘要。

## 使用 CLI 选择依据并编辑

运行 `cargo build --bin origence-skill` 构建，使用 `target/debug/origence-skill`，也可将 `target/debug` 加入 PATH。以下示例使用占位符。选择一个且仅一个固定来源。

```sh
origence-skill asset-source LEARNING_ASSET_UUID 1
```

将该 JSON 对象复制为私有 `selection.json` 的 `source`。`asset-source` 也接受已获授权的精确知识或记忆版本。它只返回地址和哈希，来源正文及私有 Learning 依据不复制进候选。现有来源可见性和 Learning 依据检查继续生效。CLI 不运行 Improve 或提取私有轮次，应选择已发布的固定版本。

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

所有者须确认公开**方法和选定依据两者**。该标志是用户显式声明，无法检测秘密或代替独立核验。标志为 false 或缺失时，保存前就会失败。字段严格且有上限，文件实际读取最多 1 MiB。名称与步骤使用既有纯文本包校验。不会新增可执行元数据、动态 shell 展开或模型。

```sh
origence-skill save CANDIDATE_UUID --expected-revision 0 --input selection.json
origence-skill candidate CANDIDATE_UUID
# Edit selection.json manually, then append an exact revision:
origence-skill save CANDIDATE_UUID --expected-revision 1 --input selection.json
```

`SelectedExperience::candidate()` 是公开、与宿主无关的确定性预填函数。选定步骤保留为可编辑的 Skill 正文，并绑定一个精确来源。既有 `save_skill_candidate` 服务与事务会先核验实时权限、逻辑所有权和来源权威再持久化。单独调用预填函数不会授权或创建服务端对象。相同 ID、预期修订号与内容重试时返回同一修订。更改负载会冲突，较旧的编辑器不能覆盖新版本。

选定依据保存在仅所有者可读的版本化备注对象中。步骤、依据、来源或备注的任何修改都会追加修订，使旧批准失效。使用该对象时，若审阅中的依据不同于已保存的选择，服务会拒绝。更改依据须编辑候选，直接调用 HTTP 也一样。未使用该对象的手工候选保留原显式审阅输入约定。原始备注、源 ID 与私有支持材料不会自动进入选定审阅包或分发包。

## 审阅、批准和显式发布

将精确的已保存修订和发布目标提交给部署管理员审核。

```sh
origence-skill submit CANDIDATE_UUID REVIEW_UUID --revision 2 \
  --tenant-id TENANT_UUID \
  --workspace-id WORKSPACE_UUID --skill-id SKILL_UUID --version 1
origence-skill review REVIEW_UUID
# 管理员批准后，候选所有者也可以发布。
origence-skill publish REVIEW_UUID EXACT_PACKET_DIGEST
```

提交时，服务端在读取后再次检查当前修订。并发编辑会阻止提交。审阅包只包含生成的包、选定依据以及审阅和目标标识。审阅不授予访问原始归档的权限。发布是独立步骤，再次检查当前修订、凭据、来源与摘要权威。已审阅方法在显式发布前仍是提议，其指令不授予工具执行权限，也不能证明自报结果真实。

## 在项目使用已发布版本

进入可信、私有的项目根目录。通过现有密钥管理方式配置 `OC_SERVER_URL` 和有权读取发布工作区的 `OC_API_KEY`。先检查返回的工作区、指令、引用文件和版本。安装使用 `package` 返回的**包级** `digest`，请与审阅包摘要、各文件的 SHA-256 区分。

```sh
origence-skill discover "报销审核" --limit 5
origence-skill package SKILL_UUID 1
origence-skill project codex install SKILL_UUID 1 PACKAGE_DIGEST
origence-skill project claude install SKILL_UUID 1 PACKAGE_DIGEST
```

按需选择客户端。[Codex](https://developers.openai.com/codex/skills/) 使用 `.agents/skills/NAME/`，[Claude Code](https://code.claude.com/docs/en/skills) 使用 `.claude/skills/NAME/`。安装文件是明文。每个项目的每个客户端最多固定同一工作区的 16 个包。`.origence/skills/CLIENT/` 保存清单和摘要，不保存 Key。安装前把这些本地目录排除在版本控制、共享构建和同步范围外。操作期间关闭相关客户端，避免其他程序同时写入。在其他目录操作时，把 `--dir PATH` 放在客户端名之后。

**每次开启受管新会话前都要刷新。** 在项目根目录运行对应命令，仅在成功后启动客户端。在新会话里用 Codex 的 `$NAME` 或 Claude Code 的 `/NAME` 显式调用。加载、上下文限制和执行权限由客户端控制，所需 MCP 工具另行配置。下载或写入文件成功不能证明实际调用。

```sh
origence-skill project codex refresh && codex
origence-skill project claude refresh && claude
```

刷新先停用受管文件，再逐个在线重新授权下载固定版本。全部通过清单、包及每个文件的校验后才重新启用。刷新不会自动选新版本。服务离线、Key 吊销、版本撤回或来源失效都会阻止启动。升级或回退会先写完并校验目标包，暂存新的固定记录后才停用旧版。暂存中断时旧记录和文件保留。切换中断可能使原生目录缺失。先用 `list` 核对固定版本，恢复在线访问后执行 `refresh`，或离线移除失效记录，再刷新其余包。不要手工启用残留的暂存文件。遇到任何错误都应停止启动。若发现手动修改、额外文件或链接，先检查并保留自己的工作，再重试。同一客户端有并发写操作时，等前一个完成再重试。

```sh
origence-skill project codex list
origence-skill package SKILL_UUID 2
origence-skill project codex install SKILL_UUID 2 NEW_DIGEST --replace PACKAGE_DIGEST
origence-skill project codex remove SKILL_UUID NEW_DIGEST
```

把客户端名换成 `claude` 即可对 Claude Code 操作。升级和回退都要提供当前固定摘要，目标版本仍须在线授权。若 Skill 改名，先移除旧记录。重复安装相同版本会重新验证权限。`list` 和 `remove` 支持离线操作。列表只表示固定意图，移除本地副本不改变服务端发布状态。有权撤回的发布者可另行执行 `origence-skill withdraw SKILL_UUID 1`，阻止此后下载版本 1。

刷新由用户显式触发，无后台代理或启动钩子。直接打开客户端仍可能读到上次的文件。服务端撤回不能清除既有上下文、独立副本或离线文件。应关闭旧会话，在**每个项目的每个客户端**分别刷新或移除。

测试结果及验收范围见 [Issue 88 历史验证](https://github.com/TheLudlows/Origence/blob/a56246406a0688f646a45a85cc2954fb14a8d28a/docs/validation/issue-88-skill.md)。
