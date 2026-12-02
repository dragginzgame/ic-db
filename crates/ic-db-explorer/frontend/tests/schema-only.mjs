// Run against db explorer --no-open from qualification/schema-browser-example.
import assert from "node:assert/strict";
import { chromium } from "playwright-core";

const base = process.argv[2];
assert.ok(base, "pass the URL printed by db explorer");
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_BIN,
});
try {
  const page = await browser.newPage();
  const requests = [];
  page.on("request", (request) =>
    requests.push(new URL(request.url()).pathname),
  );
  await page.goto(base);
  const select = page.getByLabel("Store", { exact: true });
  await select.waitFor();
  assert.deepEqual(await select.locator("option").allTextContents(), [
    "Hub/probe.account.v1",
    "Hub/probe.audit.v1",
    "Shard/probe.shard.v1",
  ]);
  await page.getByRole("heading", { name: "Entry", exact: true }).waitFor();
  await select.selectOption("Hub/probe.audit.v1");
  await page
    .getByRole("heading", { name: "AuditEvent", exact: true })
    .waitFor();
  assert.deepEqual(
    await page.getByRole("region", { name: "Schema", exact: true }).locator("tbody th").allTextContents(),
    ["revision", "id"],
  );
  await page.getByText("Primary key", { exact: true }).waitFor();
  await page.getByRole("heading", { name: "Indexes" }).waitFor();
  await page.getByText("Named types (2)").click();
  await page.getByRole("heading", { name: "Revision · Newtype" }).waitFor();
  await select.selectOption("Shard/probe.shard.v1");
  await page
    .getByRole("heading", { name: "ShardRecord", exact: true })
    .waitFor();
  assert.equal(
    await page.getByRole("region", { name: "Stored records" }).count(),
    0,
  );
  await page.goBack();
  await page.getByRole("heading", { name: "AuditEvent", exact: true }).waitFor();
  assert.equal(await select.inputValue(), "Hub/probe.audit.v1");
  await page.goForward();
  await page.reload();
  await page.getByRole("heading", { name: "ShardRecord", exact: true }).waitFor();
  assert.equal(await select.inputValue(), "Shard/probe.shard.v1");
  await select.selectOption("Hub/probe.audit.v1");
  await page.getByRole("list", { name: "Editor", exact: true })
    .getByRole("button", { name: "Editor.AuditEvent" }).click();
  await page.getByRole("region", { name: "Schema", exact: true })
    .getByRole("link", { name: "Generation.AuditEvent.id" }).click();
  await page.reload();
  await page.getByRole("heading", { name: "Generation.AuditEvent", exact: true }).waitFor();
  await page.getByRole("link", { name: "Editor.AuditEvent.source_id" }).waitFor();
  await page.getByRole("searchbox", { name: "Filter entities" }).fill("Generation.AuditEvent");
  assert.equal(await page.getByRole("navigation", { name: "Entities" }).getByRole("button").count(), 1);
  await page.getByRole("searchbox", { name: "Filter entities" }).fill("");
  await page.getByRole("button", { name: /^User / }).click();
  const weak = page.getByRole("region", { name: "Schema", exact: true }).getByRole("row")
    .filter({ has: page.getByRole("rowheader", { name: "user_id", exact: true }) });
  await weak.getByRole("link", { name: "User.id", exact: true }).click();
  await page.getByRole("heading", { name: "User", exact: true }).waitFor();
  assert.equal(await select.inputValue(), "Hub/probe.account.v1");
  await page.goBack();
  await weak.waitFor();
  const stale = new URL(page.url());
  stale.searchParams.set("entity", "Old.AuditEvent");
  await page.goto(stale.href);
  await page.getByRole("alert").filter({ hasText: "Old.AuditEvent" }).waitFor();
  assert.equal(await page.locator("article h1").count(), 0);
  await page.getByRole("button", { name: "Editor.AuditEvent" }).click();
  await page.getByRole("heading", { name: "Editor.AuditEvent", exact: true }).waitFor();
  assert.ok(!requests.some((path) => path.startsWith("/api/records")));
  for (const path of [
    "api/records?entity=Entry",
    "api/records-store/entries/1",
    "api/schema?store=Unknown",
  ]) {
    assert.equal(
      (await page.request.get(new URL(path, base).href)).status(),
      404,
    );
  }
  console.log(
    "Verified three compiled store schemas, store selection, and metadata-only routes.",
  );
} finally {
  await browser.close();
}
