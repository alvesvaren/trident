import { Button } from "../ui/Button";
import { formatActiveDocument } from "./formatting";
import { setAutoFormat, useAutoFormat } from "./settings";

/** Actions on the text, shown under the editor. */
export function EditorToolbar() {
  const autoFormat = useAutoFormat();
  return (
    <div className="flex items-center gap-2 border-t border-control-border px-2 py-1.5">
      <Button onClick={() => void formatActiveDocument()} title="Format the document">
        Format
      </Button>
      <Button
        pressed={autoFormat}
        aria-pressed={autoFormat}
        onClick={() => setAutoFormat(!autoFormat)}
        title="Format statements as you finish them, and after canvas edits"
      >
        Auto-format
      </Button>
    </div>
  );
}
