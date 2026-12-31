const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const money = (price) => price.toLocaleString("en-US", { style: "currency", currency: "USD" });
const day = (time) => new Date(time * 1000).toLocaleDateString();
const say = (message) => ($("status").textContent = message);

function element(tag, ...children) {
  const el = document.createElement(tag);
  el.append(...children);
  return el;
}

let rows = [];
const table = { filters: {}, search: "", sort: "price", descending: false };

// DIY prices are typed in by hand and kept by part name, so they apply to every PC with that part.
const prices = JSON.parse(localStorage.getItem("diyPrices") || "{}");
let closing;

function closeCard() {
  clearTimeout(closing);
  closing = setTimeout(() => {
    if (!$("card").contains(document.activeElement)) $("card").hidden = true;
  }, 250);
}

function openCard(anchor, name) {
  clearTimeout(closing);
  const card = $("card");
  const search = element("button", "Search PCPartPicker");
  search.onclick = () => invoke("search_part", { terms: searchTerms(name) }).catch(say);
  const input = element("input");
  Object.assign(input, { type: "number", min: "0", step: "0.01", value: prices[name] ?? "" });
  input.onchange = () => {
    if (input.value === "") delete prices[name];
    else prices[name] = Number(input.value);
    localStorage.setItem("diyPrices", JSON.stringify(prices));
    render();
  };
  card.replaceChildren(element("p", name), element("label", "DIY price $ ", input), " ", search);
  card.hidden = false;
  const box = anchor.getBoundingClientRect();
  card.style.left = `${Math.max(8, Math.min(box.left, innerWidth - card.offsetWidth - 8))}px`;
  const below = box.bottom + card.offsetHeight < innerHeight;
  card.style.top = `${below ? box.bottom : box.top - card.offsetHeight}px`;
}

// Makes `el` show the price card for `name` on hover or keyboard focus.
function withCard(el, name) {
  if (!name || name === "None") return el;
  el.tabIndex = 0;
  el.onmouseenter = el.onfocus = () => openCard(el, name);
  el.onmouseleave = el.onblur = closeCard;
  return el;
}

function header(column, label) {
  const sort = element("button", label + (table.sort === column ? (table.descending ? " ▼" : " ▲") : ""));
  sort.onclick = () => {
    table.descending = table.sort === column && !table.descending;
    table.sort = column;
    render();
  };
  const cell = element("th", sort);
  if (column === "price" || column === "title") return cell;
  const values = [...new Set(rows.map((r) => cellOf(r, column)))].sort();
  const filter = element("select", new Option("All", ""), ...values.map((v) => new Option(v, v)));
  filter.setAttribute("aria-label", `Filter ${label}`);
  filter.value = table.filters[column] ?? "";
  filter.onchange = () => {
    table.filters[column] = filter.value;
    render();
  };
  cell.append(filter);
  return cell;
}

function render() {
  const { columns, common } = rows.length ? splitColumns(rows) : { columns: [], common: [] };
  $("common").replaceChildren(...common.map(([name, value]) => withCard(element("li", `${name}: ${value}`), value)));
  $("head").replaceChildren(
    header("price", "Price"),
    header("title", "PC"),
    element("th"),
    element("th", "DIY"),
    ...columns.map((c) => header(c, c)),
  );
  const shown = arrange(rows, table);
  const highest = Math.max(...rows.map((r) => r.price));
  $("count").textContent = `${shown.length} of ${rows.length} PCs`;
  $("results").replaceChildren(
    ...shown.map((r) => {
      const bar = element("span");
      bar.className = "bar";
      bar.style.width = `${(r.price / highest) * 100}%`;
      const open = element("button", "Open configured");
      open.disabled = !r.selected.length;
      open.onclick = () => invoke("open_config", { url: r.url, time: r.time }).catch(say);
      const parts = columns.map((c) => withCard(element("td", cellOf(r, c)), cellOf(r, c)));
      const diy = diyTotal(r, prices);
      let compare = `${diy.priced} of ${diy.of} parts priced`;
      if (diy.priced === diy.of) {
        const gap = r.price - diy.total;
        compare = `${money(diy.total)}: Cyber ${money(Math.abs(gap))} ${gap > 0 ? "more" : "less"}`;
      }
      return element("tr", element("td", money(r.price), bar), element("td", r.title), element("td", open), element("td", compare), ...parts);
    }),
  );
}

async function showCheck(time) {
  rows = time ? await invoke("check_at", { time }) : [];
  table.filters = {};
  render();
}

async function refresh() {
  const view = await invoke("view");
  const { best, trend } = view;
  $("best").textContent = best ? `Best ever: ${money(best.price)}, ${best.title}, on ${day(best.time)}` : "";
  $("last").textContent = view.last_run
    ? `Last check ${day(view.last_run)}. Skipped PCs: ${view.skipped}.`
    : "Not checked yet.";
  drawTrend($("trend"), $("tip"), trend.map((r) => [r.time, r.price]), money, day);
  const when = (time) => new Date(time * 1000).toLocaleString();
  $("check").replaceChildren(
    ...trend.toReversed().map((r) => new Option(`${when(r.time)}, from ${money(r.price)}`, r.time)),
  );
  await showCheck(trend.at(-1)?.time);
  $("build").replaceChildren(
    ...view.build.map((p) =>
      element("li", `${p.section}: ${p.name}${p.required ? " (required)" : ""}${p.alternatives.length ? `, or ${p.alternatives.length} equivalents` : ""}`),
    ),
  );
  $("autostart").checked = view.autostart;
}

const run = (command, args) => invoke(command, args).then(refresh).catch(say);

$("create").onclick = () => run("create");
$("find").onclick = () => run("find");
$("clear").onclick = () => run("clear_skipped");
$("export").onclick = () => invoke("export_csv").then((path) => say(`Saved ${path}`), say);
$("autostart").onchange = (event) => run("set_autostart", { enabled: event.target.checked });
$("check").onchange = (event) => showCheck(Number(event.target.value)).catch(say);
$("search").oninput = (event) => {
  table.search = event.target.value;
  render();
};
$("card").onmouseenter = () => clearTimeout(closing);
$("card").onmouseleave = $("card").onfocusout = closeCard;
listen("status", (event) => say(event.payload));
listen("changed", refresh);
refresh().catch(say);
