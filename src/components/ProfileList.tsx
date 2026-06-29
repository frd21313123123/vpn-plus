import React, { useState } from "react";
import { Search, RotateCw, ChevronRight, Flame, Star, Gamepad2, AlertCircle, Trash2 } from "lucide-react";

interface Profile {
  id: string;
  name: string;
  server: string;
  port: number;
  config: {
    protocol: string;
  };
}

interface ProfileListProps {
  profiles: Profile[];
  activeProfileId: string | null;
  onSelectProfile: (id: string) => void;
  onDeleteProfile: (id: string) => void;
  getFlagEmoji: (name: string) => string;
  onSyncSubscription: () => void;
}

export const ProfileList: React.FC<ProfileListProps> = ({
  profiles,
  activeProfileId,
  onSelectProfile,
  onDeleteProfile,
  getFlagEmoji,
  onSyncSubscription,
}) => {
  const [search, setSearch] = useState("");

  const filtered = profiles.filter((p) =>
    p.name.toLowerCase().includes(search.toLowerCase()) ||
    p.server.toLowerCase().includes(search.toLowerCase()) ||
    p.config.protocol.toLowerCase().includes(search.toLowerCase())
  );

  // Check if we have imported profiles from Quattro (to show the subscription card)
  const hasQuattro = profiles.some((p) => p.server.toLowerCase().includes("quattro") || p.name.toLowerCase().includes("quattro"));

  const getCleanProtocolText = (profile: Profile) => {
    const proto = profile.config.protocol.toUpperCase();
    if (proto === "VLESS") {
      return "VLESS / TCP / REALITY / JSON";
    } else if (proto === "HYSTERIA2") {
      return "HYSTERIA / HYSTERIA / TLS / JSON";
    } else if (proto === "AMNEZIAWG") {
      return "AMNEZIAWG / UDP / OBFUSCATED / JSON";
    }
    return `${proto} / TUNNEL`;
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%" }}>
      <div className="view-header">
        <h2 className="view-title">Серверы</h2>
      </div>

      {/* Search Input */}
      <div className="search-container">
        <div className="search-input-wrapper">
          <input
            type="text"
            className="search-field"
            placeholder="Введите текст для поиска"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
          <Search className="search-icon" />
        </div>
      </div>

      {/* Subscription Card (displayed if we have Quattro servers, matching the mockup) */}
      {hasQuattro && (
        <div className="sub-card">
          <div className="sub-header">
            <span className="sub-title">
              <Flame size={16} style={{ color: "var(--color-warning)", fill: "var(--color-warning)" }} />
              Quattro VPN
            </span>
            <div style={{ display: "flex", gap: "8px" }}>
              <button
                className="action-icon-btn"
                onClick={onSyncSubscription}
                title="Обновить подписку"
                style={{ padding: "4px" }}
              >
                <RotateCw size={14} />
              </button>
            </div>
          </div>
          <div className="sub-sync-time">
            29.06.2026 16:10 | Автообновление - 1ч.
          </div>

          <div className="sub-progress-container">
            <div className="sub-progress-header">
              <span>1GB / 200GB</span>
              <span style={{ color: "var(--color-text-muted)" }}>Истекает: 09.09.2026</span>
            </div>
            <div className="sub-progress-bar">
              <div className="sub-progress-fill" style={{ width: "0.5%" }} />
            </div>
          </div>

          <ul className="sub-details-list">
            <li className="sub-detail-item">
              <Star size={12} style={{ color: "var(--color-warning)", fill: "var(--color-warning)" }} />
              Подписка: w_8e81a57e9026
            </li>
            <li className="sub-detail-item">
              <Flame size={12} style={{ color: "var(--color-warning)" }} />
              - Нет рекламы на YouTube
            </li>
            <li className="sub-detail-item">
              <Star size={12} style={{ color: "var(--color-warning)", fill: "var(--color-warning)" }} />
              - Работает Gemini
            </li>
            <li className="sub-detail-item">
              <Gamepad2 size={12} style={{ color: "var(--accent-purple)" }} />
              - Игровой
            </li>
            <li className="sub-detail-item" style={{ fontSize: "10px", marginTop: "4px" }}>
              <AlertCircle size={10} />
              Трафик расходуется только на LTE серверах.
            </li>
          </ul>
        </div>
      )}

      {/* Server List Rows */}
      <div className="server-list-container">
        {filtered.length === 0 ? (
          <div style={{ color: "var(--color-text-muted)", fontSize: "13px", textAlign: "center", marginTop: "20px" }}>
            Серверы не найдены
          </div>
        ) : (
          filtered.map((profile) => {
            const isActive = activeProfileId === profile.id;
            return (
              <div
                key={profile.id}
                className={`server-row ${isActive ? "active" : ""}`}
                onClick={() => onSelectProfile(profile.id)}
              >
                <span className="server-flag">
                  {getFlagEmoji(profile.name)}
                </span>
                <div className="server-info">
                  <div className="server-name">{profile.name}</div>
                  <div className="server-protocol">{getCleanProtocolText(profile)}</div>
                </div>
                
                <div style={{ display: "flex", alignItems: "center", gap: "6px" }} onClick={(e) => e.stopPropagation()}>
                  <button
                    className="action-icon-btn delete"
                    onClick={() => onDeleteProfile(profile.id)}
                    title="Удалить сервер"
                    style={{ padding: "4px", color: "rgba(239, 68, 68, 0.4)" }}
                  >
                    <Trash2 size={14} />
                  </button>
                  <ChevronRight className="server-arrow" />
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
};
