import { useSyncExternalStore } from "react";
import { close, open, setActiveDocument, type OpenDocument } from "../editor/document";
import { DocumentStore, type KeyValueStorage, type Workspace } from "./store";
import { TUTORIAL, TUTORIAL_NAME } from "./tutorial";

const SAMPLE = `abstract class *Shape* {
    + area(): number
}

class Circle {
    + radius: number
}

interface Drawable
Circle --|> Shape
Shape ..|> Drawable
`;

/** Keeps one Monaco model per document, created the first time the document is shown. */
function monacoWorkspace(): Workspace {
  const models = new Map<string, OpenDocument>();
  return {
    activate(id, text, onSave) {
      let doc = models.get(id);
      if (!doc) {
        doc = open(`trident:///${id}.trd`, text, onSave);
        models.set(id, doc);
      }
      setActiveDocument(doc);
    },
    close(id) {
      const doc = models.get(id);
      if (!doc) return;
      models.delete(id);
      close(doc);
    },
  };
}

/** Reading `localStorage` itself throws when site data is blocked. */
function browserStorage(): KeyValueStorage {
  try {
    return window.localStorage;
  } catch {
    return { getItem: () => null, setItem: () => {}, removeItem: () => {} };
  }
}

/** Importing this module makes a document active, so it must load before anything that reads `activeDocument()`. */
export const documents = new DocumentStore({ storage: browserStorage(), workspace: monacoWorkspace(), sample: SAMPLE });

export function useDocuments() {
  return useSyncExternalStore(documents.subscribe, documents.getSnapshot);
}

/** Opens the built-in interactive tutorial document, or switches to it if already open. */
export function openTutorial() {
  documents.openOrSwitch(TUTORIAL_NAME, TUTORIAL);
}
