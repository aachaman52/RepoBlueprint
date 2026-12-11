import dagre from "dagre";
import { Edge, MarkerType, Node } from "@xyflow/react";
import {
  CallNodeData,
  ContextPromptPack,
  FileExplanation,
  FileNodeData,
  FileRole,
  GraphOutput,
  HighlightState,
  Language,
  ModuleNodeData,
  ProjectSummary,
  SummaryFileItem,
  SymbolNode,
  ViewMode,
} from "./types";

export const CODE_LANGUAGES: Language[] = [
  "Rust",
  "TypeScript",
  "JavaScript",
  "Python",
];

export function symbolId(filePath: string, name: string, startLine: number): string {
  return `${filePath}::${name}#L${startLine}`;
}

export function inferLanguage(path: string): Language | null {
  const ext = path.split(".").pop()?.toLowerCase() ?? "";
  switch (ext) {
    case "rs":
      return "Rust";
    case "py":
      return "Python";
    case "ts":
    case "tsx":
    case "mts":
    case "cts":
      return "TypeScript";
    case "js":
    case "jsx":
    case "mjs":
    case "cjs":
      return "JavaScript";
    default:
      return null;
  }
}

export function splitFilePath(path: string): { fileName: string; directory: string } {
  const idx = path.lastIndexOf("/");
  if (idx === -1) {
    return { fileName: path, directory: "(root)" };
  }
  return {
    fileName: path.slice(idx + 1),
    directory: path.slice(0, idx),
  };
}

export function deriveModuleDirectory(path: string): string {
  const idx = path.lastIndexOf("/");
  return idx === -1 ? "(root)" : path.slice(0, idx);
}

export function buildFallbackExplanation(path: string, bundle: GraphOutput): FileExplanation {
  const lang = inferLanguage(path) ?? "TypeScript";
  const { fileName } = splitFilePath(path);
  const fileSymbols = bundle.symbols
    .filter((s) => s.file_path === path)
    .sort((a, b) => a.start_line - b.start_line || a.name.localeCompare(b.name));
  const outgoing = bundle.edges.filter((e) => e.source_file === path);
  const incoming = bundle.edges.filter((e) => e.target_file === path);

  let role: FileRole = "Core Pipeline";
  const lower = path.toLowerCase();
  if (lower.includes("/tests/") || lower.includes("_test") || lower.includes(".test.")) {
    role = "Test Suite";
  } else if (
    ["main.rs", "main.py", "index.ts", "index.tsx", "app.tsx"].includes(fileName.toLowerCase())
  ) {
    role = "Entry Point";
  } else if (fileName.endsWith(".tsx") || fileName.endsWith(".jsx")) {
    role = "UI Component";
  }

  const callers = Array.from(new Set(incoming.map((e) => splitFilePath(e.source_file).fileName)));
  const targets = Array.from(new Set(outgoing.map((e) => splitFilePath(e.target_file).fileName)));

  return {
    file_path: path,
    role,
    summary: `${fileName} (${lang}) implements part of the codebase with ${fileSymbols.length} top-level symbol(s).`,
    how_it_works: [
      fileSymbols.length > 0
        ? `Defines ${fileSymbols.slice(0, 4).map((s) => s.name).join(", ")}${
            fileSymbols.length > 4 ? ` and ${fileSymbols.length - 4} more` : ""
          }.`
        : "No top-level symbols extracted.",
      targets.length > 0
        ? `Imports code from ${targets.slice(0, 4).join(", ")}.`
        : "Does not import other internal files.",
      callers.length > 0
        ? `Used directly by ${callers.slice(0, 4).join(", ")}.`
        : "Not directly imported by other files.",
    ],
    edit_impact:
      callers.length > 0
        ? `Imported by ${callers.slice(0, 4).join(", ")}. Changing exported names or signatures can affect those callers.`
        : "Safe to edit — no other code files import this file yet.",
    symbol_summaries: fileSymbols.map((s) => ({
      name: s.name,
      kind: s.kind,
      start_line: s.start_line,
      end_line: s.end_line,
      summary: `${s.kind} defined in ${fileName}.`,
    })),
  };
}

export function buildFallbackProjectSummary(bundle: GraphOutput): ProjectSummary {
  const entryPoints: SummaryFileItem[] = [];
  const degrees = new Map<string, number>();

  for (const e of bundle.edges) {
    degrees.set(e.source_file, (degrees.get(e.source_file) ?? 0) + 1);
    degrees.set(e.target_file, (degrees.get(e.target_file) ?? 0) + 1);
  }

  for (const path of bundle.nodes) {
    const exp = bundle.explanations?.[path] ?? buildFallbackExplanation(path, bundle);
    if (exp.role === "Entry Point") {
      entryPoints.push({ file_path: path, role: exp.role, reason: exp.summary });
    }
  }

  const coreFiles: SummaryFileItem[] = bundle.nodes
    .map((p) => ({ path: p, deg: degrees.get(p) ?? 0 }))
    .filter((x) => x.deg > 0)
    .sort((a, b) => b.deg - a.deg || a.path.localeCompare(b.path))
    .slice(0, 6)
    .map((x) => {
      const exp = bundle.explanations?.[x.path] ?? buildFallbackExplanation(x.path, bundle);
      return { file_path: x.path, role: exp.role, reason: exp.summary };
    });

  return {
    overview: `Codebase containing ${bundle.node_count} source code files, ${bundle.symbols.length} top-level symbols, and ${bundle.edge_count} verified internal imports.`,
    entry_points: entryPoints,
    core_files: coreFiles,
  };
}

export interface SearchHit {
  id: string;
  label: string;
  sublabel: string;
  targetNodeId: string;
  kind: "file" | "symbol";
}

export function searchBundle(
  bundle: GraphOutput,
  query: string,
  viewMode: ViewMode,
  enabledLanguages: Set<Language>
): SearchHit[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];

  const hits: SearchHit[] = [];

  if (viewMode !== "calls") {
    for (const path of bundle.nodes) {
      const lang = inferLanguage(path);
      if (!lang || !enabledLanguages.has(lang)) continue;
      if (path.toLowerCase().includes(q)) {
        hits.push({
          id: `file:${path}`,
          label: path,
          sublabel: lang,
          targetNodeId: viewMode === "files" ? path : deriveModuleDirectory(path),
          kind: "file",
        });
      }
    }
  }

  for (const sym of bundle.symbols) {
    const lang = inferLanguage(sym.file_path);
    if (!lang || !enabledLanguages.has(lang)) continue;
    if (viewMode === "calls" && sym.kind !== "Function") continue;
    if (sym.name.toLowerCase().includes(q)) {
      const targetNodeId =
        viewMode === "files"
          ? sym.file_path
          : viewMode === "modules"
            ? deriveModuleDirectory(sym.file_path)
            : symbolId(sym.file_path, sym.name, sym.start_line);
      hits.push({
        id: `sym:${sym.file_path}:${sym.start_line}:${sym.name}`,
        label: sym.name,
        sublabel: `${sym.kind} · ${sym.file_path}:L${sym.start_line}`,
        targetNodeId,
        kind: "symbol",
      });
    }
  }

  return hits.slice(0, 20);
}

const FILE_NODE_WIDTH = 248;
const FILE_NODE_HEIGHT = 86;
const MODULE_NODE_WIDTH = 264;
const MODULE_NODE_HEIGHT = 86;
const CALL_NODE_WIDTH = 248;
const CALL_NODE_HEIGHT = 86;

export function buildFlowGraph(
  bundle: GraphOutput,
  viewMode: ViewMode,
  enabledLanguages: Set<Language>,
  selectedId: string | null,
  connectedOnly = true
): {
  nodes: Array<Node<FileNodeData | ModuleNodeData | CallNodeData>>;
  edges: Edge[];
} {
  const symbolsByFile = new Map<string, SymbolNode[]>();
  for (const sym of bundle.symbols) {
    const list = symbolsByFile.get(sym.file_path) ?? [];
    list.push(sym);
    symbolsByFile.set(sym.file_path, list);
  }

  if (viewMode === "calls") {
    const langFilteredFns = bundle.symbols.filter((sym) => {
      if (sym.kind !== "Function") return false;
      const lang = inferLanguage(sym.file_path);
      return lang !== null && enabledLanguages.has(lang);
    });

    const langFilteredIds = new Set(
      langFilteredFns.map((s) => symbolId(s.file_path, s.name, s.start_line))
    );
    const allCallEdges = (bundle.call_edges ?? []).filter(
      (c) => langFilteredIds.has(c.caller_symbol_id) && langFilteredIds.has(c.callee_symbol_id)
    );

    const connectedIds = new Set<string>();
    for (const c of allCallEdges) {
      connectedIds.add(c.caller_symbol_id);
      connectedIds.add(c.callee_symbol_id);
    }

    const fnSymbols = connectedOnly
      ? langFilteredFns.filter((sym) => {
          const id = symbolId(sym.file_path, sym.name, sym.start_line);
          return connectedIds.has(id) || id === selectedId;
        })
      : langFilteredFns;

    const visibleIds = new Set(
      fnSymbols.map((s) => symbolId(s.file_path, s.name, s.start_line))
    );
    const callEdges = allCallEdges.filter(
      (c) => visibleIds.has(c.caller_symbol_id) && visibleIds.has(c.callee_symbol_id)
    );

    const inCalls = new Map<string, number>();
    const outCalls = new Map<string, number>();
    const neighbors = new Set<string>();

    for (const c of callEdges) {
      outCalls.set(c.caller_symbol_id, (outCalls.get(c.caller_symbol_id) ?? 0) + 1);
      inCalls.set(c.callee_symbol_id, (inCalls.get(c.callee_symbol_id) ?? 0) + 1);
      if (selectedId) {
        if (c.caller_symbol_id === selectedId) neighbors.add(c.callee_symbol_id);
        if (c.callee_symbol_id === selectedId) neighbors.add(c.caller_symbol_id);
      }
    }

    const g = new dagre.graphlib.Graph();
    g.setDefaultEdgeLabel(() => ({}));
    g.setGraph({ rankdir: "LR", nodesep: 28, ranksep: 96, marginx: 24, marginy: 24 });

    for (const sym of fnSymbols) {
      const id = symbolId(sym.file_path, sym.name, sym.start_line);
      g.setNode(id, { width: CALL_NODE_WIDTH, height: CALL_NODE_HEIGHT });
    }
    for (const c of callEdges) {
      g.setEdge(c.caller_symbol_id, c.callee_symbol_id);
    }

    dagre.layout(g);

    const nodes: Array<Node<CallNodeData>> = fnSymbols.map((sym) => {
      const id = symbolId(sym.file_path, sym.name, sym.start_line);
      const pos = g.node(id);
      const { fileName } = splitFilePath(sym.file_path);
      const language = inferLanguage(sym.file_path) ?? "TypeScript";
      let highlightState: HighlightState = "normal";
      if (selectedId && visibleIds.has(selectedId)) {
        if (id === selectedId) highlightState = "selected";
        else if (neighbors.has(id)) highlightState = "neighbor";
        else highlightState = "dimmed";
      }

      return {
        id,
        type: "callNode",
        position: {
          x: (pos?.x ?? 0) - CALL_NODE_WIDTH / 2,
          y: (pos?.y ?? 0) - CALL_NODE_HEIGHT / 2,
        },
        data: {
          kind: "call",
          symbolId: id,
          name: sym.name,
          filePath: sym.file_path,
          fileName,
          language,
          startLine: sym.start_line,
          endLine: sym.end_line,
          inCalls: inCalls.get(id) ?? 0,
          outCalls: outCalls.get(id) ?? 0,
          highlightState,
        },
      };
    });

    const pairMap = new Map<string, { source: string; target: string; count: number }>();
    for (const c of callEdges) {
      const key = `${c.caller_symbol_id}\0${c.callee_symbol_id}`;
      const existing = pairMap.get(key);
      if (existing) {
        existing.count += 1;
      } else {
        pairMap.set(key, {
          source: c.caller_symbol_id,
          target: c.callee_symbol_id,
          count: 1,
        });
      }
    }

    const edges: Edge[] = Array.from(pairMap.values()).map((pair) => {
      const isDirect =
        selectedId !== null && (pair.source === selectedId || pair.target === selectedId);
      const isDimmed = selectedId !== null && visibleIds.has(selectedId) && !isDirect;
      const stroke = isDirect ? "#a78bfa" : "#52525b";

      return {
        id: `call:${pair.source}->${pair.target}`,
        source: pair.source,
        target: pair.target,
        label: pair.count > 1 ? `×${pair.count}` : undefined,
        animated: isDirect,
        markerEnd: {
          type: MarkerType.ArrowClosed,
          color: stroke,
          width: 16,
          height: 16,
        },
        style: {
          stroke,
          strokeWidth: isDirect ? 2 : 1.25,
          opacity: isDimmed ? 0.16 : 0.9,
        },
        labelStyle: {
          fill: isDirect ? "#ddd6fe" : "#a1a1aa",
          fontSize: 10,
          fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
        },
        labelBgStyle: {
          fill: "#111114",
          fillOpacity: 0.9,
        },
      };
    });

    return { nodes, edges };
  }

  if (viewMode === "files") {
    const visibleFiles = bundle.nodes.filter((path) => {
      const lang = inferLanguage(path);
      return lang !== null && enabledLanguages.has(lang);
    });
    const visibleSet = new Set(visibleFiles);
    const visibleEdges = bundle.edges.filter(
      (e) => visibleSet.has(e.source_file) && visibleSet.has(e.target_file)
    );

    const inCounts = new Map<string, number>();
    const outCounts = new Map<string, number>();
    const neighbors = new Set<string>();

    for (const e of visibleEdges) {
      outCounts.set(e.source_file, (outCounts.get(e.source_file) ?? 0) + 1);
      inCounts.set(e.target_file, (inCounts.get(e.target_file) ?? 0) + 1);
      if (selectedId) {
        if (e.source_file === selectedId) neighbors.add(e.target_file);
        if (e.target_file === selectedId) neighbors.add(e.source_file);
      }
    }

    const g = new dagre.graphlib.Graph();
    g.setDefaultEdgeLabel(() => ({}));
    g.setGraph({ rankdir: "LR", nodesep: 36, ranksep: 96, marginx: 24, marginy: 24 });

    for (const path of visibleFiles) {
      g.setNode(path, { width: FILE_NODE_WIDTH, height: FILE_NODE_HEIGHT });
    }
    for (const e of visibleEdges) {
      g.setEdge(e.source_file, e.target_file);
    }

    dagre.layout(g);

    const nodes: Array<Node<FileNodeData>> = visibleFiles.map((path) => {
      const pos = g.node(path);
      const { fileName, directory } = splitFilePath(path);
      const language = inferLanguage(path) ?? "TypeScript";
      let highlightState: HighlightState = "normal";
      if (selectedId && visibleSet.has(selectedId)) {
        if (path === selectedId) highlightState = "selected";
        else if (neighbors.has(path)) highlightState = "neighbor";
        else highlightState = "dimmed";
      }

      return {
        id: path,
        type: "fileNode",
        position: {
          x: (pos?.x ?? 0) - FILE_NODE_WIDTH / 2,
          y: (pos?.y ?? 0) - FILE_NODE_HEIGHT / 2,
        },
        data: {
          kind: "file",
          path,
          fileName,
          directory,
          language,
          symbolCount: symbolsByFile.get(path)?.length ?? 0,
          inDegree: inCounts.get(path) ?? 0,
          outDegree: outCounts.get(path) ?? 0,
          role: bundle.explanations?.[path]?.role,
          highlightState,
        },
      };
    });

    const pairMap = new Map<string, { source: string; target: string; count: number }>();
    for (const e of visibleEdges) {
      const key = `${e.source_file}\0${e.target_file}`;
      const existing = pairMap.get(key);
      if (existing) {
        existing.count += 1;
      } else {
        pairMap.set(key, { source: e.source_file, target: e.target_file, count: 1 });
      }
    }

    const edges: Edge[] = Array.from(pairMap.values()).map((pair) => {
      const isDirect =
        selectedId !== null && (pair.source === selectedId || pair.target === selectedId);
      const isDimmed = selectedId !== null && visibleSet.has(selectedId) && !isDirect;
      const stroke = isDirect ? "#38bdf8" : "#52525b";

      return {
        id: `edge:${pair.source}->${pair.target}`,
        source: pair.source,
        target: pair.target,
        label: pair.count > 1 ? `×${pair.count}` : undefined,
        animated: isDirect,
        markerEnd: {
          type: MarkerType.ArrowClosed,
          color: stroke,
          width: 16,
          height: 16,
        },
        style: {
          stroke,
          strokeWidth: isDirect ? 2 : 1.25,
          opacity: isDimmed ? 0.16 : 0.9,
        },
        labelStyle: {
          fill: isDirect ? "#bae6fd" : "#a1a1aa",
          fontSize: 10,
          fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
        },
        labelBgStyle: {
          fill: "#111114",
          fillOpacity: 0.9,
        },
      };
    });

    return { nodes, edges };
  }

  // Module / Directory Rollup View
  const moduleFiles = new Map<string, string[]>();
  for (const path of bundle.nodes) {
    const lang = inferLanguage(path);
    if (!lang || !enabledLanguages.has(lang)) continue;
    const modPath = deriveModuleDirectory(path);
    const list = moduleFiles.get(modPath) ?? [];
    list.push(path);
    moduleFiles.set(modPath, list);
  }

  const moduleNames = Array.from(moduleFiles.keys()).sort();
  const moduleSet = new Set(moduleNames);

  const pairCounts = new Map<string, { source: string; target: string; count: number }>();
  const modIn = new Map<string, number>();
  const modOut = new Map<string, number>();
  const modNeighbors = new Set<string>();

  for (const e of bundle.edges) {
    const srcLang = inferLanguage(e.source_file);
    const dstLang = inferLanguage(e.target_file);
    if (!srcLang || !dstLang || !enabledLanguages.has(srcLang) || !enabledLanguages.has(dstLang)) {
      continue;
    }
    const srcMod = deriveModuleDirectory(e.source_file);
    const dstMod = deriveModuleDirectory(e.target_file);
    if (srcMod === dstMod || !moduleSet.has(srcMod) || !moduleSet.has(dstMod)) {
      continue;
    }
    const key = `${srcMod}\0${dstMod}`;
    const prev = pairCounts.get(key);
    if (prev) {
      prev.count += 1;
    } else {
      pairCounts.set(key, { source: srcMod, target: dstMod, count: 1 });
    }
    modOut.set(srcMod, (modOut.get(srcMod) ?? 0) + 1);
    modIn.set(dstMod, (modIn.get(dstMod) ?? 0) + 1);
    if (selectedId) {
      if (srcMod === selectedId) modNeighbors.add(dstMod);
      if (dstMod === selectedId) modNeighbors.add(srcMod);
    }
  }

  const g = new dagre.graphlib.Graph();
  g.setDefaultEdgeLabel(() => ({}));
  g.setGraph({ rankdir: "LR", nodesep: 44, ranksep: 112, marginx: 24, marginy: 24 });

  for (const modPath of moduleNames) {
    g.setNode(modPath, { width: MODULE_NODE_WIDTH, height: MODULE_NODE_HEIGHT });
  }
  for (const pair of pairCounts.values()) {
    g.setEdge(pair.source, pair.target);
  }

  dagre.layout(g);

  const nodes: Array<Node<ModuleNodeData>> = moduleNames.map((modPath) => {
    const pos = g.node(modPath);
    const files = moduleFiles.get(modPath) ?? [];
    const symbolCount = files.reduce(
      (acc, f) => acc + (symbolsByFile.get(f)?.length ?? 0),
      0
    );
    const langs = Array.from(
      new Set(files.map(inferLanguage).filter((l): l is Language => l !== null))
    ).sort();

    let highlightState: HighlightState = "normal";
    if (selectedId && moduleSet.has(selectedId)) {
      if (modPath === selectedId) highlightState = "selected";
      else if (modNeighbors.has(modPath)) highlightState = "neighbor";
      else highlightState = "dimmed";
    }

    return {
      id: modPath,
      type: "moduleNode",
      position: {
        x: (pos?.x ?? 0) - MODULE_NODE_WIDTH / 2,
        y: (pos?.y ?? 0) - MODULE_NODE_HEIGHT / 2,
      },
      data: {
        kind: "module",
        modulePath: modPath,
        fileCount: files.length,
        symbolCount,
        inDegree: modIn.get(modPath) ?? 0,
        outDegree: modOut.get(modPath) ?? 0,
        languages: langs,
        highlightState,
      },
    };
  });

  const edges: Edge[] = Array.from(pairCounts.values()).map((pair) => {
    const isDirect =
      selectedId !== null && (pair.source === selectedId || pair.target === selectedId);
    const isDimmed = selectedId !== null && moduleSet.has(selectedId) && !isDirect;
    const stroke = isDirect ? "#34d399" : "#52525b";

    return {
      id: `mod-edge:${pair.source}->${pair.target}`,
      source: pair.source,
      target: pair.target,
      label: `${pair.count} ${pair.count === 1 ? "import" : "imports"}`,
      animated: isDirect,
      markerEnd: {
        type: MarkerType.ArrowClosed,
        color: stroke,
        width: 16,
        height: 16,
      },
      style: {
        stroke,
        strokeWidth: isDirect ? 2 : 1.5,
        opacity: isDimmed ? 0.16 : 0.9,
      },
      labelStyle: {
        fill: isDirect ? "#a7f3d0" : "#a1a1aa",
        fontSize: 10,
        fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
      },
      labelBgStyle: {
        fill: "#111114",
        fillOpacity: 0.92,
      },
    };
  });

  return { nodes, edges };
}

export function buildFallbackPromptPack(bundle: GraphOutput): ContextPromptPack {
  const lines: string[] = [
    "# Codebase Context",
    "",
    "> **Grounding Rule:** Rely strictly on these verified code facts; do not invent files, symbols, or relationships that are not listed below.",
    "",
  ];
  if (bundle.project_summary?.overview) {
    lines.push("## Project Overview", bundle.project_summary.overview, "");
  }
  lines.push("## File Map");
  for (const path of bundle.nodes) {
    const exp = bundle.explanations?.[path];
    if (exp) {
      lines.push(`- \`${path}\` [${exp.role}]: ${exp.summary}`);
    } else {
      lines.push(`- \`${path}\``);
    }
  }
  lines.push("");
  const compact = lines.join("\n");

  const stdLines = [...lines];
  if (bundle.edges.length > 0) {
    stdLines.push("## File Dependencies (Imports)");
    for (const edge of bundle.edges) {
      stdLines.push(`- \`${edge.source_file}\` -> \`${edge.target_file}\``);
    }
    stdLines.push("");
  }
  stdLines.push(
    "---",
    "### My Task",
    "[Describe what you want to build, debug, or refactor here]",
    ""
  );
  const standard = stdLines.join("\n");
  return { compact, standard, full: standard };
}

export function buildFilePrompt(bundle: GraphOutput, filePath: string): string {
  const exp = bundle.explanations?.[filePath];
  const symbols = bundle.symbols.filter((s) => s.file_path === filePath);
  const outgoing = bundle.edges.filter((e) => e.source_file === filePath);
  const incoming = bundle.edges.filter((e) => e.target_file === filePath);
  const calls = bundle.call_edges ?? [];
  const incomingCalls = calls.filter((c) => c.target_file === filePath);

  const lines: string[] = [
    `# File Context: \`${filePath}\``,
    "",
    "> **Grounding Rule:** Rely strictly on these verified code facts; do not invent files, symbols, or relationships.",
    "",
  ];

  if (bundle.project_summary?.overview) {
    lines.push("## Project Overview", bundle.project_summary.overview, "");
  }

  if (exp) {
    lines.push(`## Role: ${exp.role}`, exp.summary, "");
    if (exp.how_it_works.length > 0) {
      lines.push("### How It Works");
      for (const step of exp.how_it_works) {
        lines.push(`- ${step}`);
      }
      lines.push("");
    }
    lines.push("### Before You Edit", exp.edit_impact, "");
  }

  if (symbols.length > 0) {
    lines.push("### Symbols");
    for (const sym of symbols) {
      const sum = exp?.symbol_summaries.find(
        (s) => s.name === sym.name && s.start_line === sym.start_line
      )?.summary;
      lines.push(
        `- \`${sym.name}\` (${sym.kind}, L${sym.start_line}–L${sym.end_line})${sum ? `: ${sum}` : ""}`
      );
    }
    lines.push("");
  }

  if (incoming.length > 0 || incomingCalls.length > 0) {
    lines.push("### Incoming Dependents & Callers");
    for (const edge of incoming) {
      lines.push(`- Imported by \`${edge.source_file}\` (L${edge.line})`);
    }
    for (const call of incomingCalls) {
      lines.push(
        `- Called by \`${call.caller_symbol_id}\` in \`${call.source_file}\` -> \`${call.callee_name}\` (L${call.line})`
      );
    }
    lines.push("");
  }

  if (outgoing.length > 0) {
    lines.push("### Outgoing Dependencies");
    for (const edge of outgoing) {
      lines.push(`- Imports \`${edge.target_file}\` (\`${edge.specifier}\`, L${edge.line})`);
    }
    lines.push("");
  }

  lines.push(
    "---",
    "### My Task",
    `[Describe what you want to change or debug in \`${filePath}\` here]`,
    ""
  );
  return lines.join("\n");
}
