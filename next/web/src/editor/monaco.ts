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

// Token colours follow the canvas: kinds in the class title blue, symbols in the interface green.
// The names are the semantic token types the language server advertises.
type TokenName = "keyword" | "type" | "modifier" | "operator" | "macro" | "variable" | "string" | "comment";

const tokenRules = (colours: Record<TokenName, string>) =>
  Object.entries(colours).map(([token, foreground]) => ({ token, foreground }));

monaco.editor.defineTheme("trident-dark", {
  base: "vs-dark",
  inherit: true,
  rules: tokenRules({
    keyword: "d8b4fe",
    type: "93c5fd",
    modifier: "fdba74",
    operator: "d4d4d4",
    macro: "67e8f9",
    variable: "86efac",
    string: "fde047",
    comment: "737373",
  }),
  colors: { "editor.background": "#1a1a1a" },
});
monaco.editor.defineTheme("trident-light", {
  base: "vs",
  inherit: true,
  rules: tokenRules({
    keyword: "7e22ce",
    type: "1d4ed8",
    modifier: "c2410c",
    operator: "525252",
    macro: "0e7490",
    variable: "15803d",
    string: "a16207",
    comment: "737373",
  }),
  colors: {},
});

export { monaco };
