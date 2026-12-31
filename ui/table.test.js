const test = require("node:test");
const assert = require("node:assert");
const { splitColumns, arrange, searchTerms, diyTotal } = require("./table.js");

const pc = (title, price, CPU) => ({ title, price, parts: { OS: "Win", CPU, CC: "None" } });
const records = [pc("b", 2, "Ryzen"), pc("a", 3, "Intel"), pc("c", 1, "Intel")];
const titles = (options) => arrange(records, options).map((r) => r.title);

test("shared parts leave the columns", () => {
  assert.deepStrictEqual(splitColumns(records), { columns: ["CPU"], common: [["OS", "Win"]] });
});

test("sorts, filters and searches", () => {
  assert.deepStrictEqual(titles(), ["c", "b", "a"]);
  assert.deepStrictEqual(titles({ sort: "title", descending: true }), ["c", "b", "a"]);
  assert.deepStrictEqual(titles({ filters: { CPU: "Intel" } }), ["c", "a"]);
  assert.deepStrictEqual(titles({ search: "ryz" }), ["b"]);
});

test("searches by model name", () => {
  assert.strictEqual(
    searchTerms("AMD Ryzen™ 7 Processor 8700F 8C/16T 4.1GHz [Turbo 5.0GHz] 24MB"),
    "AMD Ryzen 7 Processor 8700F 8C/16T",
  );
});

test("totals only the prices entered", () => {
  const record = { parts: { CPU: "a", VIDEO: "b", CC: "c", MEMORY: "None" } };
  assert.deepStrictEqual(diyTotal(record, { a: 10, c: 99 }), { total: 10, priced: 1, of: 2 });
});
