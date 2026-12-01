import { Canvas } from "./canvas/Canvas";
import { Editor } from "./editor/Editor";
import { SplitPane } from "./ui/SplitPane";
import { setTheme, useTheme } from "./ui/theme";

export function App() {
  const theme = useTheme();
  const toggleTheme = () => setTheme(theme === "dark" ? "light" : "dark");

  return (
    <SplitPane
      start={
        <main className="h-full">
          <Editor theme={theme} />
        </main>
      }
      end={
        <section className="h-full" aria-label="Diagram">
          <Canvas theme={theme} onToggleTheme={toggleTheme} />
        </section>
      }
    />
  );
}
