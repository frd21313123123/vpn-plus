import { expect, test, type Page } from "@playwright/test";

type Args = Record<string, string>;
type Invoke = (command: string, args: Args) => Promise<unknown>;

async function openEditor(page: Page) {
  const calls: { command: string; args: Args }[] = [];
  const profile = { id: "1", name: "fixture-private-label", server: "proxy.example", port: 80, config: { protocol: "http" } };
  await page.exposeFunction("testInvoke", (command: string, args: Args) => {
    switch (command) {
      case "get_config":
        return { profiles: [], active_profile_id: null, mode: "system_proxy", dns_server: "1.1.1.1" };
      case "get_vpn_status":
        return { status: "disconnected", error: null, upload_speed: 0, download_speed: 0, upload_total: 0, download_total: 0 };
      case "import_profile_string":
      case "import_subscription":
        calls.push({ command, args });
        if ((args.url ?? args.inputStr).includes("bad.example")) throw new Error("fixture-private-error");
        return command === "import_profile_string" ? profile : [profile];
      default:
        return null;
    }
  });
  await page.addInitScript(() => {
    Object.assign(window, {
      __TAURI_INTERNALS__: {
        invoke: (cmd: string, args: Args) => (window as Window & { testInvoke: Invoke }).testInvoke(cmd, args),
        transformCallback: () => 1,
      },
      __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} },
    });
  });
  await page.route(/^https:\/\//, route => route.abort());
  await page.goto("/");
  await page.getByRole("button", { name: "Добавить сервер" }).click();
  return calls;
}

for (const scheme of ["http", "socks5"]) {
  test(`${scheme} profile uses local IPC and never becomes the refresh URL`, async ({ page }) => {
    const calls = await openEditor(page);
    const inputStr = `${scheme}://fixture-login:fixture-password@[2001:db8::1]:8080#fixture-private-label`;
    await page.getByLabel("Ссылка профиля или конфигурация AmneziaWG").fill(inputStr);
    await page.getByRole("button", { name: "Импортировать профиль" }).click();
    await expect(page.getByRole("heading", { name: "Серверы" })).toBeVisible();
    expect(calls).toEqual([{ command: "import_profile_string", args: { inputStr } }]);
    expect(await page.evaluate(() => localStorage.getItem("sub_url"))).toBeNull();
    await expect(page.getByRole("button", { name: "Обновить подписку" })).toHaveCount(0);
    await page.getByRole("button", { name: "Консоль логов" }).click();
    await expect(page.locator(".console-body")).toContainText("Профиль импортирован");
    await expect(page.locator(".console-body")).not.toContainText("fixture-");
  });
}

test("bare HTTP subscriptions persist only on success and refresh through the fetch command", async ({ page }) => {
  const calls = await openEditor(page);
  const url = "http://fixture-login:fixture-password@proxy.example:8080";
  await page.getByRole("button", { name: "Подписка", exact: true }).click();
  await page.getByLabel("Адрес подписки").fill(url);
  await page.getByRole("button", { name: "Загрузить подписку" }).click();
  await expect(page.getByRole("button", { name: "Обновить подписку" })).toBeVisible();
  await page.reload();
  await page.getByRole("button", { name: "Обновить подписку" }).click();
  await expect.poll(() => calls.length).toBe(2);
  await page.getByRole("button", { name: "Добавить сервер" }).click();
  await page.getByRole("button", { name: "Подписка", exact: true }).click();
  const failed = "https://bad.example/private-feed?token=fixture-token";
  await page.getByLabel("Адрес подписки").fill(failed);
  await page.getByRole("button", { name: "Загрузить подписку" }).click();
  await expect(page.getByRole("alert")).toBeVisible();
  expect(calls).toEqual([url, url, failed].map(value => ({ command: "import_subscription", args: { url: value } })));
  expect(await page.evaluate(() => localStorage.getItem("sub_url"))).toBe(url);
  await page.getByRole("button", { name: "Консоль логов" }).click();
  const logs = page.locator(".console-body");
  await expect(logs).toContainText("Импортировано профилей из подписки: 1");
  await expect(logs).toContainText("Не удалось загрузить подписку");
  await expect(logs).not.toContainText(/fixture-|private-feed|proxy\.example|bad\.example/);
});

test("switching tabs keeps the drafts separate and a failed profile never triggers a download", async ({ page }) => {
  const calls = await openEditor(page);
  const inputStr = "http://user:fixture-password@bad.example/feed";
  const profileField = page.getByLabel("Ссылка профиля или конфигурация AmneziaWG");
  await profileField.fill(inputStr);
  await page.getByRole("button", { name: "Подписка", exact: true }).click();
  await expect(page.getByLabel("Адрес подписки")).toHaveValue("");
  await page.getByRole("button", { name: "Профиль", exact: true }).click();
  await expect(profileField).toHaveValue(inputStr);
  await page.getByRole("button", { name: "Импортировать профиль" }).click();
  await expect(page.getByRole("alert")).toBeVisible();
  expect(calls).toEqual([{ command: "import_profile_string", args: { inputStr } }]);
  await page.getByRole("button", { name: "Консоль логов" }).click();
  await expect(page.locator(".console-body")).toContainText("Не удалось импортировать профиль");
  await expect(page.locator(".console-body")).not.toContainText("fixture-");
});

test("a successful subscription can still refresh when browser storage is unavailable", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, "localStorage", {
      get() { throw new DOMException("Storage unavailable", "SecurityError"); },
    });
  });
  const calls = await openEditor(page);
  const url = "https://provider.example/feed";
  await page.getByRole("button", { name: "Подписка", exact: true }).click();
  await page.getByLabel("Адрес подписки").fill(url);
  await page.getByRole("button", { name: "Загрузить подписку" }).click();
  await page.getByRole("button", { name: "Обновить подписку" }).click();
  await expect.poll(() => calls).toEqual([
    { command: "import_subscription", args: { url } },
    { command: "import_subscription", args: { url } },
  ]);
});
