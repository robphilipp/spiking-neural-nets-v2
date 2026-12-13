// View files (`*.view.toml`, chart layouts) in Monaco, for the layout editor's Text tab: TOML colouring,
// completions of the keys of the table the cursor is in, of a key's values and of the network's names in a
// selector, and hover help for each key (all from viewText.ts).

import type * as Monaco from "monaco-editor";
import { completionsAt, keyDoc } from "../viewText";

export const VIEW_LANGUAGE_ID = "spikes-view";

/** The built network's names, for completions in selectors (set by the editor while it's open). */
let names: { neurons: string[]; populations: string[] } = { neurons: [], populations: [] };
export function setViewNames(next: { neurons: string[]; populations: string[] }) {
  names = next;
}

export function registerViewLanguage(monaco: typeof Monaco): void {
  if (monaco.languages.getLanguages().some((l) => l.id === VIEW_LANGUAGE_ID)) return;
  monaco.languages.register({ id: VIEW_LANGUAGE_ID, extensions: [".view.toml"] });
  monaco.languages.setLanguageConfiguration(VIEW_LANGUAGE_ID, {
    comments: { lineComment: "#" },
    brackets: [
      ["[", "]"],
      ["{", "}"],
    ],
    autoClosingPairs: [
      { open: "[", close: "]" },
      { open: "{", close: "}" },
      { open: '"', close: '"', notIn: ["string"] },
    ],
    wordPattern: /[\w\-.]+/,
  });
  monaco.languages.setMonarchTokensProvider(VIEW_LANGUAGE_ID, {
    tokenizer: {
      root: [
        [/#.*$/, "comment"],
        [/^\s*\[\[?[^\]]*\]\]?/, "type"],
        [/[a-z_][a-z0-9_]*(?=\s*=)/, "key"],
        [/"([^"\\]|\\.)*"/, "string"],
        [/\b(true|false)\b/, "keyword"],
        [/-?\d+(\.\d+)?([eE][-+]?\d+)?/, "number"],
      ],
    },
  });
  monaco.languages.registerCompletionItemProvider(VIEW_LANGUAGE_ID, {
    triggerCharacters: ['"', "[", "{", " ", "="],
    provideCompletionItems(model, position) {
      const word = model.getWordUntilPosition(position);
      const range = { startLineNumber: position.lineNumber, endLineNumber: position.lineNumber, startColumn: word.startColumn, endColumn: word.endColumn };
      const items = completionsAt(model.getValue(), position.lineNumber - 1, position.column - 1, names);
      const Kind = monaco.languages.CompletionItemKind;
      return {
        suggestions: items.map((c, i) => ({
          label: c.label,
          insertText: c.insert,
          kind: c.kind === "key" ? Kind.Property : c.kind === "table" ? Kind.Module : c.kind === "name" ? Kind.Reference : Kind.EnumMember,
          documentation: c.doc ? { value: c.doc } : undefined,
          sortText: String(i).padStart(4, "0"),
          range,
        })),
      };
    },
  });
  monaco.languages.registerHoverProvider(VIEW_LANGUAGE_ID, {
    provideHover(model, position) {
      const word = model.getWordAtPosition(position);
      if (!word) return null;
      const line = model.getLineContent(position.lineNumber);
      // Only a key: a word followed by `=`.
      if (!new RegExp(`^\\s*=`).test(line.slice(word.endColumn - 1))) return null;
      const doc = keyDoc(model.getValue(), position.lineNumber - 1, word.word);
      if (!doc) return null;
      return {
        range: { startLineNumber: position.lineNumber, endLineNumber: position.lineNumber, startColumn: word.startColumn, endColumn: word.endColumn },
        contents: [{ value: `**${word.word}**` }, { value: doc }],
      };
    },
  });
}
