import { BookOpen, Compass, Cpu, X } from "lucide-react";
import { splitFilePath } from "../graphUtils";
import { ProjectSummary } from "../types";

interface ProjectGuideModalProps {
  summary: ProjectSummary;
  onJumpToFile: (filePath: string) => void;
  onClose: () => void;
}

export function ProjectGuideModal({
  summary,
  onJumpToFile,
  onClose,
}: ProjectGuideModalProps) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4">
      <div className="flex max-h-[85vh] w-full max-w-2xl flex-col overflow-hidden rounded-xl border border-zinc-800 bg-[#0d0d10] shadow-2xl">
        <div className="flex items-center justify-between border-b border-zinc-800 px-5 py-3.5">
          <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <BookOpen className="h-4 w-4 text-sky-400" />
            <span>Project Guide</span>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            title="Close Project Guide"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-5 overflow-y-auto p-5">
          <section>
            <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              What This Project Does
            </h3>
            <div className="rounded-lg border border-zinc-800 bg-[#111114] p-3.5 text-sm leading-relaxed text-zinc-100">
              {summary.overview}
            </div>
          </section>

          <section>
            <h3 className="mb-2 flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              <Compass className="h-3.5 w-3.5 text-sky-400" />
              Where Execution Starts (Entry Points)
            </h3>
            {summary.entry_points.length === 0 ? (
              <p className="text-xs text-zinc-500">No entry-point files detected.</p>
            ) : (
              <div className="space-y-2">
                {summary.entry_points.map((item) => (
                  <button
                    key={item.file_path}
                    type="button"
                    onClick={() => onJumpToFile(item.file_path)}
                    className="w-full rounded-lg border border-zinc-800 bg-[#111114] p-3 text-left transition-colors hover:border-sky-500/50"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono text-xs font-semibold text-sky-300">
                        {item.file_path}
                      </span>
                      <span className="rounded border border-sky-500/35 bg-sky-500/10 px-1.5 py-0.5 text-[10px] text-sky-300">
                        {splitFilePath(item.file_path).fileName}
                      </span>
                    </div>
                    <p className="mt-1 text-xs leading-relaxed text-zinc-300">{item.reason}</p>
                  </button>
                ))}
              </div>
            )}
          </section>

          <section>
            <h3 className="mb-2 flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              <Cpu className="h-3.5 w-3.5 text-emerald-400" />
              Key Core Files
            </h3>
            {summary.core_files.length === 0 ? (
              <p className="text-xs text-zinc-500">No connected core files found.</p>
            ) : (
              <div className="space-y-2">
                {summary.core_files.map((item) => (
                  <button
                    key={item.file_path}
                    type="button"
                    onClick={() => onJumpToFile(item.file_path)}
                    className="w-full rounded-lg border border-zinc-800 bg-[#111114] p-3 text-left transition-colors hover:border-emerald-500/50"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono text-xs font-semibold text-emerald-300">
                        {item.file_path}
                      </span>
                      <span className="rounded border border-zinc-700 bg-zinc-800/80 px-1.5 py-0.5 text-[10px] text-zinc-300">
                        {item.role}
                      </span>
                    </div>
                    <p className="mt-1 text-xs leading-relaxed text-zinc-300">{item.reason}</p>
                  </button>
                ))}
              </div>
            )}
          </section>
        </div>
      </div>
    </div>
  );
}
