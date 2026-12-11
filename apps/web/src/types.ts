export type Language = "Rust" | "Python" | "TypeScript" | "JavaScript";

export type SymbolKind =
  | "Function"
  | "Class"
  | "Interface"
  | "Struct"
  | "Enum"
  | "Trait";

export type FileRole =
  | "Entry Point"
  | "Core Pipeline"
  | "Data Models"
  | "UI Component"
  | "Output Generator"
  | "Test Suite"
  | "Configuration";

export type DiagnosticSeverity = "Warning" | "Error";
export type DiagnosticStage = "Scan" | "Parse" | "Resolve";

export interface SymbolNode {
  file_path: string;
  name: string;
  kind: SymbolKind;
  start_line: number;
  end_line: number;
}

export interface ImportEdge {
  source_file: string;
  target_file: string;
  line: number;
  specifier: string;
}

export interface CallEdge {
  caller_symbol_id: string;
  callee_symbol_id: string;
  callee_name: string;
  source_file: string;
  target_file: string;
  line: number;
}

export interface Diagnostic {
  severity: DiagnosticSeverity;
  stage: DiagnosticStage;
  file_path: string | null;
  line: number | null;
  message: string;
}

export interface SummaryFileItem {
  file_path: string;
  role: FileRole;
  reason: string;
}

export interface ProjectSummary {
  overview: string;
  entry_points: SummaryFileItem[];
  core_files: SummaryFileItem[];
}

export interface SymbolExplanation {
  name: string;
  kind: SymbolKind;
  start_line: number;
  end_line: number;
  summary: string;
}

export interface FileExplanation {
  file_path: string;
  role: FileRole;
  summary: string;
  how_it_works: string[];
  edit_impact: string;
  symbol_summaries: SymbolExplanation[];
}

export interface ContextPromptPack {
  compact: string;
  standard: string;
  full: string;
}

export interface GraphOutput {
  node_count: number;
  edge_count: number;
  nodes: string[];
  symbols: SymbolNode[];
  edges: ImportEdge[];
  call_edges?: CallEdge[];
  diagnostics: Diagnostic[];
  project_summary?: ProjectSummary;
  explanations?: Record<string, FileExplanation>;
  file_hashes?: Record<string, string>;
  prompt_pack?: ContextPromptPack;
}

export type ViewMode = "files" | "modules" | "calls";

export type HighlightState = "normal" | "selected" | "neighbor" | "dimmed";

export interface FileNodeData extends Record<string, unknown> {
  kind: "file";
  path: string;
  fileName: string;
  directory: string;
  language: Language;
  symbolCount: number;
  inDegree: number;
  outDegree: number;
  role?: FileRole;
  highlightState: HighlightState;
}

export interface ModuleNodeData extends Record<string, unknown> {
  kind: "module";
  modulePath: string;
  fileCount: number;
  symbolCount: number;
  inDegree: number;
  outDegree: number;
  languages: Language[];
  highlightState: HighlightState;
}

export interface CallNodeData extends Record<string, unknown> {
  kind: "call";
  symbolId: string;
  name: string;
  filePath: string;
  fileName: string;
  language: Language;
  startLine: number;
  endLine: number;
  inCalls: number;
  outCalls: number;
  highlightState: HighlightState;
}

export function validateGraphOutput(
  raw: unknown
): { ok: true; data: GraphOutput } | { ok: false; error: string } {
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) {
    return { ok: false, error: "Invalid graph.json: root value must be a JSON object." };
  }
  const obj = raw as Record<string, unknown>;

  if (typeof obj.node_count !== "number" || typeof obj.edge_count !== "number") {
    return {
      ok: false,
      error: "Invalid graph.json: missing numeric `node_count` or `edge_count`.",
    };
  }
  if (
    !Array.isArray(obj.nodes) ||
    !Array.isArray(obj.symbols) ||
    !Array.isArray(obj.edges) ||
    !Array.isArray(obj.diagnostics)
  ) {
    return {
      ok: false,
      error:
        "Invalid graph.json: required arrays (`nodes`, `symbols`, `edges`, `diagnostics`) are missing.",
    };
  }

  for (const n of obj.nodes) {
    if (typeof n !== "string") {
      return { ok: false, error: "Invalid graph.json: `nodes` must contain string paths." };
    }
  }

  for (const s of obj.symbols) {
    if (
      typeof s !== "object" ||
      s === null ||
      typeof (s as SymbolNode).file_path !== "string" ||
      typeof (s as SymbolNode).name !== "string" ||
      typeof (s as SymbolNode).kind !== "string" ||
      typeof (s as SymbolNode).start_line !== "number" ||
      typeof (s as SymbolNode).end_line !== "number"
    ) {
      return { ok: false, error: "Invalid graph.json: malformed entry in `symbols`." };
    }
  }

  for (const e of obj.edges) {
    if (
      typeof e !== "object" ||
      e === null ||
      typeof (e as ImportEdge).source_file !== "string" ||
      typeof (e as ImportEdge).target_file !== "string" ||
      typeof (e as ImportEdge).line !== "number" ||
      typeof (e as ImportEdge).specifier !== "string"
    ) {
      return { ok: false, error: "Invalid graph.json: malformed entry in `edges`." };
    }
  }

  if (obj.call_edges !== undefined && !Array.isArray(obj.call_edges)) {
    return {
      ok: false,
      error: "Invalid graph.json: `call_edges` must be an array when present.",
    };
  }

  if (obj.explanations !== undefined) {
    if (
      typeof obj.explanations !== "object" ||
      obj.explanations === null ||
      Array.isArray(obj.explanations)
    ) {
      return {
        ok: false,
        error: "Invalid graph.json: `explanations` must be an object map when present.",
      };
    }
  }

  return { ok: true, data: obj as unknown as GraphOutput };
}
