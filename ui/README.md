# Origence 管理界面

**简体中文** · [English](README.en.md)

Node.js 24 + TypeScript，使用浏览器原生 ES modules 和 DOM。
Node 服务没有运行时 npm 依赖，自带 HTTP 服务提供静态资源和受限的同源 API 转发。构建时打包 Markdown 解析器与清理模块，浏览器从同源加载。
业务、权限、持久化与 Worker 继续由 Origence Web API 提供。

## 启动

先按[操作文档](../docs/OPERATIONS.md#anyseek-全文与向量)配置 AnySeek 服务并启动 Origence，再执行：

```sh
cd ui
npm ci --ignore-scripts
npm run build
npm start
```

`npm start` 和直接运行 `node dist/server.js` 都自动读取仓库根目录 `.env`，复用其中的 `OC_DATA_DIR`。已有进程环境变量优先于 `ui/.env`，后者优先于根目录 `.env`，最后使用内置默认值。相对数据路径始终以仓库根目录为基准。对外提供服务时将 `ORIGENCE_UI_ORIGIN` 设为准确的 HTTPS origin，并让反向代理保留该 Host。默认仅允许 loopback Host。上游 origin 只接受 HTTP(S) 域名及端口，且转发不跟随重定向。

### 工作空间 Key 登录

成员用工作空间 Key 登录控制台或配置 Agent，侧栏只显示 Key 所属工作区。普通成员共享已发布的工作区内容，私有归档仍按成员区分。成员可在工作区概览轮换自己的 Key，保存新 Key 后重新登录并更新 Agent 配置。

### 部署管理员

本机 API 使用默认地址 `http://127.0.0.1:8080` 和仓库根目录的 `.data` 时，先启动 API，再运行 `npm start`。UI 会读取数据目录中的 `deployment-admin.key`，可以用用户名 `admin`、密码 `123` 登录。API 使用其他数据目录时，将 `OC_DATA_DIR` 设为同一个绝对路径或相对仓库根目录的路径。API 使用其他回环地址或端口时，同时设置 `ORIGENCE_API_BASE_URL` 和 `OC_DATA_DIR`。

固定密码只适用于连接本机 HTTP API 的回环控制台。将 `ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY` 设为空字符串可关闭自动配置，并保留工作空间 Key 登录。通过 `origence-deploy install` 启动时，使用安装器提供的登录方式。

部署管理员可以创建工作区、签发或撤销成员 Key，并查看部署内各工作区的完整内容，包括问答归档、反馈、私有候选、来源、附件和 Skill 草稿。侧栏选择工作区，打开 **API Key** 管理成员凭据。签发和轮换响应只显示一次明文。

知识发布的审核、驳回和撤回仍从顶部的「全局知识审核」进入。普通成员可按发布 ID 访问自己工作区保留的固定版本。Search、Resolve 和 Context Bundle 默认使用当前工作区。

如需自定义管理员密码，在 `ui` 目录运行 `node scripts/console-accounts.mjs set-password`，从标准输入提供至少 15 个字符的密码。账号库默认位于仓库根目录的 `.data/console-accounts.db`，可通过 `ORIGENCE_UI_ACCOUNTS_DB` 指定其他位置。

通过 UI 进程的 `ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY` 提供 API 的部署管理员 Key。此配置优先于本机默认账号。设置账号或轮换 Key 后，重启 UI 以加载变更。

浏览器会话使用 HttpOnly Cookie，部署重启或凭据失效后需重新登录。

## 页面

- **工作区概览**显示工作区 ID 和服务就绪状态，并提供检索知识、预览上下文、查看会话与管理记忆的入口。

- **记忆管理**支持按标题、正文、主体和属性查找已加载条目，也可筛选独立证据或有明确身份的记忆。加载下一页后沿用筛选条件。独立证据的默认标题取自正文。管理员在详情的「原始来源」可核对对应的归档问答。工作区 Key 入口还支持精确目录筛选、检索、显式与语义写入、文本提取和固定版本比较。
- **知识管理**：成员与部署管理员均可在「检索知识」切换原文检索、Wiki 和图谱。先选定知识库，即可浏览模型生成并附有原文引文的 Wiki 主题，或输入实体名查找已声明的一跳关系。点击图谱实体可继续查询。三个视图均可按已发布版本审核过的适用环境筛选，并打开引文对应的固定版本。选「不限」会纳入未标注环境的文档。另支持 Text/Markdown/PDF 上传、异步发布、更新、任务查询/重试/取消及获准的恢复/撤回。发布的 Markdown 文档默认排版展示，可切换查看原文。不执行内嵌 HTML、不加载文档图片；版本比较、引文定位和下载仍使用原文。
- **知识评审**由部署管理员在选定工作区的「知识评审」中配置。选库、勾选「写入必须送审」并保存。取消勾选并保存可恢复默认的可选评审，现行版带适用标签的文档仍须送审。列表加载失败时先点「重新加载知识库」，再选择目标库上传。作者在管理员批准后点「显式发布」，待作业完成再核对现行版和来源。
- **恢复历史正文**时打开固定版本，点「恢复此版本」或「创建恢复评审稿」。库要求评审或现行版带标签时，以最新版本为基线创建新稿，重新选择适用范围。Markdown 保留格式，PDF 默认带入可读纯文本，要保留 PDF 原件请重新上传。版本冲突时刷新现行版再核对差异。撤回现行来源不会自动恢复旧版。
- **上下文工作台**可独立选择记忆、知识、经验和当前 Key 的私有会话。展开「高级条件与预算」可设置知识库、适用环境、记忆业务日期、经验适用条件及各来源上限。预览显示实际检索方式、候选和保留情况、UTF-8 字节占用，以及能打开对应证据的冲突组。
- **会话**按最近归档时间从新到旧列出 Codex 和 Claude Code 的线程，显示客户端、轮数和最近归档时间。近 3 分钟内同步过问答的客户端线程标为「在线」，到期自动移除标识。点击「刷新会话」读取最新归档和排序。选择线程后可分页阅读提问、回答与轮次时间，支持明暗主题与窄屏。问答按 Markdown 排版并保留段内换行，内嵌 HTML 显示为文本，图片仅显示替代文字。所有者可对整轮回答或客户端已报告的单条引用记录反馈。管理员可查阅反馈和引用。所有者和管理员可展开记忆提取状态、记忆正文与回执。未提供线程标识的问答按逻辑 Key 汇总显示。

会话归档后自动提取候选，结果可以为空。所属 Key 可逐条确认保存，完成后可在记忆目录查看。同 workspace 其他 Key 无法读取；同 Key 可跨会话与客户端复用，轮换凭据保留归属。只有记忆晋升为知识才需要披露确认、审核和发布。部署管理员保留跨成员检查权限。

目录显示当前已保存且有权读取的记忆，以及已发布的知识；不是撤回或未完成作业的管理清单。
知识检索在服务端检索所选范围内的已发布知识；目录的标题筛选只匹配已加载条目。
历史查看使用显式版本；来源撤回后由服务端阻断，不用前端缓存复活历史内容。
语义记忆通过新的语义写入修订，不能使用通用 restore。
成员可读取本工作区中已发布内容的可见来源和已发布附件，并管理自己创建的内容。部署管理员可以查看和管理选定工作空间的内容。

## 代码结构

```text
src/server.ts              固定上游、路径白名单、请求大小/超时、静态资源
src/console-accounts.ts    本地账号配置与密码哈希
src/console-session.ts     控制台会话与工作区授权转发
src/client/api.ts          授权、取消、错误与身份失效
src/client/app.ts          应用框架、导航、登录与主题
src/client/assets.ts       记忆/知识目录与详情
src/client/knowledge-search.ts   知识视图、选库和筛选
src/client/knowledge-derived.ts  Wiki 陈述、图谱关系与固定引文
src/client/asset-editor.ts 写入与提取表单，保持重试幂等身份
src/client/jobs.ts         有界任务轮询与操作
src/client/context.ts      上下文预览
src/client/skill-draft.ts  固定知识版本上的 Skill 候选
src/client/source.ts       来源定位与固定版本差异
```

## 验证

```sh
npm run check
npm test
```

测试包括实际 HTTP 转发、凭据隔离、二进制上传、错误/超时、UTF-8 定位及控制台 DOM 流程。
DOM 测试不验证浏览器排版。真实后端测试从仓库根目录执行，不调用外部模型：

```sh
python3 tools/anyseek_smoke.py --anyseek-binary /path/to/anyseek_server \
  --run python3 tools/ui_smoke.py --binary target/debug/origence --ui-entry ui/dist/server.js
```

该命令使用新建临时库与测试凭据，验证 Node UI → Origence → AnySeek 的完整 HTTP 路径。
更多结果与未验证范围见 `docs/VALIDATION.md`，设计见 GitHub Issue #76。
