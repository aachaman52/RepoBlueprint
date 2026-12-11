import { Handle, NodeProps, Position } from "@xyflow/react";
import { Activity, FolderGit2 } from "lucide-react";
import { CallNodeData, FileNodeData, HighlightState, Language, ModuleNodeData } from "../types";

export function languageBadgeClasses(lang: Language): string {
  switch (lang) {
    case "Rust":
      return "border-amber-500/40 bg-amber-500/10 text-amber-300";
    case "TypeScript":
      return "border-sky-500/40 bg-sky-500/10 text-sky-300";
    case "JavaScript":
      return "border-yellow-500/40 bg-yellow-500/10 text-yellow-300";
    case "Python":
      return "border-emerald-500/40 bg-emerald-500/10 text-emerald-300";
  }
}

function cardBorderClasses(state: HighlightState, accent: "sky" | "emerald" | "violet"): string {
  if (state === "selected") {
    if (accent === "sky") {
      return "border-sky-400 ring-2 ring-sky-400/25 shadow-lg shadow-sky-950/50";
    }
    if (accent === "emerald") {
      return "border-emerald-400 ring-2 ring-emerald-400/25 shadow-lg shadow-emerald-950/50";
    }
    return "border-violet-400 ring-2 ring-violet-400/25 shadow-lg shadow-violet-950/50";
  }
  if (state === "neighbor") {
    if (accent === "sky") return "border-sky-500/50 bg-[#14151a]";
    if (accent === "emerald") return "border-emerald-500/50 bg-[#14151a]";
    return "border-violet-500/50 bg-[#14151a]";
  }
  if (state === "dimmed") {
    return "border-zinc-800/70 opacity-25";
  }
  return "border-zinc-800 hover:border-zinc-600";
}

export function FileNodeCard({ data }: NodeProps) {
  const nodeData = data as FileNodeData;

  return (
    <div
      className={`w-[248px] rounded-lg border bg-[#111114] px-3 py-2.5 text-left transition-all ${cardBorderClasses(
        nodeData.highlightState,
        "sky"
      )}`}
    >
      <Handle
        type="target"
        position={Position.Left}
        className="!h-2 !w-2 !border-zinc-700 !bg-zinc-500"
      />

      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="truncate font-mono text-xs font-semibold text-zinc-100">
            {nodeData.fileName}
          </div>
          <div className="truncate font-mono text-[10px] text-zinc-500">
            {nodeData.directory}
          </div>
        </div>
        <span
          className={`shrink-0 rounded border px-1.5 py-0.5 text-[10px] font-medium ${languageBadgeClasses(
            nodeData.language
          )}`}
        >
          {nodeData.language}
        </span>
      </div>

      <div className="mt-2.5 flex items-center justify-between border-t border-zinc-800/80 pt-1.5 font-mono text-[10px] text-zinc-400">
        <span>{nodeData.symbolCount} sym</span>
        <div className="flex items-center gap-2">
          <span title="Incoming imports">in {nodeData.inDegree}</span>
          <span title="Outgoing imports">out {nodeData.outDegree}</span>
        </div>
      </div>

      <Handle
        type="source"
        position={Position.Right}
        className="!h-2 !w-2 !border-zinc-700 !bg-zinc-500"
      />
    </div>
  );
}

export function ModuleNodeCard({ data }: NodeProps) {
  const nodeData = data as ModuleNodeData;

  return (
    <div
      className={`w-[264px] rounded-lg border bg-[#111114] px-3 py-2.5 text-left transition-all ${cardBorderClasses(
        nodeData.highlightState,
        "emerald"
      )}`}
    >
      <Handle
        type="target"
        position={Position.Left}
        className="!h-2 !w-2 !border-zinc-700 !bg-zinc-500"
      />

      <div className="flex items-start justify-between gap-2">
        <div className="flex min-w-0 items-center gap-1.5">
          <FolderGit2 className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
          <span className="truncate font-mono text-xs font-semibold text-zinc-100">
            {nodeData.modulePath}
          </span>
        </div>
        <span className="shrink-0 rounded border border-zinc-700 bg-zinc-900 px-1.5 py-0.5 font-mono text-[10px] text-zinc-300">
          {nodeData.fileCount}f
        </span>
      </div>

      <div className="mt-2.5 flex items-center justify-between border-t border-zinc-800/80 pt-1.5 font-mono text-[10px] text-zinc-400">
        <span>{nodeData.symbolCount} sym</span>
        <div className="flex items-center gap-2">
          <span>in {nodeData.inDegree}</span>
          <span>out {nodeData.outDegree}</span>
        </div>
      </div>

      <Handle
        type="source"
        position={Position.Right}
        className="!h-2 !w-2 !border-zinc-700 !bg-zinc-500"
      />
    </div>
  );
}

export function CallNodeCard({ data }: NodeProps) {
  const nodeData = data as CallNodeData;

  return (
    <div
      className={`w-[248px] rounded-lg border bg-[#111114] px-3 py-2.5 text-left transition-all ${cardBorderClasses(
        nodeData.highlightState,
        "violet"
      )}`}
    >
      <Handle
        type="target"
        position={Position.Left}
        className="!h-2 !w-2 !border-zinc-700 !bg-zinc-500"
      />

      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex items-center gap-1.5">
            <Activity className="h-3 w-3 shrink-0 text-violet-400" />
            <span className="truncate font-mono text-xs font-semibold text-zinc-100">
              {nodeData.name}
            </span>
          </div>
          <div className="mt-0.5 truncate font-mono text-[10px] text-zinc-500">
            {nodeData.fileName}:L{nodeData.startLine}
          </div>
        </div>
        <span
          className={`shrink-0 rounded border px-1.5 py-0.5 text-[10px] font-medium ${languageBadgeClasses(
            nodeData.language
          )}`}
        >
          {nodeData.language}
        </span>
      </div>

      <div className="mt-2.5 flex items-center justify-between border-t border-zinc-800/80 pt-1.5 font-mono text-[10px] text-zinc-400">
        <span title="Functions calling this function">called by {nodeData.inCalls}</span>
        <span title="Functions called by this function">calls {nodeData.outCalls}</span>
      </div>

      <Handle
        type="source"
        position={Position.Right}
        className="!h-2 !w-2 !border-zinc-700 !bg-zinc-500"
      />
    </div>
  );
}
