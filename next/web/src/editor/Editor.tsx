import { useEffect, useRef } from "react";
import { activeDocument, setActiveEditor, useActiveDocument } from "./document";
import "./formatting";
import { monaco } from "./monaco";
import { getAutoFormat, useAutoFormat } from "./settings";

/** Mounts a Monaco editor on the document model for as long as the element exists. */
function useMonacoEditor(theme: "light" | "dark") {
  const container = useRef<HTMLDivElement>(null);
  const editor = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);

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

  useEffect(() => {
    monaco.editor.setTheme(theme === "dark" ? "trident-dark" : "trident-light");
  }, [theme]);

  return container;
}

export function Editor({ theme }: { theme: "light" | "dark" }) {
  const container = useMonacoEditor(theme);
  return <div ref={container} className="h-full w-full" />;
}
