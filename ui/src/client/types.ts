export interface Identity {
  subject: { kind: string; stable_id: string };
  predicate: string;
  context: Record<string, string>;
}
export interface ConsoleWorkspace {
  id: string;
  workspace_id: string;
  role: string;
  name: string;
}
export interface ConsoleSession {
  account: string;
  binding: string;
  workspaces: ConsoleWorkspace[];
}
export interface ConsoleSessionResponse {
  mode: "account" | "workspace" | "deployment";
  setupRequired?: true;
  session: ConsoleSession | null;
}
export type ConsoleEnvironment = "production" | "staging" | "test";
export type ApplicabilityLabels = Record<string, string[]>;
export interface Asset {
  asset_id: string;
  owner_logical_key_id?: string | null;
  kind: "memory" | "knowledge";
  knowledge_base_id?: string | null;
  format?: "text" | "markdown" | "pdf";
  title: string;
  version: number;
  content?: string;
  applicability_labels?: ApplicabilityLabels;
  identity: Identity | null;
  normalization_status: string;
  semantic_status?: string;
  semantic_values?: unknown[];
  source_event_id: string;
  source_turn?: { session_id: string; turn_id: string; sequence: number; source_event_id: string };
  content_hash: string;
  can_promote?: true;
  promotion_sources?: { memory: MemoryVersion; source_event_id: string }[];
  restored_from: number | null;
}
export interface MemoryVersion {
  asset_id: string;
  version: number;
  content_sha256: string;
}
export interface Page<T> {
  items: T[];
  next_after: string | null;
}
export interface Receipt {
  job_id?: string;
  draft_id?: string;
  asset_id?: string;
  source_event_id?: string;
  state?: string;
  version?: number;
}
export interface Job {
  generation?: number;
  id: string;
  state: string;
  outcome?: string;
  error_code?: string;
  result?: { asset_id?: string; version?: number; memories?: { asset_id: string }[] };
  asset_id?: string;
}
export interface Provenance {
  type: string;
  asset_id?: string;
  asset_version?: number;
  source_event_id?: string;
  locator?: Record<string, unknown>;
  [key: string]: unknown;
}
export type LongTermMemoryState =
  | { status: "current"; value: string }
  | { status: "conflicting" | "unknown" };
export interface LongTermMemoryCitation {
  source_event_id: string;
  effective_at_ms: number | null;
  statement: { value: string; quote: string; byte_start: number; byte_end: number };
}
export interface LongTermMemoryProvenance extends Provenance {
  type: "long_term_memory";
  memory_id: string;
  version: number;
  as_of_ms: number;
  effective_from_ms: number | null;
  state: LongTermMemoryState;
  timeline: { effective_from_ms: number | null; state: LongTermMemoryState }[];
  citations: LongTermMemoryCitation[];
}
export interface ContextItem {
  evidence_id: string;
  route: string;
  title: string;
  content: string;
  provenance: LongTermMemoryProvenance | (Provenance & {
    type: "asset_chunk" | "session_turn" | "global_knowledge" | "authored_memory" | "one_hop_relation";
  });
  applicability_labels?: ApplicabilityLabels;
  normalization_status: string;
  semantic_status?: string;
  conditions?: string[];
  applicability?: string;
}
export interface Bundle {
  budget: number;
  used_bytes: number;
  items: ContextItem[];
  conflicts: { identity: Identity; evidence_ids: string[]; warning: string }[];
  omitted_conflict_groups: number;
  warnings: string[];
  rendered_context: string;
  effective_mode: string;
  requested_mode: string;
  routes: {
    route: string;
    candidates: number;
    retained: number;
    omitted_for_budget: number;
    invalidated_before_render: number;
    used_bytes: number;
  }[];
}
