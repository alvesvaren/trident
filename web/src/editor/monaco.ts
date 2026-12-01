import * as monaco from "monaco-editor";
import EditorWorker from "monaco-editor/esm/vs/editor/editor.worker?worker";

self.MonacoEnvironment = { getWorker: () => new EditorWorker() };

export const LANGUAGE_ID = "trident";

monaco.languages.register({ id: LANGUAGE_ID, extensions: [".trd"] });
monaco.languages.setLanguageConfiguration(LANGUAGE_ID, {
  comments: { lineComment: "%%" },
  // Only braces pair up: the `)` of the `--)` arrow must not look like an unmatched bracket.
  brackets: [["{", "}"]],
  autoClosingPairs: [
    { open: "{", close: "}" },
    { open: "(", close: ")" },
    { open: '"', close: '"' },
  ],
});

// Only comments, strings and numbers live here. Keywords come from the language server.
monaco.languages.setMonarchTokensProvider(LANGUAGE_ID, {
  tokenizer: {
    root: [
      [/%%.*$/, "comment"],
      [/"[^"]*"/, "string"],
      [/-?\d+/, "number"],
    ],
  },
});

// A VS Code-like palette: every keyword in one purple, names in light blue. `TokenName` lists the
// semantic token types the language server advertises, plus `number` from the tokenizer above.
type TokenName = "keyword" | "type" | "modifier" | "operator" | "macro" | "variable" | "string" | "comment" | "number";

const tokenRules = (colours: Record<TokenName, string>) =>
  Object.entries(colours).map(([token, foreground]) => ({ token, foreground }));

monaco.editor.defineTheme("trident-dark", {
  base: "vs-dark",
  inherit: true,
  rules: tokenRules({
    keyword: "C586C0",
    type: "C586C0",
    modifier: "C586C0",
    macro: "C586C0",
    operator: "D4D4D4",
    variable: "9CDCFE",
    string: "CE9178",
    number: "B5CEA8",
    comment: "777777",
  }),
  colors: {},
});
monaco.editor.defineTheme("trident-light", {
  base: "vs",
  inherit: true,
  rules: tokenRules({
    keyword: "AF00DB",
    type: "AF00DB",
    modifier: "AF00DB",
    macro: "AF00DB",
    operator: "000000",
    variable: "001080",
    string: "A31515",
    number: "098658",
    comment: "6A9955",
  }),
  colors: {},
});

export { monaco };
