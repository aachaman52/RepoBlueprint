import { useRef, useState } from "react";
import {
  Activity,
  AlertTriangle,
  BookOpen,
  CheckCircle2,
  FolderOpen,
  FolderTree,
  GitFork,
  Loader2,
  RefreshCw,
  RotateCcw,
  Search,
  Sparkles,
  Upload,
} from "lucide-react";
import { CODE_LANGUAGES, SearchHit } from "../graphUtils";
import { GraphOutput, Language, ViewMode } from "../types";

interface TopBarProps {
  bundleName: string;
  bundle: GraphOutput | null;
  viewMode: ViewMode;
  onViewModeChange: (mode: ViewMode) => void;
  connectedOnly: boolean;
  onToggleConnectedOnly: () => void;
  enabledLanguages: Set<Language>;
  onToggleLanguage: (lang: Language) => void;
  searchQuery: string;
  onSearchQueryChange: (q: string) => void;
  searchHits: SearchHit[];
  onPickSearchHit: (hit: SearchHit) => void;
  onResetLayout: () => void;
  onFileSelected: (file: File) => void;
  onOpenProjectGuide: () => void;
  onOpenAiPrompt: () => void;
  onJumpToFile: (filePath: string) => void;
  isDesktop: boolean;
  openFolderPath: string | null;
  isAnalyzing: boolean;
  onOpenFolder: () => void;
  onReanalyzeFolder: () => void;
}

export function TopBar({
  bundleName,
  bundle,
  viewMode,
  onViewModeChange,
  connectedOnly,
  onToggleConnectedOnly,
  enabledLanguages,
  onToggleLanguage,
  searchQuery,
  onSearchQueryChange,
  searchHits,
  onPickSearchHit,
  onResetLayout,
  onFileSelected,
  onOpenProjectGuide,
  onOpenAiPrompt,
  onJumpToFile,
  isDesktop,
  openFolderPath,
  isAnalyzing,
  onOpenFolder,
  onReanalyzeFolder,
}: TopBarProps) {
  const fileInputRef = useRef<HTMLInputElement>(null);
  const [diagOpen, setDiagOpen] = useState(false);
  const [searchFocused, setSearchFocused] = useState(false);

  const diagCount = bundle?.diagnostics.length ?? 0;
  const callEdgeCount = bundle?.call_edges?.length ?? 0;

  return (
    <header className="relative z-20 flex flex-wrap items-center justify-between gap-3 border-b border-zinc-800 bg-[#0d0d10] px-4 py-2.5">
      <div className="flex items-center gap-3">
        <div className="flex items-center gap-2">
          <div className="flex h-7 w-7 items-center justify-center rounded border border-sky-500/40 bg-sky-500/10 text-sky-400">
            <GitFork className="h-4 w-4" />
          </div>
          <div>
            <div className="text-sm font-semibold tracking-tight text-zinc-100">
              RepoBlueprint
            </div>
            <div className="font-mono text-[10px] text-zinc-500">
              {bundleName}
              {bundle
                ? ` · ${bundle.node_count} files · ${bundle.edge_count} imports · ${callEdgeCount} calls · ${bundle.symbols.length} sym`
                : ""}
            </div>
          </div>
        </div>

        <button
          type="button"
          onClick={onOpenProjectGuide}
          className="ml-1 flex items-center gap-1.5 rounded-md border border-sky-500/40 bg-sky-500/15 px-3 py-1.5 text-xs font-medium text-sky-200 transition-colors hover:bg-sky-500/25"
        >
          <BookOpen className="h-3.5 w-3.5" />
          <span>Project Guide</span>
        </button>

        <button
          type="button"
          onClick={onOpenAiPrompt}
          disabled={!bundle}
          className="flex items-center gap-1.5 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-3 py-1.5 text-xs font-medium text-emerald-200 transition-colors hover:bg-emerald-500/25 disabled:cursor-not-allowed disabled:opacity-50"
        >
          <Sparkles className="h-3.5 w-3.5" />
          <span>Copy AI Prompt</span>
        </button>

        <div className="flex rounded-md border border-zinc-800 bg-[#111114] p-0.5 text-xs">
          <button
            type="button"
            onClick={() => onViewModeChange("files")}
            className={`flex items-center gap-1.5 rounded px-2.5 py-1 font-medium transition-colors ${
              viewMode === "files"
                ? "bg-zinc-800 text-zinc-100"
                : "text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <GitFork className="h-3.5 w-3.5" />
            Files
          </button>
          <button
            type="button"
            onClick={() => onViewModeChange("modules")}
            className={`flex items-center gap-1.5 rounded px-2.5 py-1 font-medium transition-colors ${
              viewMode === "modules"
                ? "bg-zinc-800 text-zinc-100"
                : "text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <FolderTree className="h-3.5 w-3.5" />
            Modules
          </button>
          <button
            type="button"
            onClick={() => onViewModeChange("calls")}
            className={`flex items-center gap-1.5 rounded px-2.5 py-1 font-medium transition-colors ${
              viewMode === "calls"
                ? "bg-violet-500/25 text-violet-200"
                : "text-zinc-400 hover:text-zinc-200"
            }`}
          >
            <Activity className="h-3.5 w-3.5" />
            Calls
          </button>
        </div>

        {viewMode === "calls" && (
          <button
            type="button"
            onClick={onToggleConnectedOnly}
            className={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition-colors ${
              connectedOnly
                ? "border-violet-500/50 bg-violet-500/15 text-violet-200"
                : "border-zinc-800 bg-[#111114] text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
            }`}
            title="Hide isolated functions with zero incoming or outgoing calls"
          >
            Connected Only
          </button>
        )}
      </div>

      <div className="flex flex-wrap items-center gap-2">
        {/* Search */}
        <div className="relative">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
          <input
            id="repo-search"
            name="repo-search"
            type="text"
            value={searchQuery}
            onChange={(e) => onSearchQueryChange(e.target.value)}
            onFocus={() => setSearchFocused(true)}
            onBlur={() => setTimeout(() => setSearchFocused(false), 150)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && searchHits.length > 0) {
                onPickSearchHit(searchHits[0]);
              }
            }}
            placeholder={
              viewMode === "calls" ? "Search functions..." : "Search files or symbols..."
            }
            className="w-56 rounded-md border border-zinc-800 bg-[#111114] py-1.5 pl-8 pr-3 font-mono text-xs text-zinc-100 placeholder:text-zinc-500 focus:border-sky-500 focus:outline-none"
          />

          {searchFocused && searchQuery.trim().length > 0 && (
            <div className="absolute left-0 top-full mt-1.5 max-h-72 w-80 overflow-y-auto rounded-md border border-zinc-800 bg-[#111114] p-1 shadow-xl">
              {searchHits.length === 0 ? (
                <div className="px-2.5 py-2 text-xs text-zinc-500">
                  No matching code files or symbols.
                </div>
              ) : (
                searchHits.map((hit) => (
                  <button
                    key={hit.id}
                    type="button"
                    onMouseDown={(e) => {
                      e.preventDefault();
                      onPickSearchHit(hit);
                    }}
                    className="flex w-full flex-col rounded px-2.5 py-1.5 text-left hover:bg-zinc-800/80"
                  >
                    <span className="truncate font-mono text-xs text-zinc-100">
                      {hit.label}
                    </span>
                    <span className="truncate font-mono text-[10px] text-zinc-500">
                      {hit.sublabel}
                    </span>
                  </button>
                ))
              )}
            </div>
          )}
        </div>

        {/* Code Language Filters */}
        <div className="flex items-center gap-1 rounded-md border border-zinc-800 bg-[#111114] px-1.5 py-1">
          {CODE_LANGUAGES.map((lang) => {
            const active = enabledLanguages.has(lang);
            return (
              <button
                key={lang}
                type="button"
                onClick={() => onToggleLanguage(lang)}
                className={`rounded px-2 py-0.5 text-[11px] font-medium transition-colors ${
                  active
                    ? "bg-zinc-800 text-zinc-100"
                    : "text-zinc-500 hover:text-zinc-300"
                }`}
              >
                {lang}
              </button>
            );
          })}
        </div>

        {/* Diagnostics Popover */}
        <div className="relative">
          <button
            type="button"
            onClick={() => setDiagOpen((v) => !v)}
            className={`flex items-center gap-1.5 rounded-md border px-2.5 py-1.5 text-xs font-medium transition-colors ${
              diagCount > 0
                ? "border-amber-500/40 bg-amber-500/10 text-amber-300 hover:bg-amber-500/20"
                : "border-zinc-800 bg-[#111114] text-zinc-300 hover:border-zinc-700"
            }`}
          >
            {diagCount > 0 ? (
              <AlertTriangle className="h-3.5 w-3.5" />
            ) : (
              <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
            )}
            <span>Diagnostics ({diagCount})</span>
          </button>

          {diagOpen && (
            <div className="absolute right-0 top-full mt-1.5 max-h-80 w-96 overflow-y-auto rounded-md border border-zinc-800 bg-[#111114] p-3 shadow-2xl">
              <div className="mb-2 flex items-center justify-between border-b border-zinc-800 pb-2 text-xs font-semibold text-zinc-200">
                <span>Analysis Diagnostics ({diagCount})</span>
                <button
                  type="button"
                  onClick={() => setDiagOpen(false)}
                  className="text-[11px] text-zinc-400 hover:text-zinc-100"
                >
                  Close
                </button>
              </div>
              {diagCount === 0 ? (
                <p className="text-xs text-zinc-400">
                  Zero scan, parse, or import-resolution diagnostics reported.
                </p>
              ) : (
                <div className="space-y-2">
                  {bundle?.diagnostics.map((d, idx) => {
                    const filePath = d.file_path;
                    const clickable = Boolean(filePath);
                    return (
                      <div
                        key={`${d.stage}:${filePath ?? ""}:${idx}`}
                        onClick={
                          filePath
                            ? () => {
                                onJumpToFile(filePath);
                                setDiagOpen(false);
                              }
                            : undefined
                        }
                        className={`rounded border border-zinc-800 bg-[#09090b] p-2 text-xs ${
                          clickable
                            ? "cursor-pointer transition hover:border-zinc-600 hover:bg-zinc-900"
                            : ""
                        }`}
                      >
                        <div className="flex items-center justify-between font-mono text-[10px]">
                          <span
                            className={
                              d.severity === "Error" ? "text-rose-400" : "text-amber-400"
                            }
                          >
                            {d.severity} · {d.stage}
                          </span>
                          <span className="text-zinc-500">
                            {filePath ?? "repository"}
                            {d.line ? `:L${d.line}` : ""}
                          </span>
                        </div>
                        <p className="mt-1 text-zinc-300">{d.message}</p>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}
        </div>

        {/* Reset Layout */}
        <button
          type="button"
          onClick={onResetLayout}
          className="flex items-center gap-1.5 rounded-md border border-zinc-800 bg-[#111114] px-2.5 py-1.5 text-xs font-medium text-zinc-300 hover:border-zinc-700 hover:text-zinc-100"
          title="Recompute dagre layout and fit view"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          Reset Layout
        </button>

        {/* Tauri Desktop Folder Controls */}
        {isDesktop && (
          <>
            <button
              type="button"
              disabled={isAnalyzing}
              onClick={onOpenFolder}
              className="flex items-center gap-1.5 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-1.5 text-xs font-medium text-emerald-200 hover:bg-emerald-500/25 disabled:opacity-50"
            >
              {isAnalyzing ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <FolderOpen className="h-3.5 w-3.5" />
              )}
              <span>Open Folder...</span>
            </button>

            {openFolderPath && (
              <button
                type="button"
                disabled={isAnalyzing}
                onClick={onReanalyzeFolder}
                className="flex items-center gap-1.5 rounded-md border border-zinc-700 bg-[#111114] px-2.5 py-1.5 text-xs font-medium text-zinc-200 hover:border-emerald-500/50 disabled:opacity-50"
                title={`Re-analyze ${openFolderPath}`}
              >
                <RefreshCw className={`h-3.5 w-3.5 ${isAnalyzing ? "animate-spin" : ""}`} />
                <span>Re-analyze</span>
              </button>
            )}
          </>
        )}

        {/* Load local graph.json */}
        <input
          ref={fileInputRef}
          type="file"
          accept=".json,application/json"
          className="hidden"
          onChange={(e) => {
            const file = e.target.files?.[0];
            if (file) {
              onFileSelected(file);
              e.target.value = "";
            }
          }}
        />
        <button
          type="button"
          onClick={() => fileInputRef.current?.click()}
          className="flex items-center gap-1.5 rounded-md border border-sky-500/40 bg-sky-500/10 px-2.5 py-1.5 text-xs font-medium text-sky-300 hover:bg-sky-500/20"
        >
          <Upload className="h-3.5 w-3.5" />
          Load graph.json
        </button>
      </div>
    </header>
  );
}
