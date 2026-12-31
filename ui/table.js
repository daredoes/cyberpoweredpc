// Pure table logic: which part slots differ between PCs, and filtering and sorting.
const FIRST_COLUMNS = ["CPU", "VIDEO", "MOTHERBOARD", "FAN", "MEMORY", "HDD", "POWERSUPPLY", "CAS"];

const cellOf = (record, column) => {
  if (column === "price") return record.price;
  if (column === "title") return record.title;
  return record.parts[column] ?? "";
};

// Slots equal in every PC are listed once; the rest become columns.
function splitColumns(records) {
  const rank = (name) => (FIRST_COLUMNS.indexOf(name) + 1 || FIRST_COLUMNS.length + 1);
  const names = [...new Set(records.flatMap((r) => Object.keys(r.parts)))].sort(
    (a, b) => rank(a) - rank(b) || a.localeCompare(b),
  );
  const columns = [];
  const common = [];
  for (const name of names) {
    const values = new Set(records.map((r) => cellOf(r, name)));
    if (values.size > 1) columns.push(name);
    else if (cellOf(records[0], name) !== "None") common.push([name, cellOf(records[0], name)]);
  }
  return { columns, common };
}

// `filters` maps a column to the one value it must have; `search` matches any text.
function arrange(records, { filters = {}, search = "", sort = "price", descending = false } = {}) {
  const needle = search.trim().toLowerCase();
  const matches = (r) =>
    Object.entries(filters).every(([column, value]) => !value || cellOf(r, column) === value) &&
    (!needle || [r.title, ...Object.values(r.parts)].join("\n").toLowerCase().includes(needle));
  const compare = (a, b) => {
    const [x, y] = [cellOf(a, sort), cellOf(b, sort)];
    const order = typeof x === "number" ? x - y : x.localeCompare(y);
    return (descending ? -order : order) || a.price - b.price;
  };
  return records.filter(matches).sort(compare);
}

// The model name without the clock speeds and marketing that defeat a shop search.
function searchTerms(name) {
  return name
    .replace(/\[[^\]]*\]|\([^)]*\)/g, " ")
    .replace(/[™®]/g, "")
    .replace(/^CyberPowerPC /i, "")
    .split(/\s+(?:w\/|with|\d+(?:\.\d+)?GHz|-\s)|,/i)[0]
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 8)
    .join(" ");
}

// Sum of the hand-entered prices for a PC's main parts, and how many are still missing.
function diyTotal(record, prices) {
  const names = [...FIRST_COLUMNS, "KEYBOARD", "OS"].map((slot) => record.parts[slot]).filter((n) => n && n !== "None");
  const priced = names.filter((name) => name in prices);
  return {
    total: priced.reduce((sum, name) => sum + prices[name], 0),
    priced: priced.length,
    of: names.length,
  };
}

if (typeof module !== "undefined") module.exports = { splitColumns, arrange, cellOf, searchTerms, diyTotal };
