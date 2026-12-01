import { Canvas } from "./canvas/Canvas";
import { DocumentMenu } from "./documents/DocumentMenu";
import { Editor } from "./editor/Editor";
import { EditorToolbar } from "./editor/EditorToolbar";
import { SplitPane } from "./ui/SplitPane";
import { setTheme, useTheme } from "./ui/theme";

export function App() {
  const theme = useTheme();
  const toggleTheme = () => setTheme(theme === "dark" ? "light" : "dark");

  return (
    <SplitPane
      start={
        <main className="relative flex h-full flex-col">
          <DocumentMenu />
          <div className="min-h-0 flex-1">
            <Editor theme={theme} />
          </div>
          <EditorToolbar />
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
