import React, { useEffect, useRef, useState } from "react";
import { Trash2, Scroll } from "lucide-react";

interface LogLine {
  text: string;
  type: "system" | "stdout" | "stderr" | "error";
  time: string;
}

interface LogViewProps {
  logs: LogLine[];
  onClearLogs: () => void;
}

export const LogView: React.FC<LogViewProps> = ({ logs, onClearLogs }) => {
  const consoleRef = useRef<HTMLDivElement>(null);
  const [autoScroll, setAutoScroll] = useState(true);

  useEffect(() => {
    if (autoScroll && consoleRef.current) {
      consoleRef.current.scrollTop = consoleRef.current.scrollHeight;
    }
  }, [logs, autoScroll]);

  const handleScroll = () => {
    if (!consoleRef.current) return;
    const { scrollTop, scrollHeight, clientHeight } = consoleRef.current;
    const isAtBottom = scrollHeight - scrollTop - clientHeight < 30;
    setAutoScroll(isAtBottom);
  };

  const getLineClass = (type: string) => {
    switch (type) {
      case "system":
        return "log-line system";
      case "stderr":
        return "log-line stderr";
      case "error":
        return "log-line error";
      default:
        return "log-line stdout";
    }
  };

  return (
    <div className="console-container">
      <div className="view-header" style={{ marginBottom: "12px" }}>
        <h2 className="view-title">Консоль ядра</h2>
      </div>

      <div style={{ display: "flex", gap: "8px", marginBottom: "12px" }}>
        <button
          className={`btn btn-secondary ${autoScroll ? "btn-primary" : ""}`}
          onClick={() => setAutoScroll(true)}
          style={{ padding: "6px 12px", fontSize: "11px", display: "flex", alignItems: "center", gap: "4px" }}
        >
          <Scroll size={12} />
          Следить
        </button>
        <button
          className="btn btn-secondary"
          onClick={onClearLogs}
          style={{ padding: "6px 12px", fontSize: "11px", display: "flex", alignItems: "center", gap: "4px" }}
        >
          <Trash2 size={12} />
          Очистить
        </button>
      </div>

      <div
        ref={consoleRef}
        className="console-body"
        onScroll={handleScroll}
      >
        {logs.length === 0 ? (
          <div style={{ color: "var(--color-text-muted)", margin: "auto", fontSize: "12px", fontStyle: "italic" }}>
            Логи пусты. Подключитесь к серверу для вывода.
          </div>
        ) : (
          logs.map((log, idx) => (
            <div key={idx} className={getLineClass(log.type)}>
              <span style={{ color: "rgba(255,255,255,0.15)", marginRight: "6px" }}>
                [{log.time}]
              </span>
              {log.text}
            </div>
          ))
        )}
      </div>
    </div>
  );
};
