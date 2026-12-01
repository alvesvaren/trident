import { z } from "zod";

const INDEX_KEY = "trident-docs";
const ACTIVE_KEY = "trident-active-doc";
const docKey = (id: string) => `trident-doc:${id}`;

/** Where the single document of an earlier version of the app was saved. */
const LEGACY_KEY = "trident-editor-code";

const DEFAULT_NAME = "Untitled";

const IndexSchema = z.array(z.object({ id: z.string().min(1), name: z.string(), updatedAt: z.number() }));

export type DocumentMeta = z.infer<typeof IndexSchema>[number];

export interface DocumentsSnapshot {
  /** Newest edit first. Never empty. */
  documents: readonly DocumentMeta[];
  activeId: string;
}

/** The part of `Storage` the store uses, so tests can pass a plain object. */
export type KeyValueStorage = Pick<Storage, "getItem" | "setItem" | "removeItem">;

/**
 * Where documents come to life. The store decides which documents exist and which is active.
 * The workspace owns their editor models.
 */
export interface Workspace {
  /** Shows the document, creating its model from `text` the first time. `onSave` receives later text. */
  activate(id: string, text: string, onSave: (text: string) => void): void;
  /** Releases everything held for the document. */
  close(id: string): void;
}

export interface DocumentStoreOptions {
  storage: KeyValueStorage;
  workspace: Workspace;
  /** The text of the very first document, when there is nothing to migrate. */
  sample: string;
}

/** `Untitled`, then `Untitled 2` and so on: the first name not yet taken. */
function freshName(taken: ReadonlySet<string>): string {
  let name = DEFAULT_NAME;
  for (let n = 2; taken.has(name); n++) name = `${DEFAULT_NAME} ${n}`;
  return name;
}

/** The documents the user has, kept in storage and mirrored into the workspace. */
export class DocumentStore {
  private readonly storage: KeyValueStorage;
  private readonly workspace: Workspace;
  private readonly listeners = new Set<() => void>();
  /** Latest text of every document touched this session, so blocked storage loses nothing. */
  private readonly texts = new Map<string, string>();
  private index: DocumentMeta[];
  private activeId: string;
  private snapshot: DocumentsSnapshot;

  constructor({ storage, workspace, sample }: DocumentStoreOptions) {
    this.storage = storage;
    this.workspace = workspace;

    const stored = this.readIndex();
    if (stored.length > 0) {
      this.index = stored;
      const saved = this.read(ACTIVE_KEY);
      this.activeId = stored.some(meta => meta.id === saved) ? saved! : this.sorted()[0]!.id;
    } else {
      const legacy = this.read(LEGACY_KEY);
      const meta = this.add(DEFAULT_NAME, legacy ?? sample);
      this.index = [meta];
      this.activeId = meta.id;
      this.persistIndex();
      this.write(ACTIVE_KEY, meta.id);
      // The old key goes only once the new entries are in place.
      if (legacy !== null) this.erase(LEGACY_KEY);
    }
    this.snapshot = this.makeSnapshot();
    this.show(this.activeId);
  }

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  readonly getSnapshot = () => this.snapshot;

  /** Starts an empty document and switches to it. */
  create(): string {
    return this.createWith(freshName(this.names()), "");
  }

  /** Starts a document from a file's text, named after the file without its extension. */
  openFile(fileName: string, text: string): string {
    const name = fileName.replace(/\.[^.]*$/, "").trim() || DEFAULT_NAME;
    return this.createWith(name, text);
  }

  /** Switches to an existing document with `name`, or creates one with `text`. */
  openOrSwitch(name: string, text: string): string {
    const existing = this.index.find(meta => meta.name === name);
    if (existing) {
      this.switchTo(existing.id);
      return existing.id;
    }
    return this.createWith(name, text);
  }

  /** Returns false when the name is empty after trimming. */
  rename(id: string, name: string): boolean {
    const trimmed = name.trim();
    if (trimmed === "") return false;
    this.update(id, meta => ({ ...meta, name: trimmed }));
    return true;
  }

  switchTo(id: string) {
    if (id === this.activeId || !this.index.some(meta => meta.id === id)) return;
    this.activeId = id;
    this.write(ACTIVE_KEY, id);
    this.show(id);
    this.publish();
  }

  /** Deleting the last document leaves one new empty one. */
  remove(id: string) {
    if (!this.index.some(meta => meta.id === id)) return;
    this.index = this.index.filter(meta => meta.id !== id);
    this.texts.delete(id);
    this.erase(docKey(id));
    this.workspace.close(id);
    if (this.index.length === 0) this.index = [this.add(DEFAULT_NAME, "")];
    this.persistIndex();
    if (id === this.activeId) {
      this.activeId = this.sorted()[0]!.id;
      this.write(ACTIVE_KEY, this.activeId);
      this.show(this.activeId);
    }
    this.publish();
  }

  private createWith(name: string, text: string): string {
    const meta = this.add(name, text);
    this.index = [...this.index, meta];
    this.persistIndex();
    this.switchTo(meta.id);
    return meta.id;
  }

  /** Writes a new document's text and returns its entry. The caller adds it to the index. */
  private add(name: string, text: string): DocumentMeta {
    const meta = { id: crypto.randomUUID(), name, updatedAt: Date.now() };
    this.texts.set(meta.id, text);
    this.write(docKey(meta.id), text);
    return meta;
  }

  private names(): Set<string> {
    return new Set(this.index.map(meta => meta.name));
  }

  /** Makes the workspace show the document, loading its text if this session has not seen it. */
  private show(id: string) {
    const text = this.texts.get(id) ?? this.read(docKey(id)) ?? "";
    this.texts.set(id, text);
    this.workspace.activate(id, text, saved => this.save(id, saved));
  }

  private save(id: string, text: string) {
    if (!this.index.some(meta => meta.id === id)) return;
    this.texts.set(id, text);
    this.write(docKey(id), text);
    this.update(id, meta => ({ ...meta, updatedAt: Date.now() }));
  }

  private update(id: string, change: (meta: DocumentMeta) => DocumentMeta) {
    this.index = this.index.map(meta => (meta.id === id ? change(meta) : meta));
    this.persistIndex();
    this.publish();
  }

  private sorted(): DocumentMeta[] {
    return [...this.index].sort((a, b) => b.updatedAt - a.updatedAt);
  }

  private makeSnapshot(): DocumentsSnapshot {
    return { documents: this.sorted(), activeId: this.activeId };
  }

  private publish() {
    this.snapshot = this.makeSnapshot();
    for (const listener of this.listeners) listener();
  }

  /** A missing or corrupt index counts as no documents. */
  private readIndex(): DocumentMeta[] {
    const raw = this.read(INDEX_KEY);
    if (raw === null) return [];
    try {
      const parsed = IndexSchema.safeParse(JSON.parse(raw));
      return parsed.success ? parsed.data : [];
    } catch {
      return [];
    }
  }

  private persistIndex() {
    this.write(INDEX_KEY, JSON.stringify(this.index));
  }

  // Storage can be blocked or full. The documents then live on in this session only.

  private read(key: string): string | null {
    try {
      return this.storage.getItem(key);
    } catch {
      return null;
    }
  }

  private write(key: string, value: string) {
    try {
      this.storage.setItem(key, value);
    } catch {
      // Ignored on purpose: see above.
    }
  }

  private erase(key: string) {
    try {
      this.storage.removeItem(key);
    } catch {
      // Ignored on purpose: see above.
    }
  }
}
