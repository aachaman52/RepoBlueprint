import { useEffect, useState } from "react";
import { Check, Copy, Sparkles, X } from "lucide-react";
import { buildFallbackPromptPack } from "../graphUtils";
import { ContextPromptPack, GraphOutput } from "../types";

type PromptTier = keyof ContextPromptPack;

interface AiPromptModalProps {
  open: boolean;
  bundle: GraphOutput | null;
  onClose: () => void;
}

const TIER_META: { id: PromptTier; label: string; hint: string }[] = [
  { id: "compact", label: "Compact", hint: "~1k–3k tokens · Overview + File Map" },
  {
    id: "standard",
    label: "Standard (Recommended)",
    hint: "~4k–12k tokens · Imports, Calls & Blast Radius",
  },
  { id: "full", label: "Full", hint: "Complete · All Symbol Summaries & Line Refs" },
];

export function AiPromptModal({ open, bundle, onClose }: AiPromptModalProps) {
  const [tier, setTier] = useState<PromptTier>("standard");
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    setCopied(false);
  }, [tier, open]);

  if (!open || !bundle) return null;

  const pack = bundle.prompt_pack ?? buildFallbackPromptPack(bundle);
  const promptText = pack[tier];
  const charCount = promptText.length;
  const estTokens = Math.max(1, Math.round(charCount / 4));

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(promptText);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard API may be unavailable in restricted contexts.
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="flex max-h-[86vh] w-full max-w-3xl flex-col rounded-xl border border-zinc-800 bg-[#111114] shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between border-b border-zinc-800 px-5 py-3.5">
          <div className="flex items-center gap-2">
            <Sparkles className="h-4 w-4 text-emerald-400" />
            <h2 className="text-sm font-semibold text-zinc-100">
              Whole-Codebase AI Context Prompt
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            aria-label="Close AI Prompt modal"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800/80 bg-[#09090b] px-5 py-2.5">
          <div className="flex flex-wrap items-center gap-1.5">
            {TIER_META.map((t) => (
              <button
                key={t.id}
                type="button"
                onClick={() => setTier(t.id)}
                title={t.hint}
                className={`rounded-md px-2.5 py-1 text-xs font-medium transition ${
                  tier === t.id
                    ? "bg-emerald-500/20 text-emerald-300 ring-1 ring-emerald-500/40"
                    : "bg-zinc-900 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
                }`}
              >
                {t.label}
              </button>
            ))}
          </div>

          <div className="flex items-center gap-3">
            <span className="font-mono text-[11px] text-zinc-400">
              {charCount.toLocaleString()} chars · ~{estTokens.toLocaleString()} tokens
            </span>
            <button
              type="button"
              onClick={handleCopy}
              className="flex items-center gap-1.5 rounded-md bg-emerald-600 px-3 py-1.5 text-xs font-medium text-white transition hover:bg-emerald-500"
            >
              {copied ? (
                <>
                  <Check className="h-3.5 w-3.5" />
                  <span>Copied!</span>
                </>
              ) : (
                <>
                  <Copy className="h-3.5 w-3.5" />
                  <span>Copy Prompt</span>
                </>
              )}
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto p-4">
          <pre className="whitespace-pre-wrap break-words rounded-lg border border-zinc-800 bg-[#09090b] p-3.5 font-mono text-[11px] leading-relaxed text-zinc-300">
            {promptText}
          </pre>
        </div>
      </div>
    </div>
  );
}
