const assert = require("node:assert/strict");
const { pathToFileURL } = require("node:url");
const fs = require("node:fs");
const { execFileSync } = require("node:child_process");
(async () => {
  const browser = await require("playwright")[
    process.argv[2] || "chromium"
  ].launch({ executablePath: process.env.BROWSER_PATH });
  try {
    const p = await browser.newPage({ offline: true, acceptDownloads: true });
    const errors = [];
    p.on("pageerror", (e) => errors.push(e.message));
    p.setDefaultTimeout(5000);
    p.on("dialog", (d) =>
      d.accept(d.type() === "prompt" ? "prueba á.salmon" : undefined),
    );
    const ready = async () =>
      p.waitForFunction(() =>
        document.querySelector("#valid").textContent.includes("Válido"),
      );
    const status = async (str) =>
      p.waitForFunction(
        (s) => document.querySelector("#status").textContent.includes(s),
        str,
      );
    const download = async (f) => {
      const [d] = await Promise.all([p.waitForEvent("download"), f()]);
      return fs.readFileSync(await d.path());
    };
    await p.goto(pathToFileURL("target/studio/Salmon.html").href);
    await ready();
    await p.focus("#next");
    await p.keyboard.press("Enter");
    await status("1/3 · odd");
    await p.click("#prev");
    await status("0/3");
    await p.click("#finish");
    await status("Aceptada");
    const trace = JSON.parse(
      await download(() => p.selectOption("#export", "JSON")),
    );
    const cli = JSON.parse(
      execFileSync(process.env.SALMON || "target/debug/salmon", [
        "trace",
        "examples/dfa.salmon",
        "101",
      ]),
    );
    assert.deepEqual(trace, cli);
    await p.click("#play");
    await p.click("#play");
    await p.click("#cancel");
    await status("Cancelada");
    await p.click("#reset");
    await ready();
    await p.setInputFiles("#file", {
      name: "á b.salmon",
      mimeType: "text/plain",
      buffer: Buffer.from("dfa prueba {\r\ninitial:árbol\r\n}"),
    });
    await p.waitForSelector("#errors button");
    await p.click("#errors button");
    assert.equal(await p.evaluate(() => document.activeElement.id), "source");
    const good =
      "enfa prueba {\ninitial:árbol\nfinal:fin\nárbol:eps=fin\nfin:eps=árbol\n}";
    await p.fill("#source", good);
    await p.fill("#word", "");
    await ready();
    await status("Aceptada");
    assert.equal(await p.locator("#graph circle").count(), 3);
    for (const type of ["SVG", "PNG", "TXT"]) {
      const bytes = await download(() => p.selectOption("#export", type));
      if (type === "PNG") assert.equal(bytes.subarray(1, 4).toString(), "PNG");
      else assert(bytes.toString().includes("árbol"));
    }
    assert.equal((await download(() => p.click("#save"))).toString(), good);
    const session = await download(() => p.click("#session"));
    await p.selectOption("#example", "nfa");
    await ready();
    await p.click("#play");
    await p.fill("#limit", "1");
    await ready();
    await p.click("#finish");
    await status("inconcluso");
    await p.setInputFiles("#file", {
      name: "session.json",
      mimeType: "application/json",
      buffer: session,
    });
    await status("Aceptada");
    assert.equal(await p.inputValue("#source"), good);
    await p.selectOption("#example", "empty");
    await ready();
    await status("Rechazada");
    await p.selectOption("#example", "tokens");
    await ready();
    await p.click("#finish");
    await status("Aceptada");
    await p.fill("#word", "recuperar");
    await ready();
    await p.reload();
    if (await p.isVisible("#recover")) {
      await p.click("#recover");
      await ready();
      assert.equal(await p.inputValue("#word"), "recuperar");
    }
    await p.fill("#source", "nfa vacio {initial:q final:[] q:[]}");
    await ready();
    assert.equal(await p.locator("#graph circle").count(), 1);
    await p.fill("#source", "x".repeat(65537));
    await status("64 KiB");
    const families = [
      ["mealy", "01", "Salida producida", "Salida: 1 0"],
      ["moore", "101", "Salida producida", "even odd odd even"],
      ["npda", "aabb", "Aceptada", "Pila"],
      ["dpda", "(())", "Aceptada", "Pila"],
      ["tm", "01", "Aceptada", "Cinta 0"],
      ["ntm", "", "Aceptada", "Testigo:"],
      ["mtm", "ab", "Aceptada", "Cinta 1"],
    ];
    for (const [example, input, outcome, panel] of families) {
      await p.selectOption("#example", example);
      await p.waitForFunction(
        (name) => document.querySelector("#machine").textContent.startsWith(name),
        example.toUpperCase(),
      );
      await ready();
      await p.fill("#word", input);
      await ready();
      await p.click("#next");
      await p.click("#finish");
      await status(outcome);
      assert((await p.locator("#memory").textContent()).includes(panel));
      const familyTrace = JSON.parse(
        await download(() => p.selectOption("#export", "JSON")),
      );
      const familyCli = JSON.parse(
        execFileSync(process.env.SALMON || "target/debug/salmon", [
          "trace",
          "examples/" + example + ".salmon",
          input,
        ]),
      );
      assert.deepEqual(familyTrace, familyCli);
    }
    await p.selectOption("#example", "ntm");
    await p.waitForFunction(() =>
      document.querySelector("#machine").textContent.startsWith("NTM"),
    );
    await ready();
    assert((await p.locator("#memory").textContent()).includes("Ramas"));
    await p.fill("#limit", "0");
    await ready();
    await p.click("#finish");
    await status("inconcluso");
    await p.fill("#limit", "4096");
    await ready();
    await p.click("#play");
    await p.click("#cancel");
    await status("Cancelada");
    await p.selectOption("#example", "mealy");
    await p.waitForFunction(() =>
      document.querySelector("#machine").textContent.startsWith("MEALY"),
    );
    await ready();
    const familySession = await download(() => p.click("#session"));
    await p.selectOption("#example", "dfa");
    await ready();
    await p.setInputFiles("#file", {
      name: "family-session.json",
      mimeType: "application/json",
      buffer: familySession,
    });
    await ready();
    await p.click("#finish");
    await status("Salida producida");
    assert.equal(await p.inputValue("#word"), "01");
    await p.selectOption("#example", "dfa");
    await ready();
    await p.setViewportSize({ width: 390, height: 840 });
    assert(
      await p.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    );
    assert.deepEqual(errors, []);
    console.log("Offline studio OK", browser.browserType().name());
  } finally {
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
