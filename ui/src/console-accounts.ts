import { randomBytes, scrypt, timingSafeEqual } from "node:crypto";
import { closeSync, mkdirSync, openSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";

export const workspaceIdPattern = /^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/i;
export const deploymentKeyPattern = /^oc_admin_[a-f0-9]{64}$/;
export const localAdminPassword = "123";
const localAdminHashPrefix = "local-admin$";
const hashPattern = /^(?:local-admin\$)?scrypt-v1\$([a-f0-9]{32})\$([a-f0-9]{64})$/;
const scryptOptions = { N: 32768, r: 8, p: 3, maxmem: 64 * 1024 * 1024 };

export interface ConsoleAdmin {
  passwordHash: string;
  deploymentAuthorization: string;
}

function derive(password: string, salt: Buffer): Promise<Buffer> {
  return new Promise((resolve, reject) => {
    scrypt(password, salt, 32, scryptOptions, (error, hash) => {
      if (error) reject(error);
      else resolve(hash);
    });
  });
}

export function validPasswordInput(value: unknown): value is string {
  return typeof value === "string" && Buffer.byteLength(value) <= 1024;
}

export async function hashConsolePassword(password: string): Promise<string> {
  if (!validPasswordInput(password) || [...password].length < 15)
    throw new Error("Use at least 15 characters and no more than 1024 UTF-8 bytes.");
  return encodePassword(password);
}

async function encodePassword(password: string) {
  const salt = randomBytes(16);
  const hash = await derive(password, salt);
  return `scrypt-v1$${salt.toString("hex")}$${hash.toString("hex")}`;
}

export async function hashLocalAdminPassword(): Promise<string> {
  return localAdminHashPrefix + await encodePassword(localAdminPassword);
}

export function isLocalAdminHash(value?: string) {
  return value?.startsWith(localAdminHashPrefix) === true;
}

export async function passwordMatches(password: string, stored: string): Promise<boolean> {
  const match = hashPattern.exec(stored);
  if (!match) throw new Error("Invalid console password hash");
  const result = await derive(password, Buffer.from(match[1]!, "hex"));
  return timingSafeEqual(result, Buffer.from(match[2]!, "hex"));
}

const applicationId = 0x4f434143;
const schemaVersion = 1;
const sqliteOptions = { enableForeignKeyConstraints: true, timeout: 5000 };
export function consoleAccountsPath(override: string | undefined) {
  return override || fileURLToPath(new URL("../../.data/console-accounts.db", import.meta.url));
}

function hasErrorCode(error: unknown, code: string) {
  return error instanceof Error && "code" in error && error.code === code;
}

export function loadConfiguredConsoleAdmin(env: NodeJS.ProcessEnv): ConsoleAdmin | undefined {
  const key = env.ORIGENCE_UI_DEPLOYMENT_ADMIN_KEY;
  if (!key) return;
  if (!deploymentKeyPattern.test(key))
    throw new Error("Invalid deployment administrator key");
  const passwordHash = withAccountsDatabase(consoleAccountsPath(env.ORIGENCE_UI_ACCOUNTS_DB), true, (db) =>
    db.prepare("SELECT password_hash FROM oc_console_accounts WHERE username = 'admin'").get()?.password_hash);
  if (typeof passwordHash !== "string" || !hashPattern.test(passwordHash))
    throw new Error("Deployment administrator login requires a valid admin password");
  return { passwordHash, deploymentAuthorization: `Bearer ${key}` };
}

export async function loadLocalConsoleAdmin(dataDir = ".data"): Promise<ConsoleAdmin | undefined> {
  const root = fileURLToPath(new URL("../../", import.meta.url));
  let key: string;
  try {
    key = (await readFile(resolve(root, dataDir, "deployment-admin.key"), "utf8")).trimEnd();
  } catch (error) {
    if (hasErrorCode(error, "ENOENT")) return;
    throw new Error("Cannot read the local deployment administrator key file");
  }
  if (!deploymentKeyPattern.test(key)) throw new Error("Invalid deployment administrator key");
  return {
    passwordHash: await hashLocalAdminPassword(),
    deploymentAuthorization: `Bearer ${key}`,
  };
}

export function prepareConsoleAccounts(path: string) {
  mkdirSync(dirname(path), { recursive: true, mode: 0o700 });
  try {
    closeSync(openSync(path, "wx", 0o600));
  } catch (error) {
    if (hasErrorCode(error, "EEXIST")) return;
    throw error;
  }
  const db = new DatabaseSync(path, sqliteOptions);
  try {
    db.exec(`
      BEGIN IMMEDIATE;
      CREATE TABLE oc_console_accounts (
        username TEXT PRIMARY KEY,
        password_hash TEXT NOT NULL
      ) STRICT;
      PRAGMA application_id = ${applicationId};
      PRAGMA user_version = ${schemaVersion};
      COMMIT;
    `);
  } finally {
    db.close();
  }
}

function withAccountsDatabase<T>(path: string, readOnly: boolean, run: (db: DatabaseSync) => T): T {
  // Check that the file already exists before opening a writable connection.
  closeSync(openSync(path, "r"));
  const db = new DatabaseSync(path, { ...sqliteOptions, readOnly });
  try {
    if (
      db.prepare("PRAGMA application_id").get()?.application_id !== applicationId ||
      db.prepare("PRAGMA user_version").get()?.user_version !== schemaVersion
    ) throw new Error("Invalid or incompatible Origence console account database");
    return run(db);
  } finally {
    db.close();
  }
}

export function setConsoleAdminPassword(path: string, passwordHash: string): void {
  if (!hashPattern.test(passwordHash)) throw new Error("Invalid console password hash");
  withAccountsDatabase(path, false, (db) => {
    db.prepare(`
      INSERT INTO oc_console_accounts (username, password_hash) VALUES ('admin', ?)
      ON CONFLICT (username) DO UPDATE SET password_hash = excluded.password_hash
    `).run(passwordHash);
  });
}

export function removeConsoleAdmin(path: string): void {
  withAccountsDatabase(path, false, (db) => {
    db.prepare("DELETE FROM oc_console_accounts WHERE username = 'admin'").run();
  });
}
