import { expect, test, type Page } from "@playwright/test";
import { center, driverFor, fixture, overlap, type AppDriver } from "../driver";

test.describe("rendering", () => {
  test("typed source renders as nodes", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.typeSource("class Typed\nrectangle Box\nTyped --> Box");
    await expect.poll(() => app.nodeTitles()).toEqual(expect.arrayContaining(["Typed", "Box"]));
  });

  test("every shape in a fixture is drawn", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource(fixture("diagrams/readme-shapes.trd"));
    await expect.poll(async () => (await app.nodeTitles()).sort()).toEqual(["Decision", "End", "Process", "Start"]);
  });

  test("a line with an error does not hide the rest of the diagram", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource(fixture("errors/misspelled-keyword.trd"));
    await expect.poll(async () => (await app.nodeTitles()).sort(), { timeout: 2000 }).toEqual(["A", "C"]);
  });

  test("grid layout does not stack nodes on top of each other", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource(fixture("diagrams/readme-grid.trd"));
    const [a, b, c] = await Promise.all(["A", "B", "C"].map(t => app.nodeBox(t)));
    expect([overlap(a!, b!), overlap(b!, c!), overlap(a!, c!)]).toEqual([false, false, false]);
  });
});

test.describe("canvas edits", () => {
  async function dragFree(page: Page, app: AppDriver) {
    const from = center(await app.nodeBox("Free"));
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x + 40, from.y + 30, { steps: 8 });
    await page.mouse.move(from.x + 80, from.y + 60, { steps: 8 });
    await page.mouse.up();
    return from;
  }

  test("dragging a node pins it where it was dropped", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource(fixture("diagrams/positions-and-sizes.trd"));

    const from = await dragFree(page, app);

    await expect.poll(() => app.source()).toMatch(/class Free\s*\{\s*@pos: \(-?\d+, -?\d+\)\s*\}/);
    const moved = center(await app.nodeBox("Free"));
    expect(Math.round(moved.x - from.x)).toBeCloseTo(80, -1);
    expect(Math.round(moved.y - from.y)).toBeCloseTo(60, -1);
  });

  test("one undo reverts a whole drag", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    const original = fixture("diagrams/positions-and-sizes.trd");
    await app.setSource(original);

    await dragFree(page, app);
    await expect.poll(() => app.source()).toContain("@pos");

    await app.undo();
    await expect.poll(() => app.source(), { timeout: 2000 }).toBe(original);
  });

  test("dragging a corner handle resizes the node", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource(fixture("diagrams/positions-and-sizes.trd"));
    const box = await app.nodeBox("Free");
    const corner = { x: box.x + box.width, y: box.y + box.height };

    await page.mouse.move(corner.x - 1, corner.y - 1);
    await page.mouse.down();
    await page.mouse.move(corner.x + 60, corner.y + 40, { steps: 10 });
    await page.mouse.up();

    await expect.poll(() => app.source()).toMatch(/class Free\s*\{[^}]*@width: \d+[^}]*@height: \d+/);
    const resized = await app.nodeBox("Free");
    expect(resized.width).toBeGreaterThan(box.width + 40);
    expect(resized.height).toBeGreaterThan(box.height + 20);
  });

  test("dragging a side handle writes only that axis and leaves the other auto-sized", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource(fixture("diagrams/positions-and-sizes.trd"));
    const box = await app.nodeBox("Free");
    const east = { x: box.x + box.width - 1, y: box.y + box.height / 2 };

    await page.mouse.move(east.x, east.y);
    await page.mouse.down();
    await page.mouse.move(east.x + 70, east.y, { steps: 10 });
    await page.mouse.up();

    await expect.poll(() => app.source()).toMatch(/class Free\s*\{[^}]*@width: \d+/);
    const block = (await app.source()).match(/class Free\s*\{[^}]*\}/)?.[0] ?? "";
    expect(block).not.toContain("@height");
  });

  test("the lock icon unpins one node", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource(fixture("diagrams/positions-and-sizes.trd"));
    await app.unlock("Locked");
    await expect.poll(() => app.source()).not.toContain("@pos: (100, 200)");
    expect(await app.source()).toContain("@pos: (-50, -40)");
  });

  test("unlocking everything removes every @pos", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource(fixture("diagrams/groups.trd"));
    await app.unlockAll();
    await expect.poll(() => app.source()).not.toContain("@pos");
  });

  test("dragging a node keeps comments and formatting", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource(fixture("diagrams/comments.trd"));
    const from = center(await app.nodeBox("B"));
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x + 60, from.y + 40, { steps: 10 });
    await page.mouse.up();

    await expect.poll(() => app.source()).toContain("@pos");
    const source = await app.source();
    for (const kept of ["%% trailing comment", "%% trailing after a relation", "%% comment inside a block", "A-->B : uses"]) {
      expect(source).toContain(kept);
    }
  });

  test("a middle-button pan that starts on a group does not move it", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    const original = fixture("diagrams/groups.trd");
    await app.setSource(original);
    const group = await app.groupBox("Fixed");
    const start = { x: group.x + group.width - 10, y: group.y + group.height - 10 };

    await page.mouse.move(start.x, start.y);
    await page.mouse.down({ button: "middle" });
    await page.mouse.move(start.x + 120, start.y + 80, { steps: 10 });
    await page.mouse.up({ button: "middle" });

    await page.waitForTimeout(200);
    expect(await app.source()).toBe(original);
  });
});

test.describe("editor", () => {
  test("renaming a node updates every reference", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource(fixture("diagrams/implicit-nodes.trd"));
    await app.rename("Declared", "Root");
    await expect.poll(() => app.source()).not.toContain("Declared");
    const source = await app.source();
    expect(source).toContain("class Root");
    expect(source).toMatch(/Root\s*-->\s*Implicit1/);
    expect(source).toMatch(/Implicit2\s*--\|>\s*Root/);
  });

  test("Vim mode toggles keybindings, shows status, and survives a reload", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource("class First\nclass Second\n");

    const vimToggle = page.getByRole("checkbox", { name: "Vim" });
    const status = page.getByRole("status", { name: "Vim status" });
    await expect(vimToggle).not.toBeChecked();
    await expect(status).toBeHidden();

    await vimToggle.check();
    await expect(status).toContainText("--NORMAL--");

    await page.locator(".monaco-editor .view-lines").click();
    await page.keyboard.press("Control+Home");
    await page.keyboard.type("dd");
    await expect.poll(() => app.source()).toBe("class Second\n");

    await page.keyboard.type("i");
    await expect(status).toContainText("--INSERT--");
    await page.keyboard.type("%% ");
    await page.keyboard.press("Escape");
    await expect(status).toContainText("--NORMAL--");
    await expect.poll(() => app.source()).toBe("%% class Second\n");

    await page.reload();
    await expect(vimToggle).toBeChecked();
    await expect(status).toContainText("--NORMAL--");

    await vimToggle.uncheck();
    await expect(status).toBeHidden();
    await page.locator(".monaco-editor .view-lines").click();
    await page.keyboard.press("Control+Home");
    await page.keyboard.type("dd");
    await expect.poll(() => app.source()).toContain("dd%% class Second");
  });
});

test.describe("export", () => {
  test("SVG export contains the diagram and no editing handles", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    await app.setSource(fixture("diagrams/positions-and-sizes.trd"));
    const svg = await app.exportSvg();
    expect(svg).toMatch(/^<svg/);
    for (const title of ["Locked", "Sized", "Both", "Box", "Free"]) {
      expect(svg).toContain(`>${title}<`);
    }
    expect(svg).not.toContain("resize-handles");
    expect(svg).not.toContain("var(--");
  });

  test("PNG export opens a dropdown below the button, and Fullscreen is available", async ({ page }) => {
    const app = driverFor(page);
    await app.open();
    const pngButton = page.getByRole("button", { name: "Export PNG" });
    await expect(page.getByRole("button", { name: "Fullscreen" })).toBeVisible();

    const buttonBox = (await pngButton.boundingBox())!;
    await pngButton.click();
    const option = page.getByRole("button", { name: "Export PNG at 2x" });
    await expect(option).toBeVisible();
    const optionBox = (await option.boundingBox())!;
    expect(optionBox.y).toBeGreaterThanOrEqual(buttonBox.y + buttonBox.height);

    await page.keyboard.press("Escape");
    await expect(option).toBeHidden();
  });
});

test.describe("responsive layout", () => {
  test("stacks preview above editor on mobile viewports", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    const app = driverFor(page);
    await app.open();
    const diagramBox = (await page.locator("section[aria-label=Diagram]").boundingBox())!;
    const editorBox = (await page.locator("main").boundingBox())!;
    expect(diagramBox.y + diagramBox.height).toBeLessThanOrEqual(editorBox.y + 10);
  });
});
