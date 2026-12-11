import { useState } from "react";
import {
  Activity,
  AlertTriangle,
  ArrowDownLeft,
  ArrowUpRight,
  Check,
  ChevronDown,
  ChevronRight,
  Code2,
  Copy,
  FileCode2,
  FolderGit2,
  Hash,
  X,
} from "lucide-react";
import {
  buildFallbackExplanation,
  buildFilePrompt,
  deriveModuleDirectory,
  inferLanguage,
  splitFilePath,
  symbolId,
} from "../graphUtils";
import { FileRole, GraphOutput, SymbolKind, ViewMode } from "../types";
import { languageBadgeClasses } from "./GraphNodes";

interface InspectorPanelProps {
  bundle: GraphOutput;
  viewMode: ViewMode;
  selectedId: string;
  onSelectNode: (id: string) => void;
  onInspectFile: (filePath: string) => void;
  onJumpToCall: (symId: string) => void;
  onClose: () => void;
}

function roleBadgeClasses(role: FileRole): string {
  switch (role) {
    case "Entry Point":
      return "border-sky-500/40 bg-sky-500/15 text-sky-300";
    case "Core Pipeline":
      return "border-indigo-500/40 bg-indigo-500/15 text-indigo-300";
    case "Data Models":
      return "border-amber-500/40 bg-amber-500/15 text-amber-300";
    case "UI Component":
      return "border-pink-500/40 bg-pink-500/15 text-pink-300";
    case "Output Generator":
      return "border-emerald-500/40 bg-emerald-500/15 text-emerald-300";
    case "Test Suite":
      return "border-purple-500/40 bg-purple-500/15 text-purple-300";
    case "Configuration":
      return "border-zinc-500/40 bg-zinc-500/15 text-zinc-300";
  }
}

function symbolKindClasses(kind: SymbolKind): string {
  switch (kind) {
    case "Function":
      return "border-sky-500/30 bg-sky-500/10 text-sky-300";
    case "Struct":
      return "border-amber-500/30 bg-amber-500/10 text-amber-300";
    case "Enum":
      return "border-purple-500/30 bg-purple-500/10 text-purple-300";
    case "Trait":
    case "Interface":
      return "border-emerald-500/30 bg-emerald-500/10 text-emerald-300";
    case "Class":
      return "border-rose-500/30 bg-rose-500/10 text-rose-300";
  }
}

function parseSymbolLabel(symId: string): { filePath: string; name: string; linePart: string } {
  const [filePath, rest = ""] = symId.split("::");
  const [name, linePart = ""] = rest.split("#");
  return { filePath, name, linePart };
}

export function InspectorPanel({
  bundle,
  viewMode,
  selectedId,
  onSelectNode,
  onInspectFile,
  onJumpToCall,
  onClose,
}: InspectorPanelProps) {
  const [specsOpen, setSpecsOpen] = useState(false);
  const [filePromptCopied, setFilePromptCopied] = useState(false);

  if (viewMode === "calls") {
    const fnSym = bundle.symbols.find(
      (s) =>
        s.kind === "Function" &&
        symbolId(s.file_path, s.name, s.start_line) === selectedId
    );
    const meta = parseSymbolLabel(selectedId);
    const filePath = fnSym?.file_path ?? meta.filePath;
    const fnName = fnSym?.name ?? meta.name;
    const startLine = fnSym?.start_line ?? 1;
    const endLine = fnSym?.end_line ?? startLine;
    const language = inferLanguage(filePath) ?? "TypeScript";
    const explanation =
      bundle.explanations?.[filePath] ?? buildFallbackExplanation(filePath, bundle);
    const symSummary =
      explanation.symbol_summaries.find(
        (s) => s.name === fnName && s.start_line === startLine
      )?.summary ?? `Function defined in ${splitFilePath(filePath).fileName}.`;

    const allCalls = bundle.call_edges ?? [];
    const outgoingCalls = allCalls.filter((c) => c.caller_symbol_id === selectedId);
    const incomingCalls = allCalls.filter((c) => c.callee_symbol_id === selectedId);

    return (
      <aside className="flex h-full w-[420px] shrink-0 flex-col border-l border-zinc-800 bg-[#0d0d10]">
        <div className="flex items-start justify-between gap-2 border-b border-zinc-800 px-4 py-3">
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-1.5">
              <Activity className="h-3.5 w-3.5 text-violet-400" />
              <span className="font-mono text-sm font-semibold text-zinc-100">{fnName}</span>
              <span
                className={`rounded border px-1.5 py-0.5 text-[10px] font-medium ${languageBadgeClasses(
                  language
                )}`}
              >
                {language}
              </span>
            </div>
            <button
              type="button"
              onClick={() => onInspectFile(filePath)}
              className="mt-1 truncate text-left font-mono text-[11px] text-sky-300 hover:underline"
              title="Open file in Files view"
            >
              {filePath}:L{startLine}–L{endLine}
            </button>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            title="Close inspector"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-5 overflow-y-auto px-4 py-4">
          <section className="space-y-2">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              What This Function Does
            </h3>
            <div className="rounded-lg border border-zinc-800 bg-[#111114] p-3.5 text-[13px] leading-relaxed text-zinc-100">
              {symSummary}
            </div>
          </section>

          <section>
            <h3 className="mb-2 flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              <ArrowDownLeft className="h-3.5 w-3.5 text-violet-400" />
              Called By ({incomingCalls.length})
            </h3>
            {incomingCalls.length === 0 ? (
              <p className="text-xs text-zinc-500">
                No tracked top-level functions call{" "}
                <code className="font-mono text-zinc-300">{fnName}</code> directly.
              </p>
            ) : (
              <div className="space-y-1.5">
                {incomingCalls.map((call, idx) => {
                  const caller = parseSymbolLabel(call.caller_symbol_id);
                  return (
                    <button
                      key={`in-call:${call.caller_symbol_id}:${call.line}:${idx}`}
                      type="button"
                      onClick={() => onSelectNode(call.caller_symbol_id)}
                      className="w-full rounded-md border border-zinc-800/80 bg-[#111114] px-3 py-2 text-left hover:border-violet-500/50"
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span className="truncate font-mono text-xs font-semibold text-violet-300">
                          {caller.name}
                        </span>
                        <span className="shrink-0 font-mono text-[10px] text-zinc-500">
                          L{call.line}
                        </span>
                      </div>
                      <div className="mt-0.5 truncate font-mono text-[10px] text-zinc-500">
                        {call.source_file}
                      </div>
                    </button>
                  );
                })}
              </div>
            )}
          </section>

          <section>
            <h3 className="mb-2 flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              <ArrowUpRight className="h-3.5 w-3.5 text-sky-400" />
              Calls ({outgoingCalls.length})
            </h3>
            {outgoingCalls.length === 0 ? (
              <p className="text-xs text-zinc-500">
                Does not invoke any tracked functions in the repository.
              </p>
            ) : (
              <div className="space-y-1.5">
                {outgoingCalls.map((call, idx) => (
                  <button
                    key={`out-call:${call.callee_symbol_id}:${call.line}:${idx}`}
                    type="button"
                    onClick={() => onSelectNode(call.callee_symbol_id)}
                    className="w-full rounded-md border border-zinc-800/80 bg-[#111114] px-3 py-2 text-left hover:border-sky-500/50"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="truncate font-mono text-xs font-semibold text-sky-300">
                        {call.callee_name}
                      </span>
                      <span className="shrink-0 font-mono text-[10px] text-zinc-500">
                        L{call.line}
                      </span>
                    </div>
                    <div className="mt-0.5 truncate font-mono text-[10px] text-zinc-500">
                      {call.target_file}
                    </div>
                  </button>
                ))}
              </div>
            )}
          </section>
        </div>
      </aside>
    );
  }

  if (viewMode === "modules") {
    const memberFiles = bundle.nodes
      .filter((p) => deriveModuleDirectory(p) === selectedId)
      .sort();
    const memberSet = new Set(memberFiles);
    const symbolsCount = bundle.symbols.filter((s) => memberSet.has(s.file_path)).length;

    const outgoing = bundle.edges.filter(
      (e) =>
        memberSet.has(e.source_file) && deriveModuleDirectory(e.target_file) !== selectedId
    );
    const incoming = bundle.edges.filter(
      (e) =>
        memberSet.has(e.target_file) && deriveModuleDirectory(e.source_file) !== selectedId
    );

    return (
      <aside className="flex h-full w-[420px] shrink-0 flex-col border-l border-zinc-800 bg-[#0d0d10]">
        <div className="flex items-start justify-between gap-2 border-b border-zinc-800 px-4 py-3">
          <div className="min-w-0">
            <div className="flex items-center gap-1.5 text-[11px] font-medium uppercase tracking-wider text-emerald-400">
              <FolderGit2 className="h-3.5 w-3.5" />
              Module / Folder Overview
            </div>
            <div className="mt-1 break-all font-mono text-sm font-semibold text-zinc-100">
              {selectedId}
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            title="Close inspector"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-5 overflow-y-auto px-4 py-4">
          <div className="rounded-lg border border-zinc-800 bg-[#111114] p-3 text-xs leading-relaxed text-zinc-300">
            This folder groups <strong className="text-zinc-100">{memberFiles.length}</strong>{" "}
            code file(s) defining <strong className="text-zinc-100">{symbolsCount}</strong>{" "}
            top-level symbol(s), with <strong className="text-zinc-100">{incoming.length}</strong>{" "}
            incoming and <strong className="text-zinc-100">{outgoing.length}</strong> outgoing
            cross-folder connections. Click any file below to read its plain-English guide.
          </div>

          <section>
            <h3 className="mb-2 text-xs font-semibold uppercase tracking-wider text-zinc-400">
              Code Files in This Folder ({memberFiles.length})
            </h3>
            <div className="space-y-1.5">
              {memberFiles.map((file) => {
                const { fileName } = splitFilePath(file);
                const lang = inferLanguage(file) ?? "TypeScript";
                const role = bundle.explanations?.[file]?.role;
                return (
                  <button
                    key={file}
                    type="button"
                    onClick={() => onInspectFile(file)}
                    className="flex w-full items-center justify-between gap-2 rounded-md border border-zinc-800/80 bg-[#111114] px-3 py-2 text-left hover:border-sky-500/50"
                  >
                    <div className="min-w-0">
                      <div className="truncate font-mono text-xs text-zinc-100">{fileName}</div>
                      {role && <div className="text-[10px] text-zinc-500">{role}</div>}
                    </div>
                    <span
                      className={`shrink-0 rounded border px-1.5 py-0.5 text-[10px] ${languageBadgeClasses(
                        lang
                      )}`}
                    >
                      {lang}
                    </span>
                  </button>
                );
              })}
            </div>
          </section>

          <section>
            <h3 className="mb-2 flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-zinc-400">
              <ArrowUpRight className="h-3.5 w-3.5 text-emerald-400" />
              Uses Other Folders ({outgoing.length})
            </h3>
            {outgoing.length === 0 ? (
              <p className="text-xs text-zinc-500">No outgoing cross-folder imports.</p>
            ) : (
              <div className="space-y-1.5">
                {outgoing.map((edge, idx) => {
                  const targetMod = deriveModuleDirectory(edge.target_file);
                  return (
                    <button
                      key={`${edge.source_file}:${edge.line}:${idx}`}
                      type="button"
                      onClick={() => onSelectNode(targetMod)}
                      className="w-full rounded border border-zinc-800/80 bg-[#111114] px-2.5 py-1.5 text-left hover:border-emerald-500/50"
                    >
                      <div className="truncate font-mono text-xs text-emerald-300">
                        {edge.target_file}
                      </div>
                      <div className="mt-0.5 truncate font-mono text-[10px] text-zinc-500">
                        via {splitFilePath(edge.source_file).fileName}:L{edge.line}
                      </div>
                    </button>
                  );
                })}
              </div>
            )}
          </section>

          <section>
            <h3 className="mb-2 flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-zinc-400">
              <ArrowDownLeft className="h-3.5 w-3.5 text-sky-400" />
              Used By Other Folders ({incoming.length})
            </h3>
            {incoming.length === 0 ? (
              <p className="text-xs text-zinc-500">No incoming cross-folder imports.</p>
            ) : (
              <div className="space-y-1.5">
                {incoming.map((edge, idx) => {
                  const sourceMod = deriveModuleDirectory(edge.source_file);
                  return (
                    <button
                      key={`${edge.source_file}:${edge.line}:${idx}`}
                      type="button"
                      onClick={() => onSelectNode(sourceMod)}
                      className="w-full rounded border border-zinc-800/80 bg-[#111114] px-2.5 py-1.5 text-left hover:border-sky-500/50"
                    >
                      <div className="truncate font-mono text-xs text-sky-300">
                        {edge.source_file}
                      </div>
                      <div className="mt-0.5 truncate font-mono text-[10px] text-zinc-500">
                        uses {splitFilePath(edge.target_file).fileName}:L{edge.line}
                      </div>
                    </button>
                  );
                })}
              </div>
            )}
          </section>
        </div>
      </aside>
    );
  }

  // File Inspector View (Plain-English Guide first, Technical Specs collapsed below)
  const language = inferLanguage(selectedId) ?? "TypeScript";
  const { fileName } = splitFilePath(selectedId);
  const explanation =
    bundle.explanations?.[selectedId] ?? buildFallbackExplanation(selectedId, bundle);

  const fileSymbols = bundle.symbols
    .filter((s) => s.file_path === selectedId)
    .sort((a, b) => a.start_line - b.start_line || a.name.localeCompare(b.name));
  const outgoing = bundle.edges.filter((e) => e.source_file === selectedId);
  const incoming = bundle.edges.filter((e) => e.target_file === selectedId);

  const callEdges = bundle.call_edges ?? [];
  const calledByMap = new Map<string, number>();
  const callsMap = new Map<string, number>();
  for (const c of callEdges) {
    callsMap.set(c.caller_symbol_id, (callsMap.get(c.caller_symbol_id) ?? 0) + 1);
    calledByMap.set(c.callee_symbol_id, (calledByMap.get(c.callee_symbol_id) ?? 0) + 1);
  }

  const uniqueCallers = Array.from(new Set(incoming.map((e) => e.source_file)));
  const uniqueTargets = Array.from(new Set(outgoing.map((e) => e.target_file)));
  const fileHash = bundle.file_hashes?.[selectedId];

  return (
    <aside className="flex h-full w-[420px] shrink-0 flex-col border-l border-zinc-800 bg-[#0d0d10]">
      {/* Header */}
      <div className="flex items-start justify-between gap-2 border-b border-zinc-800 px-4 py-3">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-1.5">
            <FileCode2 className="h-3.5 w-3.5 text-sky-400" />
            <span className="font-mono text-sm font-semibold text-zinc-100">{fileName}</span>
            <span
              className={`rounded border px-1.5 py-0.5 text-[10px] font-medium ${roleBadgeClasses(
                explanation.role
              )}`}
            >
              {explanation.role}
            </span>
            <span
              className={`rounded border px-1.5 py-0.5 text-[10px] font-medium ${languageBadgeClasses(
                language
              )}`}
            >
              {language}
            </span>
          </div>
          <div className="mt-1 break-all font-mono text-[11px] text-zinc-500">{selectedId}</div>
        </div>
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={async () => {
              try {
                await navigator.clipboard.writeText(buildFilePrompt(bundle, selectedId));
                setFilePromptCopied(true);
                window.setTimeout(() => setFilePromptCopied(false), 1800);
              } catch {
                // Clipboard API may be unavailable in restricted contexts.
              }
            }}
            className="flex items-center gap-1 rounded border border-emerald-500/40 bg-emerald-500/15 px-2 py-1 text-[11px] font-medium text-emerald-200 transition hover:bg-emerald-500/25"
            title="Copy focused AI context prompt for this file"
          >
            {filePromptCopied ? (
              <>
                <Check className="h-3 w-3" />
                <span>Copied!</span>
              </>
            ) : (
              <>
                <Copy className="h-3 w-3" />
                <span>Copy File Prompt</span>
              </>
            )}
          </button>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            title="Close inspector"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div className="flex-1 space-y-5 overflow-y-auto px-4 py-4">
        {/* 1. Plain-English Guide (Always Visible at Top) */}
        <section className="space-y-2">
          <h3 className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
            What This File Does
          </h3>
          <div className="rounded-lg border border-zinc-800 bg-[#111114] p-3.5 text-[13px] leading-relaxed text-zinc-100">
            {explanation.summary}
          </div>
        </section>

        {/* How It Works */}
        {explanation.how_it_works.length > 0 && (
          <section>
            <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              How It Works
            </h3>
            <ul className="space-y-2 rounded-lg border border-zinc-800/80 bg-[#111114] p-3">
              {explanation.how_it_works.map((bullet, idx) => (
                <li key={idx} className="flex items-start gap-2 text-xs leading-relaxed text-zinc-300">
                  <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-sky-400" />
                  <span>{bullet}</span>
                </li>
              ))}
            </ul>
          </section>
        )}

        {/* Before You Edit */}
        <section>
          <div
            className={`rounded-lg border p-3 ${
              uniqueCallers.length > 0
                ? "border-amber-500/35 bg-amber-500/10"
                : "border-emerald-500/30 bg-emerald-500/10"
            }`}
          >
            <div className="flex items-center gap-1.5 text-xs font-semibold text-zinc-100">
              <AlertTriangle
                className={`h-3.5 w-3.5 ${
                  uniqueCallers.length > 0 ? "text-amber-400" : "text-emerald-400"
                }`}
              />
              <span>Before You Edit</span>
            </div>
            <p className="mt-1.5 text-xs leading-relaxed text-zinc-200">
              {explanation.edit_impact}
            </p>

            {(uniqueCallers.length > 0 || uniqueTargets.length > 0) && (
              <div className="mt-2.5 flex flex-wrap gap-1.5">
                {uniqueCallers.map((caller) => (
                  <button
                    key={`caller:${caller}`}
                    type="button"
                    onClick={() => onSelectNode(caller)}
                    className="rounded border border-amber-500/30 bg-[#111114]/90 px-2 py-0.5 font-mono text-[10px] text-amber-200 hover:border-amber-400"
                    title={`Jump to caller ${caller}`}
                  >
                    ← {splitFilePath(caller).fileName}
                  </button>
                ))}
                {uniqueTargets.map((target) => (
                  <button
                    key={`target:${target}`}
                    type="button"
                    onClick={() => onSelectNode(target)}
                    className="rounded border border-sky-500/30 bg-[#111114]/90 px-2 py-0.5 font-mono text-[10px] text-sky-200 hover:border-sky-400"
                    title={`Jump to dependency ${target}`}
                  >
                    → {splitFilePath(target).fileName}
                  </button>
                ))}
              </div>
            )}
          </div>
        </section>

        {/* What's Inside */}
        <section>
          <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
            What&apos;s Inside ({explanation.symbol_summaries.length})
          </h3>
          {explanation.symbol_summaries.length === 0 ? (
            <p className="text-xs text-zinc-500">No top-level functions or types in this file.</p>
          ) : (
            <div className="space-y-2">
              {explanation.symbol_summaries.map((sym, idx) => {
                const symId = symbolId(selectedId, sym.name, sym.start_line);
                const isFn = sym.kind === "Function";
                const inCallCount = calledByMap.get(symId) ?? 0;
                const outCallCount = callsMap.get(symId) ?? 0;

                return (
                  <div
                    key={`${sym.name}:${sym.start_line}:${idx}`}
                    className="rounded-md border border-zinc-800/80 bg-[#111114] px-3 py-2"
                  >
                    <div className="flex items-center justify-between gap-2">
                      {isFn ? (
                        <button
                          type="button"
                          onClick={() => onJumpToCall(symId)}
                          className="truncate text-left font-mono text-xs font-semibold text-zinc-100 hover:text-violet-300"
                          title="Inspect this function in Calls view"
                        >
                          {sym.name}
                        </button>
                      ) : (
                        <span className="truncate font-mono text-xs font-semibold text-zinc-100">
                          {sym.name}
                        </span>
                      )}
                      <span className="shrink-0 font-mono text-[10px] text-zinc-500">
                        L{sym.start_line}–L{sym.end_line}
                      </span>
                    </div>

                    {isFn && (
                      <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() => onJumpToCall(symId)}
                          className="rounded border border-violet-500/30 bg-violet-500/10 px-1.5 py-0.5 font-mono text-[10px] text-violet-200 hover:border-violet-400"
                          title="Jump to function in Calls view"
                        >
                          called by {inCallCount}
                        </button>
                        <button
                          type="button"
                          onClick={() => onJumpToCall(symId)}
                          className="rounded border border-zinc-700 bg-zinc-900 px-1.5 py-0.5 font-mono text-[10px] text-zinc-300 hover:border-violet-400"
                          title="Jump to function in Calls view"
                        >
                          calls {outCallCount}
                        </button>
                      </div>
                    )}

                    <p className="mt-1.5 text-xs leading-relaxed text-zinc-400">{sym.summary}</p>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {/* 2. Technical Specs (Collapsible Accordion, Collapsed by Default) */}
        <section className="border-t border-zinc-800 pt-3">
          <button
            type="button"
            onClick={() => setSpecsOpen((v) => !v)}
            className="flex w-full items-center justify-between rounded-md border border-zinc-800 bg-[#111114] px-3 py-2 text-left text-xs font-medium text-zinc-300 hover:border-zinc-700 hover:text-zinc-100"
          >
            <div className="flex items-center gap-2">
              {specsOpen ? (
                <ChevronDown className="h-3.5 w-3.5 text-zinc-400" />
              ) : (
                <ChevronRight className="h-3.5 w-3.5 text-zinc-400" />
              )}
              <span>Technical Specs</span>
            </div>
            <span className="font-mono text-[10px] text-zinc-500">
              {fileSymbols.length} AST · {incoming.length} in · {outgoing.length} out
            </span>
          </button>

          {specsOpen && (
            <div className="mt-3 space-y-4 rounded-md border border-zinc-800/80 bg-[#09090b] p-3">
              {fileHash && (
                <div>
                  <h4 className="mb-1 flex items-center gap-1.5 font-mono text-[10px] uppercase tracking-wider text-zinc-500">
                    <Hash className="h-3 w-3" />
                    BLAKE3 Fingerprint
                  </h4>
                  <div className="break-all rounded border border-zinc-800 bg-[#111114] px-2 py-1 font-mono text-[10px] text-zinc-400">
                    {fileHash}
                  </div>
                </div>
              )}

              <div>
                <h4 className="mb-1.5 flex items-center gap-1.5 font-mono text-[10px] uppercase tracking-wider text-zinc-500">
                  <Code2 className="h-3 w-3" />
                  Raw AST Symbols ({fileSymbols.length})
                </h4>
                {fileSymbols.length === 0 ? (
                  <p className="text-xs text-zinc-500">None</p>
                ) : (
                  <div className="space-y-1">
                    {fileSymbols.map((sym, idx) => (
                      <div
                        key={`raw:${sym.name}:${sym.start_line}:${idx}`}
                        className="flex items-center justify-between gap-2 rounded border border-zinc-800 bg-[#111114] px-2 py-1"
                      >
                        <div className="flex min-w-0 items-center gap-2">
                          <span
                            className={`shrink-0 rounded border px-1.5 py-0.5 text-[10px] ${symbolKindClasses(
                              sym.kind
                            )}`}
                          >
                            {sym.kind}
                          </span>
                          <span className="truncate font-mono text-[11px] text-zinc-200">
                            {sym.name}
                          </span>
                        </div>
                        <span className="shrink-0 font-mono text-[10px] text-zinc-500">
                          L{sym.start_line}–L{sym.end_line}
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              <div>
                <h4 className="mb-1.5 flex items-center gap-1.5 font-mono text-[10px] uppercase tracking-wider text-zinc-500">
                  <ArrowUpRight className="h-3 w-3 text-sky-400" />
                  Outgoing Import Specifiers ({outgoing.length})
                </h4>
                {outgoing.length === 0 ? (
                  <p className="text-xs text-zinc-500">None</p>
                ) : (
                  <div className="space-y-1">
                    {outgoing.map((edge, idx) => (
                      <button
                        key={`spec-out:${edge.target_file}:${edge.line}:${idx}`}
                        type="button"
                        onClick={() => onSelectNode(edge.target_file)}
                        className="w-full rounded border border-zinc-800 bg-[#111114] px-2 py-1 text-left hover:border-sky-500/50"
                      >
                        <div className="flex items-center justify-between gap-2 font-mono text-[11px] text-sky-300">
                          <span className="truncate">{edge.target_file}</span>
                          <span className="shrink-0 text-[10px] text-zinc-500">L{edge.line}</span>
                        </div>
                        <div className="truncate font-mono text-[10px] text-zinc-500">
                          {edge.specifier}
                        </div>
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <div>
                <h4 className="mb-1.5 flex items-center gap-1.5 font-mono text-[10px] uppercase tracking-wider text-zinc-500">
                  <ArrowDownLeft className="h-3 w-3 text-emerald-400" />
                  Incoming Specifiers ({incoming.length})
                </h4>
                {incoming.length === 0 ? (
                  <p className="text-xs text-zinc-500">None</p>
                ) : (
                  <div className="space-y-1">
                    {incoming.map((edge, idx) => (
                      <button
                        key={`spec-in:${edge.source_file}:${edge.line}:${idx}`}
                        type="button"
                        onClick={() => onSelectNode(edge.source_file)}
                        className="w-full rounded border border-zinc-800 bg-[#111114] px-2 py-1 text-left hover:border-emerald-500/50"
                      >
                        <div className="flex items-center justify-between gap-2 font-mono text-[11px] text-emerald-300">
                          <span className="truncate">{edge.source_file}</span>
                          <span className="shrink-0 text-[10px] text-zinc-500">L{edge.line}</span>
                        </div>
                        <div className="truncate font-mono text-[10px] text-zinc-500">
                          {edge.specifier}
                        </div>
                      </button>
                    ))}
                  </div>
                )}
              </div>
            </div>
          )}
        </section>
      </div>
    </aside>
  );
}
