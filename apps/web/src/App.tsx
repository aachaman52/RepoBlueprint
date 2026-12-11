import { DragEvent, useCallback, useEffect, useMemo, useState } from "react";
import {
  Background,
  BackgroundVariant,
  Controls,
  MiniMap,
  ReactFlow,
  ReactFlowProvider,
  useReactFlow,
} from "@xyflow/react";
import { AlertCircle, UploadCloud, X } from "lucide-react";
import { CallNodeCard, FileNodeCard, ModuleNodeCard } from "./components/GraphNodes";
import { InspectorPanel } from "./components/InspectorPanel";
import { AiPromptModal } from "./components/AiPromptModal";
import { ProjectGuideModal } from "./components/ProjectGuideModal";
import { TopBar } from "./components/TopBar";
import {
  analyzeLocalFolder,
  isTauriDesktop,
  pickLocalFolder,
} from "./desktopAdapter";
import {
  CODE_LANGUAGES,
  SearchHit,
  buildFallbackProjectSummary,
  buildFlowGraph,
  inferLanguage,
  searchBundle,
} from "./graphUtils";
import { GraphOutput, Language, ViewMode, validateGraphOutput } from "./types";

const nodeTypes = {
  fileNode: FileNodeCard,
  moduleNode: ModuleNodeCard,
  callNode: CallNodeCard,
};

function ViewerCanvas() {
  const { fitView, setCenter } = useReactFlow();

  const isDesktop = isTauriDesktop();
  const [bundle, setBundle] = useState<GraphOutput | null>(null);
  const [bundleName, setBundleName] = useState<string>("sample-graph.json");
  const [openFolderPath, setOpenFolderPath] = useState<string | null>(null);
  const [isAnalyzing, setIsAnalyzing] = useState<boolean>(false);
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  const [viewMode, setViewMode] = useState<ViewMode>("files");
  const [connectedOnly, setConnectedOnly] = useState<boolean>(true);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [enabledLanguages, setEnabledLanguages] = useState<Set<Language>>(
    () => new Set(CODE_LANGUAGES)
  );
  const [layoutVersion, setLayoutVersion] = useState<number>(0);
  const [isDragging, setIsDragging] = useState<boolean>(false);
  const [projectGuideOpen, setProjectGuideOpen] = useState<boolean>(false);
  const [aiPromptOpen, setAiPromptOpen] = useState<boolean>(false);

  useEffect(() => {
    let active = true;
    fetch("/sample-graph.json")
      .then(async (res) => {
        if (!res.ok) {
          throw new Error(`HTTP ${res.status} loading /sample-graph.json`);
        }
        return res.json();
      })
      .then((json: unknown) => {
        if (!active) return;
        const checked = validateGraphOutput(json);
        if (checked.ok) {
          setBundle(checked.data);
          setBundleName("sample-graph.json");
          setErrorBanner(null);
        } else {
          setErrorBanner(checked.error);
        }
      })
      .catch((err: unknown) => {
        if (!active) return;
        setErrorBanner(
          err instanceof Error ? err.message : "Failed to load sample-graph.json"
        );
      });
    return () => {
      active = false;
    };
  }, []);

  const loadGraphFile = useCallback((file: File) => {
    const reader = new FileReader();
    reader.onload = () => {
      try {
        const text = typeof reader.result === "string" ? reader.result : "";
        const parsed: unknown = JSON.parse(text);
        const checked = validateGraphOutput(parsed);
        if (!checked.ok) {
          setErrorBanner(`${file.name}: ${checked.error}`);
          return;
        }
        setBundle(checked.data);
        setBundleName(file.name);
        setOpenFolderPath(null);
        setSelectedId(null);
        setSearchQuery("");
        setEnabledLanguages(new Set(CODE_LANGUAGES));
        setErrorBanner(null);
        setLayoutVersion((v) => v + 1);
      } catch (err: unknown) {
        setErrorBanner(
          `${file.name}: Invalid JSON (${err instanceof Error ? err.message : "parse failed"})`
        );
      }
    };
    reader.onerror = () => {
      setErrorBanner(`${file.name}: Failed to read file.`);
    };
    reader.readAsText(file);
  }, []);

  const runDesktopAnalysis = useCallback(
    async (folderPath: string) => {
      setIsAnalyzing(true);
      setErrorBanner(null);
      try {
        const output = await analyzeLocalFolder(folderPath, true);
        const folderLabel =
          folderPath.replace(/[/\\]+$/, "").split(/[/\\]/).pop() ?? folderPath;
        setBundle(output);
        setBundleName(folderLabel);
        setOpenFolderPath(folderPath);
        setSelectedId(null);
        setSearchQuery("");
        setEnabledLanguages(new Set(CODE_LANGUAGES));
        setLayoutVersion((v) => v + 1);
        setTimeout(() => fitView({ padding: 0.16, duration: 250 }), 50);
      } catch (err: unknown) {
        setErrorBanner(
          err instanceof Error ? err.message : "Failed to analyze selected folder."
        );
      } finally {
        setIsAnalyzing(false);
      }
    },
    [fitView]
  );

  const handleOpenFolder = useCallback(async () => {
    try {
      const selected = await pickLocalFolder();
      if (selected) {
        await runDesktopAnalysis(selected);
      }
    } catch (err: unknown) {
      setErrorBanner(err instanceof Error ? err.message : "Failed to open folder picker.");
    }
  }, [runDesktopAnalysis]);

  const handleReanalyzeFolder = useCallback(async () => {
    if (!openFolderPath) return;
    await runDesktopAnalysis(openFolderPath);
  }, [openFolderPath, runDesktopAnalysis]);

  const { nodes, edges } = useMemo(() => {
    if (!bundle) {
      return { nodes: [], edges: [] };
    }
    void layoutVersion;
    return buildFlowGraph(bundle, viewMode, enabledLanguages, selectedId, connectedOnly);
  }, [bundle, viewMode, enabledLanguages, selectedId, connectedOnly, layoutVersion]);

  const searchHits = useMemo(() => {
    if (!bundle) return [];
    return searchBundle(bundle, searchQuery, viewMode, enabledLanguages);
  }, [bundle, searchQuery, viewMode, enabledLanguages]);

  const projectSummary = useMemo(() => {
    if (!bundle) return null;
    return bundle.project_summary ?? buildFallbackProjectSummary(bundle);
  }, [bundle]);

  const focusNode = useCallback(
    (nodeId: string) => {
      setSelectedId(nodeId);
      const target = nodes.find((n) => n.id === nodeId);
      if (target) {
        setCenter(target.position.x + 124, target.position.y + 43, {
          zoom: 1.05,
          duration: 300,
        });
      }
    },
    [nodes, setCenter]
  );

  const handlePickSearchHit = useCallback(
    (hit: SearchHit) => {
      setSearchQuery(hit.label);
      focusNode(hit.targetNodeId);
    },
    [focusNode]
  );

  const handleToggleLanguage = useCallback((lang: Language) => {
    setEnabledLanguages((prev) => {
      const next = new Set(prev);
      if (next.has(lang)) {
        next.delete(lang);
      } else {
        next.add(lang);
      }
      return next;
    });
  }, []);

  const handleViewModeChange = useCallback(
    (mode: ViewMode) => {
      setViewMode(mode);
      setSelectedId(null);
      setTimeout(() => fitView({ padding: 0.16, duration: 250 }), 40);
    },
    [fitView]
  );

  const handleToggleConnectedOnly = useCallback(() => {
    setConnectedOnly((prev) => !prev);
    setTimeout(() => fitView({ padding: 0.16, duration: 250 }), 40);
  }, [fitView]);

  const handleResetLayout = useCallback(() => {
    setSelectedId(null);
    setLayoutVersion((v) => v + 1);
    setTimeout(() => fitView({ padding: 0.16, duration: 250 }), 40);
  }, [fitView]);

  const handleJumpToFile = useCallback(
    (filePath: string) => {
      const lang = inferLanguage(filePath);
      if (lang) {
        setEnabledLanguages((prev) => new Set(prev).add(lang));
      }
      setViewMode("files");
      setProjectGuideOpen(false);
      setSelectedId(filePath);
      setTimeout(() => fitView({ padding: 0.2, duration: 250 }), 50);
    },
    [fitView]
  );

  const handleJumpToCall = useCallback(
    (symId: string) => {
      const filePath = symId.split("::")[0];
      const lang = inferLanguage(filePath);
      if (lang) {
        setEnabledLanguages((prev) => new Set(prev).add(lang));
      }
      setViewMode("calls");
      setSelectedId(symId);
      setTimeout(() => fitView({ padding: 0.2, duration: 250 }), 50);
    },
    [fitView]
  );

  const handleDragOver = useCallback((e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setIsDragging(true);
  }, []);

  const handleDragLeave = useCallback((e: DragEvent<HTMLDivElement>) => {
    if (e.currentTarget.contains(e.relatedTarget as globalThis.Node | null)) return;
    setIsDragging(false);
  }, []);

  const handleDrop = useCallback(
    (e: DragEvent<HTMLDivElement>) => {
      e.preventDefault();
      setIsDragging(false);
      const file = e.dataTransfer.files?.[0];
      if (file) {
        loadGraphFile(file);
      }
    },
    [loadGraphFile]
  );

  return (
    <div
      className="relative flex h-screen w-screen flex-col overflow-hidden bg-[#09090b] text-zinc-100"
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
    >
      <TopBar
        bundleName={bundleName}
        bundle={bundle}
        viewMode={viewMode}
        onViewModeChange={handleViewModeChange}
        connectedOnly={connectedOnly}
        onToggleConnectedOnly={handleToggleConnectedOnly}
        enabledLanguages={enabledLanguages}
        onToggleLanguage={handleToggleLanguage}
        searchQuery={searchQuery}
        onSearchQueryChange={setSearchQuery}
        searchHits={searchHits}
        onPickSearchHit={handlePickSearchHit}
        onResetLayout={handleResetLayout}
        onFileSelected={loadGraphFile}
        onOpenProjectGuide={() => setProjectGuideOpen(true)}
        onOpenAiPrompt={() => setAiPromptOpen(true)}
        onJumpToFile={handleJumpToFile}
        isDesktop={isDesktop}
        openFolderPath={openFolderPath}
        isAnalyzing={isAnalyzing}
        onOpenFolder={handleOpenFolder}
        onReanalyzeFolder={handleReanalyzeFolder}
      />

      {errorBanner && (
        <div className="z-20 flex items-center justify-between gap-3 border-b border-rose-500/40 bg-rose-950/60 px-4 py-2 text-xs text-rose-200">
          <div className="flex items-center gap-2 font-mono">
            <AlertCircle className="h-4 w-4 shrink-0 text-rose-400" />
            <span>{errorBanner}</span>
          </div>
          <button
            type="button"
            onClick={() => setErrorBanner(null)}
            className="rounded p-0.5 text-rose-300 hover:bg-rose-900/60"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      <div className="relative flex min-h-0 flex-1">
        <div className="relative h-full flex-1">
          <ReactFlow
            nodes={nodes}
            edges={edges}
            nodeTypes={nodeTypes}
            fitView
            fitViewOptions={{ padding: 0.16 }}
            minZoom={0.15}
            maxZoom={2}
            onNodeClick={(_event, node) => focusNode(node.id)}
            onPaneClick={() => setSelectedId(null)}
            proOptions={{ hideAttribution: true }}
          >
            <Background
              variant={BackgroundVariant.Dots}
              gap={20}
              size={1}
              color="#27272a"
            />
            <Controls showInteractive={false} />
            <MiniMap
              pannable
              zoomable
              nodeColor={(n) => {
                const state = (n.data as { highlightState?: string } | undefined)?.highlightState;
                if (state === "selected") return "#38bdf8";
                if (state === "neighbor") return "#0284c7";
                return "#3f3f46";
              }}
              maskColor="rgba(9, 9, 11, 0.72)"
            />
          </ReactFlow>

          {nodes.length === 0 && (
            <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
              <div className="rounded-lg border border-zinc-800 bg-[#111114]/90 px-4 py-3 text-center text-xs text-zinc-400">
                No nodes match the active filters.
              </div>
            </div>
          )}
        </div>

        {bundle && selectedId && (
          <InspectorPanel
            bundle={bundle}
            viewMode={viewMode}
            selectedId={selectedId}
            onSelectNode={focusNode}
            onInspectFile={handleJumpToFile}
            onJumpToCall={handleJumpToCall}
            onClose={() => setSelectedId(null)}
          />
        )}
      </div>

      {projectGuideOpen && projectSummary && (
        <ProjectGuideModal
          summary={projectSummary}
          onJumpToFile={handleJumpToFile}
          onClose={() => setProjectGuideOpen(false)}
        />
      )}

      <AiPromptModal
        open={aiPromptOpen}
        bundle={bundle}
        onClose={() => setAiPromptOpen(false)}
      />

      {isDragging && (
        <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-xs">
          <div className="flex flex-col items-center gap-2 rounded-xl border-2 border-dashed border-sky-400 bg-[#111114] px-8 py-6 text-center">
            <UploadCloud className="h-8 w-8 text-sky-400" />
            <div className="text-sm font-semibold text-zinc-100">Drop graph.json to inspect</div>
            <div className="font-mono text-xs text-zinc-400">
              100% client-side — nothing leaves your browser
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

export default function App() {
  return (
    <ReactFlowProvider>
      <ViewerCanvas />
    </ReactFlowProvider>
  );
}
