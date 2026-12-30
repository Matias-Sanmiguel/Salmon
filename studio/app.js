"use strict";
const $ = (id) => document.getElementById(id),
  src = $("source"),
  graph = $("graph"),
  word = $("word");
const enc = new TextEncoder(),
  dec = new TextDecoder(),
  key = "salmon.studio.1:" + location.pathname;
const workerURL = URL.createObjectURL(
  new Blob([bundle.worker], { type: "text/javascript" }),
);
const text = {
  Accepted: "Aceptada",
  Rejected: "Rechazada",
  Running: "En curso",
  Limit: "Límite alcanzado · inconcluso",
  Error: "Error de entrada",
  Produced: "Salida producida",
  Stuck: "Detenida sin transición",
};
let revision = 0,
  worker,
  delay,
  clock,
  position = 0,
  result,
  zoom = 1,
  dirty = false,
  name = "dfa.salmon",
  selected = "";
const statusLine = (s) => ($("status").textContent = s);
const session = () => ({
  version: 1,
  source: src.value,
  word: word.value,
  zoom,
  name,
  limit: +$("limit").value,
});
function remember() {
  try {
    localStorage.setItem(key, JSON.stringify(session()));
  } catch {
    $("valid").textContent = "Sin recuperación local";
  }
}
function pause() {
  clearInterval(clock);
  clock = null;
  $("play").textContent = "Reproducir";
}
function stop() {
  pause();
  revision++;
  worker?.terminate();
  clearTimeout(delay);
  result = null;
  position = 0;
  for (const id of ["graph", "tape", "memory", "table", "errors"])
    $(id).replaceChildren();
  $("machine").textContent = "Grafo";
  $("valid").textContent = "";
}
function highlight() {
  const lines = src.value.split("\n");
  $("lines").textContent = lines.map((_, i) => i + 1).join("\n");
  const pre = $("syntax");
  pre.replaceChildren();
  const re =
    /\/\/[^\n]*|"[^"\n]*"|\b(?:dfa|enfa|nfa|mealy|moore|npda|dpda|tm|ntm|mtm|initial|final|eps|alphabet|output|stack|start|accept|reject|blank|tape|tapes)\b/g;
  let i = 0;
  for (const m of src.value.matchAll(re)) {
    pre.append(src.value.slice(i, m.index));
    const span = document.createElement("span");
    span.className = m[0][0] === "/" ? "c" : m[0][0] === '"' ? "s" : "k";
    span.textContent = m[0];
    pre.append(span);
    i = m.index + m[0].length;
  }
  pre.append(src.value.slice(i) + "\n");
  src.onscroll();
}
src.onscroll = () => {
  $("syntax").scrollTop = src.scrollTop;
  $("syntax").scrollLeft = src.scrollLeft;
  $("lines").style.transform = "translateY(-" + src.scrollTop + "px)";
};
function jump(span) {
  const bytes = enc.encode(src.value),
    off = (n) => dec.decode(bytes.slice(0, n)).length;
  src.focus();
  src.setSelectionRange(off(span.start), off(span.end));
  src.scrollTop = Math.max(
    0,
    (src.value.slice(0, off(span.start)).split("\n").length - 3) * 26,
  );
}
function button(parent, label, fn) {
  const b = document.createElement("button");
  b.textContent = label;
  b.onclick = fn;
  parent.append(b);
}
function refresh(edit = false) {
  stop();
  selected = "";
  if (src.value.length <= 65536) {
    src.style.color = "";
    highlight();
  } else {
    $("syntax").replaceChildren();
    $("lines").textContent = "";
    src.style.color = "white";
  }

  if (edit) {
    dirty = true;
    remember();
  }
  $("filename").textContent = name + (dirty ? " *" : "");
  if (!enc.encode(src.value).length) {
    statusLine("Escribí un autómata");
    return;
  }
  if (
    enc.encode(src.value).length > 65536 ||
    enc.encode(word.value).length > 65536
  ) {
    statusLine("Máximo 64 KiB por entrada");
    return;
  }
  if (!$("limit").checkValidity() || !$("limit").value) {
    statusLine("Elegí entre 0 y 4096 pasos");
    return;
  }
  const rev = revision;
  statusLine("Validando…");
  delay = setTimeout(() => {
    worker = new Worker(workerURL);
    worker.onerror = () => {
      if (rev === revision) statusLine("No se pudo iniciar el motor local");
    };
    worker.onmessage = ({ data }) => {
      if (rev !== revision) return;
      worker.terminate();
      result = data;
      if (data.errors) {
        $("valid").textContent = "Revisar";
        statusLine("Corregí el código para continuar");
        for (const e of data.errors) {
          const prefix = dec
            .decode(enc.encode(src.value).slice(0, e.span.start))
            .split("\n");
          button(
            $("errors"),
            prefix.length +
              ":" +
              (Array.from(prefix.at(-1)).length + 1) +
              " · " +
              e.code +
              " " +
              e.message,
            () => jump(e.span),
          );
        }
        return;
      }
      if (!data.model) {
        statusLine(text[data.outcome]);
        return;
      }
      $("valid").textContent = "✓ Válido";
      $("machine").textContent =
        data.model.kind.toUpperCase() + " · " + data.model.name;
      draw();
      show();
    };
    worker.postMessage({
      source: src.value,
      word: word.value,
      limit: +$("limit").value,
      wasm: bundle.wasm,
    });
  }, 130);
}
function svg(parent, tag, attrs = {}, label) {
  const el = document.createElementNS(graph.namespaceURI, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  if (label !== undefined) el.textContent = label;
  parent.append(el);
  return el;
}
function resize() {
  graph.setAttribute("width", 100 * zoom + "%");
  graph.setAttribute("height", 100 * zoom + "%");
}
function draw() {
  const { model: m, spans } = result,
    n = m.states.length;
  const stateLabel = (s) =>
    s +
    (s === m.initial ? " · inicial" : "") +
    ((m.finals || []).includes(s) ? " · final" : "") +
    (m.state_output && m.state_output[m.states.indexOf(s)]
      ? " · out " + m.state_output[m.states.indexOf(s)]
      : "");
  const label = (t) => {
    const input =
      t.input === null
        ? "ε"
        : Array.isArray(t.input)
          ? t.input.join(",")
          : JSON.stringify(t.input);
    if (t.output) return input + "/" + JSON.stringify(t.output);
    if (t.pop)
      return (
        input +
        "/" +
        t.pop +
        " → " +
        (t.push && t.push.length ? t.push.join(" ") : "[]")
      );
    if (t.write) return input + " → " + t.write.join(",");
    return input;
  };
  const nav = (id, span, title) => {
    const fn = () => {
      selected = id;
      jump(span);
      paint();
    };
    button($("table"), title, fn);
    const g = svg(graph, "g", {
      "data-key": id,
      tabindex: "0",
      role: "button",
      "aria-label": title,
    });
    svg(g, "title", {}, title);
    g.onclick = fn;
    g.onkeydown = (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        fn();
      }
    };
    return g;
  };
  graph.replaceChildren();
  $("table").replaceChildren();
  if (n > 80 || m.transitions.reduce((a, t) => a + t.to.length, 0) > 240) {
    svg(
      graph,
      "text",
      { x: 12, y: 40 },
      "Grafo grande. Consultá la lista de estados y transiciones.",
    );
    graph.removeAttribute("viewBox");
    for (const s of m.states.slice(0, 500))
      button($("table"), stateLabel(s), () =>
        jump(spans.states[m.states.indexOf(s)]),
      );
    for (const [i, t] of m.transitions.slice(0, 500).entries())
      button(
        $("table"),
        t.from + " → " + label(t) + " → " + t.to.join(", "),
        () => jump(spans.edges[i]),
      );
    return;
  }
  const marker = svg(svg(graph, "defs"), "marker", {
    id: "arrow",
    markerWidth: 8,
    markerHeight: 8,
    refX: 7,
    refY: 4,
    orient: "auto",
  });
  svg(marker, "path", { d: "M0 0 L8 4 L0 8 Z", fill: "#455976" });
  const r = Math.max(40, ...m.states.map((s) => s.length * 5 + 14)),
    gap = Math.max(
      250,
      r * 3,
      ...m.transitions.map((t) => label(t).length * 10 + 90),
    );
  const radius = n < 2 ? 0 : gap / (2 * Math.sin(Math.PI / n)),
    pad = r + 120;
  const cx = radius + pad,
    cy = n < 3 ? pad + 24 : cx;
  const pts = m.states.map((s, i) => {
    const a = Math.PI + (i * 2 * Math.PI) / n;
    return [cx + radius * Math.cos(a), cy + radius * Math.sin(a)];
  });
  graph.setAttribute("viewBox", [0, 0, cx * 2, cy * 2].join(" "));
  resize();
  const line = (g, d) =>
    svg(g, "path", {
      d,
      stroke: "#455976",
      "stroke-width": 2,
      fill: "none",
      "marker-end": "url(#arrow)",
    });
  const caption = (g, x, y, s) =>
    svg(
      g,
      "text",
      {
        x,
        y,
        "text-anchor": "middle",
        "dominant-baseline": "central",
        "font-family": "monospace",
        "font-size": 16,
        fill: "#16283e",
        stroke: "white",
        "stroke-width": 5,
        "paint-order": "stroke",
        "xml:space": "preserve",
      },
      s,
    );
  const pairs = new Map();
  m.transitions.forEach((t, i) =>
    t.to.forEach((dest) => {
      const a = m.states.indexOf(t.from),
        b = m.states.indexOf(dest),
        k = a + "," + b;
      if (!pairs.has(k)) pairs.set(k, { a, b, ids: [] });
      pairs.get(k).ids.push(i);
    }),
  );
  for (const { a, b, ids } of pairs.values()) {
    const [x, y] = pts[a],
      [u, v] = pts[b],
      g = svg(graph, "g", { "data-edges": ids.join(",") });
    let tx, ty;
    if (a === b) {
      const dir = y > cy + 1 ? 1 : -1,
        h = y + dir * (r + 92);
      line(
        g,
        "M" +
          [x - r * 0.71, y + dir * r * 0.71] +
          " C" +
          [x - r * 1.6, h, x + r * 1.6, h, x + r * 0.71, y + dir * r * 0.71],
      );
      tx = x;
      ty = h - dir * 10;
    } else {
      const d = Math.hypot(u - x, v - y),
        dx = (u - x) / d,
        dy = (v - y) / d;
      const bend = pairs.has(b + "," + a) ? Math.min(76, d * 0.3) : 0;
      const mx = (x + u) / 2 - dy * bend,
        my = (y + v) / 2 + dx * bend;
      const k = r / Math.hypot(mx - x, my - y);
      line(
        g,
        "M" +
          [x + (mx - x) * k, y + (my - y) * k] +
          " Q" +
          [mx, my, u + (mx - u) * k, v + (my - v) * k],
      );
      tx = (x + u + 2 * mx) / 4;
      ty = (y + v + 2 * my) / 4;
    }
    ids.forEach((id, j) => {
      const t = m.transitions[id],
        item = nav(
          "e" + id,
          spans.edges[id],
          t.from + " → " + label(t) + " → " + m.states[b],
        );
      caption(item, tx, ty + 22 * (j - (ids.length - 1) / 2), label(t));
    });
  }
  m.states.forEach((s, i) => {
    const [x, y] = pts[i],
      g = nav("q" + i, spans.states[i], stateLabel(s));
    if (s === m.initial) line(g, "M" + [x - r - 44, y] + " L" + [x - r - 3, y]);
    svg(g, "circle", {
      cx: x,
      cy: y,
      r,
      fill: "white",
      stroke: "#243854",
      "stroke-width": 2,
    });
    if ((m.finals || []).includes(s))
      svg(g, "circle", {
        cx: x,
        cy: y,
        r: r - 6,
        fill: "none",
        stroke: "#243854",
        "stroke-width": 2,
      });
    const title = caption(g, x, y, s);
    title.removeAttribute("stroke");
    svg(
      g,
      "text",
      {
        x,
        y: y + 21,
        "font-size": 11,
        "text-anchor": "middle",
        fill: "#11544f",
      },
      "",
    );
  });
}
function paint() {
  const f = result?.frames?.[position],
    edges = new Set([...(f?.edges || []), ...(f?.epsilon || [])]);
  for (const g of graph.querySelectorAll("[data-key]")) {
    const id = g.dataset.key,
      i = +id.slice(1);
    if (id.startsWith("q")) {
      const active = f?.active.includes(i);
      g.querySelector("circle").setAttribute(
        "fill",
        active ? "#96e6d9" : "white",
      );
      g.querySelector("circle").setAttribute(
        "stroke-width",
        selected === id ? 5 : 2,
      );
      g.lastChild.textContent = active ? "● ACTIVO" : "";
    } else
      g.lastChild.setAttribute(
        "font-weight",
        edges.has(i) || selected === id ? "bold" : "normal",
      );
  }
  for (const g of graph.querySelectorAll("[data-edges]")) {
    const used = g.dataset.edges.split(",").some((x) => edges.has(+x));
    g.firstChild.setAttribute("stroke", used ? "#bb4029" : "#455976");
    g.firstChild.setAttribute("stroke-width", used ? 4 : 2);
  }
}
function show() {
  paint();
  const f = result?.frames?.[position];
  if (!f) {
    statusLine(result?.message || "");
    return;
  }
  const tape = $("tape");
  tape.replaceChildren();
  const start = Math.max(0, f.index - 8);
  if (start) tape.append("…");
  result.word.slice(start, f.index + 12).forEach((s, i) => {
    const t = document.createElement("span");
    t.textContent = s.trim() ? s : JSON.stringify(s);
    t.className =
      start + i === f.index ? "now" : start + i < f.index ? "past" : "";
    tape.append(t);
  });
  if (result.word.length > f.index + 12) tape.append("…");
  if (!result.word.length) tape.append("ε · Palabra vacía");
  const names = f.active.map((i) => result.model.states[i]);
  const memory = $("memory");
  memory.replaceChildren();
  if (f.output)
    memory.append("Salida: " + (f.output.length ? f.output.join(" ") : "ε"));
  if (result.model.stackAlphabet)
    memory.append(
      (memory.childNodes.length ? " · " : "") +
        "Pila (tope a la derecha): " +
        (f.stack && f.stack.length ? f.stack.join(" ") : "∅"),
    );
  if (f.tapes)
    f.tapes.forEach((cells, t) => {
      memory.append(
        (memory.childNodes.length ? " · " : "") +
          "Cinta " +
          t +
          " @" +
          (f.heads ? f.heads[t] : 0) +
          ": " +
          cells.join(" "),
      );
    });
  if (f.branches) memory.append(" · Ramas: " + f.branches);
  if (f.witness)
    memory.append(
      " · Testigo: " + f.witness.map((i) => result.model.states[i]).join(" → "),
    );
  statusLine(
    (text[f.outcome] || f.outcome) +
      " · " +
      f.index +
      "/" +
      result.word.length +
      " · " +
      (names.join(", ") || "∅") +
      ((f.epsilon || []).length ? " · ε × " + f.epsilon.length : ""),
  );
  if (f.outcome !== "Running") pause();
}
function go(n) {
  if (result?.frames) {
    position = Math.max(0, Math.min(n, result.frames.length - 1));
    show();
  }
}
$("play").onclick = () => {
  if (clock) {
    pause();
    return;
  }
  if (!result?.frames) return;
  if (position === result.frames.length - 1) go(0);
  if (result.frames.length === 1) return;
  $("play").textContent = "Pausar";
  clock = setInterval(() => go(position + 1), +$("speed").value);
};
$("speed").onchange = () => {
  if (clock) {
    pause();
    $("play").click();
  }
};
for (const [id, n] of Object.entries({
  prev: () => position - 1,
  next: () => position + 1,

  finish: () => Infinity,
})) {
  $(id).onclick = () => {
    pause();
    go(n());
  };
}
$("cancel").onclick = () => {
  stop();
  statusLine("Cancelada · inconcluso");
};
$("reset").onclick = () => {
  if (!result) return refresh();
  pause();
  go(0);
};
for (const [id, k] of Object.entries({ plus: 1.25, minus: 0.8, fit: 0 })) {
  $(id).onclick = () => {
    zoom = k ? Math.min(24, Math.max(1, zoom * k)) : 1;
    resize();
    remember();
  };
}
src.onclick = () => {
  if (!result?.spans) return;
  const offset = enc.encode(src.value.slice(0, src.selectionStart)).length;
  selected = "";
  for (const [kind, spans] of Object.entries(result.spans)) {
    const i = spans.findIndex((s) => s && s.start <= offset && offset < s.end);
    if (i >= 0) selected = kind[0] === "e" ? "e" + i : "q" + i;
  }
  paint();
};
for (const el of [word, src, $("limit")]) el.oninput = () => refresh(true);
document.onkeydown = (e) => {
  if (e.ctrlKey && e.key === "Enter") $("play").click();
};
function download(blob, file) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = file;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 30000);
}
$("save").onclick = () => {
  const filename = prompt("Nombre de la copia", name);
  if (!filename) return;
  name = filename.replace(/\.salmon$/i, "") + ".salmon";
  download(new Blob([src.value], { type: "text/plain;charset=utf-8" }), name);
  $("filename").textContent = name;
  dirty = false;
  remember();
};
$("session").onclick = () =>
  download(
    new Blob([JSON.stringify(session())], { type: "application/json" }),
    name + ".json",
  );
function restore(s) {
  if (
    s.version !== 1 ||
    typeof s.source !== "string" ||
    typeof s.word !== "string" ||
    typeof s.name !== "string" ||
    enc.encode(s.source).length > 65536 ||
    enc.encode(s.word).length > 65536 ||
    typeof s.zoom !== "number" ||
    !(s.zoom >= 1 && s.zoom <= 24) ||
    !Number.isInteger(s.limit) ||
    s.limit < 0 ||
    s.limit > 4096
  )
    throw Error("Sesión inválida");
  name = s.name;
  word.value = s.word;
  src.value = s.source;
  zoom = +s.zoom;
  $("limit").value = s.limit;
  dirty = false;
  refresh();
}
const replaceOK = () =>
  !dirty || confirm("¿Descartar los cambios sin guardar?");
$("open").onclick = () => $("file").click();
$("file").onchange = async (e) => {
  const file = e.target.files[0];
  e.target.value = "";
  if (!file) return;
  try {
    if (file.size > 800000) throw Error("Archivo demasiado grande");
    const s = new TextDecoder("utf8", { fatal: true }).decode(
      await file.arrayBuffer(),
    );
    if (!replaceOK()) return;
    if (file.name.toLowerCase().endsWith(".json")) restore(JSON.parse(s));
    else {
      if (file.size > 65536) throw Error("Máximo 64 KiB");
      name = file.name;
      src.value = s;
      zoom = 1;
      $("limit").value = 4096;
      dirty = false;
      refresh();
    }
  } catch (e) {
    alert(e.message);
  }
};
try {
  const last = localStorage.getItem(key);
  if (last) {
    $("recover").hidden = false;
    $("recover").onclick = () => {
      if (replaceOK()) {
        try {
          restore(JSON.parse(last));
          dirty = true;
        } catch {
          alert("No se pudo recuperar el borrador");
        }
      }
    };
  }
} catch {}
window.onbeforeunload = (e) => {
  if (dirty) {
    e.preventDefault();
    e.returnValue = true;
  }
};
for (const id in bundle.examples)
  $("example").add(new Option(id + ".salmon", id));
$("example").onchange = (e) => {
  const id = e.target.value;
  e.target.value = "";
  if (!id || !replaceOK()) return;
  name = id + ".salmon";
  src.value = bundle.examples[id];
  word.value =
    {
      dfa: "101",
      enfa: "aa",
      nfa: "baba",
      tokens: 'open "end marker"',
      mealy: "01",
      moore: "101",
      npda: "aabb",
      dpda: "(())",
      tm: "01",
      ntm: "",
      mtm: "ab",
      "npda-cycle": "",
    }[id] ||
    "";
  zoom = 1;
  $("limit").value = 4096;
  dirty = false;
  refresh();
};
$("export").onchange = async (e) => {
  const type = e.target.value;
  e.target.value = "";
  if (!result?.frames) {
    statusLine("Validá el modelo y la palabra antes de exportar");
    return;
  }
  const file = name + "." + type.toLowerCase();
  if (type === "JSON" || type === "TXT") {
    const lines = [
      result.model.name,
      JSON.stringify(result.word),
      ...result.frames.map(
        (f) =>
          f.index +
          " · " +
          f.active.map((i) => result.model.states[i]).join(", ") +
          " · ε × " +
          (f.epsilon || []).length +
          (f.output ? " · out " + f.output.join(" ") : "") +
          (f.stack ? " · pila " + f.stack.join(" ") : "") +
          (f.witness
            ? " · testigo " +
              f.witness.map((i) => result.model.states[i]).join(" → ")
            : "") +
          " · " +
          (text[f.outcome] || f.outcome),
      ),
    ];
    download(
      new Blob([type === "JSON" ? JSON.stringify(result) : lines.join("\n")]),
      file,
    );
    return;
  }
  const copy = graph.cloneNode(true),
    box = graph.viewBox.baseVal;
  if (!box.width || !graph.hasAttribute("viewBox")) {
    statusLine("Grafo demasiado grande para exportar");
    return;
  }
  const k = Math.min(+$("scale").value, 4096 / Math.max(box.width, box.height));
  const w = Math.ceil(box.width * k),
    h = Math.ceil(box.height * k);
  copy.setAttribute("width", w);
  copy.setAttribute("height", h);
  copy.prepend(
    svg(copy, "rect", {
      width: box.width,
      height: box.height,
      fill: $("bg").value,
    }),
  );
  const blob = new Blob([new XMLSerializer().serializeToString(copy)], {
    type: "image/svg+xml",
  });
  if (type === "SVG") {
    download(blob, file);
    return;
  }
  const img = new Image(),
    canvas = document.createElement("canvas");
  canvas.width = w;
  canvas.height = h;
  img.src = URL.createObjectURL(blob);
  try {
    await img.decode();
    canvas.getContext("2d").drawImage(img, 0, 0);
    canvas.toBlob((b) =>
      b ? download(b, file) : statusLine("No se pudo generar el PNG"),
    );
  } catch {
    statusLine("Error al exportar PNG");
  } finally {
    URL.revokeObjectURL(img.src);
  }
};
src.value = bundle.examples.dfa;
refresh();
