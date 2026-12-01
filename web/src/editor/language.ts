import type {
  CodeAction,
  CompletionItem,
  DocumentSymbol,
  FoldingRange,
  Hover,
  Location,
  MarkupContent,
  Range,
  WorkspaceEdit,
} from "vscode-languageserver-protocol";
import { lsp } from "../lsp/client";
import { toLspPosition, toLspRange, toMonacoRange, toMonacoWorkspaceEdit } from "./document";
import { LANGUAGE_ID, monaco } from "./monaco";

/** Registers Monaco's language providers. Each one forwards to the language server. */

type Model = monaco.editor.ITextModel;

const textDocument = (model: Model) => ({ uri: model.uri.toString() });

const atPosition = (model: Model, position: monaco.IPosition) => ({
  textDocument: textDocument(model),
  position: toLspPosition(position),
});

const markdown = (content: MarkupContent) => ({ value: content.value });

const { CompletionItemKind } = monaco.languages;

/** Keyed by the LSP `CompletionItemKind` number. */
const COMPLETION_KIND: Record<number, monaco.languages.CompletionItemKind> = {
  7: CompletionItemKind.Class,
  10: CompletionItemKind.Property,
  14: CompletionItemKind.Keyword,
  15: CompletionItemKind.Snippet,
  20: CompletionItemKind.EnumMember,
  24: CompletionItemKind.Operator,
};

function toCompletion(item: CompletionItem, fallback: monaco.IRange): monaco.languages.CompletionItem {
  const edit = item.textEdit && "range" in item.textEdit ? item.textEdit : undefined;
  const documentation = item.documentation;
  return {
    label: item.label,
    kind: COMPLETION_KIND[item.kind ?? 0] ?? CompletionItemKind.Text,
    detail: item.detail,
    documentation: typeof documentation === "object" ? markdown(documentation) : documentation,
    insertText: edit?.newText ?? item.label,
    // 2 is `InsertTextFormat.Snippet`.
    insertTextRules: item.insertTextFormat === 2 ? monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet : undefined,
    range: edit ? toMonacoRange(edit.range) : fallback,
    sortText: item.sortText,
  };
}

const toLocation = (location: Location): monaco.languages.Location => ({
  uri: monaco.Uri.parse(location.uri),
  range: toMonacoRange(location.range),
});

/** LSP symbol kinds count from 1 and Monaco's from 0. */
function toSymbol(symbol: DocumentSymbol): monaco.languages.DocumentSymbol {
  return {
    name: symbol.name,
    detail: symbol.detail ?? "",
    kind: symbol.kind - 1,
    tags: [],
    range: toMonacoRange(symbol.range),
    selectionRange: toMonacoRange(symbol.selectionRange),
    children: symbol.children?.map(toSymbol),
  };
}

const NOT_A_NAME = "Put the cursor on a node or group name to rename it.";

monaco.languages.registerHoverProvider(LANGUAGE_ID, {
  async provideHover(model, position) {
    const hover = await lsp.request<Hover | null>("textDocument/hover", atPosition(model, position));
    if (!hover || typeof hover.contents !== "object" || !("kind" in hover.contents)) return null;
    return { range: hover.range && toMonacoRange(hover.range), contents: [markdown(hover.contents)] };
  },
});

monaco.languages.registerCompletionItemProvider(LANGUAGE_ID, {
  triggerCharacters: ["@", ":"],
  async provideCompletionItems(model, position) {
    const items = await lsp.request<CompletionItem[]>("textDocument/completion", atPosition(model, position));
    const word = model.getWordUntilPosition(position);
    const fallback = new monaco.Range(position.lineNumber, word.startColumn, position.lineNumber, word.endColumn);
    return { suggestions: items.map(item => toCompletion(item, fallback)) };
  },
});

monaco.languages.registerDefinitionProvider(LANGUAGE_ID, {
  async provideDefinition(model, position) {
    const location = await lsp.request<Location | null>("textDocument/definition", atPosition(model, position));
    return location && toLocation(location);
  },
});

monaco.languages.registerReferenceProvider(LANGUAGE_ID, {
  async provideReferences(model, position, context) {
    const locations = await lsp.request<Location[]>("textDocument/references", {
      ...atPosition(model, position),
      context: { includeDeclaration: context.includeDeclaration },
    });
    return locations.map(toLocation);
  },
});

monaco.languages.registerRenameProvider(LANGUAGE_ID, {
  async resolveRenameLocation(model, position) {
    const prepared = await lsp.request<{ range: Range; placeholder: string } | null>(
      "textDocument/prepareRename",
      atPosition(model, position),
    );
    if (!prepared) return { range: new monaco.Range(1, 1, 1, 1), text: "", rejectReason: NOT_A_NAME };
    return { range: toMonacoRange(prepared.range), text: prepared.placeholder };
  },
  async provideRenameEdits(model, position, newName) {
    try {
      const edit = await lsp.request<WorkspaceEdit>("textDocument/rename", { ...atPosition(model, position), newName });
      return toMonacoWorkspaceEdit(edit);
    } catch (error) {
      return { edits: [], rejectReason: error instanceof Error ? error.message : String(error) };
    }
  },
});

monaco.languages.registerDocumentSymbolProvider(LANGUAGE_ID, {
  async provideDocumentSymbols(model) {
    const symbols = await lsp.request<DocumentSymbol[]>("textDocument/documentSymbol", { textDocument: textDocument(model) });
    return symbols.map(toSymbol);
  },
});

monaco.languages.registerFoldingRangeProvider(LANGUAGE_ID, {
  async provideFoldingRanges(model) {
    const ranges = await lsp.request<FoldingRange[]>("textDocument/foldingRange", { textDocument: textDocument(model) });
    return ranges.map(range => ({
      start: range.startLine + 1,
      end: range.endLine + 1,
      kind: range.kind === "comment" ? monaco.languages.FoldingRangeKind.Comment : undefined,
    }));
  },
});

monaco.languages.registerCodeActionProvider(LANGUAGE_ID, {
  async provideCodeActions(model, range, context) {
    const actions = await lsp.request<CodeAction[]>("textDocument/codeAction", {
      textDocument: textDocument(model),
      range: toLspRange(range),
      context: { diagnostics: [] },
    });
    return {
      actions: actions.map(action => ({
        title: action.title,
        kind: action.kind,
        isPreferred: action.isPreferred,
        edit: action.edit && toMonacoWorkspaceEdit(action.edit),
        diagnostics: context.markers.filter(marker => marker.code === action.diagnostics?.[0]?.code),
      })),
      dispose() {},
    };
  },
});

// The legend comes from the server, so the token types are named in one place only.
void lsp.capabilities.then(({ semanticTokensProvider }) => {
  if (!semanticTokensProvider) return;
  const legend = semanticTokensProvider.legend;
  monaco.languages.registerDocumentSemanticTokensProvider(LANGUAGE_ID, {
    getLegend: () => ({ tokenTypes: legend.tokenTypes, tokenModifiers: legend.tokenModifiers }),
    async provideDocumentSemanticTokens(model) {
      const { data } = await lsp.request<{ data: number[] }>("textDocument/semanticTokens/full", {
        textDocument: textDocument(model),
      });
      return { data: new Uint32Array(data) };
    },
    releaseDocumentSemanticTokens() {},
  });
});
