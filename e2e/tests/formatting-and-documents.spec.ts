import { expect, test } from "@playwright/test";
import { center, driverFor, fixture } from "../driver";

test("with Auto on, a drag formats the file and keeps its comments", async ({ page }) => {
  const app = driverFor(page);
  await app.open();
  await app.setSource(fixture("diagrams/comments.trd"));
  await page.getByRole("checkbox", { name: "Auto" }).check();

  const from = center(await app.nodeBox("B"));
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x + 60, from.y + 40, { steps: 10 });
  await page.mouse.up();

  await expect.poll(() => app.source()).toContain("@pos");
  const source = await app.source();
  expect(source).toContain("A --> B : uses");
  for (const comment of ["%% Header comment", "%% trailing comment", "%% trailing after a relation", "%% comment inside a block", "%% Final comment"]) {
    expect(source).toContain(comment);
  }
});

test("Format tidies the whole document and separates closed blocks", async ({ page }) => {
  const app = driverFor(page);
  await app.open();
  await app.setSource("class    A   %% note\nclass C {\n+ x: int\n}\nA-->B\n\n\n\nclass B\n");
  await page.getByRole("button", { name: "Format the document" }).click();
  await expect.poll(() => app.source()).toBe("class A %% note\nclass C {\n    + x: int\n}\n\nA --> B\n\nclass B\n");
});

test("Auto-format preserves trailing blank lines when pressing Enter", async ({ page }) => {
  const app = driverFor(page);
  await app.open();
  await app.setSource("class A\n");
  await page.getByRole("checkbox", { name: "Auto" }).check();

  await page.locator(".monaco-editor .view-lines").click();
  await page.keyboard.press("Control+End");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");

  await expect.poll(() => app.source()).toBe("class A\n\n\n");
});

test("Tutorial opens a valid, formatted interactive guide", async ({ page }) => {
  const app = driverFor(page);
  await app.open();
  await page.getByRole("button", { name: "Open interactive tutorial" }).click();

  await expect.poll(() => app.nodeTitles()).toEqual(expect.arrayContaining(["Account", "Shop Customer", "Payable", "User"]));
  const before = await app.source();
  await page.getByRole("button", { name: "Format the document" }).click();
  await page.waitForTimeout(300);
  expect(await app.source()).toBe(before);
});

test("documents keep their own text and survive a reload", async ({ page }) => {
  const app = driverFor(page);
  await app.open();
  await app.setSource("class First\n");

  await page.getByRole("button", { name: "Documents", exact: true }).click();
  await page.getByRole("button", { name: "New", exact: true }).click();
  await app.typeSource("class Second");
  await expect.poll(() => app.nodeTitles()).toEqual(["Second"]);

  await page.reload();
  await expect.poll(() => app.nodeTitles()).toEqual(["Second"]);
  await page.getByRole("button", { name: "Documents", exact: true }).click();
  await page.getByRole("button", { name: "Untitled", exact: true }).click();
  await expect.poll(() => app.nodeTitles()).toEqual(["First"]);
});
