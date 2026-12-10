import { realpathSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import {
  connectClaude, connectCodeagent, connectCodex, removeClaude, removeCodeagent, removeCodex,
} from "./installer/agents.mjs";
import {
  ask, defaultEndpoint, installationResult, npm, progress, repo, rollback, runInstaller, status,
  tokenPattern, withoutWorkspaceKey,
} from "./installer/command.mjs";
import {
  check, executable, keyFingerprint, prependPath, restoreUserEnvironment,
  windows, windowsSettings, writeUserEnvironment,
} from "./installer/platform.mjs";
import { connectMcp, endpointUrl, identity, workspaceName } from "./installer/protocol.mjs";

const agents = {
  claude: { label: "Claude Code", binary: "claude", package: "@anthropic-ai/claude-code@2.1.330",
    profile: "CLAUDE_CONFIG_DIR", archives: true, connect: connectClaude },
  codex: { label: "Codex", binary: "codex", package: "@openai/codex@0.171.0",
    profile: "CODEX_HOME", archives: true, connect: connectCodex },
  // CodeAgent has no Origence plugin: setup registers its native user-scope
  // HTTP MCP server, and npm provisioning plus the archiving hook do not apply.
  codeagent: { label: "CodeAgent", binary: "codeagent", archives: false, connect: connectCodeagent },
};
const usage = `Usage: origence-setup install [--agent claude|codex|codeagent|both|all] [--endpoint URL] [--token KEY | --from-env]
       origence-setup uninstall [--json]
       origence-setup upload --file PATH --knowledge-base UUID [--review [--asset UUID --expected-version N]]

--agent CLIENT             Install Claude Code (default), Codex, CodeAgent, both, all, or a comma-separated list
--endpoint URL             Origence API origin, without /mcp (default ${defaultEndpoint})
--token KEY                Workspace API key (prefer --from-env or the hidden prompt)
--from-env                 Read OC_SERVER_URL and OC_API_KEY without prompting
--force                    Update settings for all installed agents
--turn-sync-project DIR    Archive private turns for this project
--turn-sync-all-projects   Archive new private turns from all directories (default for new setups)
--no-turn-sync             Pause private turn archiving
--claude PATH              Claude Code executable, if it is outside PATH
--codex PATH               Codex executable, if it is outside PATH
--codeagent PATH           CodeAgent executable, if it is outside PATH
--json                     Emit JSON Lines, even in a terminal

Use origence-deploy to start a local API and console.`;

function turnSyncProject(directory) {
  const path = resolve(directory);
  check(statSync(path, { throwIfNoEntry: false })?.isDirectory(),
    "Choose an existing project directory for private turn archiving.");
  const project = realpathSync(path);
  // Match the plugin's project scope for Git worktrees and regular checkouts.
  for (let current = project; ; current = dirname(current)) {
    const git = join(current, ".git");
    const marker = statSync(git, { throwIfNoEntry: false });
    if (marker?.isFile() || (marker?.isDirectory() && statSync(join(git, "HEAD"), { throwIfNoEntry: false })?.isFile())) {
      return current;
    }
    if (current === dirname(current)) return project;
  }
}

function clientBinary(state, name, selected) {
  const agent = agents[name];
  if (selected) {
    const binary = executable(resolve(selected));
    check(binary, `The requested ${agent.label} executable could not be found. Check --${name}.`);
    return binary;
  }
  const installed = executable(agent.binary);
  if (!agent.package) {
    // CodeAgent ships through its own installer; setup only reuses an existing executable.
    check(installed, `${agent.label} was not found on PATH. Install it, or pass its executable with --${name}.`);
    return installed;
  }
  const prefix = join(state.dir, name);
  const bin = join(prefix, "node_modules", ".bin", agent.binary);
  const found = installed ?? executable(bin);
  if (found) return found;
  progress(`Installing the ${agent.label} client with npm.`);
  npm("install", "--prefix", prefix, "--no-audit", "--no-fund", agent.package);
  const binary = executable(bin);
  check(binary, `${agent.label} was not installed. Install it or pass its native executable with --${name}.`);
  return binary;
}

async function uninstall(state) {
  await rollback(state, {
    claude: () => removeClaude(state, process.env),
    codex: () => removeCodex(state, process.env),
    codeagent: () => removeCodeagent(state, process.env),
    environment: () => restoreUserEnvironment(state),
  }, "Removed Agent configuration owned by setup and rolled back its managed user environment settings.");
}

async function confirm(prompt, defaultYes) {
  for (;;) {
    const answer = (await ask(prompt)).trim().toLowerCase();
    if (!answer) return defaultYes;
    if (answer === "y" || answer === "yes") return true;
    if (answer === "n" || answer === "no") return false;
    process.stderr.write("Enter y or n.\n");
  }
}

async function workspaceCredential(endpoint, token, interactive) {
  if (interactive && token) {
    let existing;
    if (tokenPattern.test(token)) {
      try { existing = await identity(endpoint, token); }
      catch (error) {
        if (error.status !== 401) throw error;
        process.stderr.write("The current workspace API key was rejected (HTTP 401).\n");
      }
    } else {
      process.stderr.write("The current workspace API key has an invalid format.\n");
    }
    if (existing && await confirm("Reuse the current workspace API key? [Y/n] ", true)) {
      return { token, who: existing };
    }
  }
  if (interactive) {
    progress("Use the key for the workspace you want to connect. Your input is hidden.");
    token = (await ask("Workspace API key: ", true)).trim();
  }
  check(token, "Enter a workspace API key at the terminal prompt, or set OC_SERVER_URL and OC_API_KEY and use --from-env.");
  check(tokenPattern.test(token), "The workspace token is not valid printable credential text.");
  return { token, who: await identity(endpoint, token) };
}

function agentSelection(target) {
  if (target === "all") return Object.keys(agents);
  if (target === "both") return ["claude", "codex"];
  return target.split(",").map(name => name.trim()).filter(Boolean);
}

function selectorText(names) {
  return names.length === 2 && names.includes("claude") && names.includes("codex") ? "both" : names.join(",");
}

async function install(state, args) {
  const target = args.agent ?? "claude";
  const selected = agentSelection(target);
  check(selected.length && selected.every(name => agents[name]),
    "Choose --agent claude, codex, codeagent, both, all, or a comma-separated client list.");
  const installed = Object.keys(agents).filter(name => state.value[name]);
  const old = state.value.config;
  const projectOption = args["turn-sync-project"];
  const archiveOptions = [projectOption !== undefined, args["turn-sync-all-projects"], args["no-turn-sync"]];
  check(archiveOptions.filter(Boolean).length <= 1 && projectOption !== "",
    "Choose one of --turn-sync-project DIR, --turn-sync-all-projects, or --no-turn-sync.");
  const previousScope = old?.turnSyncProject ?? process.env.OC_TURN_SYNC_PROJECT ?? "*";
  const archiveScope = args["no-turn-sync"] ? "" : args["turn-sync-all-projects"] ? "*" : projectOption ?? previousScope;
  const allProjects = projectOption === undefined && archiveScope === "*";
  const interactive = process.stdin.isTTY && !args["from-env"];
  progress("Preparing Origence Agent setup.");
  const endpointInput = args.endpoint ?? (args["from-env"] ? process.env.OC_SERVER_URL : old?.endpoint ?? process.env.OC_SERVER_URL)
    ?? (interactive ? (await ask("Origence API address [" + defaultEndpoint + "]: ")).trim() || defaultEndpoint : defaultEndpoint);
  const endpoint = endpointUrl(endpointInput).origin;
  const allInstalledSelected = installed.every(name => selected.includes(name));
  check(!allProjects || allInstalledSelected,
    `All-directory archiving is shared by installed Agents. Rerun with --agent ${selectorText(installed)} to configure every installed client.`);
  const forceAllowed = args.force && allInstalledSelected;
  const changeMessage = "This endpoint and key are shared by installed Agents. To change them, rerun with --force and select all installed Agents.";
  check(!old || old.endpoint === endpoint || forceAllowed, changeMessage);

  const savedKey = () => windows
    ? windowsSettings({ action: "read", names: ["OC_API_KEY"] }).OC_API_KEY?.value || process.env.OC_API_KEY
    : old?.token ?? process.env.OC_API_KEY;
  const offerKeyChoice = interactive && args.token === undefined;
  const initialKey = args.token ?? (args["from-env"] ? process.env.OC_API_KEY : savedKey());
  progress("Checking the workspace API key.");
  const { token, who } = await workspaceCredential(endpoint, initialKey, offerKeyChoice);
  const previousFingerprint = state.value.registry?.OC_API_KEY?.fingerprint;
  const keyChanged = windows
    ? (previousFingerprint !== undefined && previousFingerprint !== keyFingerprint(token))
      || (old?.key && old.key !== who.id)
    : old?.token !== token;
  if (old && keyChanged) {
    if (offerKeyChoice) {
      const shared = installed.map(name => agents[name].label).join(" and ");
      check(allInstalledSelected,
        `${shared} share one workspace API key. Rerun with --agent ${selectorText(installed)} to update every installed client.`);
      if (installed.length > 1) {
        check(await confirm(`${shared} share this workspace API key. Update every installed client? [y/N] `, false),
          "Workspace API key change canceled.");
      }
    } else {
      check(forceAllowed, changeMessage);
    }
  }
  let turnSync = !archiveScope || allProjects ? archiveScope : turnSyncProject(archiveScope);
  if (turnSync && selected.every(name => !agents[name].archives)) {
    turnSync = "";
    progress("CodeAgent has no private turn archiving plugin.");
    status("turn-sync", "skipped", "CodeAgent connects for retrieval only. The Claude Code or Codex plugin archives new turns.");
  }
  status("whoami", "success", { workspace_id: who.workspace_id, role: who.role });
  progress("Checking the Origence MCP connection.");
  const mcp = await connectMcp(endpoint, token, who.workspace_id);
  status("http-mcp", "success", { tools: mcp.toolCount, workspace_id: who.workspace_id });
  const name = allProjects && turnSync ? await workspaceName(endpoint, token, who.workspace_id) : undefined;
  if (name) {
    status("turn-sync", "configured", { scope: "all-projects", workspace_name: name, workspace_id: who.workspace_id });
    progress(`Private archiving will send new turns from all directories to ${name} (${who.workspace_id}).`);
  }

  const env = withoutWorkspaceKey(process.env);
  for (const name of selected) {
    const variable = agents[name].profile;
    if (!variable) continue;
    const profile = env[variable] ? resolve(env[variable]) : null;
    check(!state.value[name] || state.value[name].configDir === profile,
      `Use the ${agents[name].label} profile used for setup, or uninstall before selecting another profile.`);
    if (profile) env[variable] = profile;
  }
  const launchers = join(repo, "bin");
  check(executable(join(launchers, "origence-setup")), "The installer package is missing its origence-setup launcher.");
  const clients = Object.fromEntries(selected.map(name => [
    name, clientBinary(state, name, args[name] ?? state.value[name]?.executable),
  ]));
  const dirs = [...new Set([
    launchers, dirname(process.execPath),
    ...Object.keys(agents).map(name => clients[name] ?? state.value[name]?.executable).filter(Boolean).map(dirname),
  ])];
  env.PATH = prependPath(process.env.PATH, dirs);
  check(executable("node", env.PATH), "Node.js 24 must be on the Agent hook PATH.");
  const vars = { OC_API_KEY: token, OC_SERVER_URL: endpoint, OC_WORKSPACE_ID: who.workspace_id,
    OC_TURN_SYNC_PROJECT: turnSync };
  for (const name of selected) {
    progress(`Configuring the Origence connection for ${agents[name].label}.`);
    agents[name].connect(state, clients[name], { ...env, ...vars }, endpoint, allProjects);
  }
  writeUserEnvironment(state, vars, dirs);
  state.value.config = { endpoint, ...(windows ? {} : { token }),
    workspace: who.workspace_id, key: who.id, turnSyncProject: turnSync };
  state.save();
  status("user-environment", "success", "Saved the Agent environment. Restart your terminal and the selected clients.");
  installationResult({ endpoint, workspace_id: who.workspace_id, role: who.role,
    agents: selected, private_turn_sync: Boolean(turnSync) }, {
    title: "Origence Agent setup complete",
    fields: [
      ["Clients", selected.map(name => agents[name].label).join(", ")],
      ["API", endpoint],
      ["Workspace", name ? `${name} (${who.workspace_id})` : who.workspace_id],
      ["Private archiving", turnSync ? (allProjects ? "On for all directories" : "On for the selected project") : "Paused"],
      ["Project", turnSync && !allProjects ? turnSync : undefined],
    ],
    next: [
      "Reopen your terminal and the configured clients.",
      "In each client, use /mcp to check the connection and context_session to verify the workspace.",
      ...(selected.includes("codex") ? ["In Codex, review the Origence hooks in /hooks and trust them if approved."] : []),
    ],
  });
}

if (process.argv[2] === "upload") {
  const { uploadKnowledge } = await import("./installer/knowledge.mjs");
  await uploadKnowledge(process.argv.slice(3));
} else {
  await runInstaller({
    name: "origence-setup", scope: "agent", usage, install, uninstall,
    strings: ["agent", "endpoint", "token", "claude", "codex", "codeagent", "turn-sync-project"],
    flags: ["turn-sync-all-projects", "no-turn-sync"],
  });
}
