const { chromium } = require(process.env.PW_PATH || "playwright-core");
const fs = require("node:fs");
async function test() {
  const browser = await chromium.launch({ channel: "msedge", headless: true });
  try {
    const page = await browser.newPage({
      viewport: { width: 850, height: 550 },
    });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.setDefaultTimeout(4500);
    await page.addInitScript(() => {
      const net = {
        listen: true,
        profile: "balanced",
        utp: true,
        port: 0,
        lan: false,
        upnp: false,
      };
      const job = {
        id: "one",
        name: "Debian de prueba",
        dir: "D",
        status: "Activa",
        selected: [0],
        files: [{ name: "test.iso", done: 4096, size: 8192 }],
        peers: 1,
        down: 1000,
        up: 200,
        seen: 19,
      };
      const snapshot = {
        config: {
          net,
          max: 3,
          dir: "D",
          up: 0,
          down: 0,
          notify: true,
          tray: true,
          start: false,
        },
        jobs: [job],
        mapping: [],
        actual: { requested: net, port: 5566, utp: true },
        dht: 5,
        dht6: 3,
        free: 30000,
        health: {
          one: {
            phase: "Esperando autorización",
            useful: 1,
            blocked: 1,
            productive: 0,
            announced: 10,
            pending: 0,
            warning: "60 s sin bloques nuevos",
          },
        },
      };
      window.__TAURI_INTERNALS__ = {
        metadata: {
          currentWindow: { label: "main" },
          currentWebview: { label: "main" },
        },
        transformCallback: () => 1,
        invoke: async (name) =>
          ({
            snapshot,
            get_peer_details: {
              live: [
                {
                  label: "Par 1",
                  down: 0,
                  up: 0,
                  age: 60,
                  flow: {
                    received: 4096,
                    requested: 1,
                    pending: 0,
                    tcp: true,
                    choked: true,
                  },
                },
              ],
              network: {
                peers: {},
                counts: {},
                trackers: {},
                failures: [],
                errors: [],
              },
              events: [[10000, "Prueba"]],
            },
            get_piece_map: { bins: [3, 1], count: [0, 1, 0, 1], stride: 1 },
            get_transfer_history: [
              [1, 10, 2],
              [2, 12, 1],
            ],
          })[name],
      };
    });
    await page.route("http://flow.test/**", (route) => {
      const url = new URL(route.request().url());
      return route.fulfill({
        path: "dist" + (url.pathname === "/" ? "/index.html" : url.pathname),
      });
    });
    await page.goto("http://flow.test");
    await page.getByText("Debian de prueba").click();
    for (const tab of [
      "Resumen",
      "Pares",
      "Trackers",
      "Piezas",
      "Archivos",
      "Registro",
    ]) {
      await page.locator("nav").getByText(tab, { exact: true }).click();
      await page.waitForTimeout(150);
      console.log(
        tab,
        await page
          .locator(".panelbody")
          .evaluate((el) => [
            el.clientHeight,
            el.scrollWidth - el.clientWidth,
            el.innerText.slice(0, 60),
          ]),
      );
    }
    await page.keyboard.press("Escape");
    await page.getByText("Configuración", { exact: true }).click();
    await page
      .getByText("Equilibrado", { exact: false })
      .first()
      .waitFor({ state: "attached" });
    console.log("errors", errors);
    if (errors.length) throw Error(errors.join());
  } finally {
    await browser.close();
  }
}
test().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
