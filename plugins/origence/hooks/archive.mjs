import { randomUUID } from "node:crypto";
import { realpathSync } from "node:fs";
import { isAbsolute } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import {
  clientId, digest, host, HttpStatus, identify, pathBytes, rawUuid, scopedId, uuid,
} from "./protocol.mjs";
import { privateJson, spool, spoolDirectory } from "./spool.mjs";

const TEXT_LIMIT = 64 * 1024;
const TURN_LIMIT = 16;
const RECEIPT_LIMIT = 256;
const REJECTIONS = { 404: "archive source unavailable", 409: "archived turn conflict" };
const rejectionNotices = Object.values(REJECTIONS);
const initial = () => ({ target: null, prompts: [], pending: [], recent: [] });
const valid = state => Array.isArray(state?.prompts) && state.prompts.length <= TURN_LIMIT &&
  Array.isArray(state.pending) && state.pending.length <= TURN_LIMIT &&
  Array.isArray(state.recent) && state.recent.length <= RECEIPT_LIMIT &&
  (state.deliveryNotice === undefined || rejectionNotices.includes(state.deliveryNotice));
const validReceipts = receipts => receipts !== null && typeof receipts === "object" && !Array.isArray(receipts) &&
  Object.keys(receipts).length <= TURN_LIMIT && Object.entries(receipts).every(([id, rejection]) =>
    uuid(id) === id && (rejection === null || rejectionNotices.includes(rejection)));
// A local admission gets its own receipt key even if the same native turn ID
// has aged out of the recent list. Existing pending entries use the turn ID.
const receiptId = input => input.queued_id ?? input.turn_id;
const answerHash = text => [...digest("origence-private-turn-sync-answer-v1", text)];
const sameHash = (a, b) => Array.isArray(a) && a.length === b.length && a.every((value, i) => value === b[i]);
const sameTarget = (a, b) => a?.tenant === b.tenant && a.workspace === b.workspace &&
  a.logical_key === b.logical_key && a.session === b.session;

export function redact(input, bearer) {
  if (typeof input !== "string" || Buffer.byteLength(input) > TEXT_LIMIT) return null;
  let out = "", offset = 0, depth = 0;
  for (const match of input.matchAll(/<private(?=>|[\t\n\v\f\r ])|<\/private>/gi)) {
    if (match[0].startsWith("</")) {
      if (depth > 0 && --depth === 0) offset = match.index + match[0].length;
    } else {
      if (depth === 0) out += input.slice(offset, match.index) + "[redacted]";
      depth++;
    }
  }
  if (depth === 0) out += input.slice(offset);
  if (!out.trim() || out.trim() === "[redacted]") return null;

  let pem = false;
  const lines = out.replaceAll(bearer, "[redacted]").match(/[^\n]*\n|[^\n]+$/g) ?? [];
  out = "";
  for (const line of lines) {
    const lower = line.toLowerCase();
    if (lower.includes("-----begin ") && lower.includes("private key-----")) {
      pem = true;
      out += "[redacted]\n";
    } else if (!pem) {
      out += credential(lower) ? "[redacted]" + (line.endsWith("\n") ? "\n" : "") : line;
    }
    if (pem && lower.includes("-----end ") && lower.includes("private key-----")) pem = false;
  }
  return out.trim() && Buffer.byteLength(out) <= TEXT_LIMIT ? out : null;
}

function credential(line) {
  if (line.includes("bearer ") || line.includes("authorization: basic ")) return true;
  for (const word of line.split(/[\s"'\x60,()]/)) {
    if (Buffer.byteLength(word) >= 16 && /^(sk-|ghp_|gho_|github_pat_|akia|xoxb-)/.test(word)) return true;
    if (/:\/\/[^\/@]*:[^\/@]*@/.test(word)) return true;
  }
  return /(?:^|[^a-z0-9_-])(?:[a-z0-9_-]*_)?(?:api_key|api-key|apikey|access_token|token|password|secret)[\s"'\x60]*[=:]/.test(line);
}

function archiveEvent(input, client, token) {
  if (input.agent_id != null) return null;
  const session = clientId(input.session_id);
  if (!session) return null;
  const kind = input.hook_event_name;
  const sessionKey = scopedId("origence-private-turn-sync-session-v1", client, session);
  if (kind === "SessionEnd") return { kind, sessionKey };
  const nativeTurn = clientId(client === "codex" ? input.turn_id : input.prompt_id);
  if (!nativeTurn) return null;
  const turn = scopedId("origence-private-turn-sync-id-v1", client, session, nativeTurn);
  switch (kind) {
    case "UserPromptSubmit":
      if (input.prompt != null && typeof input.prompt !== "string") return null;
      return { kind, turn, sessionKey, text: redact(input.prompt, token) };
    case "Stop": {
      if (input.last_assistant_message == null) return { kind, turn, text: null };
      if (typeof input.last_assistant_message !== "string") return null;
      const answer = redact(input.last_assistant_message, token);
      return answer == null ? { kind: "abandon", turn } : { kind, turn, text: answer };
    }
    case "Interrupt":
    case "StopFailure":
      return { kind: "abandon", turn };
    default:
      return null;
  }
}

function finish(state, turn, answer = null) {
  state.prompts = state.prompts.filter(prompt => prompt.turn !== turn);
  state.recent.push([turn, answer]);
  if (state.recent.length > RECEIPT_LIMIT) state.recent.shift();
}

function reconcile(state, receipts) {
  state.pending = state.pending.filter(input => {
    const id = receiptId(input);
    if (!Object.hasOwn(receipts, id)) return true;
    finish(state, input.turn_id, answerHash(input.answer));
    if (receipts[id] !== null) state.deliveryNotice = receipts[id];
    return false;
  });
}

function observe(state, { kind, turn, sessionKey, text }, client) {
  if (kind === "SessionEnd") {
    state.prompts = state.prompts.filter(prompt => prompt.session !== sessionKey);
    return;
  }
  const pending = state.pending.find(item => item.turn_id === turn);
  const recent = state.recent.find(([id]) => id === turn);
  if (pending || recent) {
    const before = pending ? answerHash(pending.answer) : recent[1];
    if (before && kind === "Stop" && text && !sameHash(before, answerHash(text)))
      return "completed turn changed; first answer kept";
    return;
  }
  const index = state.prompts.findIndex(item => item.turn === turn);
  if (kind === "abandon" || kind === "UserPromptSubmit" && text == null) {
    finish(state, turn);
    return;
  }
  if (kind === "UserPromptSubmit") {
    if (index >= 0) return state.prompts[index].text !== text ? "prompt changed; first observation kept" : undefined;
    const full = state.prompts.length === TURN_LIMIT;
    if (full) finish(state, state.prompts[0].turn);
    state.prompts.push({ session: sessionKey, turn, text });
    if (full) return "an unfinished turn exceeded the local queue limit";
    return;
  }
  if (!text) return "completed answer was unavailable";
  if (index < 0) return "matching prompt was unavailable";
  if (state.pending.length === TURN_LIMIT) return "completed turn could not enter the full archive queue";
  const [{ session, text: question }] = state.prompts.splice(index, 1);
  state.pending.push({
    queued_id: randomUUID(), turn_id: turn, question, answer: text,
    client_thread: { client: client === "codex" ? "codex" : "claude_code", thread_id: session },
  });
}

function scopedHost({ base, token, workspace }, signal) {
  return host(base, token, workspace, signal);
}

async function deliverBatch(queue, context, target) {
  const identity = await identify(scopedHost(context, AbortSignal.timeout(8000)), context.workspace);
  if (!sameTarget(identity.target, target)) throw new Error("archive scope changed");
  const path = "/v1/sessions/" + target.session + "/turns";
  let receipts = queue.receipts.read();
  for (let index = 0; index < 4; index++) {
    const pending = queue.read().pending;
    const input = pending.find(item => !Object.hasOwn(receipts, receiptId(item)));
    if (!input) break;
    const turn = uuid(input.turn_id);
    const id = receiptId(input);
    if (!turn || typeof id !== "string" || uuid(id) !== id || typeof input.question !== "string" || typeof input.answer !== "string" ||
        !input.question.trim() || !input.answer.trim() ||
        Buffer.byteLength(input.question) > TEXT_LIMIT || Buffer.byteLength(input.answer) > TEXT_LIMIT)
      throw new Error("invalid queued archive turn");
    const clientThread = input.client_thread;
    if (clientThread !== undefined &&
        (!uuid(clientThread?.thread_id) ||
        clientThread.client !== (context.client === "codex" ? "codex" : "claude_code")))
      throw new Error("invalid queued archive thread");
    let rejection = null;
    try {
      const receipt = await identity.host.call(path, {
        turn_id: turn, question: input.question, answer: input.answer,
        // Hooks observe text and delivery, never actual use. Ignore even apparent citations in the answer.
        used_evidence: [], evidence_use: "unknown", client_thread: clientThread,
      }, "turn-sync-" + turn);
      if (receipt.state !== "archived" || receipt.session_id !== target.session ||
          receipt.turn_id !== turn || !uuid(receipt.source_event_id)) throw new Error("invalid archive receipt");
    } catch (error) {
      if (!(error instanceof HttpStatus) || !Object.hasOwn(REJECTIONS, error.status)) throw error;
      rejection = REJECTIONS[error.status];
    }
    // Only the sender writes receipts. Preserve the confirmations still
    // referenced by the producer's snapshot, leaving at most TURN_LIMIT.
    const confirmed = { [id]: rejection };
    for (const item of pending) {
      const key = receiptId(item);
      if (Object.hasOwn(receipts, key)) confirmed[key] = receipts[key];
    }
    queue.receipts.write(confirmed);
    receipts = confirmed;
  }
}

function archiveQueue(context, configured) {
  if (!configured) return;
  const allProjects = configured === "*";
  if (!allProjects) {
    if (!isAbsolute(configured)) throw new Error("invalid archive project");
    if (realpathSync.native(configured) !== context.project) return;
  }
  const { client, token, data, project, base, workspace } = context;
  const scope = scopedId("origence-private-turn-sync-scope-v1",
    client, pathBytes(project), base, rawUuid(workspace ?? undefined), token);
  const directory = spoolDirectory(data, project, "turns-" + scope + ".queue", { allProjects });
  return {
    ...spool(directory, "turns-v1.json", 16 * 1024 * 1024, initial, valid),
    receipts: privateJson(directory, "receipts-v1.json", 4096, () => ({}), validReceipts),
  };
}

function deliveryState(queue) {
  const receipts = queue.receipts.read();
  const { target, pending } = queue.read();
  return { target, waiting: pending.some(input => !Object.hasOwn(receipts, receiptId(input))) };
}

async function drain(queue, context) {
  const retryDelays = [250, 1000, 4000, 15000, 30000];
  let failures = 0;
  for (;;) {
    try {
      const { target, waiting } = deliveryState(queue);
      if (!waiting) return true;
      checkTarget(target, context.workspace);
      await deliverBatch(queue, context, target);
      failures = 0;
    } catch (error) {
      if (error instanceof HttpStatus && error.status < 500 &&
          error.status !== 408 && error.status !== 429) return false;
      if (failures === retryDelays.length) return false;
      await delay(retryDelays[failures++]);
    }
  }
}

export async function uploadArchive(context, configured) {
  const queue = archiveQueue(context, configured);
  if (!queue) return;
  do {
    const idle = await queue.send(() => drain(queue, context));
    if (!idle) return;
    // Recheck after releasing the sender lock. A hook that enqueues before
    // release is seen here, and a later hook can acquire the lock itself.
  } while (deliveryState(queue).waiting);
}

function checkTarget(target, workspace) {
  if (!uuid(target?.tenant) || !uuid(target.workspace) || !uuid(target.logical_key) ||
      !uuid(target.session) || workspace && target.workspace !== workspace)
    throw new Error("invalid archive target");
}

export async function syncArchive(context, input, configured, wakeUploader) {
  if (!configured) return;
  const { client, token, workspace } = context;
  const event = archiveEvent(input, client, token);
  if (!event) return;
  const queue = archiveQueue(context, configured);
  if (!queue) return;
  const snapshot = queue.read();
  let target = snapshot.target;
  if (!target) {
    if (event.kind !== "UserPromptSubmit" || !event.text) return;
    target = (await identify(scopedHost(context, AbortSignal.timeout(2000)), workspace)).target;
  }
  checkTarget(target, workspace);
  let notice;
  let pending = snapshot.pending.length;
  if (event.kind !== "SessionEnd" ||
      snapshot.pending.length || snapshot.deliveryNotice || snapshot.prompts.some(prompt => prompt.session === event.sessionKey)) {
    try {
      ({ notice, pending } = queue.update(state => {
        if (state.target && !sameTarget(state.target, target)) throw new Error("archive scope changed");
        state.target = target;
        reconcile(state, queue.receipts.read());
        const observed = observe(state, event, client);
        const deliveryNotice = state.deliveryNotice;
        if (!observed) delete state.deliveryNotice;
        return { notice: observed ?? deliveryNotice, pending: state.pending.length };
      }));
    } catch {
      notice = "a turn could not be recorded";
    }
  }
  if (pending) await wakeUploader();
  return notice;
}
