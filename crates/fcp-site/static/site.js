// Pages work without this script; its controls stay hidden unless it runs.
(() => {
  const root = document.documentElement.dataset.root || "";
  const go = (href) => {
    location.href = root + href;
  };

  // Pages rebuild hourly, only after collection succeeds.
  const built = Number(document.documentElement.dataset.built);
  const hours = Math.floor((Date.now() / 1000 - built) / 3600);
  const stale = document.querySelector(".stale");
  if (stale && hours >= 3) {
    const age = hours < 48 ? `${hours} hours` : `${Math.floor(hours / 24)} days`;
    stale.textContent = `Last rebuilt ${age} ago, though it should be hourly: this data may be out of date.`;
    stale.hidden = false;
  }

  const pick = document.querySelector(".style-pick");
  if (pick) {
    const select = pick.querySelector("select");
    select.value = document.documentElement.dataset.style || "";
    if (select.selectedIndex < 0) select.value = "";
    select.addEventListener("change", () => {
      const style = select.value;
      try {
        if (style) localStorage.setItem("style", style);
        else localStorage.removeItem("style");
      } catch {}
      if (style) document.documentElement.dataset.style = style;
      else delete document.documentElement.dataset.style;
    });
    pick.hidden = false;
  }

  const toggle = document.querySelector("button.theme");
  if (toggle) {
    const html = document.documentElement;
    const system = matchMedia("(prefers-color-scheme: dark)");
    const dark = () => (html.dataset.theme || (system.matches ? "dark" : "light")) === "dark";
    const show = () => toggle.setAttribute("aria-pressed", dark());
    toggle.addEventListener("click", () => {
      const next = dark() ? "light" : "dark";
      // Choosing what the system already wants goes back to following it.
      const follow = next === (system.matches ? "dark" : "light");
      try {
        if (follow) localStorage.removeItem("theme");
        else localStorage.setItem("theme", next);
      } catch {}
      if (follow) delete html.dataset.theme;
      else html.dataset.theme = next;
      show();
    });
    system.addEventListener("change", show);
    show();
    toggle.hidden = false;
  }

  // Cells sort by `data-sort` if set, else by text; "1,823d" sorts as a number.
  const sortKey = (cell) => {
    const text = (cell?.dataset.sort ?? cell?.textContent ?? "").trim();
    return text === "—" ? "" : text;
  };
  const asNumber = (s) => (/^-?[\d,]+(\.\d+)?d?$/.test(s) ? Number(s.replace(/[,d]/g, "")) : null);
  for (const table of document.querySelectorAll("table.t")) {
    const body = table.tBodies[0];
    const head = table.tHead?.rows[0];
    if (!body || !head || body.rows.length < 2) continue;
    [...head.cells].forEach((th, i) => {
      if (th.hasAttribute("data-nosort")) return;
      const button = document.createElement("button");
      button.type = "button";
      button.className = "sort";
      button.append(...th.childNodes);
      th.append(button);
      button.addEventListener("click", () => {
        const up = th.getAttribute("aria-sort") !== "ascending";
        for (const cell of head.cells) cell.removeAttribute("aria-sort");
        th.setAttribute("aria-sort", up ? "ascending" : "descending");
        const rows = [...body.rows].sort((a, b) => {
          const x = sortKey(a.cells[i]);
          const y = sortKey(b.cells[i]);
          // Blanks go last either way.
          if (x === "" || y === "") return (x === "") - (y === "");
          const [nx, ny] = [asNumber(x), asNumber(y)];
          const order = nx !== null && ny !== null ? nx - ny : x.localeCompare(y, undefined, { numeric: true });
          return up ? order : -order;
        });
        body.append(...rows);
      });
    });
  }

  const form = document.querySelector("form.find");
  if (form) setUpFind(form);

  function setUpFind(form) {
    const input = form.elements.q;
    const list = form.querySelector('[role="listbox"]');
    const LIMITS = { fcps: 6, people: 3, teams: 3 };
    let index;
    let results = [];
    let active = -1;

    // Fetched on first use, so pages that never search never download it.
    const load = () => {
      index ??= fetch(root + "search.json").then((response) => response.json());
      return index;
    };

    // `4032`, `#4032`, `rfcs#4032`, `rust-lang/rfcs#4032` or a GitHub URL.
    const parseRef = (q) => {
      const url = q.match(/github\.com\/([^/\s]+\/[^/\s]+)\/(?:issues|pull)\/(\d+)/);
      if (url) return { repo: url[1].toLowerCase(), number: url[2] };
      const ref = q.match(/^(?:([\w.-]+(?:\/[\w.-]+)?)#)?#?(\d+)$/);
      if (!ref) return null;
      return { repo: ref[1]?.toLowerCase(), number: ref[2] };
    };
    const refMatches = (fcp, ref) => {
      const [repo, number] = fcp.ref.toLowerCase().split("#");
      if (number !== ref.number) return false;
      if (!ref.repo) return true;
      return ref.repo.includes("/") ? repo === ref.repo : repo.endsWith("/" + ref.repo);
    };

    const search = (data, raw) => {
      const q = raw.trim();
      if (!q) return [];
      const ref = parseRef(q);
      if (ref) {
        const fcps = data.fcps.filter((f) => refMatches(f, ref)).slice(0, LIMITS.fcps);
        if (fcps.length === 0) {
          const what = ref.repo ? `${ref.repo}#${ref.number}` : `#${ref.number}`;
          return [{ kind: "none", text: `No FCP on ${what}` }];
        }
        return fcps.map((f) => ({ kind: "fcps", item: f }));
      }
      const words = q.replace(/^@/, "").toLowerCase().split(/\s+/);
      const has = (...fields) => {
        const text = fields.join(" ").toLowerCase();
        return words.every((w) => text.includes(w));
      };
      const term = words.join(" ");
      const pick = (kind, items, fields, exact = () => false) =>
        items
          .filter((x) => has(...fields(x)))
          .sort((a, b) => exact(b) - exact(a))
          .slice(0, LIMITS[kind])
          .map((item) => ({ kind, item }));
      // Teams and people are few and exact, so they go above the many FCP titles.
      return [
        ...pick(
          "teams",
          data.teams,
          (t) => [t.name, t.href],
          (t) => t.name.toLowerCase() === term || t.href.toLowerCase().endsWith(`/t-${term}/`),
        ),
        ...pick(
          "people",
          data.people,
          (p) => [p.login, p.name],
          (p) => p.login.toLowerCase() === term || p.name.toLowerCase() === term,
        ),
        ...pick("fcps", data.fcps, (f) => [f.title, f.short]),
      ];
    };

    const HEADINGS = { fcps: "FCPs", people: "People", teams: "Teams" };
    const render = () => {
      list.replaceChildren();
      let kind;
      results.forEach((r, i) => {
        if (r.kind === "none") {
          const li = document.createElement("li");
          li.className = "none";
          li.textContent = r.text;
          list.append(li);
          return;
        }
        if (r.kind !== kind) {
          kind = r.kind;
          const heading = document.createElement("li");
          heading.className = "group";
          heading.setAttribute("role", "presentation");
          heading.textContent = HEADINGS[kind];
          list.append(heading);
        }
        const li = document.createElement("li");
        li.id = "find-result-" + i;
        li.setAttribute("role", "option");
        li.setAttribute("aria-selected", String(i === active));
        const main = document.createElement("span");
        main.className = "main";
        const sub = document.createElement("span");
        sub.className = "sub";
        if (r.kind === "fcps") {
          main.textContent = r.item.title;
          const chip = document.createElement("span");
          chip.className = "chip " + r.item.chip;
          chip.textContent = r.item.status;
          main.append(" ", chip);
          sub.textContent = `${r.item.short} · ${r.item.teams}`;
        } else if (r.kind === "people") {
          main.textContent = r.item.name;
          sub.textContent = r.item.name === r.item.login ? "" : r.item.login;
        } else {
          main.textContent = r.item.name;
        }
        li.append(main, sub);
        li.addEventListener("pointerdown", (event) => event.preventDefault());
        li.addEventListener("click", () => go(r.item.href));
        list.append(li);
      });
      const open = results.length > 0;
      list.hidden = !open;
      input.setAttribute("aria-expanded", String(open));
      const current = document.getElementById("find-result-" + active);
      if (current) {
        input.setAttribute("aria-activedescendant", current.id);
        current.scrollIntoView({ block: "nearest" });
      } else {
        input.removeAttribute("aria-activedescendant");
      }
    };

    const update = async () => {
      const data = await load();
      if (document.activeElement !== input) return;
      results = search(data, input.value);
      active = results.findIndex((r) => r.kind !== "none");
      render();
    };
    const close = () => {
      results = [];
      active = -1;
      render();
    };

    // Refocusing after Escape should restore matches for the retained query.
    const refresh = () => update().catch(() => {});
    input.addEventListener("focus", refresh);
    input.addEventListener("input", refresh);
    input.addEventListener("blur", close);
    input.addEventListener("keydown", (event) => {
      const choices = results.map((r, i) => (r.kind === "none" ? -1 : i)).filter((i) => i >= 0);
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        if (choices.length === 0) return;
        event.preventDefault();
        const at = choices.indexOf(active);
        const step = event.key === "ArrowDown" ? 1 : -1;
        active = choices[(at + step + choices.length) % choices.length];
        render();
      }
    });
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      const chosen = results[active];
      if (chosen && chosen.kind !== "none") go(chosen.item.href);
    });
    const disclosure = form.closest("details");
    disclosure.hidden = false;
    const focusSearch = () => {
      input.focus();
      input.select();
    };
    disclosure.addEventListener("toggle", () => {
      if (disclosure.open) focusSearch();
    });
    disclosure.addEventListener("focusout", (event) => {
      if (event.relatedTarget && !disclosure.contains(event.relatedTarget)) disclosure.open = false;
    });
    document.addEventListener("keydown", (event) => {
      if (event.key === "/" && !event.ctrlKey && !event.metaKey && !event.altKey && !event.target.matches("input, select, textarea")) {
        event.preventDefault();
        if (disclosure.open) focusSearch();
        else disclosure.open = true;
      } else if (event.key === "Escape" && disclosure.open) {
        event.preventDefault();
        disclosure.open = false;
        disclosure.querySelector("summary").focus();
      }
    });
    document.addEventListener("click", (event) => {
      if (!disclosure.contains(event.target)) disclosure.open = false;
    });
  }

  const view = document.querySelector("[data-view]");
  if (view) setUpList(view);

  // Charts carry native tooltips; show them at once instead of after the browser's delay.
  const charts = [...document.querySelectorAll(".viz, table.heat, table.bars-table, .journey, .hist, .ranks")];
  if (charts.length) {
    for (const chart of charts) {
      for (const title of chart.querySelectorAll("title")) {
        title.parentElement.dataset.tip = title.textContent;
        title.remove();
      }
      for (const el of chart.querySelectorAll("[title]")) {
        el.dataset.tip = el.title;
        el.removeAttribute("title");
      }
    }
    const tip = document.createElement("div");
    tip.className = "tip";
    tip.hidden = true;
    document.body.append(tip);
    const show = (event) => {
      const el = event.target.closest?.("[data-tip]");
      if (!el || !charts.some((chart) => chart.contains(el))) {
        tip.hidden = true;
        return;
      }
      tip.textContent = el.dataset.tip;
      tip.hidden = false;
      const { width, height } = tip.getBoundingClientRect();
      const below = event.clientY + 18 + height < innerHeight;
      tip.style.left = Math.max(8, Math.min(event.clientX + 14, innerWidth - width - 8)) + "px";
      tip.style.top = (below ? event.clientY + 18 : event.clientY - height - 12) + "px";
    };
    document.addEventListener("pointermove", show);
    document.addEventListener("pointerdown", show);
    addEventListener("scroll", () => (tip.hidden = true), { passive: true });
  }

  // Line charts: follow the pointer with a rule, and a dot on each line.
  const svgNs = "http://www.w3.org/2000/svg";
  const svgEl = (name, attrs) => {
    const el = document.createElementNS(svgNs, name);
    for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
    return el;
  };
  for (const svg of document.querySelectorAll("svg.viz:has([data-ys])")) {
    const cross = svgEl("g", { class: "cross" });
    cross.style.display = "none";
    svg.append(cross);
    svg.addEventListener("pointerover", (event) => {
      const hit = event.target.closest("[data-ys]");
      if (!hit) return;
      const x = hit.dataset.x;
      const top = Number(hit.getAttribute("y"));
      const bottom = top + Number(hit.getAttribute("height"));
      cross.replaceChildren(
        svgEl("line", { x1: x, x2: x, y1: top, y2: bottom }),
        ...hit.dataset.ys.split(" ").map((y) => svgEl("circle", { cx: x, cy: y, r: 4 })),
      );
      cross.style.display = "";
    });
    svg.addEventListener("pointerleave", () => (cross.style.display = "none"));
  }

  // One team picked across a page's charts, kept in the URL as #team=.
  const picks = [...document.querySelectorAll("[data-team-pick] input")];
  const teamed = charts.filter((chart) => chart.querySelector("[data-team]"));
  if (picks.length || teamed.length) {
    const pickTeam = (team) => {
      const known = picks.some((input) => input.value === team);
      for (const input of picks) input.checked = input.value === (known ? team : "");
      for (const chart of teamed) {
        let picked = false;
        for (const el of chart.querySelectorAll("[data-team]")) {
          el.classList.toggle("picked", el.dataset.team === team);
          picked ||= el.dataset.team === team;
        }
        chart.classList.toggle("has-pick", picked);
      }
      history.replaceState(history.state, "", team ? "#team=" + encodeURIComponent(team) : location.pathname + location.search);
    };
    const fromHash = () => decodeURIComponent(/^#team=(.+)$/.exec(location.hash)?.[1] ?? "");
    for (const input of picks) input.addEventListener("change", () => pickTeam(input.value));
    for (const chart of teamed) {
      chart.classList.add("has-teams");
      chart.addEventListener("click", (event) => {
        const row = event.target.closest("[data-team]");
        if (!row || event.target.closest("a")) return;
        pickTeam(row.classList.contains("picked") ? "" : row.dataset.team);
      });
    }
    addEventListener("hashchange", () => {
      if (location.hash.startsWith("#team=")) pickTeam(fromHash());
    });
    if (fromHash()) pickTeam(fromHash());
  }

  // The week chart is in UTC; offer the reader's own time zone, to the hour.
  const zoneButton = document.querySelector("button.tz");
  const shift = Math.round(-new Date().getTimezoneOffset() / 60);
  if (zoneButton && shift !== 0) {
    const days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    const zone = Intl.DateTimeFormat().resolvedOptions().timeZone || "your time zone";
    let local = false;
    zoneButton.hidden = false;
    zoneButton.addEventListener("click", () => {
      local = !local;
      const by = local ? shift : 0;
      for (const svg of document.querySelectorAll("svg.week")) {
        const [left, top, cell] = ["left", "top", "cell"].map((k) => Number(svg.dataset[k]));
        for (const rect of svg.querySelectorAll("rect[data-day]")) {
          const at = (((Number(rect.dataset.day) * 24 + Number(rect.dataset.hour) + by) % 168) + 168) % 168;
          const [day, hour] = [Math.floor(at / 24), at % 24];
          rect.setAttribute("x", left + hour * cell + 1);
          rect.setAttribute("y", top + day * cell + 1);
          const hh = String(hour).padStart(2, "0");
          const tip = `${days[day]} ${hh}:00–${hh}:59 ${local ? zone : "UTC"}: ${rect.dataset.count} ${svg.dataset.what}`;
          if (rect.dataset.tip !== undefined) rect.dataset.tip = tip;
          else rect.querySelector("title").textContent = tip;
        }
      }
      for (const el of document.querySelectorAll(".week-zone")) el.textContent = local ? zone : "UTC";
      zoneButton.textContent = local ? "Show in UTC" : "Show in my time zone";
    });
  }

  // Remember the list URL, including filters, without adding it to shared issue links.
  const back = document.querySelector("[data-back]");
  if (back && document.referrer) {
    const from = new URL(document.referrer);
    const base = new URL(root, location.href);
    if (from.origin === base.origin && from.pathname.startsWith(base.pathname)) {
      const [section, name] = from.pathname.slice(base.pathname.length).split("/");
      const sections = { "": "Overview", teams: "Teams", people: "People", concerns: "Concerns", followup: "Follow-up" };
      if (Object.hasOwn(sections, section)) {
        back.href = from.href;
        back.textContent = sections[section];
        if (section === "people" && name) back.textContent = "@" + name;
        if (section === "teams" && name) back.textContent = name.replace(/^T-/, "");
        if (history.state?.from === from.href) back.textContent = history.state.label;
        else {
          try {
            const source = JSON.parse(sessionStorage.getItem("fcp-source"));
            if (source?.from === from.href && source.to === location.href) {
              sessionStorage.removeItem("fcp-source");
              back.textContent = source.label;
              history.replaceState(source, "");
            }
          } catch {}
        }
        back.addEventListener("click", (event) => {
          if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey || !history.state?.from) return;
          event.preventDefault();
          history.back();
        });
      }
    }
  }

  function setUpList(view) {
    const kind = view.dataset.view;
    const directory = kind === "teams" || kind === "people";
    const controls = [...view.querySelectorAll("[name]")];
    const fields = Object.fromEntries(controls.map((el) => [el.name, el]));
    const { team, sort, only, roster, inactive } = fields;
    const tabs = [...view.querySelectorAll("[data-panel]")];
    const rows = [...view.querySelectorAll("tbody tr")];
    const status = view.querySelector("[role=status]");
    const empty = view.querySelector(".empty");
    const params = new URLSearchParams(location.search);
    if (kind === "concerns" && location.hash.startsWith("#team=") && !params.has("team")) {
      params.set("team", location.hash.slice(6));
      history.replaceState(history.state, "", location.pathname + "?" + params);
    }
    const headers = [...view.querySelectorAll("thead th")];
    const groups = [...view.querySelectorAll("section.group")];
    const cmp = new Intl.Collator("en", { sensitivity: "base", numeric: true });
    const matches = (values, value) => !value || values.toLowerCase().split(" ").includes(value.toLowerCase());
    const count = (n, singular, plural = singular + "s") => n + " " + (n === 1 ? singular : plural);
    const panelMatches = (row, panel) => {
      const d = row.dataset;
      switch (panel) {
        case "running": return !!d.ends;
        case "proposed": return !d.ends;
        case "sign": return Number(d.need) > 0;
        case "concern": return Number(d.concerns) > 0;
        default: return true;
      }
    };
    let panel = tabs.find((tab) => tab.dataset.panel === params.get("panel"))?.dataset.panel || "all";
    // Each overview tab has its own default order; a reader's own choice survives switching tabs.
    const tabSort = { all: "soon", proposed: "new", running: "soon" };
    const sortDefault = () => (kind === "overview" ? tabSort[panel] : defaults.get(sort));
    const setPanel = (next) => {
      if (kind === "overview" && (sort.value === tabSort[panel] || next === "running")) sort.value = tabSort[next];
      panel = next;
    };

    // Column buttons and the narrow-screen sort menu share one selected order.
    if (directory || kind === "concerns") {
      if (!directory) {
        for (const i of [3, 0, 1, 2, 4]) {
          for (const dir of ["asc", "desc"]) {
            sort.add(new Option(headers[i].textContent + (dir === "asc" ? " (ascending)" : " (descending)"), i + "-" + dir));
          }
        }
        const i = headers.findIndex((th) => th.hasAttribute("aria-sort"));
        if (i >= 0) sort.value = i + (headers[i].getAttribute("aria-sort") === "ascending" ? "-asc" : "-desc");
      }
      headers.forEach((th, i) => {
        if (directory && i > 0) return;
        // Keep the column name when the narrow layout hides its sort button.
        const label = document.createElement("span");
        label.className = "mobile";
        label.textContent = th.textContent;
        const button = document.createElement("button");
        button.className = "sort";
        button.append(...th.childNodes);
        th.append(label, button);
        button.onclick = () => {
          const desc = th.getAttribute("aria-sort") === "ascending";
          sort.value = directory ? (desc ? "desc" : "name") : i + (desc ? "-desc" : "-asc");
          update();
        };
      });
    }

    const defaults = new Map(controls.map((el) => [el, el.value]));
    for (const el of controls) {
      const value = params.get(el.name);
      if (el.type === "checkbox") el.checked = value === "1";
      else if (value !== null && (!el.options || [...el.options].some((o) => o.value === value))) el.value = value;
      el.addEventListener(el.type === "search" ? "input" : "change", () => {
        if (el === team && roster) roster.checked = false;
        update();
      });
    }
    if (kind === "overview" && !params.has("sort")) sort.value = sortDefault();

    // A person's current membership and their involvement in older proposals can differ.
    function tasks(row) {
      const scope = team.value;
      if (!matches(row.dataset.teams, scope) && (roster.checked || !matches(row.dataset.involved, scope))) return false;
      const counts = { review: 0, owns: 0, author: 0 };
      const details = row.querySelector("details");
      if (details) {
        for (const task of details.querySelectorAll("[data-kind]")) {
          task.hidden = !matches(task.dataset.teams, scope);
          if (!task.hidden) counts[task.dataset.kind]++;
        }
        const labels = [
          counts.review && count(counts.review, "review"),
          counts.owns && count(counts.owns, "concern"),
          counts.author && count(counts.author, "proposal"),
        ].filter(Boolean);
        details.hidden = !labels.length;
        details.previousElementSibling.hidden = !!labels.length;
        details.querySelector("summary").textContent = labels.join(" / ");
      }
      row.dataset.work = counts.review + counts.owns;
      return !fields.role.value || counts[fields.role.value] > 0;
    }

    function orderRows() {
      const key = sort.value;
      let compare;
      if (directory) {
        const byName = (a, b) => cmp.compare(a.dataset.name, b.dataset.name);
        compare = (a, b) => {
          if (key === "work" || key === "step") return b.dataset[key] - a.dataset[key] || byName(a, b);
          return key === "desc" ? -byName(a, b) : byName(a, b);
        };
        if (key === "name" || key === "desc") headers[0].setAttribute("aria-sort", key === "name" ? "ascending" : "descending");
        else headers[0].removeAttribute("aria-sort");
      } else if (kind === "concerns") {
        const [i, dir] = key.split("-");
        for (const th of headers) th.removeAttribute("aria-sort");
        headers[i].setAttribute("aria-sort", dir === "asc" ? "ascending" : "descending");
        compare = (a, b) => cmp.compare(sortKey(a.cells[i]), sortKey(b.cells[i])) * (dir === "asc" ? 1 : -1);
      } else {
        compare = (a, b) => {
          if (key === "soon") return (a.dataset.ends || Number.MAX_SAFE_INTEGER) - (b.dataset.ends || Number.MAX_SAFE_INTEGER) || b.dataset.date - a.dataset.date;
          if (key === "many") return b.dataset.concerns - a.dataset.concerns;
          return (a.dataset.date - b.dataset.date) * (key === "new" ? -1 : 1);
        };
      }
      const ordered = [...rows].sort(compare);
      const body = view.querySelector("tbody");
      if (ordered.some((row, i) => row !== body.rows[i])) body.append(...ordered);
    }

    function showGroup(group) {
      const more = group.querySelector(".more-rows");
      const visible = [...group.querySelectorAll("tbody tr")].filter((r) => !r.hidden);
      group.hidden = !visible.length;
      group.querySelector("small").textContent = visible.length;
      more.hidden = visible.length <= 4;
      const extra = visible.slice(3);
      const fold = () => {
        const expanded = more.getAttribute("aria-expanded") === "true";
        more.textContent = expanded ? "Show fewer" : "Show all " + visible.length;
        extra.forEach((r) => r.hidden = !more.hidden && !expanded);
      };
      more.onclick = () => {
        const expand = more.getAttribute("aria-expanded") !== "true";
        more.setAttribute("aria-expanded", expand);
        fold();
        if (expand) extra[0].querySelector("a.title").focus();
        else more.scrollIntoView({ block: "nearest" });
      };
      fold();
    }

    function update() {
      if (roster) {
        roster.parentElement.hidden = !team.value;
        inactive.parentElement.hidden = !!team.value;
      }
      const filtered = rows.filter((row) => {
        const d = row.dataset;
        if ("inactive" in d && !inactive.checked && !team?.value) return false;
        if (kind === "people" && !tasks(row)) return false;
        if (kind !== "people" && team?.value && !matches(d.teams, team.value)) return false;
        return !(only?.checked && d.remaining !== "0");
      });
      for (const tab of tabs) {
        tab.setAttribute("aria-pressed", panel === tab.dataset.panel);
        tab.querySelector("span").textContent = filtered.filter((r) => panelMatches(r, tab.dataset.panel)).length;
      }
      const shown = new Set(filtered.filter((r) => panelMatches(r, panel)));
      for (const row of rows) row.hidden = !shown.has(row);
      if (sort) orderRows();
      if (status) {
        const n = shown.size;
        status.textContent = { teams: count(n, "team"), people: count(n, "person", "people"),
          concerns: count(n, "concern"), overview: count(n, "issue") }[kind];
      }
      empty.hidden = shown.size > 0;
      for (const group of groups) showGroup(group);
      const next = new URLSearchParams();
      for (const el of controls) {
        if (el.type === "checkbox" ? el.checked : el.value !== (el === sort ? sortDefault() : defaults.get(el))) next.set(el.name, el.type === "checkbox" ? "1" : el.value);
      }
      if (panel !== "all") next.set("panel", panel);
      const search = next.size ? "?" + next : "";
      if (search !== location.search) history.replaceState(history.state, "", location.pathname + search + location.hash);
    }

    for (const tab of tabs) tab.onclick = () => {
      setPanel(tab.dataset.panel);
      update();
    };
    for (const el of view.querySelectorAll(".controls, .tabs, .order select")) el.hidden = false;
    const disclosures = [...view.querySelectorAll("details, .more-rows")];
    for (const i of history.state?.expanded || []) {
      const el = disclosures[i];
      if (el?.matches("details")) el.open = true;
      else el?.setAttribute("aria-expanded", "true");
    }
    update();
    document.addEventListener("click", (event) => {
      const link = event.target.closest("a");
      if (!link || !link.href.startsWith(new URL(root + "fcp/", location.href).href)) return;
      const expanded = disclosures.flatMap((el, i) => el.open || el.getAttribute("aria-expanded") === "true" ? [i] : []);
      history.replaceState({ expanded }, "");
      if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
      const label = view.dataset.origin || document.querySelector(".nav [aria-current]").firstChild.textContent.trim();
      try { sessionStorage.setItem("fcp-source", JSON.stringify({ from: location.href, label, to: link.href })); } catch {}
    });
  }
})();
