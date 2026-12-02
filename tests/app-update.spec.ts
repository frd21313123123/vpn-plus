import { expect, test } from "@playwright/test";

test("startup and the settings button share a single retryable application update", async ({ page }) => {
  await page.addInitScript(() => {
    let calls = 0;
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        transformCallback: () => 1,
        invoke: async (cmd: string, args: { allowDisconnect?: boolean; onProgress?: { onmessage: (event: unknown) => void } }) => {
          if (cmd === "plugin:app|version") return "0.2.0";
          if (cmd === "get_config") return { profiles: [], active_profile_id: null, mode: "system_proxy", dns_server: "1.1.1.1" };
          if (cmd === "get_vpn_status") return { status: "disconnected" };
          if (cmd !== "update_application") return null;
          calls++;
          if (args.allowDisconnect !== (calls === 4)) throw new Error("Unexpected VPN disconnect permission");
          if (calls === 1) return { status: "no_release" };
          if (calls === 2) throw new Error("Сеть недоступна");
          if (calls === 3) {
            args.onProgress!.onmessage({ phase: "downloading", version: "0.3.0", percent: 45 });
            return new Promise(resolve => {
              Object.assign(window, { finishUpdate: () => resolve({ status: "disconnect_first", version: "0.3.0" }) });
            });
          }
          return { status: "up_to_date" };
        },
      },
      __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} },
    });
  });
  await page.goto("/");
  await page.getByRole("button", { name: "Настройки", exact: true }).click();
  const status = page.locator(".app-update-settings").getByRole("status");
  const check = page.getByRole("button", { name: "Проверить и обновить" });

  await expect(status).toContainText("пока нет опубликованных");
  await check.click();
  await expect(status).toContainText("Сеть недоступна");
  await check.click();
  await expect(status).toContainText("45%");
  await expect(check).toBeDisabled();
  await page.evaluate(() => (window as Window & { finishUpdate: () => void }).finishUpdate());
  await expect(status).toContainText("VPN подключён");
  await page.getByRole("button", { name: "Обновить с отключением VPN" }).click();
  await expect(status).toContainText("актуальная версия");
});
