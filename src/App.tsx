import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Plus, Globe, Settings as SettingsIcon, Terminal, LogOut, Info, ArrowLeft } from "lucide-react";
import "./App.css";

import { Dashboard } from "./components/Dashboard";
import { ProfileList } from "./components/ProfileList";
import { ProfileEditor } from "./components/ProfileEditor";
import { Settings } from "./components/Settings";
import { LogView } from "./components/LogView";

interface VpnStatus {
  status: string;
  error: string | null;
  upload_speed: number;
  download_speed: number;
  upload_total: number;
  download_total: number;
}

interface Profile {
  id: string;
  name: string;
  server: string;
  port: number;
  config: {
    protocol: string;
  };
}

interface AppConfig {
  mode: string;
  dns_server: string;
  profiles: Profile[];
  active_profile_id: string | null;
}

interface LogLine {
  text: string;
  type: "system" | "stdout" | "stderr" | "error";
  time: string;
}

function App() {
  const [activeView, setActiveView] = useState<"servers" | "add" | "settings" | "logs">("servers");
  const [isAdmin, setIsAdmin] = useState(false);
  
  // Dependency download state
  const [downloading, setDownloading] = useState(true);
  const [downloadStatus, setDownloadStatus] = useState("Проверка файлов ядра...");

  // Application Config state
  const [config, setConfig] = useState<AppConfig>({
    mode: "system_proxy",
    dns_server: "8.8.8.8",
    profiles: [],
    active_profile_id: null,
  });

  // VPN connection status state
  const [vpnStatus, setVpnStatus] = useState<VpnStatus>({
    status: "disconnected",
    error: null,
    upload_speed: 0.0,
    download_speed: 0.0,
    upload_total: 0.0,
    download_total: 0.0,
  });

  // Ping states
  const [activePing, setActivePing] = useState<number | null>(null);
  const [activePingLoading, setActivePingLoading] = useState(false);

  // Streaming logs state
  const [logs, setLogs] = useState<LogLine[]>([]);

  // Add a log line helper
  const addLog = (text: string, type: "system" | "stdout" | "stderr" | "error" = "stdout") => {
    const time = new Date().toLocaleTimeString();
    setLogs((prev) => {
      const newLogs = [...prev, { text, type, time }];
      if (newLogs.length > 500) {
        return newLogs.slice(newLogs.length - 500);
      }
      return newLogs;
    });
  };

  // Initialization
  useEffect(() => {
    // 1. Check UAC/Admin
    invoke<boolean>("get_admin_status")
      .then((res) => setIsAdmin(res))
      .catch((e) => addLog(`Ошибка проверки прав администратора: ${e}`, "error"));

    // 2. Download dependencies
    invoke("download_deps")
      .then(() => {
        setDownloading(false);
        addLog("Компоненты ядра успешно верифицированы.", "system");
        refreshConfig();
      })
      .catch((e) => {
        setDownloadStatus(`Ошибка загрузки компонентов ядра: ${e}`);
        addLog(`Верификация зависимостей провалилась: ${e}`, "error");
      });

    // 3. Listen to download progress events
    const unlistenProgress = listen<string>("download-progress", (event) => {
      setDownloadStatus(event.payload);
      addLog(event.payload, "system");
    });

    // 4. Listen to VPN status updates
    const unlistenStatus = listen<VpnStatus>("vpn-status", (event) => {
      setVpnStatus(event.payload);
    });

    // 5. Listen to VPN logs
    const unlistenLogs = listen<string>("vpn-log", (event) => {
      const line = event.payload;
      let type: "stdout" | "stderr" = "stdout";
      if (line.startsWith("[CORE]")) {
        type = "stderr";
      }
      addLog(line, type);
    });

    // Fetch current status to sync GUI state
    invoke<VpnStatus>("get_vpn_status")
      .then((status) => setVpnStatus(status))
      .catch((e) => console.error("Failed to fetch initial VPN status", e));

    return () => {
      unlistenProgress.then((fn) => fn());
      unlistenStatus.then((fn) => fn());
      unlistenLogs.then((fn) => fn());
    };
  }, []);

  const refreshConfig = () => {
    invoke<AppConfig>("get_config")
      .then((cfg) => {
        setConfig(cfg);
        // If there is an active profile, ping it
        if (cfg.active_profile_id) {
          const active = cfg.profiles.find((p) => p.id === cfg.active_profile_id);
          if (active) {
            pingActiveServer(active.server, active.port);
          }
        }
      })
      .catch((e) => addLog(`Не удалось загрузить конфигурацию: ${e}`, "error"));
  };

  const handleSaveAppConfig = async (mode: string, dnsServer: string) => {
    try {
      await invoke("save_app_config", { mode, dns_server: dnsServer });
      refreshConfig();
    } catch (e: any) {
      addLog(`Не удалось сохранить конфигурацию: ${e}`, "error");
      throw e;
    }
  };

  const handleSaveProfile = (profile: any) => {
    invoke("add_profile", { profile })
      .then(() => {
        addLog(`Профиль сохранен: ${profile.name}`, "system");
        refreshConfig();
      })
      .catch((e) => addLog(`Не удалось сохранить профиль: ${e}`, "error"));
  };

  const handleImportString = async (inputStr: string) => {
    const trimmed = inputStr.trim();
    try {
      if (trimmed.startsWith("http://") || trimmed.startsWith("https://")) {
        addLog(`Загрузка подписки по адресу: ${trimmed}...`, "system");
        // Save subscription URL for refresh reload buttons
        localStorage.setItem("sub_url", trimmed);
        
        const importedList: Profile[] = await invoke("import_subscription", { url: trimmed });
        addLog(`Успешно импортировано ${importedList.length} серверов из подписки.`, "system");
        refreshConfig();
        return importedList.length > 0 ? importedList[0] : null;
      } else {
        const imported: Profile = await invoke("import_profile_string", { input_str: trimmed });
        addLog(`Импортирован профиль: ${imported.name} (${imported.config.protocol.toUpperCase()})`, "system");
        refreshConfig();
        return imported;
      }
    } catch (e: any) {
      addLog(`Ошибка импорта: ${e}`, "error");
      throw e;
    }
  };

  const handleSyncSubscription = () => {
    const url = localStorage.getItem("sub_url");
    if (url) {
      handleImportString(url).catch((e) => alert(`Ошибка обновления подписки: ${e}`));
    } else {
      alert("Ссылка подписки не найдена. Пожалуйста, импортируйте подписку заново.");
    }
  };

  const handleDeleteProfile = (id: string) => {
    invoke("delete_profile", { id })
      .then(() => {
        addLog("Профиль удален.", "system");
        refreshConfig();
      })
      .catch((e) => addLog(`Не удалось удалить профиль: ${e}`, "error"));
  };

  const handleSelectProfile = (id: string) => {
    if (vpnStatus.status === "connected" || vpnStatus.status === "connecting") {
      alert("Пожалуйста, отключите VPN перед сменой сервера.");
      return;
    }
    // Save selection in backend config
    invoke("set_active_profile", { id })
      .then(() => {
        refreshConfig();
      })
      .catch((e) => addLog(`Не удалось выбрать сервер: ${e}`, "error"));
  };

  const handleToggleConnect = () => {
    if (!config.active_profile_id) return;

    if (vpnStatus.status === "connected") {
      addLog("Отключение VPN...", "system");
      invoke("stop_vpn")
        .then(() => addLog("VPN отключен.", "system"))
        .catch((e) => {
          addLog(`Не удалось остановить VPN: ${e}`, "error");
          alert(`Ошибка отключения VPN: ${e}`);
        });
    } else if (vpnStatus.status === "disconnected") {
      if (config.mode === "tun" && !isAdmin) {
        alert("Режим TUN требует прав Администратора. Запустите приложение от имени Администратора или переключитесь в режим Proxy.");
        return;
      }
      addLog(`Подключение к серверу...`, "system");
      invoke("start_vpn", { profile_id: config.active_profile_id })
        .then(() => addLog("Инициировано подключение VPN.", "system"))
        .catch((e) => {
          addLog(`Не удалось запустить VPN: ${e}`, "error");
          alert(`Ошибка запуска VPN: ${e}`);
        });
    }
  };

  const pingActiveServer = (host: string, port: number) => {
    setActivePingLoading(true);
    invoke<number>("ping_server", { host, port })
      .then((ms) => setActivePing(ms))
      .catch(() => setActivePing(999))
      .finally(() => setActivePingLoading(false));
  };

  const handleSetMode = (newMode: string) => {
    invoke("save_app_config", { mode: newMode, dns_server: config.dns_server })
      .then(() => {
        refreshConfig();
        addLog(`Режим маршрутизации изменен на: ${newMode.toUpperCase()}`, "system");
      })
      .catch((e) => addLog(`Не удалось изменить режим: ${e}`, "error"));
  };

  const handleTriggerRedownload = () => {
    setDownloading(true);
    setDownloadStatus("Переустановка компонентов ядра...");
    addLog("Запуск ручного скачивания компонентов ядра...", "system");
    invoke("download_deps")
      .then(() => {
        setDownloading(false);
        addLog("Компоненты ядра переустановлены успешно.", "system");
      })
      .catch((e) => {
        setDownloadStatus(`Ошибка скачивания: ${e}`);
        addLog(`Не удалось обновить ядро: ${e}`, "error");
      });
  };

  const getFlagEmoji = (name: string) => {
    const n = name.toLowerCase();
    if (n.includes("нидерланды") || n.includes("netherlands") || n.includes("nl")) return "🇳🇱";
    if (n.includes("швеция") || n.includes("sweden") || n.includes("se")) return "🇸🇪";
    if (n.includes("германия") || n.includes("germany") || n.includes("de")) return "🇩🇪";
    if (n.includes("бельгия") || n.includes("belgium") || n.includes("be")) return "🇧🇪";
    if (n.includes("великобритания") || n.includes("uk") || n.includes("united kingdom") || n.includes("gb")) return "🇬🇧";
    if (n.includes("латвия") || n.includes("latvia") || n.includes("lv")) return "🇱🇻";
    if (n.includes("финляндия") || n.includes("finland") || n.includes("fi")) return "🇫🇮";
    if (n.includes("швейцария") || n.includes("switzerland") || n.includes("ch")) return "🇨🇭";
    if (n.includes("польша") || n.includes("poland") || n.includes("pl")) return "🇵🇱";
    if (n.includes("эстония") || n.includes("estonia") || n.includes("ee")) return "🇪🇪";
    if (n.includes("сша") || n.includes("usa") || n.includes("us")) return "🇺🇸";
    if (n.includes("франция") || n.includes("france") || n.includes("fr")) return "🇫🇷";
    if (n.includes("сингапур") || n.includes("singapore") || n.includes("sg")) return "🇸🇬";
    if (n.includes("япония") || n.includes("japan") || n.includes("jp")) return "🇯🇵";
    return "🌐";
  };

  const activeProfile = config.profiles.find((p) => p.id === config.active_profile_id) || null;

  return (
    <div className="app-container">
      {/* Dependency Download Overlay */}
      {downloading && (
        <div className="download-overlay">
          <div className="download-box">
            <h2 className="download-title">Инициализация VPN Plus</h2>
            <p className="download-desc">
              Пожалуйста, подождите, пока мы подготавливаем безопасные компоненты ядра для работы VPN.
            </p>
            <div className="progress-bar-container" style={{ height: "6px", backgroundColor: "rgba(255,255,255,0.05)", borderRadius: "3px", overflow: "hidden", marginBottom: "12px" }}>
              <div className="progress-bar-fill" style={{ height: "100%", width: "100%" }} />
            </div>
            <span className="progress-status" style={{ fontSize: "11px", color: "var(--accent-purple)", fontFamily: "monospace" }}>
              {downloadStatus}
            </span>
          </div>
        </div>
      )}

      {/* 1. Thin Left Sidebar */}
      <aside className="sidebar">
        <div style={{ width: "100%" }}>
          <div className="logo-container">
            <ArrowLeft className="logo-icon" onClick={() => setActiveView("servers")} />
          </div>

          <nav className="nav-links">
            <button
              className={`nav-button ${activeView === "add" ? "active" : ""}`}
              onClick={() => setActiveView("add")}
              title="Добавить сервер"
            >
              <Plus className="nav-icon" />
            </button>
            <button
              className={`nav-button ${activeView === "servers" ? "active" : ""}`}
              onClick={() => setActiveView("servers")}
              title="Список серверов"
            >
              <Globe className="nav-icon" />
            </button>
            <button
              className={`nav-button ${activeView === "settings" ? "active" : ""}`}
              onClick={() => setActiveView("settings")}
              title="Настройки"
            >
              <SettingsIcon className="nav-icon" />
            </button>
            <button
              className={`nav-button ${activeView === "logs" ? "active" : ""}`}
              onClick={() => setActiveView("logs")}
              title="Консоль логов"
            >
              <Terminal className="nav-icon" />
            </button>
          </nav>
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: "16px", alignItems: "center" }}>
          {vpnStatus.status === "connected" && (
            <button
              className="nav-button"
              onClick={handleToggleConnect}
              title="Отключить VPN"
              style={{ color: "var(--color-danger)" }}
            >
              <LogOut className="nav-icon" />
            </button>
          )}
          <button
            className="nav-button"
            onClick={() => alert("VPN Plus v0.1.0\nРазработано с использованием Tauri и Rust.")}
            title="О программе"
            style={{ height: "auto" }}
          >
            <Info className="nav-icon" />
          </button>
        </div>
      </aside>

      {/* 2. Middle Panel View */}
      <main className="middle-panel">
        {activeView === "servers" && (
          <ProfileList
            profiles={config.profiles}
            activeProfileId={config.active_profile_id}
            onSelectProfile={handleSelectProfile}
            onDeleteProfile={handleDeleteProfile}
            getFlagEmoji={getFlagEmoji}
            onSyncSubscription={handleSyncSubscription}
          />
        )}

        {activeView === "add" && (
          <ProfileEditor
            onSave={handleSaveProfile}
            onImportString={handleImportString}
            onCancel={() => setActiveView("servers")}
          />
        )}

        {activeView === "settings" && (
          <Settings
            currentMode={config.mode}
            currentDns={config.dns_server}
            isAdmin={isAdmin}
            onSaveConfig={handleSaveAppConfig}
            onTriggerRedownload={handleTriggerRedownload}
            redownloadLoading={downloading}
          />
        )}

        {activeView === "logs" && (
          <LogView
            logs={logs}
            onClearLogs={() => setLogs([])}
          />
        )}
      </main>

      {/* 3. Persistent Connection Dashboard Panel */}
      <Dashboard
        vpnStatus={vpnStatus}
        activeProfile={activeProfile}
        activePing={activePing}
        pingLoading={activePingLoading}
        onToggleConnect={handleToggleConnect}
        onPingActive={() => activeProfile && pingActiveServer(activeProfile.server, activeProfile.port)}
        currentMode={config.mode}
        onSetMode={handleSetMode}
        getFlagEmoji={getFlagEmoji}
      />
    </div>
  );
}

export default App;
