import React, { useEffect, useState } from "react";
import { Power, Wifi, Gamepad2, Zap, Star } from "lucide-react";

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

interface DashboardProps {
  vpnStatus: VpnStatus;
  activeProfile: Profile | null;
  activePing: number | null;
  pingLoading: boolean;
  onToggleConnect: () => void;
  onPingActive: () => void;
  currentMode: string;
  onSetMode: (mode: string) => void;
  getFlagEmoji: (name: string) => string;
}

export const Dashboard: React.FC<DashboardProps> = ({
  vpnStatus,
  activeProfile,
  activePing,
  pingLoading,
  onToggleConnect,
  onPingActive,
  currentMode,
  onSetMode,
  getFlagEmoji,
}) => {
  const [timer, setTimer] = useState<string>("00:00:00");
  const [connectTime, setConnectTime] = useState<number | null>(null);

  useEffect(() => {
    if (vpnStatus.status === "connected") {
      if (!connectTime) {
        setConnectTime(Date.now());
      }
      const interval = setInterval(() => {
        const diff = Date.now() - (connectTime || Date.now());
        const secs = Math.floor((diff / 1000) % 60);
        const mins = Math.floor((diff / (1000 * 60)) % 60);
        const hrs = Math.floor((diff / (1000 * 60 * 60)) % 24);
        
        const format = (num: number) => String(num).padStart(2, "0");
        setTimer(`${format(hrs)}:${format(mins)}:${format(secs)}`);
      }, 1000);

      return () => clearInterval(interval);
    } else {
      setConnectTime(null);
      setTimer("00:00:00");
    }
  }, [vpnStatus.status, connectTime]);

  const getStatusTextRussian = () => {
    switch (vpnStatus.status) {
      case "connected":
        return "ПОДКЛЮЧЁН";
      case "connecting":
        return "ПОДКЛЮЧЕНИЕ...";
      case "disconnecting":
        return "ОТКЛЮЧЕНИЕ...";
      default:
        return "ОТКЛЮЧЁН";
    }
  };

  const cleanServerName = (name: string) => {
    // Strip emojis and prefixes for a clean display
    let cleaned = name.replace(/[\uE000-\uF8FF]|\uD83C[\uDC00-\uDFFF]|\uD83D[\uDC00-\uDFFF]|[\u2011-\u26FF]|\uD83E[\uDD10-\uDDFF]/g, "");
    cleaned = cleaned.replace(/^[|🎮⚡⭐\s]+/, "");
    // Remove "LTE Авто - ", "Авто | ", etc.
    cleaned = cleaned.replace(/LTE Auto - |LTE Авто - |Авто \| /i, "");
    return cleaned.trim() || "Сервер";
  };

  const isLte = activeProfile && activeProfile.name.toLowerCase().includes("lte");
  const isGame = activeProfile && activeProfile.name.toLowerCase().includes("игровой");

  return (
    <div className="right-panel">
      {/* 1. Connection Dial */}
      <div className="dial-container">
        <div className={`dial-outer-ring ${vpnStatus.status}`} />
        <button
          className={`dial-inner ${vpnStatus.status === "connected" ? "connected" : ""}`}
          onClick={onToggleConnect}
          disabled={vpnStatus.status === "connecting" || vpnStatus.status === "disconnecting" || !activeProfile}
          title={!activeProfile ? "Пожалуйста, выберите сервер" : ""}
        >
          <Power className="dial-power-icon" />
          <span className="dial-status-text">{getStatusTextRussian()}</span>
          {vpnStatus.status === "connected" && (
            <span className="dial-timer">{timer}</span>
          )}
        </button>
      </div>

      {/* 2. Active Server details & Controller */}
      <div className="dash-bottom">
        {activeProfile ? (
          <>
            <span className="active-flag">
              {getFlagEmoji(activeProfile.name)}
            </span>
            <div className="active-server-details">
              {isGame && <Gamepad2 />}
              {isLte && <Zap />}
              <Star />
              <span>{cleanServerName(activeProfile.name)}</span>
            </div>
            
            <button
              className="ping-btn"
              onClick={onPingActive}
              disabled={pingLoading}
            >
              <Wifi size={16} />
              {pingLoading ? "Проверка..." : activePing !== null ? `Пинг: ${activePing} ms` : "Тест пинга"}
            </button>
          </>
        ) : (
          <div style={{ color: "var(--color-text-muted)", fontSize: "13px", textAlign: "center" }}>
            Выберите профиль для подключения
          </div>
        )}

        <div className="mode-selector">
          <button
            className={`mode-pill ${currentMode === "system_proxy" ? "active" : ""}`}
            onClick={() => onSetMode("system_proxy")}
            disabled={vpnStatus.status === "connected" || vpnStatus.status === "connecting"}
            title={vpnStatus.status === "connected" ? "Отключите VPN перед изменением режима" : ""}
          >
            Proxy
          </button>
          <button
            className={`mode-pill ${currentMode === "tun" ? "active" : ""}`}
            onClick={() => onSetMode("tun")}
            disabled={vpnStatus.status === "connected" || vpnStatus.status === "connecting"}
            title={vpnStatus.status === "connected" ? "Отключите VPN перед изменением режима" : ""}
          >
            TUN
          </button>
        </div>
      </div>
    </div>
  );
};
