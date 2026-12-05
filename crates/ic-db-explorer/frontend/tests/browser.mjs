// Run against the live, seeded PocketIC fixture started by make explorer-serve.
import assert from "node:assert/strict";
import { chromium } from "playwright-core";

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_BIN,
});
try {
  const page = await browser.newPage();
  const base = process.env.IC_DB_EXPLORER_URL ?? "http://127.0.0.1:4175";
  await page.goto(base);
  const records = page.getByRole("region", { name: "Stored records" });
  async function checkSchemaOrder() {
    const columns = await records.locator("thead th").allTextContents();
    assert.ok(columns.length > 0);
    assert.deepEqual(
      await page
        .getByRole("region", { name: "Schema", exact: true })
        .locator("tbody th")
        .allTextContents(),
      columns.filter((name) => name !== "Related records"),
    );
  }
  const first = records.locator("tbody tr:first-child td:first-child");
  await first.filter({ hasText: /^1$/ }).waitFor();
  await records.getByRole("button", { name: "Documents for Entry 1" }).click();
  const related = page.getByRole("region", { name: "Documents for Entry 1" });
  await related.getByText(/First document/).waitFor();
  await related.getByText(/Field report 1/).waitFor();
  await related.getByRole("button", { name: "Next documents" }).click();
  await related.getByText("No documents on this page.").waitFor();
  await related.getByRole("button", { name: "Previous documents" }).click();
  await related.getByText(/First document/).waitFor();
  await related.getByRole("button", { name: "Close" }).click();
  for (const id of [3, 5]) {
    await page.getByRole("button", { name: "Next" }).click();
    await first.filter({ hasText: new RegExp(`^${id}$`) }).waitFor();
  }
  // A full final page can carry a continuation. Only the canister proves exhaustion.
  await page.getByRole("button", { name: "Next" }).click();
  await records.getByText("No records on this page.").waitFor();
  await checkSchemaOrder();
  assert.equal(
    await page.getByRole("button", { name: "Next" }).isDisabled(),
    true,
  );
  await page.getByRole("button", { name: "Previous" }).click();
  await first.filter({ hasText: /^5$/ }).waitFor();
  await page.getByRole("button", { name: "Previous" }).click();
  await first.filter({ hasText: /^3$/ }).waitFor();
  await page.getByRole("button", { name: /^Document / }).click();
  await records.getByText("First document", { exact: true }).waitFor();
  const entryLink = page
    .getByRole("region", { name: "Relations" })
    .getByRole("link", { name: "Entry.id", exact: true });
  await entryLink.click();
  await page.getByRole("heading", { name: "Entry", exact: true }).waitFor();
  assert.equal(new URL(page.url()).searchParams.get("entity"), "Entry");
  await page
    .getByRole("link", { name: "Document.entry_id", exact: true })
    .click();
  await entryLink.waitFor();
  await page.goBack();
  await page.getByRole("heading", { name: "Referenced by" }).waitFor();
  await page.goForward();
  await entryLink.waitFor();
  await page.reload();
  await entryLink.waitFor();
  await records.getByLabel("Include Entry").check();
  await records.getByRole("columnheader", { name: "entry.amount" }).waitFor();
  assert.deepEqual(
    await records.locator("tbody tr td:last-child").allTextContents(),
    ["11", "11"],
  );
  await records.getByRole("link", { name: "Entry 1" }).first().click();
  await page
    .getByRole("region", { name: "Entry 1", exact: true })
    .getByText("Category 1 · Amount 11")
    .waitFor();
  assert.equal(new URL(page.url()).searchParams.get("lookup"), "1");
  await page.reload();
  await page.getByText("Category 1 · Amount 11").waitFor();
  await page.goBack();
  await records.getByRole("link", { name: "Entry 1" }).first().waitFor();
  const docs = base + "/api/records-store/documents";
  const firstChild = await (
    await page.request.get(docs + "?take=1&entry_id=1")
  ).json();
  assert.equal(firstChild.rows[0].title, "First document");
  const after = Buffer.from(firstChild.next).toString("hex");
  const secondChild = await (
    await page.request.get(docs + "?take=1&entry_id=1&after=" + after.toUpperCase())
  ).json();
  assert.equal(secondChild.rows[0].title, "Field report 1");
  assert.equal(
    (
      await page.request.get(docs + "?take=1&entry_id=2&after=" + after)
    ).status(),
    422,
  );
  assert.equal((await page.request.get(docs + "?take=33")).status(), 422);
  for (const invalid of ["", "xx", "+1", "00".repeat(1024)]) {
    const response = await page.request.get(docs, { params: { take: 2, after: invalid } });
    assert.equal(response.status(), 400);
    assert.equal(await response.text(), "Invalid cursor");
  }
  assert.equal(
    (
      await page.request.get(
        base + "/api/records-store/entries/18446744073709551615",
      )
    ).status(),
    404,
  );
  await page.getByRole("button", { name: /^Numbered / }).click();
  assert.deepEqual(
    await page.getByRole("heading", { name: /^(Relations|Referenced by)$/ }).allTextContents(),
    ["Relations", "Referenced by"],
  );
  await page.getByRole("region", { name: "Relations" }).getByText("Numbered.target").waitFor();
  await page.getByRole("region", { name: "Referenced by" })
    .getByRole("link", { name: "KeyRow.owner" }).click();
  await page.getByRole("heading", { name: "KeyRow", exact: true }).waitFor();
  await page.getByRole("button", { name: /^IdentityRow / }).click();
  await records.getByText("2vxsx-fae", { exact: true }).waitFor();
  await page.getByRole("button", { name: /^WideNumbers / }).click();
  await records.getByText(String(2n ** 128n - 1n), { exact: true }).waitFor();
  await page.getByRole("button", { name: /^EnvelopeRow / }).click();
  await records.getByText("Group 1", { exact: true }).waitFor();
  await page.getByRole("button", { name: /^TimeRow / }).click();
  await records
    .getByRole("cell", { name: "2 s", exact: true })
    .first()
    .waitFor();
  await records
    .getByRole("cell", { name: "2023-11-15T22:13:20.000Z", exact: true })
    .first()
    .waitFor();
  await page
    .getByText("Nonnegative elapsed time · 1 ms precision · 8 bytes", {
      exact: true,
    })
    .first()
    .waitFor();
  const schema = await (await page.request.get(base + "/api/schema")).json();
  let recordCount = 0;
  for (const entity of schema.entities) {
    const count = await countRows("RecordsStore", entity.name);
    assert.ok(count >= 6, entity.name);
    recordCount += count;
    const response = await page.request.get(base + "/api/records", {
      params: { entity: entity.name },
    });
    assert.equal(response.status(), 200, entity.name);
    const { page: result } = await response.json();
    assert.deepEqual(
      result.columns.slice().sort(),
      entity.fields.map((f) => f.name).sort(),
      entity.name,
    );
    assert.equal(result.rows.length, 2, entity.name);
    for (const row of result.rows)
      assert.equal(row.length, result.columns.length);
  }
  assert.equal(recordCount, 191);
  assert.equal(
    (await page.request.get(base + "/api/records?entity=Unknown")).status(),
    422,
  );
  await page.getByRole("heading", { name: "Schema", exact: true }).waitFor();
  await page.getByRole("button", { name: /^Entry / }).click();
  await first.filter({ hasText: /^1$/ }).waitFor();
  assert.equal((await page.request.post(base + "/api/records")).status(), 405);
  assert.equal(
    (
      await page.request.get(base + "/api/records?entity=Entry&after=xx")
    ).status(),
    400,
  );
  const store = page.getByLabel("Store", { exact: true });
  await store.selectOption("RpgStore");
  await page.getByRole("heading", { name: "Character", exact: true }).waitFor();
  await records.getByRole("textbox").fill("Gothmog");
  await records.getByRole("button", { name: "Run query" }).click();
  await records.getByText("Gothmog", { exact: true }).waitFor();
  assert.equal(await records.locator("tbody tr").count(), 1);
  await checkSchemaOrder();
  const description = records
    .locator("td details summary")
    .filter({ hasText: "Gothmog is a level" });
  const row = records.locator("tbody tr");
  const compactHeight = (await row.boundingBox()).height;
  assert.ok(compactHeight <= 42, `Collapsed row is ${compactHeight}px tall`);
  const previewHeight = (await description.boundingBox()).height;
  await description.focus();
  await description.press("Enter");
  assert.ok((await description.boundingBox()).height > previewHeight);
  assert.ok((await row.boundingBox()).height > compactHeight);
  await description.press("Enter");
  assert.equal((await row.boundingBox()).height, compactHeight);
  assert.equal((await description.boundingBox()).height, previewHeight);
  await page.getByRole("button", { name: /^Grid / }).click();
  await records.getByRole("textbox").fill("ruins");
  await records.getByRole("button", { name: "Run query" }).click();
  await records.getByText("ruins", { exact: true }).first().waitFor();
  async function countRows(store, entity) {
    const ids = new Set();
    let after;
    do {
      const params = { store, entity };
      if (after) params.after = after;
      const response = await page.request.get(base + "/api/records", {
        params,
      });
      assert.equal(response.status(), 200);
      const { page: result } = await response.json();
      const column = result.columns.indexOf("id");
      assert.ok(column >= 0);
      for (const row of result.rows) {
        assert.ok(!ids.has(row[column]), `duplicate key in ${store}.${entity}`);
        ids.add(row[column]);
      }
      after = result.next && Buffer.from(result.next).toString("hex");
    } while (after);
    return ids.size;
  }
  assert.equal(await countRows("RpgStore", "Character"), 58);
  assert.equal(await countRows("RpgStore", "Grid"), 400);
  await page.getByRole("button", { name: /^Visit / }).click();
  await records.getByRole("link", { name: "Grid 0", exact: true }).click();
  await records.locator("tbody tr").first().waitFor();
  assert.equal(await records.locator("tbody tr").count(), 1);
  await page.goBack();
  await records.getByRole("link", { name: "Grid 4294967295", exact: true }).click();
  await records.getByText("No current Grid with ID 4294967295.").waitFor();
  await store.selectOption("RecordsStore");
  await first.filter({ hasText: /^1$/ }).waitFor();
  // Use the same seeded data first through the local adapter and then through
  // a host-supplied transport with a second canister selection.
  await page.goto(base + "/?store=RecordsStore&entity=Document&view=data");
  const data = page.getByRole("region", {name:"Data",exact:true});
  await data.getByRole("link",{name:"Entry 1",exact:true}).first().click();
  await page.getByRole("heading",{name:"Entry",exact:true}).waitFor();
  await data.locator("tbody tr").first().waitFor();
  assert.equal(await data.locator("tbody tr").count(),1);
  await page.route("**/api/browse", route => route.fulfill({ status: 503, body: "" }), { times: 1 });
  await page.reload();
  await data.getByRole("alert").filter({ hasText: "Service Unavailable" }).waitFor();
  const subaccount = key => page.request.post(base + "/api/browse", {
    data: {store: "RecordsStore", entity: "SubaccountKey", key: [key], rows: 1, bytes: 4096},
  });
  for (const [digits, expectedRows] of [["01".repeat(32), 1], ["aB".repeat(32), 0]]) {
    const response = await subaccount(digits);
    assert.equal(response.status(), 200);
    assert.equal((await response.json()).rows.length, expectedRows);
  }
  for (const digits of ["+1".repeat(32), "01".repeat(31), "01".repeat(33)]) {
    const response = await subaccount(digits);
    assert.equal(response.status(), 422);
    assert.equal(await response.text(), "Invalid subaccount");
  }
  const catalog=await (await page.request.get(base+"/api/schema?store=RecordsStore")).json();
  catalog.schema_fingerprint=Buffer.from(catalog.status.schema).toString("hex");
  await page.addInitScript(schema=>{
    window.icDbExplorer={
      canisters:["first","second"].map(id=>({id,label:id,stores:[{key:"m1.records.v1",schema}]})),
      async readPage(canister,req,signal){
        window.lastBrowse={canister,req};
        if (window.delayNextPage && req.after) {
          window.delayNextPage = false;
          window.delayedSignal = signal;
          return new Promise((_, reject) => {
            window.finishDelayedRead = () => reject(new Error("stale page"));
          });
        }
        const response=await fetch("/api/browse",{method:"POST",headers:{"Content-Type":"application/json"},
          body:JSON.stringify({...req,store:"RecordsStore",rows:2,bytes:req.entity==="BinaryObject"?16:req.bytes}),signal});
        if(!response.ok)throw Error(await response.text());
        return response.json();
      }
    };
  },catalog);
  await page.goto(base+"/?view=data&entity=Entry");
  await data.locator("tbody tr").first().waitFor();
  await data.getByRole("button",{name:"Next"}).click();
  await data.getByText("Page 2").waitFor();
  await data.locator("tbody tr").first().waitFor();
  assert.ok((await page.evaluate(()=>window.lastBrowse.req.after)).length>0);
  await page.evaluate(() => {
    window.delayNextPage = true;
  });
  await data.getByRole("button", { name: "Previous" }).click();
  await data.locator("tbody tr").first().waitFor();
  await data.getByRole("button", { name: "Next" }).click();
  await page.waitForFunction(() => Boolean(window.finishDelayedRead));
  await data.getByRole("button", { name: "Previous" }).click();
  await data.locator("tbody tr").first().waitFor();
  assert.equal(await page.evaluate(() => {
    window.finishDelayedRead();
    return window.delayedSignal.aborted;
  }), true);
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  assert.equal(await data.getByRole("alert").count(), 0);
  await page.getByLabel("Canister").selectOption("second");
  await data.getByText("Page 1").waitFor();
  await data.locator("tbody tr").first().waitFor();
  assert.equal(await page.evaluate(()=>window.lastBrowse.canister),"second");
  for(const [entity,value] of [["BinaryObject","Truncated"],["TimeRow","2023-11-15T22:13:20.000Z"],["IdentityRow","2vxsx-fae"]]){
    await page.getByRole("button",{name:new RegExp("^"+entity+" ")}).click();
    await data.getByText(value,{exact:true}).first().waitFor();
  }
  await page.getByRole("button",{name:/^Document /}).click();
  await data.getByRole("link",{name:"Entry 1",exact:true}).first().click();
  await page.getByRole("heading",{name:"Entry",exact:true}).waitFor();
  await data.locator("tbody tr").first().waitFor();
  assert.deepEqual(await page.evaluate(()=>window.lastBrowse.req.key),["1"]);
  await page.route("**/api/browse",async route=>{
    const res=await route.fetch();
    await route.fulfill({json:{...await res.json(),fingerprint:"outdated"}});
  });
  await page.getByRole("button",{name:/^Document /}).click();
  await data.getByRole("alert").filter({hasText:/schema has changed/}).waitFor();
  console.log(
    "Verified real rows, forward/back paging, all catalogue entities and read-only routes.",
  );
} finally {
  await browser.close();
}
