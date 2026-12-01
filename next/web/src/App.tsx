import { Canvas } from "./canvas/Canvas";
import { DocumentMenu } from "./documents/DocumentMenu";
import { Editor } from "./editor/Editor";
import { setTheme, useTheme } from "./ui/theme";

export function App() {
  const theme = useTheme();
  const toggleTheme = () => setTheme(theme === "dark" ? "light" : "dark");

  return (
    <div className="flex h-full">
      <main className="relative min-w-0 flex-1 border-r border-control-border">
        <DocumentMenu />
        <Editor theme={theme} />
      </main>
      <section className="min-w-0 flex-1" aria-label="Diagram">
        <Canvas theme={theme} onToggleTheme={toggleTheme} />
      </section>
    </div>
  );
}
