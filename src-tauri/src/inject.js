// Runs inside the store window only (the userscript half of the app).
// The configurator is a petite-vue app whose reactive state is `window.cp_config`.
(() => {
  const config = () => window.cp_config;
  const partsOf = (section) => Object.values(section.parts);
  const attrsOf = (part) => Array.from(part.attrs || []);
  const text = (html) => new DOMParser().parseFromString(String(html), "text/html").body.textContent.trim();

  function selected() {
    return Object.values(config().oSections).flatMap((section) =>
      partsOf(section)
        .filter((part) => part.chk)
        .flatMap((part) => {
          const base = { section: section.id, id: part.id, attr: null, name: text(part.n), required: false, alternatives: [] };
          const attrs = attrsOf(part)
            .filter((attr) => attr.chk)
            .map((attr) => ({ ...base, attr: attr.id, name: `${base.name} (${text(attr.n)})` }));
          return [base, ...attrs];
        }),
    );
  }

  function apply(build) {
    // Site pop-ups would stall a hidden window. They come back afterwards for hand edits.
    const { alert, confirm } = window;
    window.alert = () => {};
    window.confirm = () => true;
    const find = (want) => {
      const section = config().oSections[want.section];
      const part = section && partsOf(section).find((p) => p.id === want.id);
      return want.attr ? part && attrsOf(part).find((a) => a.id === want.attr) : part;
    };
    // A slot is filled by the cheapest of its part and alternatives that this PC sells.
    const ids = (want) => [want.id, ...(want.alternatives || [])];
    for (const want of build) {
      if (want.attr) {
        const attr = find(want);
        if (attr && !attr.chk) config().oRender.sel(want.section, want.id, want.attr);
        continue;
      }
      const [best] = ids(want)
        .map((id) => find({ ...want, id }))
        .filter((part) => part && part.availability !== false)
        .sort((a, b) => a.p - b.p);
      if (best && !best.chk) config().oRender.sel(want.section, best.id);
    }
    const parts = {};
    for (const s of selected().filter((p) => !p.attr)) {
      parts[s.section] = parts[s.section] ? `${parts[s.section]}, ${s.name}` : s.name;
    }
    // The CPU fixes the socket. A board or cooler recorded for one CPU cannot be
    // demanded of a PC that may take a different one.
    const cpuVaries = build.some((want) => want.section === "CPU" && want.alternatives?.length);
    const locked = (want) => cpuVaries && ["MOTHERBOARD", "FAN"].includes(want.section);
    Object.assign(window, { alert, confirm });
    return {
      selected: selected(),
      title: config().oSystem.n,
      price: Number(config().oSystem.p),
      missing: build
        .filter((want) => want.required && !locked(want) && !(want.attr ? find(want)?.chk : ids(want).some((id) => find({ ...want, id })?.chk)))
        .map((want) => want.name),
      parts,
    };
  }

  // Floating "Save build" button, shown while recording.
  function record() {
    const box = document.createElement("div");
    box.id = "cp-panel";
    box.style.cssText =
      "position:fixed;right:16px;bottom:16px;z-index:2147483647;background:#fff;color:#000;border:2px solid #000;border-radius:8px;padding:12px;max-width:420px;max-height:70vh;overflow:auto;font:13px sans-serif";
    const button = (label, onClick) => {
      const el = document.createElement("button");
      el.type = "button";
      el.textContent = label;
      el.onclick = onClick;
      return el;
    };
    const start = () =>
      box.replaceChildren("Customize the PC, then ", button("Review build", review));
    const review = () => {
      const parts = selected();
      const rows = parts.map((part) => {
        const label = document.createElement("label");
        label.style.display = "block";
        const check = document.createElement("input");
        check.type = "checkbox";
        check.checked = ["CPU", "VIDEO"].includes(part.section);
        check.onchange = () => (part.required = check.checked);
        check.onchange();
        label.append(check, ` ${part.section}: ${part.name}`);
        if (part.attr) return label;
        const others = document.createElement("details");
        const summary = document.createElement("summary");
        summary.textContent = "Also accept";
        others.append(summary);
        for (const other of partsOf(config().oSections[part.section])) {
          // Section dividers carry a placeholder price of 9999.
          if (other.id === part.id || other.p === 9999) continue;
          const row = document.createElement("label");
          row.style.display = "block";
          const box = document.createElement("input");
          box.type = "checkbox";
          box.onchange = () => {
            const chosen = new Set(part.alternatives);
            if (box.checked) chosen.add(other.id);
            else chosen.delete(other.id);
            part.alternatives = [...chosen];
          };
          row.append(box, ` ${text(other.n)}`);
          others.append(row);
        }
        const slot = document.createElement("div");
        slot.append(label, others);
        return slot;
      });
      box.replaceChildren(
        "Tick the required parts. A PC without them is skipped. If the CPU accepts alternatives, motherboard and cooler follow the CPU.",
        ...rows,
        button("Save build", () => {
          window.cpSaved = parts;
          box.replaceChildren("Saved.");
        }),
        button("Back", start),
      );
    };
    start();
    document.body.append(box);
  }

  window.cp = { apply, record, ready: () => Boolean(config()?.oRunStatus.bInited) };
})();
