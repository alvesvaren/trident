import { Canvas } from "./canvas/Canvas";
import { Editor } from "./editor/Editor";
import { EditorToolbar } from "./editor/EditorToolbar";
import { setTheme, useTheme } from "./ui/theme";

export function App() {
  const theme = useTheme();
  const toggleTheme = () => setTheme(theme === "dark" ? "light" : "dark");

  return (
    <div className="flex h-full">
      <main className="flex min-w-0 flex-1 flex-col border-r border-control-border">
        <div className="min-h-0 flex-1">
          <Editor theme={theme} />
        </div>
        <EditorToolbar />
      </main>
      <section className="min-w-0 flex-1" aria-label="Diagram">
        <Canvas theme={theme} onToggleTheme={toggleTheme} />
      </section>
    </div>
  );
}
