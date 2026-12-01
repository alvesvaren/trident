import { useEffect, useRef } from "react";
import { model, setActiveEditor } from "./document";
import { monaco } from "./monaco";

/** Mounts a Monaco editor on the document model for as long as the element exists. */
function useMonacoEditor(theme: "light" | "dark") {
  const container = useRef<HTMLDivElement>(null);
  const editor = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);

  useEffect(() => {
    if (!container.current) return;
    const instance = monaco.editor.create(container.current, {
      model,
      automaticLayout: true,
      minimap: { enabled: false },
      fontFamily: "'Fira Code VF', ui-monospace, monospace",
      fontLigatures: true,
      fontSize: 14,
      scrollBeyondLastLine: false,
      "semanticHighlighting.enabled": true,
    });
    editor.current = instance;
    setActiveEditor(instance);
    return () => {
      setActiveEditor(undefined);
      instance.dispose();
    };
  }, []);

  useEffect(() => {
    monaco.editor.setTheme(theme === "dark" ? "trident-dark" : "trident-light");
  }, [theme]);

  return container;
}

export function Editor({ theme }: { theme: "light" | "dark" }) {
  const container = useMonacoEditor(theme);
  return <div ref={container} className="h-full w-full" />;
}
