import { useState } from "react";
import { rdpClipboardHint } from "../lib/rdpClipboard";
import type { RdpClipboardStatus, RdpPreferences, RdpResizeMode } from "../types/api";

const RESOLUTIONS = [
  { label: "1280 × 800（默认）", width: 1280, height: 800 },
  { label: "1440 × 900", width: 1440, height: 900 },
  { label: "1920 × 1080 (Full HD)", width: 1920, height: 1080 },
  { label: "2560 × 1440 (2K)", width: 2560, height: 1440 },
];

interface RdpSettingsModalProps {
  initial: RdpPreferences;
  clipboardStatus: RdpClipboardStatus | null;
  onSave: (prefs: RdpPreferences) => void;
  onClose: () => void;
}

export function RdpSettingsModal({ initial, clipboardStatus, onSave, onClose }: RdpSettingsModalProps) {
  const [width, setWidth] = useState(initial.width);
  const [height, setHeight] = useState(initial.height);
  const [resizeMode, setResizeMode] = useState<RdpResizeMode>(initial.resizeMode);
  const [fullscreen, setFullscreen] = useState(initial.fullscreen);
  const [macOsFreeRdp, setMacOsFreeRdp] = useState(initial.macOsFreeRdp);
  const clipboardHint = clipboardStatus && rdpClipboardHint(clipboardStatus, resizeMode, macOsFreeRdp);

  function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    onSave({ width, height, resizeMode, fullscreen, macOsFreeRdp });
  }

  return (
    <div className="modal-backdrop">
      <div className="modal-card">
        <h3>远程桌面设置</h3>
        <form onSubmit={handleSubmit} className="modal-form">
          {clipboardStatus === "macOs" && (
            <label className="field">
              <span>远程桌面客户端</span>
              <select
                value={macOsFreeRdp ? "freerdp" : "windowsApp"}
                onChange={(e) => setMacOsFreeRdp(e.target.value === "freerdp")}
              >
                <option value="windowsApp">Windows App · 手动登录</option>
                <option value="freerdp">FreeRDP · 自动登录工作账户</option>
              </select>
            </label>
          )}
          {clipboardStatus === "macOs" && macOsFreeRdp && (
            <div className="inline-hint">安装 FreeRDP 的命令为 <code>brew install freerdp</code></div>
          )}
          <label className="field">
            <span>分辨率</span>
            <select
              value={`${width}x${height}`}
              onChange={(e) => {
                const [w, h] = e.target.value.split("x").map(Number);
                setWidth(w);
                setHeight(h);
              }}
            >
              {RESOLUTIONS.map((r) => (
                <option key={r.label} value={`${r.width}x${r.height}`}>
                  {r.label}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>缩放模式</span>
            <select
              value={resizeMode}
              onChange={(e) => setResizeMode(e.target.value as RdpResizeMode)}
            >
              <option value="original">固定分辨率 · 原始大小</option>
              <option value="scale">固定分辨率 · 等比缩放 (Smart Sizing)</option>
              <option value="dynamic">动态分辨率 · 随窗口变化</option>
            </select>
          </label>
          {clipboardHint && <div className="inline-hint">{clipboardHint}</div>}
          <label className="checkbox-row">
            <input
              type="checkbox"
              checked={fullscreen}
              onChange={(e) => setFullscreen(e.target.checked)}
            />
            <span>启动时全屏显示</span>
          </label>
          <div className="modal-actions">
            <button type="button" className="secondary-btn" onClick={onClose}>
              取消
            </button>
            <button type="submit" className="primary-btn">
              保存设置
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
