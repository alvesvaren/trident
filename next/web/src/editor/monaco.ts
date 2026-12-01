import * as monaco from "monaco-editor";
import EditorWorker from "monaco-editor/esm/vs/editor/editor.worker?worker";

self.MonacoEnvironment = { getWorker: () => new EditorWorker() };

export const LANGUAGE_ID = "trident";

monaco.languages.register({ id: LANGUAGE_ID, extensions: [".trd"] });
monaco.languages.setLanguageConfiguration(LANGUAGE_ID, {
  comments: { lineComment: "%%" },
  brackets: [
    ["{", "}"],
    ["(", ")"],
  ],
  autoClosingPairs: [
    { open: "{", close: "}" },
    { open: "(", close: ")" },
    { open: '"', close: '"' },
  ],
});

// Only comments and strings live here. Keywords come from the language server.
monaco.languages.setMonarchTokensProvider(LANGUAGE_ID, {
  tokenizer: {
    root: [
      [/%%.*$/, "comment"],
      [/"[^"]*"/, "string"],
    ],
  },
});

monaco.editor.defineTheme("trident-dark", {
  base: "vs-dark",
  inherit: true,
  rules: [],
  colors: { "editor.background": "#1a1a1a" },
});
monaco.editor.defineTheme("trident-light", { base: "vs", inherit: true, rules: [], colors: {} });

export { monaco };
