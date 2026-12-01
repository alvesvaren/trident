import { Check, ChevronDown, Download, FolderOpen, Plus, Trash2 } from "lucide-react";
import { useEffect, useRef, useState, type KeyboardEvent, type RefObject } from "react";
import { activeDocument } from "../editor/document";
import { Button } from "../ui/Button";
import { documents, useDocuments } from "./documents";

/** Calls `onDismiss` on a press outside `ref` or on Escape, while `enabled`. */
function useDismiss(ref: RefObject<HTMLElement | null>, enabled: boolean, onDismiss: () => void) {
  useEffect(() => {
    if (!enabled) return;
    const onPointerDown = (event: PointerEvent) => {
      if (event.target instanceof Node && !ref.current?.contains(event.target)) onDismiss();
    };
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") onDismiss();
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [ref, enabled, onDismiss]);
}

/** Saves the active document's text as `<name>.trd` through a temporary blob URL. */
function download(name: string) {
  const url = URL.createObjectURL(new Blob([activeDocument().model.getValue()], { type: "text/plain" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = `${name.replace(/[\\/:*?"<>|]/g, "_")}.trd`;
  link.click();
  URL.revokeObjectURL(url);
}

/** The document's name as an input. Enter or blur saves, Escape cancels, and an empty name is refused. */
function RenameInput({ id, name, onDone }: { id: string; name: string; onDone: () => void }) {
  const settled = useRef(false);
  const finish = (value: string | null) => {
    if (settled.current) return;
    // An empty name is refused and the input stays open.
    if (value !== null && !documents.rename(id, value)) return;
    settled.current = true;
    onDone();
  };
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter") finish(event.currentTarget.value);
    if (event.key === "Escape") {
      event.stopPropagation();
      finish(null);
    }
  };
  return (
    <input
      autoFocus
      aria-label="Document name"
      defaultValue={name}
      onFocus={event => event.currentTarget.select()}
      onKeyDown={onKeyDown}
      onBlur={event => {
        // Leaving with an empty name discards it.
        finish(event.currentTarget.value.trim() === "" ? null : event.currentTarget.value);
      }}
      className="h-8 w-40 rounded border border-accent bg-control px-2 font-mono text-xs text-control-text outline-none"
    />
  );
}

function DeleteConfirmation({ name, onConfirm, onCancel }: { name: string; onConfirm: () => void; onCancel: () => void }) {
  return (
    <div className="flex flex-col gap-2 p-2" role="alertdialog" aria-label="Confirm delete">
      <p className="text-xs text-control-text">Delete “{name}”? This cannot be undone.</p>
      <div className="flex gap-2">
        <Button autoFocus onClick={onConfirm} className="flex-1">
          Delete
        </Button>
        <Button onClick={onCancel} className="flex-1">
          Cancel
        </Button>
      </div>
    </div>
  );
}

const ITEM = "w-full justify-start border-transparent bg-transparent";

/** The corner control of the editor: the current name, and a menu to switch, create, open, download and delete. */
export function DocumentMenu() {
  const { documents: list, activeId } = useDocuments();
  const current = list.find(meta => meta.id === activeId)!;
  const [menuOpen, setMenuOpen] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const [confirmingDelete, setConfirmingDelete] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const fileInput = useRef<HTMLInputElement>(null);

  const closeMenu = () => {
    setMenuOpen(false);
    setConfirmingDelete(false);
  };
  useDismiss(root, menuOpen, () => {
    closeMenu();
    toggle.current?.focus();
  });

  const openFile = async (file: File | undefined) => {
    if (!file) return;
    documents.openFile(file.name, await file.text());
    closeMenu();
  };

  return (
    <div ref={root} className="absolute top-2 left-2 z-10">
      <div className="flex gap-1">
        {renaming ? (
          <RenameInput id={current.id} name={current.name} onDone={() => setRenaming(false)} />
        ) : (
          <Button onClick={() => setRenaming(true)} title="Rename document" aria-label={`Rename ${current.name}`} className="max-w-48">
            <span className="truncate">{current.name}</span>
          </Button>
        )}
        <Button
          ref={toggle}
          variant="icon"
          title="Documents"
          aria-haspopup="true"
          aria-expanded={menuOpen}
          onClick={() => (menuOpen ? closeMenu() : setMenuOpen(true))}
        >
          <ChevronDown size={14} />
        </Button>
      </div>
      {menuOpen && (
        <div className="mt-1 flex w-60 flex-col rounded border border-control-border bg-control shadow-lg">
          <ul className="max-h-64 overflow-y-auto p-1" aria-label="Documents">
            {list.map(meta => (
              <li key={meta.id}>
                <Button
                  className={ITEM}
                  aria-current={meta.id === activeId}
                  onClick={() => {
                    documents.switchTo(meta.id);
                    closeMenu();
                  }}
                >
                  <Check size={14} className={meta.id === activeId ? "" : "invisible"} />
                  <span className="truncate">{meta.name}</span>
                </Button>
              </li>
            ))}
          </ul>
          <div className="flex flex-col border-t border-control-border p-1">
            {confirmingDelete ? (
              <DeleteConfirmation
                name={current.name}
                onCancel={() => setConfirmingDelete(false)}
                onConfirm={() => {
                  documents.remove(current.id);
                  closeMenu();
                }}
              />
            ) : (
              <>
                <Button
                  className={ITEM}
                  onClick={() => {
                    documents.create();
                    closeMenu();
                  }}
                >
                  <Plus size={14} /> New
                </Button>
                <Button className={ITEM} onClick={() => fileInput.current?.click()}>
                  <FolderOpen size={14} /> Open file…
                </Button>
                <Button className={ITEM} onClick={() => download(current.name)}>
                  <Download size={14} /> Download
                </Button>
                <Button className={ITEM} onClick={() => setConfirmingDelete(true)}>
                  <Trash2 size={14} /> Delete
                </Button>
              </>
            )}
          </div>
        </div>
      )}
      <input
        ref={fileInput}
        type="file"
        accept=".trd,.txt"
        hidden
        onChange={event => {
          void openFile(event.currentTarget.files?.[0]);
          event.currentTarget.value = "";
        }}
      />
    </div>
  );
}
