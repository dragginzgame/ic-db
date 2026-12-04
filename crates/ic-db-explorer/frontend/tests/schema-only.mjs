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
  // Hosted catalogs use bare store keys. Both stores declare an entity named User.
  const stores = await Promise.all(["probe.audit.v1", "probe.account.v1"].map(async (key) => {
    const url = new URL("api/schema", base);
    url.searchParams.set("store", "Hub/" + key);
    return { key, schema: await (await page.request.get(url.href)).json() };
  }));
  await page.addInitScript((stores) => {
    // Capture the first hosted render, before a later render can replace a loading message.
    const firstRender = new MutationObserver(() => {
      const root = document.getElementById("root");
      if (root?.firstElementChild) {
        window.firstHostedEntity = root.querySelector("article h1")?.textContent;
        firstRender.disconnect();
      }
    });
    firstRender.observe(document, { childList: true, subtree: true });
    window.icDbExplorer = {
      canisters: [
        { id: "both", label: "Both stores", stores },
        { id: "audit", label: "Audit only", stores: stores.slice(0, 1) },
      ],
      async readPage(_, { store, key }) {
        const source = store === "probe.audit.v1";
        return {
          fingerprint: stores.find((entry) => entry.key === store).schema.schema_fingerprint,
          columns: source ? ["id", "user_id"] : ["id"],
          rows: [source ? [{ Scalar: "1" }, { Scalar: "42" }] : [{ Scalar: key[0] }]],
          next: null,
        };
      },
    };
  }, stores);
  const hostedStore = page.getByRole("combobox", { name: /^Store/ });
  const hosted = new URL(base);
  hosted.search = new URLSearchParams({ canister: "both", store: "probe.audit.v1", entity: "User" });
  await page.goto(hosted.href);
  await weak.waitFor();
  assert.equal(await page.evaluate(() => window.firstHostedEntity), "User");
  await weak.getByRole("link", { name: "User.id", exact: true }).click();
  assert.equal(await hostedStore.inputValue(), "probe.account.v1");
  await page.goBack();
  await page.getByRole("button", { name: "Data", exact: true }).click();
  await page.getByRole("link", { name: "User 42", exact: true }).click();
  await page.getByRole("cell", { name: "42", exact: true }).waitFor();
  assert.equal(await hostedStore.inputValue(), "probe.account.v1");
  hosted.searchParams.set("canister", "audit");
  await page.goto(hosted.href);
  await weak.getByText("User.id", { exact: false }).waitFor();
  assert.equal(await weak.getByRole("link").count(), 0);
  console.log(
    "Verified three compiled store schemas, store selection, and metadata-only routes.",
  );
} finally {
  await browser.close();
}
