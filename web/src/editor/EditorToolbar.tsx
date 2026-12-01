import { BookOpen } from "lucide-react";
import { openTutorial } from "../documents/documents";
import { Button } from "../ui/Button";
import { formatActiveDocument } from "./formatting";
import { setAutoFormat, setVimMode, useAutoFormat, useVimMode } from "./settings";

/** Format now, or tick Auto to format statements as they are finished and after canvas edits. */
function FormatControl() {
  const autoFormat = useAutoFormat();
  return (
    <div className="inline-flex h-8 items-stretch overflow-hidden rounded border border-control-border font-mono text-xs">
      <Button onClick={() => void formatActiveDocument()} title="Format the document" variant="segment">
        Format
      </Button>
      <label
        className="flex cursor-pointer items-center gap-1.5 border-l border-control-border bg-control px-2.5 text-control-text hover:bg-control-hover"
        title="Format statements as you finish them, and after canvas edits"
      >
        <input type="checkbox" className="accent-accent" checked={autoFormat} onChange={e => setAutoFormat(e.target.checked)} />
        Auto
      </label>
    </div>
  );
}

/** Toggle Vim keybindings in the editor. */
function VimControl() {
  const vimMode = useVimMode();
  return (
    <label
      className="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded border border-control-border bg-control px-2.5 font-mono text-xs text-control-text hover:bg-control-hover"
      title="Use Vim keybindings in the editor"
    >
      <input type="checkbox" className="accent-accent" checked={vimMode} onChange={e => setVimMode(e.target.checked)} />
      Vim
    </label>
  );
}

/** Actions on the text, shown under the editor. */
export function EditorToolbar() {
  return (
    <div className="flex flex-wrap items-center gap-2 border-t border-control-border px-2 py-1.5">
      <FormatControl />
      <VimControl />
      <Button onClick={openTutorial} title="Open interactive tutorial" className="ml-auto">
        <BookOpen size={14} /> Tutorial
      </Button>
    </div>
  );
}
