import React, { useState } from "react";
import { Import, Save } from "lucide-react";

interface ProfileEditorProps {
  onSave: (profile: any) => void;
  onImportString: (input: string) => Promise<any>;
  onCancel: () => void;
}

export const ProfileEditor: React.FC<ProfileEditorProps> = ({
  onSave,
  onImportString,
  onCancel,
}) => {
  const [tab, setTab] = useState<"import" | "manual">("import");
  
  // Import tab state
  const [importText, setImportText] = useState("");
  const [importError, setImportError] = useState<string | null>(null);

  // Manual tab state
  const [name, setName] = useState("");
  const [server, setServer] = useState("");
  const [port, setPort] = useState(443);
  const [protocol, setProtocol] = useState<"vless" | "hysteria2" | "amneziawg" | "http" | "socks5">("vless");

  const [proxyUsername, setProxyUsername] = useState("");
  const [proxyPassword, setProxyPassword] = useState("");

  // Protocol-specific state
  // VLESS
  const [uuid, setUuid] = useState("");
  const [flow, setFlow] = useState("xtls-rprx-vision");
  const [vlessSni, setVlessSni] = useState("");
  const [realityPublicKey, setRealityPublicKey] = useState("");
  const [realityShortId, setRealityShortId] = useState("");

  // Hysteria 2
  const [hyPassword, setHyPassword] = useState("");
  const [hySni, setHySni] = useState("");
  const [hyInsecure, setHyInsecure] = useState(false);

  // AmneziaWG
  const [awgLocalAddress, setAwgLocalAddress] = useState("10.0.0.2/32");
  const [awgPrivateKey, setAwgPrivateKey] = useState("");
  const [awgPeerPublicKey, setAwgPeerPublicKey] = useState("");
  const [awgPresharedKey, setAwgPresharedKey] = useState("");
  const [awgMtu, setAwgMtu] = useState(1420);
  const [awgJc, setAwgJc] = useState(4);
  const [awgJd, setAwgJd] = useState(1);
  const [awgJg, setAwgJg] = useState(4);
  const [awgTb, setAwgTb] = useState(1);
  const [awgH1, setAwgH1] = useState(1);
  const [awgH2, setAwgH2] = useState(2);
  const [awgH3, setAwgH3] = useState(3);
  const [awgH4, setAwgH4] = useState(4);

  const handleImportSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setImportError(null);
    if (!importText.trim()) {
      setImportError("Вставьте ссылку подписки или конфигурацию прокси.");
      return;
    }

    try {
      await onImportString(importText);
      setImportText("");
      onCancel();
    } catch (err: any) {
      setImportError(err.toString());
    }
  };

  const handleManualSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!name || !server || !port) {
      alert("Пожалуйста, заполните Имя, Сервер и Порт.");
      return;
    }

    let config: any = { protocol };

    if (protocol === "http" || protocol === "socks5") {
      config = { protocol, username: proxyUsername, password: proxyPassword };
    } else if (protocol === "vless") {
      config = {
        ...config,
        uuid,
        flow: flow || null,
        sni: vlessSni || server,
        reality_public_key: realityPublicKey || null,
        reality_short_id: realityShortId || null,
      };
    } else if (protocol === "hysteria2") {
      config = {
        ...config,
        password: hyPassword,
        sni: hySni || server,
        insecure: hyInsecure,
      };
    } else if (protocol === "amneziawg") {
      config = {
        ...config,
        local_address: awgLocalAddress,
        private_key: awgPrivateKey,
        peer_public_key: awgPeerPublicKey,
        preshared_key: awgPresharedKey || null,
        mtu: Number(awgMtu),
        jc: Number(awgJc),
        jd: Number(awgJd),
        jg: Number(awgJg),
        tb: Number(awgTb),
        h1: Number(awgH1),
        h2: Number(awgH2),
        h3: Number(awgH3),
        h4: Number(awgH4),
      };
    }

    const newProfile = {
      id: String(Date.now()),
      name,
      server,
      port: Number(port),
      config,
    };

    onSave(newProfile);
    onCancel();
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%" }}>
      <div className="view-header">
        <h2 className="view-title">Добавить сервер</h2>
      </div>

      {/* Selector tabs */}
      <div style={{ display: "flex", gap: "8px", marginBottom: "16px" }}>
        <button
          type="button"
          className={`btn ${tab === "import" ? "btn-primary" : "btn-secondary"}`}
          onClick={() => setTab("import")}
          style={{ padding: "6px 12px", fontSize: "12px" }}
        >
          Импорт ссылки
        </button>
        <button
          type="button"
          className={`btn ${tab === "manual" ? "btn-primary" : "btn-secondary"}`}
          onClick={() => setTab("manual")}
          style={{ padding: "6px 12px", fontSize: "12px" }}
        >
          Вручную
        </button>
      </div>

      {tab === "import" ? (
        <form onSubmit={handleImportSubmit} className="form-section">
          <div>
            <label className="form-label">Ссылка подписки или URI подключения</label>
            <textarea
              className="textarea-field"
              placeholder="Вставьте ссылку https://... (для подписки) или vless://... / hysteria2://... / AmneziaWG [Interface] конфигурацию..."
              value={importText}
              onChange={(e) => setImportText(e.target.value)}
            />
          </div>

          {importError && (
            <div
              style={{
                color: "#ff5252",
                fontSize: "12px",
                background: "rgba(255, 255, 255, 0.02)",
                padding: "8px 12px",
                borderRadius: "6px",
                border: "1px solid var(--border-color)",
              }}
            >
              {importError}
            </div>
          )}

          <div className="form-buttons">
            <button type="submit" className="btn btn-primary">
              <Import size={14} style={{ marginRight: "4px" }} />
              Импортировать
            </button>
            <button type="button" className="btn btn-secondary" onClick={onCancel}>
              Отмена
            </button>
          </div>
        </form>
      ) : (
        <form onSubmit={handleManualSubmit} className="form-section" style={{ overflowY: "auto", paddingRight: "4px" }}>
          <div>
            <label className="form-label">Имя профиля</label>
            <input
              type="text"
              className="text-field"
              placeholder="Мой Сервер"
              value={name}
              onChange={(e) => setName(e.target.value)}
              required
            />
          </div>

          <div className="form-row">
            <div>
              <label className="form-label">Протокол</label>
              <select
                className="select-field"
                value={protocol}
                onChange={(e) => {
                  const val = e.target.value as any;
                  setProtocol(val);
                  if (val === "amneziawg") setPort(51820);
                  else if (val === "http") setPort(8080);
                  else if (val === "socks5") setPort(1080);
                  else setPort(443);
                }}
              >
                <option value="http">HTTP CONNECT</option>
                <option value="socks5">SOCKS5</option>
                <option value="vless">VLESS</option>
                <option value="hysteria2">Hysteria 2</option>
                <option value="amneziawg">AmneziaWG</option>
              </select>
            </div>
            <div>
              <label className="form-label">Порт</label>
              <input
                type="number"
                className="text-field"
                min={1}
                max={65535}
                value={port}
                onChange={(e) => setPort(Number(e.target.value))}
                required
              />
            </div>
          </div>

          <div>
            <label className="form-label">Сервер (Хост)</label>
            <input
              type="text"
              className="text-field"
              placeholder="vpn.example.com"
              value={server}
              onChange={(e) => setServer(e.target.value)}
              required
            />
          </div>

          {(protocol === "http" || protocol === "socks5") && (
            <div className="form-row">
              <label className="form-label">
                Логин (необязательно)
                <input className="text-field" value={proxyUsername} required={proxyPassword.length > 0}
                  onChange={(e) => setProxyUsername(e.target.value)} />
              </label>
              <label className="form-label">
                Пароль
                <input type="password" className="text-field" value={proxyPassword}
                  onChange={(e) => setProxyPassword(e.target.value)} />
              </label>
            </div>
          )}

          {protocol === "vless" && (
            <>
              <div>
                <label className="form-label">UUID пользователя</label>
                <input
                  type="text"
                  className="text-field"
                  placeholder="ID пользователя"
                  value={uuid}
                  onChange={(e) => setUuid(e.target.value)}
                  required
                />
              </div>
              <div className="form-row">
                <div>
                  <label className="form-label">Шифрование / Flow</label>
                  <select className="select-field" value={flow} onChange={(e) => setFlow(e.target.value)}>
                    <option value="xtls-rprx-vision">xtls-rprx-vision</option>
                    <option value="">None (Standard TLS)</option>
                  </select>
                </div>
                <div>
                  <label className="form-label">SNI</label>
                  <input
                    type="text"
                    className="text-field"
                    placeholder="SNI маскировка"
                    value={vlessSni}
                    onChange={(e) => setVlessSni(e.target.value)}
                  />
                </div>
              </div>
              <div className="form-row">
                <div>
                  <label className="form-label">REALITY Публичный Ключ</label>
                  <input
                    type="text"
                    className="text-field"
                    placeholder="pbk"
                    value={realityPublicKey}
                    onChange={(e) => setRealityPublicKey(e.target.value)}
                  />
                </div>
                <div>
                  <label className="form-label">REALITY Short ID</label>
                  <input
                    type="text"
                    className="text-field"
                    placeholder="sid"
                    value={realityShortId}
                    onChange={(e) => setRealityShortId(e.target.value)}
                  />
                </div>
              </div>
            </>
          )}

          {protocol === "hysteria2" && (
            <>
              <div>
                <label className="form-label">Пароль авторизации</label>
                <input
                  type="password"
                  className="text-field"
                  value={hyPassword}
                  onChange={(e) => setHyPassword(e.target.value)}
                  required
                />
              </div>
              <div className="form-row">
                <div>
                  <label className="form-label">SNI</label>
                  <input
                    type="text"
                    className="text-field"
                    placeholder="SNI маскировка"
                    value={hySni}
                    onChange={(e) => setHySni(e.target.value)}
                  />
                </div>
                <div style={{ display: "flex", alignItems: "center", marginTop: "16px" }}>
                  <input
                    type="checkbox"
                    checked={hyInsecure}
                    onChange={(e) => setHyInsecure(e.target.checked)}
                    style={{ marginRight: "6px", width: "16px", height: "16px", cursor: "pointer" }}
                  />
                  <span style={{ fontSize: "12px", color: "var(--color-text)" }}>Разрешить небезопасный TLS</span>
                </div>
              </div>
            </>
          )}

          {protocol === "amneziawg" && (
            <>
              <div className="form-row">
                <div>
                  <label className="form-label">Локальный IP (Address)</label>
                  <input
                    type="text"
                    className="text-field"
                    value={awgLocalAddress}
                    onChange={(e) => setAwgLocalAddress(e.target.value)}
                    required
                  />
                </div>
                <div>
                  <label className="form-label">MTU</label>
                  <input
                    type="number"
                    className="text-field"
                    value={awgMtu}
                    onChange={(e) => setAwgMtu(Number(e.target.value))}
                  />
                </div>
              </div>
              <div className="form-row">
                <div>
                  <label className="form-label">Приватный ключ</label>
                  <input
                    type="text"
                    className="text-field"
                    value={awgPrivateKey}
                    onChange={(e) => setAwgPrivateKey(e.target.value)}
                    required
                  />
                </div>
                <div>
                  <label className="form-label">Публичный ключ пира</label>
                  <input
                    type="text"
                    className="text-field"
                    value={awgPeerPublicKey}
                    onChange={(e) => setAwgPeerPublicKey(e.target.value)}
                    required
                  />
                </div>
              </div>
              <div>
                <label className="form-label">Preshared Key (Необязательно)</label>
                <input
                  type="text"
                  className="text-field"
                  value={awgPresharedKey}
                  onChange={(e) => setAwgPresharedKey(e.target.value)}
                />
              </div>

              <div style={{ fontSize: "12px", fontWeight: "700", color: "var(--accent-purple)", marginTop: "8px" }}>
                Обфускация AmneziaWG
              </div>
              <div className="form-row" style={{ gridTemplateColumns: "1fr 1fr 1fr 1fr" }}>
                <div>
                  <label className="form-label" style={{ fontSize: "9px" }}>Jc</label>
                  <input type="number" className="text-field" value={awgJc} onChange={(e) => setAwgJc(Number(e.target.value))} />
                </div>
                <div>
                  <label className="form-label" style={{ fontSize: "9px" }}>Jd</label>
                  <input type="number" className="text-field" value={awgJd} onChange={(e) => setAwgJd(Number(e.target.value))} />
                </div>
                <div>
                  <label className="form-label" style={{ fontSize: "9px" }}>Jg</label>
                  <input type="number" className="text-field" value={awgJg} onChange={(e) => setAwgJg(Number(e.target.value))} />
                </div>
                <div>
                  <label className="form-label" style={{ fontSize: "9px" }}>Tb</label>
                  <input type="number" className="text-field" value={awgTb} onChange={(e) => setAwgTb(Number(e.target.value))} />
                </div>
              </div>
              <div className="form-row" style={{ gridTemplateColumns: "1fr 1fr 1fr 1fr" }}>
                <div>
                  <label className="form-label" style={{ fontSize: "9px" }}>H1</label>
                  <input type="number" className="text-field" value={awgH1} onChange={(e) => setAwgH1(Number(e.target.value))} />
                </div>
                <div>
                  <label className="form-label" style={{ fontSize: "9px" }}>H2</label>
                  <input type="number" className="text-field" value={awgH2} onChange={(e) => setAwgH2(Number(e.target.value))} />
                </div>
                <div>
                  <label className="form-label" style={{ fontSize: "9px" }}>H3</label>
                  <input type="number" className="text-field" value={awgH3} onChange={(e) => setAwgH3(Number(e.target.value))} />
                </div>
                <div>
                  <label className="form-label" style={{ fontSize: "9px" }}>H4</label>
                  <input type="number" className="text-field" value={awgH4} onChange={(e) => setAwgH4(Number(e.target.value))} />
                </div>
              </div>
            </>
          )}

          <div className="form-buttons">
            <button type="submit" className="btn btn-primary">
              <Save size={14} style={{ marginRight: "4px" }} />
              Сохранить
            </button>
            <button type="button" className="btn btn-secondary" onClick={onCancel}>
              Отмена
            </button>
          </div>
        </form>
      )}
    </div>
  );
};
