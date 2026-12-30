# 本地运维说明

**简体中文** · [English](OPERATIONS.en.md)

适用单宿主 SQLite 权威数据、Blob 和 AnySeek 检索。按操作阅读：[启动与凭据](#初始化与凭据) · [AnySeek](#anyseek-全文与向量) · [模型](#本地-embedding-服务) · [恢复](#失败与恢复) · [备份](#备份与恢复)。进度与实测边界见 [STATUS](STATUS.md) 和 [VALIDATION](VALIDATION.md)。

## 当前阶段范围

记忆及结构化身份槽按稳定逻辑 Key 隔离，内部索引提交不代表共享。会话归档后由原有串行持久 Worker 自动提取候选，明确确认后才登记保存作业；没有新增独立 Worker 或重试循环。提取完成与记忆可检索是两个作业阶段，失败可按各自作业 ID 重试。原始会话和独立记忆来源分别保留，重启、轮换及归档重放沿用原回执；只有知识晋升需要审核发布。取消与在途请求的边界见下文。

此结构只支持新建数据库。启动校验拒绝旧的工作区共享身份索引及无所有者的长期记忆结构，不在启动时改表、转换既有记忆或重放旧候选。已有数据目录保持原样；切换前应保留配套 SQLite、Blob 和 AnySeek 备份，数据转换需要单独授权。

启动要求完整当前 schema。已有数据目录需用创建它的版本打开。
同版本持久化、重启/重试和备份恢复仍是要求，不兼容结构拒绝打开。
保留原始来源及备份，不能因使用新目录而删除或覆盖旧数据。
支持命名知识库的 SQLite 结构应使用新数据目录。知识库及文档归属随 SQLite 一同备份，恢复时继续使用同一切点的 Blob 与 AnySeek 备份。
事务查询、身份占位与发布计划约束见[存储不变量](contracts/storage.md)。

## 目录与进程

`OC_DATA_DIR` 默认 `.data`，统一包含：

| 路径 | 内容 |
| --- | --- |
| `context.db` 及 SQLite WAL | 权限、来源、版本与哈希、定位符、召回词项、任务、账本、审计和归档的序号、撤回及下游引用证据 |
| `context.db.lock` | 独占宿主的 OS 锁文件；是否有文件不等于锁仍被持有 |
| `anyseek/` | 本地模式默认的 AnySeek Catalog 与共享、私有集合，含正文、摘要和全文/向量/图索引。独立部署时按 AnySeek 规则单独备份 |
| `full-text-backend.json` | AnySeek endpoint、tenant/workspace 自动路由规则和 embedding profile/维度绑定；不含 key，随整目录备份 |
| `blobs/<tenant>/<workspace>/uploads/<hash>` | 原始文件内容；按作用域和内容 hash 定位 |

实际锁文件命名和数据库路径以配置及启动实现为准。不要直接修改任一库的业务记录；向量和图不是来源状态的权威。数据目录只授予宿主 OS 身份访问权限，API key 不能保护已经取得本地文件访问权的用户。

`origence serve`运行 HTTP 和单 Worker，Ctrl+C 请求优雅停止：HTTP 停止接收，Worker 完成当前任务后关闭存储。进程强退后 OS 自动释放锁；下次启动提升未完成作业的 run_token 并重放。不要删除锁文件来绕过正在运行的宿主。

`/health/live` 表示进程存活；`/health/ready` 要求 Worker 正在运行且存储检查通过。模型服务不计入 ready，单个模型失败体现在任务状态。启动对账或存储检查失败时不开放业务服务。

同一优先级内，单 Worker 在有到期任务的租户及工作区之间轮转，每次领取一项，同一空间按创建时间和入队顺序处理。普通作业优先于派生作业。两类作业各自记录上次领取的工作区，只有成功提交领取事务才推进对应位置。只要普通作业持续就绪，派生作业就可能一直等待。重启会重置两个轮转起点。轮转不抢占正在进行的解析或模型调用，也不保证等时分配。积压持续增加时先降低提交并发，核查存储、磁盘余量与模型响应。队列没有按空间的硬配额。

用 `GET /v1/jobs/{id}` 查看任务状态和错误码。单次模型 HTTP 请求上限为 45 秒，多分片作业可能更久。遇到 `DEPENDENCY_UNAVAILABLE` 时，可在启动前设 `RUST_LOG=warn,origence::models=debug`，按时间查看模型操作、超时、连接错误或 HTTP 状态。该错误码也可能来自其他依赖。修复依赖后对可重试的失败作业调用 `POST /v1/jobs/{id}/retry`。知识入库准备每次向量、摘要或图谱请求前都会复核任务、授权和来源。普通归档提取在读完原文、向模型发起请求前也执行这项复核。此时已确认取消的作业不会发送原文。复核与发包之间仍有竞争窗口，取消或撤回无法收回已发出的请求。保存候选或发布前仍需最终复核。

## PDF 解析

文本 PDF 使用 pdf_oxide 0.3.78，单次打开、逐页提取；同步 IO/解析在 spawn_blocking 中由单 Worker 串行等待，解析模块可直接通过库 API 调用。

| 检查 | 边界 |
| --- | --- |
| 输入与输出 | 实际读取 ≤10 MiB、1–200 页、提取全文 ≤1,000,000 UTF-8 字节；不是解析器内存预算 |
| 完整性 | 每页至少 3 个字母/数字；空白/扫描无文本页、加密、内容操作数超限或对象提前 EOF 导致整份失败，不发布部分文本 |
| 功能与错误 | 无 OCR/密码解密；IO 失败为内部错误，不支持/不合格 PDF 为输入错误 |
| 来源定位 | 页码从 1 开始，字节/行号为页内提取文本位置，不是 PDF 二进制偏移；新 parser 为 pdf-oxide-0.3.78-v1，旧版本和标记不改写，仅重新导入/更新使用新解析器 |
| 日志 | 即使 RUST_LOG 提高级别也关闭库原始日志；Worker 只记录任务 ID 与安全错误码 |

Cargo.lock 保持兼容的 office_oxide 0.1.9；0.1.13 的 DocumentIR 字段变更会使 pdf_oxide 0.3.78 编译失败。升级须运行 locked 构建与解析回归，不以删除锁文件解决。

旧实现通过子进程实现 30 秒超时后强制终止解析。本实现移除了这个硬超时：
`spawn_blocking` 的同步闭包不能通过取消 future/JoinHandle 停止，输入和输出
上限也不是解析器内部的硬内存或 CPU 预算。优雅退出仍等待当前任务完成；
作业取消阻止迟到发布，不代表立即停止解析。若后续要求不可信文档的硬时间/
内存限制或崩溃隔离，应使用专用受限解析进程，并独立设计其生命周期，
不把子进程协议放回 `main`。当前版本不承诺任意 PDF 的有界解析时长。

## 初始化与凭据

首次启动 `origence serve` 时，若数据库中还没有部署管理员，使用 `OC_DEPLOYMENT_ADMIN_KEY` 提供的 Key，或随机生成并保存到 `OC_DATA_DIR/deployment-admin.key`。自备 Key 的格式为 `oc_admin_` 加 64 位小写十六进制字符。SQLite 保存摘要。后续启动保留该管理员，环境变量仅用于首次登记。保管本地 Key 文件或注入的秘密。用管理员登录控制台或调用[部署管理 API](API.md#部署管理员)创建工作空间及轮换工作空间 Key。

`origence` 启动时自动加载当前工作目录的 `.env`，不向父目录查找。优先级为显式命令参数、已有进程环境变量、`.env`、内置默认值。文件不存在时继续使用环境变量和默认值；文件无法读取或格式错误时停止启动，错误消息不输出配置内容。配置在异步运行时创建前加载，不改变 Worker、取消或关闭语义。Compose 也会读取 `.env`。模型凭据、API token 和 `.env` 不应进入 Git。命令参数以 origence --help 为准；本地模型配置见下节。

日常启动和重启保持 `.env` 中的 `OC_DATA_DIR` 不变；从仓库根目录启动时，相对路径以仓库根目录为基准。管理界面也读取根目录 `.env`。配置的数据库与当前代码不兼容时停止并报告，不自动切换到空目录或旧版本程序。

## 远程 MCP

`origence serve` 在同一个监听地址提供 `/mcp`。默认仅接受回环 `Host`。远程部署时，用反向代理终止 TLS、
保留外部 `Host`，并设置 `OC_MCP_PUBLIC_ORIGIN=https://origence.example.com`。非默认 HTTPS 端口需保留在
Host 和 origin 内。后端监听地址只向受信反向代理开放。原生客户端通常不发送 `Origin`。带 `Origin`
的请求必须精确匹配配置的 HTTPS origin。

`/mcp` 是无状态 Streamable HTTP。每个 POST 均重验 Bearer Key 和工作区权限，单个请求体上限 1 MiB。
响应使用 JSON，不分配传输层会话 ID。用于 SSE 或传输会话关闭的 GET、DELETE 返回 405。
`context_session` 返回的业务归档仍由工作区和逻辑 Key 隔离。[客户端命令](CLIENTS.md#直连-http-mcp)

## AnySeek 全文与向量

嵌入式 SDK 和独立服务 CI 均固定为 AnySeek `8b535a7e8d305b1b6c3fbe81070b7c4589690eba`。该版本保留私有会话组读，并在本地集合冷开时拒绝 Catalog 与磁盘分区配置不一致的情况。首次部署使用新的 Origence 数据目录。远端模式还需新的 AnySeek 存储根。本版本不提供旧数据升级或迁移。

全文、摘要、向量和一跳图候选只走 AnySeek，SQLite 仍决定版本、授权、来源和可见性。已发布正文与摘要文本由同一 AnySeek collection 持久保存。Claude Code/Codex
只需要 Origence key，见[客户端接入](CLIENTS.md)。

### Origence 本地模式

```sh
origence serve --local
```

Origence 在当前进程通过 AnySeek Rust SDK 打开 `OC_DATA_DIR/anyseek`。AnySeek 以本地磁盘模式运行，
workspace 的集合在首次使用时创建。启动恢复和存储核验完成后，Origence 才开放自己的 HTTP API。
本地模式使用独立的后端绑定，选择全新 Origence 数据目录。已有嵌入式绑定时，Catalog 缺失会拒绝启动。

退出时 Origence 停止接收请求，让 Worker 收尾，再等待 SDK 排空 AnySeek 已接收的操作并释放目录锁。
SDK 查询采用 AnySeek 的准入和资源预算，运行于同一进程。进程异常退出后，下一次启动执行持久日志恢复。
强制终止进程可能中断正常关闭。原 HTTP 模式的请求超时只用于独立服务连接。

### 云上部署与独立 AnySeek

云上镜像只编译远端 AnySeek 客户端。默认入口执行 `origence serve`，通过 `OC_ANYSEEK_URL` 和
`OC_ANYSEEK_API_KEY` 连接独立部署的 AnySeek 服务。任一配置缺失时，宿主启动失败。
远端地址使用 Origence 容器可达的 HTTPS origin。服务间凭据由部署环境注入。

```sh
export OC_ANYSEEK_URL=https://anyseek.example.internal
# 通过部署环境注入 OC_ANYSEEK_API_KEY。
docker compose up --build -d host
```

云上裸机可用 `cargo build --release --locked --no-default-features --features host --bin origence`
构建远端模式的二进制。

#### 固定 Linux 制品

用干净检出固定 Origence 提交和独立 AnySeek 源码目录 `ANYSEEK_SRC`，将 `ARTIFACT_DIR` 设为已有的制品记录目录。记录工具链、架构和 CPU 特性，独立 AnySeek 仓库配置会使用本机 CPU 指令。Docker 的 `build-inputs` 可能漏报缺失的示例目标，必须完成整镜构建。

本流程用 Rust 1.98.0 构建独立服务，保留默认特征 `zh`、`vb`、`ordered-json`。嵌入依赖关闭默认特征。CI 夹具用 Rust 1.99.1 和 `--no-default-features`。同一源码提交可以产生不同的构建。独立仓库配置 `target-cpu=native`，请在目标 CPU 类型上构建，或指定 CPU 基线并复测所得制品。对实际发放的包复跑中文自然问句、适用范围、主条款与例外、撤回缺证。

```sh
set -eu
git rev-parse HEAD
git -C "$ANYSEEK_SRC" rev-parse HEAD
test "$(git -C "$ANYSEEK_SRC" rev-parse HEAD)" = 8b535a7e8d305b1b6c3fbe81070b7c4589690eba || exit 1
cargo +1.98.0 build --release --locked --bins
(cd "$ANYSEEK_SRC" && cargo +1.98.0 build --release --locked --bin anyseek_server)
peer="$ANYSEEK_SRC/target/release/anyseek_server"
{
  rustc +1.98.0 -Vv
  rustc +1.98.0 --print target-cpus | grep 'native '
  git rev-parse HEAD
  git -C "$ANYSEEK_SRC" rev-parse HEAD
  cargo +1.98.0 tree --locked --depth 0 -p anyseek --format '{p} features={f}'
  (cd "$ANYSEEK_SRC" && cargo +1.98.0 tree --locked --depth 0 -p anyseek --format '{p} features={f}')
} > "$ARTIFACT_DIR/build.txt"
sha256sum Cargo.lock "$ANYSEEK_SRC/Cargo.lock" target/release/origence target/release/origence-skill "$peer" > "$ARTIFACT_DIR/SHA256SUMS"
sha256sum -c "$ARTIFACT_DIR/SHA256SUMS"
docker build -t "origence:$(git rev-parse HEAD)" .
docker image inspect --format '{{.Id}}' "origence:$(git rev-parse HEAD)"
```

将两端源码提交、构建基础镜像摘要、校验清单和镜像 ID 存在检出目录外，部署前核验下载件。服务镜像只包含独立模式服务端，同提交的 `origence-skill` 另行发放。替换服务容器时复用原数据卷，核对就绪、现行版本、已撤回来源和 MCP 后恢复流量。

内网 CA 使用受信的公开证书。Linux Compose 可通过覆盖文件把 PEM 证书包只读挂载到容器，将 `SSL_CERT_FILE` 设为容器内的路径。宿主构建同时信任系统根和内置根，也会影响模型 HTTPS 客户端。不要挂载 CA 私钥。用不受信任证书复验连接被拒绝。AnySeek 的内网 TLS 终止与外部 MCP 入口分别配置。

每个数据请求从服务端已鉴权
Scope 取得 `tenant_id`，作为 `X-AnySeek-Tenant`；`workspace_id` 转为
`ws_<去掉连字符的 UUID>` 集合名。一个 workspace 对应一个集合，同租户不同 workspace
使用不同集合，不同租户使用不同命名空间。客户端和模型不能指定 AnySeek 路由或服务凭据。
Origence 自身的用户 key、私有会话、候选范围过滤和最终授权/来源/版本复核仍然生效。

宿主启动验证 `/api/v1/live` 服务凭据和版本；不会创建占位集合。workspace 首次检索或
发布时先读取集合，缺失才按固定 schema 创建。并发和创建响应丢失后，通过严格回读核验
schema、分词器实现、停用词摘要、容量、维度与 embedding_space_id，不覆盖不兼容集合。

`OC_ANYSEEK_URL` 要求 HTTPS origin（loopback 可用 HTTP），不能带路径、凭据或查询参数。
容器的 loopback 指容器自身。后端绑定 `origence-content-backend-v2` 保存 endpoint、路由规则、固定模型 profile/维度，
不保存服务凭据；首次使用集合时，在远端发布前持久化 analysis 摘要。只有尚无已发布全文的
空目录允许摘要暂未初始化。重开先检查已有权威发布对应的集合；已提交集合丢失或配置漂移
明确失败，不自动重建空集合。同目标轮换服务凭据不改绑定，旧绑定格式不自动转换。
备份须保存整个 Origence 目录，并按 AnySeek 规则备份各 tenant/workspace 集合。

每次发布最多 64 块、编码后的请求最多 2 MiB，文本与向量一起写入一组 Record。
SQLite 在远端提交后才发布权威版本。超时未知时检查当前组，合法作业按原持久计划恢复；
未决且超过原操作窗口时保留现场，不靠新操作 ID 猜测结果。
检索先按授权身份过滤、核对索引候选，再由 SQLite 复核可见性。撤回先阻断读取，索引清理异步执行。
实际模型效果、生产容量、跨系统在线快照不在本地 UT 证明范围。

嵌入式点查最多等待 SDK 30 秒，与查询截止时间一致。超时返回临时读取错误。AnySeek 已在线程上运行的阻塞工作可能在调用方结束等待后完成。

## 本地 embedding 服务

设置 `OC_ENABLE_MODELS=true` 启用模型功能，再填写所需的模型名。Origence 启动时从
服务进程环境读取配置；直接运行二进制和 Compose 均可通过 `.env` 配置，已有进程环境变量优先。

| 用途 | 服务地址 | API key | 模型名 |
| --- | --- | --- | --- |
| Embedding | `OC_EMBEDDING_BASE_URL` | `OC_EMBEDDING_API_KEY` | `OC_EMBEDDING_MODEL` |
| 会话自动提取、显式提取、摘要、图提取和 Improve | `OC_EXTRACTION_BASE_URL` | `OC_EXTRACTION_API_KEY` | `OC_EXTRACTION_MODEL` |

工作空间的自动提取会将归档问答发送到配置的提取端点。原文继续存放在私有 AnySeek 归档，SQLite 保存任务、来源证明与私有候选。候选序列化结果每轮最多 128 KiB，通过归档逻辑 Key 或部署管理员的管理接口读取。用户通过 Retain 确认单条候选后，独立发布作业把它写入工作区索引。归档提交成功后如果回执丢失，客户端可重放原请求补齐提取任务并取得同一回执。

任一专用地址为空时，该模型沿用 `OC_MODEL_BASE_URL`，其专用 key 为空时沿用
`OC_MODEL_API_KEY`。填写专用地址后，该地址只使用对应的专用 key，留空即不发送
Authorization。接口基址可包含 `/v1`，使用 HTTPS 或本机 loopback HTTP。
提取模型需支持 `chat/completions` 的 JSON 输出。Embedding 另需设置
`OC_EMBEDDING_DIMENSION`，只改变提取服务地址或 key 时，Embedding profile 保持不变。

以下以 Ollama 的 BGE-M3 提供兼容 OpenAI API 的 embedding 为例。

```powershell
$env:OC_ENABLE_MODELS = 'true'
$env:OC_EMBEDDING_BASE_URL = 'http://127.0.0.1:11434/v1'
$env:OC_EMBEDDING_API_KEY = 'ollama'
$env:OC_EMBEDDING_MODEL = 'bge-m3'
$env:OC_EMBEDDING_DIMENSION = '1024'
```

ollama 是本机服务的占位 key。上述命令配置当前 PowerShell 会话；新终端需重新设置或显式配置持久环境，已运行宿主不会自动刷新。先下载 bge-m3 并保持 Ollama 运行，接口为 POST /v1/embeddings；该配置不提供抽取或生成模型。

更换 Embedding 地址、模型或维度不会重建旧向量；评估使用独立临时数据目录，业务数据需按既有 profile 约束重新导入/发布。运行入口见 [评估说明](../evals/README.md)；旧引擎上的历史实验不能当作当前 AnySeek 质量结果。

## 记忆身份检查

宿主启动时严格校验现有 SQLite schema。当前结构和恰好缺少整套派生表及索引的上一结构均可启动，后者继续运行普通作业，派生 Wiki 和图谱不可用。部分安装派生结构或存在其他差异时拒绝启动，不执行迁移或修复。库调用方也可用 `SqliteStore::check_memory_identity(path)` 在独占锁下对两种受支持的结构做只读检查；该方法不创建或修复文件。

## 失败与恢复

| 现象 | 处理 |
| --- | --- |
| 锁被占用 | 使用 HTTP CLI/MCP；确需离线管理时先正常停止宿主 |
| 模型/解析失败 | 修正配置或输入；有效来源的 failed/cancelled 作业可显式 retry |
| 短暂存储错误 | 可重试时进入 retry_wait，含首次执行最多尝试 5 次。错误持久化，耗尽后 failed |
| Worker 或宿主退出 | 修复存储错误后重启；processing 在独占启动时恢复，无需等待租约超时 |
| 取消/删除发生在模型处理中 | 迟到提交复核 generation/权限/来源，不能覆盖或复活；外部孤儿由串行清理移除 |
| 原生写完成、SQLite 发布未提交 | 保存的发布计划和账本用于重放；启动先清除无 owner 产物，再幂等写入并发布 |
| cleanup 失败 | 读取仍被墓碑阻断；修复存储后重试失败的 cleanup，或重启触发全范围对账 |
| 已发布正文缺失或哈希/locator 不符 | 停止依赖该数据，保留现场并从匹配的完整备份恢复；不自动重解析来源或用空正文回退 |
| schema 不兼容 | 停止并保留现场，不自动 ALTER；使用匹配版本或新目录，不覆盖旧数据 |

已受理任务的 embedding profile 与 Worker 配置必须一致；改模型不会自动重建已有向量。强退发生在发布计划保存前，模型调用可能重复。发布保证幂等，不保证外部供应商计费恰好一次。

## 图存储与来源边界

对外 hybrid 检索只扩展一跳。实体和边由 AnySeek 的 `origence-content-sha256-v1` collection
提供候选，按来源版本附在一个现有 chunk Record 上，跟随同一组原子发布。上限仍为 64 个
chunk，并受完整请求字节预算限制；超限拒绝，不分批暴露。

`context.db` 的 owner 和发布账本仍是证据权威。来源撤回立即阻断其证据，AnySeek 中的残留投影
不会让关系复活；同一关系有其他有效来源时仍可召回。图投影随所属来源的 chunk 组清理。
宿主不再创建、打开或维护独立的 `graph.db`；已有的图文件不读、不迁移、不删除。
不提供旧库升级，不要手工清空账本或索引来试图迁移。

## 备份与恢复

SQLite 随程序编译，无需安装 SQLite 服务或客户端库。可写连接固定 WAL、
`synchronous=FULL` 与外键约束。宿主正常关闭会等待连接线程完成 SQL、回滚并关闭数据库；
请求取消不保证立即停止正在执行的 SQL；取消的租约不能继续执行后续业务。
已经发出的 COMMIT 可能完成但未确认，重试必须沿用原命令幂等键核对结果。
元数据精简、格式与只读 WAL 检查边界见[存储契约](contracts/storage.md#sqlite-与最小元数据)。

1. 正常停止宿主，确认进程结束且无离线客户端持有数据目录。在整个备份窗口阻止其他写入者写入 SQLite、Blob 和 AnySeek。
2. 将**整个** `OC_DATA_DIR` 复制到备份位置，包含 SQLite 及其 WAL、AnySeek 绑定、blobs 和关联文件。记录同一停写窗口的备份标识、文件校验值、二进制版本和非敏感模型配置。嵌入式模式一并保存其中的 `anyseek/`。独立模式按 AnySeek 指南保存同一窗口的服务归档，并将其备份 ID 与 Origence 目录一起登记。
3. 在新目录恢复已登记的配套备份。先核对备份标识、文件完整性和原绑定，再用同版本离线工具检查。启动后检查 ready，并复验样本精确版本、来源、原文件、权限、撤回和作业状态。

`/health/ready` 只报告当前依赖的就绪状态，SQLite、AnySeek 与附件是否来自同一切点须由停写窗口和备份记录核对。当前没有在线跨库快照协议。逻辑删除的原文也在备份保管范围内。

### 同版本演练

[#251 第 12 项](https://github.com/TheLudlows/Origence/issues/251) 的 Linux 合成夹具使用同一构建做同形态恢复。它核对两个固定版本、发布作业状态、下载的原文件字节、来源事件和检索定位，以及其他工作区、轮换前的 Key 和已撤回来源的拒绝行为。缺少配套 AnySeek 时验证拒绝原因，配套完整时验证就绪。恢复时用不同的管理员启动凭据，复验只有原部署管理员能访问管理员接口。

```sh
cargo build --locked --bin origence
python3 tools/private_archive_smoke.py --paired-backup --binary target/debug/origence

python3 tools/private_archive_smoke.py --paired-backup --binary target/debug/origence \
  --anyseek-binary /path/to/pinned/anyseek_server
```

命令追加 `--backup-parent /mnt/test-backup` 可将临时备份放到独立测试挂载点。导出和恢复时逐文件核对 SHA-256，演练退出时清理临时副本。

独立服务按 [AnySeek 固定版本的备份接口](https://github.com/TheLudlows/anyseek/blob/8b535a7e8d305b1b6c3fbe81070b7c4589690eba/anyseek/src/server/README.md#备份与恢复) 操作。停写后在原本地服务调用 `POST /api/v1/service-backups`，将 `backup_id`、各操作 ID、完整的 `service-backup-<backup_id>` 目录与同期 Origence 目录配套保存。服务凭据单独管理。停止原服务，使用空根目录和新凭据启动隔离的临时服务。仅将已校验的服务归档按原目录名复制到临时服务根下，用备份 ID 调用 `POST /api/v1/service-restores`。结果未知时沿用原操作 ID 和请求体核对。确认 `started=false`，且快照 `restored_from` 匹配。停止临时服务，在原绑定的 endpoint 启动返回的新根目录，再启动 Origence 恢复副本。原服务数据保持离线、完整。

Windows 手工复验先用 [原生构建入口](WINDOWS-DEV.md#启动-api-与嵌入式-anyseek) 构建。在干净检出的 PowerShell 中启动合成库。

```powershell
$root = Join-Path $env:TEMP ("origence-backup-" + [guid]::NewGuid())
$env:OC_DATA_DIR = "$root\source"
$env:OC_ENABLE_MODELS = "false"
.\target\debug\origence.exe serve --local
```

从另一个终端通过 [HTTP API](API.md) 上传两个带不同修订标记的同文档原文件，等作业完成并记录文件哈希、版本和检索来源。用第二个工作区 Key 验证拒绝，轮换原 Key，另发布并撤回一个文档来源。保留合成库的原部署管理员 Key 供复验。回到启动宿主的终端，用 Ctrl+C 正常退出并确认进程结束。

```powershell
& {
    $ErrorActionPreference = 'Stop'
    function Get-TreeManifest([string]$directory) {
        $base = (Get-Item -LiteralPath $directory).FullName
        $entries = Get-ChildItem -LiteralPath $base -Recurse -Force -File | ForEach-Object {
            $relative = $_.FullName.Substring($base.Length + 1)
            $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
            "$hash  $relative"
        } | Sort-Object
        return ($entries -join [Environment]::NewLine)
    }

    foreach ($destination in @("$root\backup", "$root\restored")) {
        if (Test-Path -LiteralPath $destination) { throw "Destination already exists: $destination" }
    }
    if (-not (Test-Path -LiteralPath "$root\source\context.db" -PathType Leaf)) {
        throw 'Source database missing'
    }
    $manifest = Get-TreeManifest "$root\source"
    Copy-Item -LiteralPath "$root\source" -Destination "$root\backup" -Recurse -Force
    if ((Get-TreeManifest "$root\backup") -cne $manifest) { throw 'Backup files differ from source' }
    Copy-Item -LiteralPath "$root\backup" -Destination "$root\restored" -Recurse -Force
    if ((Get-TreeManifest "$root\restored") -cne $manifest) { throw 'Restored files differ from source' }
    $env:OC_DATA_DIR = "$root\restored"
    $env:OC_DEPLOYMENT_ADMIN_KEY = 'oc_admin_' + [guid]::NewGuid().ToString('N') + [guid]::NewGuid().ToString('N')
    .\target\debug\origence.exe serve --local
}
```

用 `/health/ready`、原文件下载及 `Get-FileHash`、精确版本和同一组允许/拒绝请求比较恢复结果。`GET /admin/deployment/me` 应接受原管理员 Key，并以 401 拒绝新启动 Key 和工作区 Key。独立模式使用固定版本的 `anyseek_server.exe` 和上面的服务归档接口，在原绑定地址上启动恢复根后运行 `origence.exe serve`。本次夹具以 [验证记录](VALIDATION.md#paired-backup-recovery) 为准。Windows 手工复验、生产环境、S3、在线跨库快照和断电恢复仍待验收。

### 跨部署形态

本地 Catalog 绑定进程内 SDK，独立部署绑定原 AnySeek endpoint、租户/工作区路由及 embedding 配置。同形态恢复保留 `full-text-backend.json` 和配套数据，启动会拒绝绑定不符或缺失的配套数据。若恢复失败，保留源和备份，停掉失败目标，从同一组备份在新路径重试。目标验证通过前，回到原配置和原目录恢复服务。

跨形态迁移需单独实现并验收。最小协议应在停写后固化切点清单，绑定 Origence/AnySeek 版本、SQLite 和 Blob 哈希、AnySeek 集合及提交切点。目标环境需要可核验的导入入口，保留租户、工作区、逻辑 Key、文档版本、来源字节与定位、撤回记录、索引组及 embedding 配置。在隔离目标核对清单、授权和引用后切流，失败时沿用源配置。当前缺少跨形态导入和重绑定的协调流程。

## 通用消息批次

调用方使用所属工作区的 Key，批次、作业与检索在该工作区执行。见 [API](API.md#消息批次-rust-库接口)。

提交消息批次需要配置与接受规格一致的 embedding profile。批次以原文向量入库，接受规格与任务一同持久化。解析和外部调用继续在存储事务外执行，入库使用既有单 Worker。工作区 Key 轮换后，已受理的工作区作业继续在原工作区执行。

库调用方通过 `wait_message_batch` 指定观察时限。等待结束只停止观察，原持久任务由 Worker 继续处理。HTTP 宿主已移除旧评测入口的长等待处理。优雅停止仍等待当前 Worker 和进行中的 HTTP 请求。

## 检索分段诊断

设置 RUST_LOG=error,origence::search_timing=debug 可记录成功 Search 的 authorization_ms、embedding_ms、eligibility_ms、vector_ms、branches_ms、verification_ms、total_ms，以及 vector_batches/native_count/returned_count。日志不含 query、证据、用户/内容条目 ID、路径或凭据。默认 info 不输出这些 debug 事件。

branches_ms 包含候选装载、融合及已启用的辅助分支；verification_ms 是最终新权限快照及身份复核。total_ms 从输入校验后计到结果序列化前后的一部分，不包含外层 HTTP 编码或网络；不能当 HTTP 端到端延迟。失败和身份不存在的提前返回不生成该完成事件，故不能用这些事件统计错误率。完整 HTTP 耗时须另行测量。本次只增加计时，Worker、超时、取消、关闭、隔离和读取权限保证不变。

## 记忆与受控提取运行边界

属性由管理员在首次分配相关身份前注册，定义不可变，不允许改表绕过约束。
语义写入复用单 Worker、保存计划、版本竞争及来源复核；任一支持来源撤回会使整版退出读取，
通用 restore 不能绕过。详细规则见[记忆契约](contracts/memory.md)。

`semantic_extract` 使用既有 extraction 配置，单次模型请求上限 45 秒。
模型调用、JSON 校验与分词在事务外运行；计划在 embedding 前持久化。
已保存计划按原 provenance 重用，计划提交前失败可能重新调用模型，不保证外部计费一次。
尚无计划时 extraction 配置 fingerprint 必须匹配受理配置，embedding profile 始终须匹配。

调用方显式提交目标身份。受理时由服务端记录当前发布版本。提取使用现有 Worker。
恢复与最终提交复核 creator、generation/run_token、版本及完整来源；取消阻止迟到发布，
不保证停止已发出的模型调用或 blocking 工作，优雅退出等待当前作业。
空候选/duplicate 可合法完成，superseded 需重读版本再提交。输入/输出限制见
[受控提取](contracts/semantic-capture.md)和 [API](API.md#对话语义捕获)。

## 查询诊断

先比较 binding 中的 analysis_fingerprint 与 AnySeek collection 的 analysis.fingerprint。
通过新 API 的查询响应可按 x-anyseek-request-id 关联服务器的 response_prepared 调试日志；
HTTP 错误提供安全的 x-anyseek-error-code。该日志只说明响应已准备，body 交付仍未确认。
查询诊断 v2 必须返回与配置一致的 embedding_space_sha256；同维度换空间也会拒绝。
后端索引进度在查询后采样，出现落后/失败/恢复标志时先处理 AnySeek 健康状态，
不能手动推进消费序号或以空召回掩盖故障。完整字段与采集边界见 [API](API.md#检索诊断)。

## Windows 原生开发联启

使用 `origence.exe serve --local` 启动 API 和本地 AnySeek。需要一起启动控制台时，
使用 `.\bin\origence-deploy.cmd install`。详见 [Windows 开发说明](WINDOWS-DEV.md)。

## 私有问答归档与配套恢复

私有问答的恢复依赖 SQLite 与 AnySeek 的配套备份。工作区与管理员接口保留归档原文。
[AnySeek 备份保留策略](#anyseek-全文与向量) · [归档 API](API.md#会话归档与幂等反馈)

客户端 `Stop` 持久化本地队列并启动后台上传进程后返回。后台将已核对的回执单独落盘，不占用 Hook 写队列的锁。下一次同范围的 Hook 清理已确认的本地问答，本地待发与待清理的配对问答合计最多 16 轮。`SessionEnd` 也可唤醒上传进程，正常退出客户端后进程可继续运行。队列初次绑定时，提示提交 Hook 仍有 2 秒的在线身份查询预算。每个队列同时由一个进程按顺序发送，每批最多 4 轮，身份查询与归档请求合用 8 秒 HTTP 预算。临时失败最多退避重试 5 次，间隔依次为 250 毫秒、1 秒、4 秒、15 秒和 30 秒。持续失败或后台进程被终止时，已配对问答留在队列中，下一次提示可按原轮次和幂等键恢复投递。明确的归档冲突和来源不可用会报告给后续 Hook。

诊断冷启动归档时，在服务端设置 `RUST_LOG=warn,origence::archive_timing=debug,origence::anyseek=debug`。`private archive completed` 记录集合准备、词项和向量计算、AnySeek 写入、来源证明和提取作业登记的毫秒耗时。`archive_initialized` 区分归档是否已初始化，`job_reused` 标记作业复用。事件仅记录成功归档和重放的服务端耗时。分别测量客户端 Hook 返回和服务端可回读的耗时。

遇到归档 503，查 `AnySeek temporarily unavailable` 的操作、上游状态、白名单错误码和校验后的请求 ID。若 `create` 返回 429 `busy`，错开共享服务的首次建集合请求。保留原轮次和幂等键，让现有上传进程排空。传输异常先查连通性、证书链与就绪探针。归档已确认而提取滞后时查 `GET /v1/jobs/{memory_job_id}`，按作业状态处理。

Linux 要检查**实际持有索引的进程**。嵌入模式看 Origence，独立模式看 AnySeek。用 `/proc/$pid/limits` 的 Max open files 与 `ls -U /proc/$pid/fd | wc -l` 对照，索引换段时的短时峰值可能高于采样值。确认 EMFILE 后暂停新提交，保留待投递队列，核查磁盘与进程限额。按实测为对应服务设置 `LimitNOFILE`，容器设 `ulimits.nofile`，重启并确认就绪后重放原请求。测试机硬限额允许时可在独立 shell 中用 `ulimit -Sn 4096` 复核同一负载。按同时活跃的集合数量留余量，见[实测边界](VALIDATION.md#archive-operations)。

1. 停止 Origence 和配套 AnySeek，记录版本并备份完整 Origence 数据目录。独立模式另备份 AnySeek
   数据目录，嵌入模式的 AnySeek 在 Origence 目录内。保留原始备份。
2. 用同版本在隔离环境恢复成对目录和绑定文件，再通过 API 验证按序分页、关键词、向量召回及跨 Key 隔离。
3. 需要精确清单时，库调用方可在停机副本上使用 `archive_maintenance::run` 或嵌入模式的 `run_embedded`，比较恢复前后的条数和 `directory_sha256`。

在线快照、跨版本恢复和介质物理擦除超出本验证范围。

## Linux 私有归档耐久验证

在隔离的 Linux 测试机上使用 Python 3.11+、Node 24 和上面核验过的制品。插件演练在隔离代理上给首次建集合返回 429，检查真实上传进程退避 5 次后停止。重启宿主、唤醒上传后，通过 HTTP 和 MCP 核对同一条归档。长测使用可持续运行的监督进程，从检出根目录执行。两种部署分机或分目录运行。

```sh
python3 tools/private_archive_smoke.py --hook-recovery --binary target/release/origence --anyseek-binary "$peer"
python3 tools/archive_soak.py --binary target/release/origence --directory "$ARTIFACT_DIR/embedded"
python3 tools/archive_soak.py --binary target/release/origence --anyseek-binary "$peer" --directory "$ARTIFACT_DIR/standalone"
```

每次仅启动隔离的回环进程。样本是合成问答，提取端固定延迟 200 毫秒返回空候选。计时前在提取中强制结束测试宿主，重启后核对原回执与作业恢复。默认每分钟并发提交 4 轮 HTTP，MCP 重放并回读其中 1 轮，逐轮检查提取作业。记录退避状态。非预期 HTTP 状态、终态失败、单批超过 60 秒或采样间隔超过设定值加 60 秒时失败退出。短测可加 `--seconds 120 --interval 3`。这些观察值不能证明模型质量或生产吞吐量。

保护 `fixture.json`、测试凭据及数据目录，单独保存并校验 `observations.jsonl` 的摘要。将二进制摘要与制品清单核对。按 `segment` 检查 UTC、连续批号、延迟、待处理数、重试和排空时间、CPU 秒、RSS（KiB）、文件描述符及磁盘余量。正式验收要求最终集成包两种模式各自单段有恢复记录，起止 `requested_duration_s=7200`（默认值），连续采样 `elapsed_s` 至少 7200 秒，正常结束且 `completed_requested_duration=true`。短测的完成标记只对应所请求的时间，不计入 2 小时。中断后先停止上次测试残留的进程，再用原命令加 `--resume`。工具校验制品与负载配置，在原库开启新计时段，不累加中断前的时间。
