import { afterEach, describe, expect, it, vi } from "vitest";
import { DocumentStore, type DocumentsSnapshot, type KeyValueStorage, type Workspace } from "./store";

function memoryStorage(initial: Record<string, string> = {}): KeyValueStorage & { data: Map<string, string> } {
  const data = new Map(Object.entries(initial));
  return {
    data,
    getItem: key => data.get(key) ?? null,
    setItem: (key, value) => void data.set(key, value),
    removeItem: key => void data.delete(key),
  };
}

function fakeWorkspace() {
  const shown: { id: string; text: string }[] = [];
  const closed: string[] = [];
  const savers = new Map<string, (text: string) => void>();
  const workspace: Workspace = {
    activate: (id, text, onSave) => {
      shown.push({ id, text });
      savers.set(id, onSave);
    },
    close: id => void closed.push(id),
  };
  return { workspace, shown, closed, type: (id: string, text: string) => savers.get(id)?.(text) };
}

function setup(initial: Record<string, string> = {}) {
  const storage = memoryStorage(initial);
  const host = fakeWorkspace();
  const store = new DocumentStore({ storage, workspace: host.workspace, sample: "sample" });
  const names = () => store.getSnapshot().documents.map(d => d.name);
  const active = (): DocumentsSnapshot["documents"][number] => {
    const { documents, activeId } = store.getSnapshot();
    return documents.find(d => d.id === activeId)!;
  };
  return { storage, host, store, names, active };
}

describe("first start", () => {
  it("opens one Untitled document with the sample", () => {
    const { names, host } = setup();
    expect(names()).toEqual(["Untitled"]);
    expect(host.shown.at(-1)?.text).toBe("sample");
  });

  it("migrates the old single-document key and removes it afterwards", () => {
    const { storage, host, names, active } = setup({ "trident-editor-code": "class A" });
    expect(names()).toEqual(["Untitled"]);
    expect(host.shown.at(-1)?.text).toBe("class A");
    expect(storage.getItem(`trident-doc:${active().id}`)).toBe("class A");
    expect(storage.getItem("trident-editor-code")).toBeNull();
  });

  it("keeps the old key when storage rejects writes", () => {
    const storage = memoryStorage({ "trident-editor-code": "class A" });
    storage.setItem = () => {
      throw new Error("quota");
    };
    const host = fakeWorkspace();
    new DocumentStore({ storage, workspace: host.workspace, sample: "sample" });
    expect(host.shown.at(-1)?.text).toBe("class A");
  });

  it.each(["not json", "{}", '[{"id":1}]', "[]"])("starts fresh from a corrupt index %j", raw => {
    const { names, host } = setup({ "trident-docs": raw });
    expect(names()).toEqual(["Untitled"]);
    expect(host.shown.at(-1)?.text).toBe("sample");
  });

  it("survives storage that throws on every call", () => {
    const storage: KeyValueStorage = {
      getItem: () => {
        throw new Error("blocked");
      },
      setItem: () => {
        throw new Error("blocked");
      },
      removeItem: () => {
        throw new Error("blocked");
      },
    };
    const store = new DocumentStore({ storage, workspace: fakeWorkspace().workspace, sample: "sample" });
    store.create();
    expect(store.getSnapshot().documents).toHaveLength(2);
  });
});

describe("restoring", () => {
  it("reopens the saved documents and the active one", () => {
    const first = setup();
    first.store.create();
    const secondId = first.store.getSnapshot().activeId;
    const second = setup(Object.fromEntries(first.storage.data));
    expect(second.names().sort()).toEqual(["Untitled", "Untitled 2"]);
    expect(second.store.getSnapshot().activeId).toBe(secondId);
  });
});

describe("naming", () => {
  it("numbers new documents and reuses a freed name", () => {
    const { store, names } = setup();
    store.create();
    store.create();
    expect(names().sort()).toEqual(["Untitled", "Untitled 2", "Untitled 3"]);
    const two = store.getSnapshot().documents.find(d => d.name === "Untitled 2")!;
    store.remove(two.id);
    store.create();
    expect(names().sort()).toEqual(["Untitled", "Untitled 2", "Untitled 3"]);
  });

  it("names an opened file without its extension", () => {
    const { store, active, host } = setup();
    store.openFile("shapes.v2.trd", "class B");
    expect(active().name).toBe("shapes.v2");
    expect(host.shown.at(-1)?.text).toBe("class B");
  });

  it("opens a named document once and switches back to it afterwards", () => {
    const { store, active, names, host } = setup();
    const tutorialId = store.openOrSwitch("Tutorial", "class Intro");
    expect(active().name).toBe("Tutorial");
    expect(host.shown.at(-1)?.text).toBe("class Intro");

    store.create();
    expect(active().name).toBe("Untitled 2");

    expect(store.openOrSwitch("Tutorial", "ignored")).toBe(tutorialId);
    expect(active().id).toBe(tutorialId);
    expect(names().filter(n => n === "Tutorial")).toHaveLength(1);
  });

  it("renames, trimming, and refuses empty names", () => {
    const { store, active } = setup();
    const { id } = active();
    expect(store.rename(id, "  Billing ")).toBe(true);
    expect(active().name).toBe("Billing");
    expect(store.rename(id, "   ")).toBe(false);
    expect(active().name).toBe("Billing");
  });
});

describe("saving", () => {
  afterEach(() => vi.useRealTimers());

  it("stores the text and moves the document to the top", () => {
    vi.useFakeTimers({ now: 1000 });
    const { store, storage, host, names } = setup();
    vi.setSystemTime(2000);
    store.create();
    const [newer, older] = store.getSnapshot().documents;
    store.rename(older!.id, "Old");
    expect(names()[0]).toBe("Untitled 2");
    vi.setSystemTime(3000);
    host.type(older!.id, "class Edited");
    expect(storage.getItem(`trident-doc:${older!.id}`)).toBe("class Edited");
    expect(names()[0]).toBe("Old");
    expect(newer!.id).not.toBe(older!.id);
  });
});

describe("switching and deleting", () => {
  it("shows the stored text of the document switched to", () => {
    const { store, host } = setup();
    const firstId = store.getSnapshot().activeId;
    store.create();
    store.switchTo(firstId);
    expect(host.shown.at(-1)).toEqual({ id: firstId, text: "sample" });
  });

  it("closes a deleted document and activates another", () => {
    const { store, host } = setup();
    const firstId = store.getSnapshot().activeId;
    store.create();
    const secondId = store.getSnapshot().activeId;
    store.remove(secondId);
    expect(host.closed).toEqual([secondId]);
    expect(store.getSnapshot().activeId).toBe(firstId);
  });

  it("ignores saves that arrive after a delete", () => {
    const { store, storage, host } = setup();
    const { activeId } = store.getSnapshot();
    store.create();
    store.remove(activeId);
    host.type(activeId, "late");
    expect(storage.getItem(`trident-doc:${activeId}`)).toBeNull();
  });

  it("leaves one empty document when the last is deleted", () => {
    const { store, host, names, active } = setup();
    store.remove(store.getSnapshot().activeId);
    expect(names()).toEqual(["Untitled"]);
    expect(host.shown.at(-1)?.text).toBe("");
    expect(active().id).toBe(store.getSnapshot().activeId);
  });
});
