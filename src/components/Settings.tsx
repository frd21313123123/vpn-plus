import React, { useState } from "react";
import type { useAppUpdate } from "../useAppUpdate";
import { ShieldCheck, ShieldAlert, Cpu, Save, RefreshCw } from "lucide-react";

interface SettingsProps {
  appUpdate: ReturnType<typeof useAppUpdate>;
  vpnActive: boolean;
  currentMode: string;
  currentDns: string;
  isAdmin: boolean;
  onSaveConfig: (mode: string, dns: string) => Promise<void>;
  onTriggerRedownload: () => void;
  redownloadLoading: boolean;
}

export const Settings: React.FC<SettingsProps> = ({
  appUpdate,
  vpnActive,
  currentMode,
  currentDns,
  isAdmin,
  onSaveConfig,
  onTriggerRedownload,
  redownloadLoading,
}) => {
  const [mode, setMode] = useState(currentMode);
  const [dns, setDns] = useState(currentDns);
  const [saving, setSaving] = useState(false);
  const [saveStatus, setSaveStatus] = useState<string | null>(null);

  const updateWithDisconnect = vpnActive || appUpdate.phase === "deferred";

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setSaveStatus(null);
    try {
      await onSaveConfig(mode, dns);
      setSaveStatus("Настройки сохранены!");
      setTimeout(() => setSaveStatus(null), 3000);
    } catch (err: any) {
      setSaveStatus(`Ошибка: ${err}`);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div>
      <div className="view-header">
        <h2 className="view-title">Настройки</h2>
      </div>

      <section className="settings-list app-update-settings">
        <div className="setting-item">
          <div className="setting-label">Обновление VPN Plus{appUpdate.version && ` · v${appUpdate.version}`}</div>
          <div className="setting-desc" role="status">{appUpdate.message}</div>
          <button type="button" className="btn btn-secondary" disabled={appUpdate.busy} onClick={() => appUpdate.run(updateWithDisconnect)}>
            <RefreshCw size={14} className={appUpdate.busy ? "spin-dial" : ""} />
            {updateWithDisconnect ? "Обновить с отключением VPN" : "Проверить и обновить"}
          </button>
        </div>
      </section>

      <form onSubmit={handleSubmit} className="settings-list" style={{ marginBottom: "24px" }}>
        {/* VPN Mode */}
        <div className="setting-item">
          <div className="setting-label">Режим VPN</div>
          <div className="setting-desc">
            Режим TUN перенаправляет весь трафик системы, включая консольные утилиты и игры, но требует прав Администратора. Режим Proxy запускает стандартный локальный SOCKS/HTTP прокси.
          </div>
          <select
            className="select-field"
            value={mode}
            onChange={(e) => setMode(e.target.value)}
          >
            <option value="system_proxy">System Proxy</option>
            <option value="tun">TUN Mode</option>
          </select>
        </div>

        {/* DNS Server */}
        <div className="setting-item">
          <div className="setting-label">Безопасный DNS-сервер</div>
          <div className="setting-desc">
            Удаленный DNS-сервер для перехвата и шифрования DNS-запросов внутри тоннеля.
          </div>
          <input
            type="text"
            className="text-field"
            placeholder="8.8.8.8"
            value={dns}
            onChange={(e) => setDns(e.target.value)}
            required
          />
        </div>

        {saveStatus && (
          <div
            style={{
              color: saveStatus.startsWith("Ошибка") ? "#ff5252" : "var(--color-success)",
              fontSize: "12px",
              background: "rgba(255, 255, 255, 0.02)",
              padding: "8px 12px",
              borderRadius: "6px",
              border: "1px solid var(--border-color)",
            }}
          >
            {saveStatus}
          </div>
        )}

        <button type="submit" className="btn btn-primary" disabled={saving}>
          <Save size={14} style={{ marginRight: "4px" }} />
          {saving ? "Сохранение..." : "Сохранить"}
        </button>
      </form>

      <div className="view-header" style={{ marginTop: "24px" }}>
        <h3 style={{ fontSize: "16px", fontWeight: "700" }}>Диагностика</h3>
      </div>

      <div className="settings-list">
        {/* Administrator status */}
        <div className="setting-item" style={{ borderBottom: "none" }}>
          <div style={{ display: "flex", alignItems: "center", gap: "8px", marginBottom: "6px" }}>
            {isAdmin ? (
              <ShieldCheck size={20} style={{ color: "var(--color-success)" }} />
            ) : (
              <ShieldAlert size={20} style={{ color: "#ff5252" }} />
            )}
            <div style={{ fontWeight: "600", fontSize: "13px" }}>Права Администратора</div>
          </div>
          <div className="setting-desc">
            {isAdmin
              ? "Приложение запущено с повышенными правами администратора."
              : "TUN-режим недоступен без прав администратора. Перезапустите программу от имени Администратора."}
          </div>
        </div>

        {/* Re-download core */}
        <div className="setting-item" style={{ borderBottom: "none" }}>
          <div style={{ display: "flex", alignItems: "center", gap: "8px", marginBottom: "6px" }}>
            <Cpu size={20} style={{ color: "var(--accent-blue)" }} />
            <div style={{ fontWeight: "600", fontSize: "13px" }}>Зависимости Ядра</div>
          </div>
          <div className="setting-desc">
            Ручное принудительное перекачивание исполняемого файла ядра `sing-box.exe` и драйвера `wintun.dll`.
          </div>
          <button
            type="button"
            className="btn btn-secondary"
            onClick={onTriggerRedownload}
            disabled={redownloadLoading}
            style={{ width: "100%", display: "flex", justifySelf: "center", gap: "6px" }}
          >
            <RefreshCw size={14} className={redownloadLoading ? "spin-dial" : ""} />
            Обновить ядро
          </button>
        </div>
      </div>
    </div>
  );
};
