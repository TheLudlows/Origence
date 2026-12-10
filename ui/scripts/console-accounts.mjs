import { parseArgs } from "node:util";
import {
  consoleAccountsPath,
  hashConsolePassword,
  hashLocalAdminPassword,
  prepareConsoleAccounts,
  setConsoleAdminPassword,
} from "../dist/console-accounts.js";

const usage = `Usage: node scripts/console-accounts.mjs [--db PATH] COMMAND
  set-password                 read the admin password from stdin
  set-local-admin-password     configure the loopback admin password`;

async function readPassword() {
  const chunks = [];
  let bytes = 0;
  for await (const chunk of process.stdin) {
    bytes += chunk.length;
    if (bytes > 1026) throw new Error("Password input is too long.");
    chunks.push(chunk);
  }
  return Buffer.concat(chunks).toString("utf8").replace(/\r?\n$/, "");
}

try {
  const { values, positionals } = parseArgs({
    options: { db: { type: "string" } },
    allowPositionals: true,
  });
  const [command] = positionals;
  const path = consoleAccountsPath(values.db ?? process.env.ORIGENCE_UI_ACCOUNTS_DB);
  if (positionals.length !== 1 || !["set-password", "set-local-admin-password"].includes(command))
    throw new Error(usage);
  const passwordHash = command === "set-password"
    ? await hashConsolePassword(await readPassword())
    : await hashLocalAdminPassword();
  prepareConsoleAccounts(path);
  setConsoleAdminPassword(path, passwordHash);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
