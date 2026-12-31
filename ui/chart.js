// Cheapest price per check, as a single-series line with a hover readout.
// eslint-disable-next-line no-unused-vars
function drawTrend(svg, tip, points, money, day) {
  const width = svg.clientWidth || 800;
  const height = 200;
  const pad = { left: 70, right: 80, top: 12, bottom: 22 };
  const node = (name, attrs, text) => {
    const el = document.createElementNS("http://www.w3.org/2000/svg", name);
    for (const [key, value] of Object.entries(attrs)) el.setAttribute(key, value);
    if (text !== undefined) el.textContent = text;
    return el;
  };
  svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
  svg.replaceChildren();
  tip.textContent = "";
  if (!points.length) return;

  const times = points.map(([t]) => t);
  const prices = points.map(([, p]) => p);
  let low = Math.min(...prices);
  let high = Math.max(...prices);
  // A flat series still needs a range to sit in the middle of.
  const margin = (high - low) * 0.1 || low * 0.02 || 1;
  low -= margin;
  high += margin;
  const span = times.at(-1) - times[0];
  const inner = width - pad.left - pad.right;
  const x = (t) => pad.left + (span ? ((t - times[0]) / span) * inner : inner / 2);
  const y = (p) => pad.top + ((high - p) / (high - low)) * (height - pad.top - pad.bottom);

  for (const price of [low, (low + high) / 2, high]) {
    svg.append(
      node("line", { class: "grid", x1: pad.left, x2: width - pad.right, y1: y(price), y2: y(price) }),
      node("text", { x: pad.left - 8, y: y(price) + 4, "text-anchor": "end" }, money(Math.round(price))),
    );
  }
  svg.append(node("text", { x: x(times[0]), y: height - 4, "text-anchor": span ? "start" : "middle" }, day(times[0])));
  if (span) svg.append(node("text", { x: x(times.at(-1)), y: height - 4, "text-anchor": "end" }, day(times.at(-1))));

  svg.append(node("polyline", { class: "series", points: points.map(([t, p]) => `${x(t)},${y(p)}`).join(" ") }));
  const cross = node("line", { class: "cross", y1: pad.top, y2: height - pad.bottom, visibility: "hidden" });
  svg.append(cross);
  for (const [t, p] of points) svg.append(node("circle", { cx: x(t), cy: y(p), r: 4 }));
  const [lastTime, lastPrice] = points.at(-1);
  svg.append(node("text", { class: "end", x: x(lastTime) + 8, y: y(lastPrice) + 4 }, money(lastPrice)));

  svg.onpointermove = (event) => {
    const at = ((event.clientX - svg.getBoundingClientRect().left) / svg.clientWidth) * width;
    const [t, p] = points.reduce((a, b) => (Math.abs(x(b[0]) - at) < Math.abs(x(a[0]) - at) ? b : a));
    cross.setAttribute("x1", x(t));
    cross.setAttribute("x2", x(t));
    cross.setAttribute("visibility", "visible");
    tip.textContent = `${day(t)}: ${money(p)}`;
  };
  svg.onpointerleave = () => {
    cross.setAttribute("visibility", "hidden");
    tip.textContent = "";
  };
}
