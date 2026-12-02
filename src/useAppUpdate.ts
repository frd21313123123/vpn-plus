import { useCallback, useEffect, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";

type UpdateProgress =
  | { phase: "downloading"; version: string; percent: number }
  | { phase: "installing"; version: string };

type UpdateOutcome =
  | { status: "no_release" | "up_to_date" }
  | { status: "disconnect_first" | "restarting"; version: string };

type UpdateState = {
  phase: "idle" | "checking" | "downloading" | "installing" | "done" | "deferred" | "error";
  message: string;
};

export function useAppUpdate() {
  const [version, setVersion] = useState("");
  const [state, setState] = useState<UpdateState>({
    phase: "idle",
    message: "VPN Plus проверяет новые версии при запуске.",
  });
  const inFlight = useRef(false);
  const started = useRef(false);

  const run = useCallback(async (allowDisconnect = false) => {
    if (inFlight.current) return;
    inFlight.current = true;
    setState({ phase: "checking", message: "Проверяем релизы на GitHub…" });
    try {
      const progress = new Channel<UpdateProgress>();
      progress.onmessage = (event) => {
        if (event.phase === "downloading") {
          setState({ phase: "downloading", message: `Скачиваем VPN Plus ${event.version} · ${event.percent}%` });
        } else {
          setState({ phase: "installing", message: `Устанавливаем VPN Plus ${event.version}…` });
        }
      };
      const result = await invoke<UpdateOutcome>("update_application", { onProgress: progress, allowDisconnect });
      switch (result.status) {
        case "no_release":
          setState({ phase: "done", message: "На GitHub пока нет опубликованных стабильных релизов." });
          break;
        case "up_to_date":
          setState({ phase: "done", message: "У вас установлена актуальная версия VPN Plus." });
          break;
        case "disconnect_first":
          setState({ phase: "deferred", message: `Доступна версия ${result.version}. VPN подключён. Можно установить обновление с отключением или вернуться к нему позже.` });
          break;
        case "restarting":
          setState({ phase: "installing", message: `Перезапускаем VPN Plus ${result.version}…` });
          break;
      }
    } catch (error) {
      setState({ phase: "error", message: String(error) });
    } finally {
      inFlight.current = false;
    }
  }, []);

  useEffect(() => {
    if (!isTauri() || started.current) return;
    started.current = true;
    void getVersion().then(setVersion).catch(() => {});
    void run();
  }, [run]);

  const busy = state.phase === "checking" || state.phase === "downloading" || state.phase === "installing";
  return { version, ...state, busy, run };
}
