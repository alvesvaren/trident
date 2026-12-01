import type { VimAdapterInstance } from "monaco-vim";
import { useEffect, useRef } from "react";
import { activeDocument, setActiveEditor, useActiveDocument } from "./document";
import "./formatting";
import { monaco } from "./monaco";
import { getAutoFormat, useAutoFormat, useVimMode } from "./settings";

/** Mounts a Monaco editor on the document model for as long as the element exists. */
function useMonacoEditor(theme: "light" | "dark") {
  const container = useRef<HTMLDivElement>(null);
  const statusBar = useRef<HTMLDivElement>(null);
  const editor = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);
  const vim = useRef<VimAdapterInstance | null>(null);

  useEffect(() => {
    if (!container.current) return;
    const instance = monaco.editor.create(container.current, {
      model: activeDocument().model,
      automaticLayout: true,
      minimap: { enabled: false },
      // Leaves room for the document menu in the corner.
      padding: { top: 48 },
      fontFamily: "'Fira Code VF', ui-monospace, monospace",
      fontLigatures: true,
      fontSize: 14,
      scrollBeyondLastLine: false,
      "semanticHighlighting.enabled": true,
      formatOnType: getAutoFormat(),
    });
    editor.current = instance;
    setActiveEditor(instance);
    return () => {
      vim.current?.dispose();
      vim.current = null;
      editor.current = null;
      setActiveEditor(undefined);
      instance.dispose();
    };
  }, []);

  const { model } = useActiveDocument();
  useEffect(() => {
    if (editor.current && editor.current.getModel() !== model) editor.current.setModel(model);
  }, [model]);

  const autoFormat = useAutoFormat();
  useEffect(() => {
    editor.current?.updateOptions({ formatOnType: autoFormat });
  }, [autoFormat]);

  const vimMode = useVimMode();
  useEffect(() => {
    if (!vimMode || !editor.current || !statusBar.current) return;
    let cancelled = false;
    void import("monaco-vim").then(({ initVimMode }) => {
      if (cancelled || !editor.current || !statusBar.current) return;
      vim.current = initVimMode(editor.current, statusBar.current);
    });
    return () => {
      cancelled = true;
      vim.current?.dispose();
      vim.current = null;
    };
  }, [vimMode]);

  useEffect(() => {
    monaco.editor.setTheme(theme === "dark" ? "trident-dark" : "trident-light");
  }, [theme]);

  return { container, statusBar };
}

export function Editor({ theme }: { theme: "light" | "dark" }) {
  const { container, statusBar } = useMonacoEditor(theme);
  return (
    <div className="flex h-full flex-col">
      <div ref={container} className="min-h-0 flex-1" />
      <div
        ref={statusBar}
        role="status"
        aria-label="Vim status"
        className="border-t border-control-border bg-control px-2.5 py-1 font-mono text-xs text-control-text empty:hidden [&_input]:border-none [&_input]:bg-transparent [&_input]:font-mono [&_input]:text-xs [&_input]:text-control-text [&_input]:outline-none [&>span:not(:empty)]:mr-3"
      />
    </div>
  );
}
