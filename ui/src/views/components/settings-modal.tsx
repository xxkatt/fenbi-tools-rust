import * as React from "react";
import {
  Button,
  ColorPicker,
  InputNumber,
  Modal,
  Select,
  Switch,
  message,
} from "antd";
import { TSetting } from "../types";
import { useSetting } from "./hooks";
import { useVscodeMessage } from "../hooks/useVscodeMessage";
import { getVscodeApi } from "../utils/vscodeApi";

const vscode = getVscodeApi();

const STEALTH_PRESET: TSetting = {
  color: "#bcbec4",
  backgroundColor: "#1e1f22",
  buttonBorderColor: "#393b40",
  correctColor: "#5fad65",
  wrongColor: "#c75450",
  canvasBrushColor: "#d26b6b",
  canvasBrushWidth: 2,
  fontSize: 12,
};

const DIM_PRESET: TSetting = {
  color: "#8f959e",
  backgroundColor: "#191a1d",
  buttonBorderColor: "#2c2e33",
  correctColor: "#4d8f55",
  wrongColor: "#a84a47",
  canvasBrushColor: "#b86464",
  canvasBrushWidth: 2,
  fontSize: 12,
};

export const SettingsModal: React.FC = () => {
  const [messageApi, messageHolder] = message.useMessage({
    top: 38,
    maxCount: 1,
  });
  const { setting, setSetting } = useSetting();
  const [open, setOpen] = React.useState(false);
  const [draft, setDraft] = React.useState<TSetting>({});

  const openModal = React.useCallback(() => {
    setDraft({
      color: setting.color || "#bcbec4",
      backgroundColor: setting.backgroundColor || "#1e1f22",
      answerMode: setting.answerMode === "single" ? "single" : "all",
      needLineThrough: Boolean(setting.needLineThrough),
      fontSize: Number(setting.fontSize) || 12,
      correctColor: setting.correctColor || "#5fad65",
      wrongColor: setting.wrongColor || "#c75450",
      buttonBorderColor:
        setting.buttonBorderColor || setting.cardBorderColor || "#393b40",
      canvasBrushColor: setting.canvasBrushColor || "#d26b6b",
      canvasBrushWidth: Number(setting.canvasBrushWidth) || 2,
    });
    setOpen(true);
  }, [setting]);

  useVscodeMessage(
    React.useCallback(
      (incoming) => {
        if (incoming.command === "openSettingsModal") {
          openModal();
        }
        if (incoming.command === "settingsUpdated") {
          messageApi.success({
            content:
              (incoming.data as { message?: string })?.message || "设置已保存",
            duration: 1.2,
          });
        }
      },
      [messageApi, openModal],
    ),
  );

  const updateDraft = <TKey extends keyof TSetting>(
    key: TKey,
    value: TSetting[TKey],
  ) => {
    setDraft((prev) => ({ ...prev, [key]: value }));
  };

  const applyPreset = (preset: TSetting) => {
    setDraft((prev) => ({ ...prev, ...preset }));
  };

  const handleSave = () => {
    const payload = {
      color: draft.color || "#bcbec4",
      backgroundColor: draft.backgroundColor || "#1e1f22",
      answerMode: draft.answerMode === "single" ? "single" : "all",
      needLineThrough: Boolean(draft.needLineThrough),
      fontSize: Number(draft.fontSize) || 12,
      correctColor: draft.correctColor || "#5fad65",
      wrongColor: draft.wrongColor || "#c75450",
      buttonBorderColor: draft.buttonBorderColor || "#393b40",
      canvasBrushColor: draft.canvasBrushColor || "#d26b6b",
      canvasBrushWidth: Number(draft.canvasBrushWidth) || 2,
    };
    vscode.postMessage({
      command: "updateSettings",
      postData: payload,
    });
    setSetting((prev) => ({ ...prev, ...payload }));
    setOpen(false);
  };

  return (
    <>
      <Modal
        className="stealth-modal"
        title="偏好设置"
        open={open}
        width="calc(100% - 20px)"
        style={{ top: 14, maxWidth: 340 }}
        okText="保存"
        cancelText="取消"
        onOk={handleSave}
        onCancel={() => setOpen(false)}
        styles={{
          body: {
            maxHeight: "calc(100vh - 136px)",
            overflowY: "auto",
            padding: "4px 2px 2px",
          },
        }}
      >
        <div className="stealth-settings-form">
          <div className="stealth-settings-section">
            <div className="stealth-settings-row">
              <span className="stealth-settings-label">隐蔽配色预设</span>
              <div className="stealth-settings-inline-actions">
                <Button
                  size="small"
                  onClick={() => applyPreset(STEALTH_PRESET)}
                >
                  IDE 原生
                </Button>
                <Button size="small" onClick={() => applyPreset(DIM_PRESET)}>
                  极低对比
                </Button>
              </div>
            </div>
          </div>

          <div className="stealth-settings-section">
            <div className="stealth-settings-row">
              <span className="stealth-settings-label">账号 Cookie</span>
              <div className="stealth-settings-inline-actions">
                <Button
                  size="small"
                  onClick={() => {
                    setOpen(false);
                    vscode.postMessage({ command: "openCookieModal" });
                  }}
                >
                  更新
                </Button>
                <Button
                  size="small"
                  onClick={() => {
                    setOpen(false);
                    vscode.postMessage({ command: "clearCookieDirect" });
                  }}
                >
                  清除
                </Button>
              </div>
            </div>
          </div>

          <div className="stealth-settings-section">
            <div className="stealth-settings-row">
              <span className="stealth-settings-label">答题模式</span>
              <Select
                size="small"
                value={draft.answerMode || "all"}
                options={[
                  { label: "整页答题", value: "all" },
                  { label: "逐题答题", value: "single" },
                ]}
                style={{ width: 120 }}
                onChange={(value) => updateDraft("answerMode", value)}
              />
            </div>

            <div className="stealth-settings-row">
              <span className="stealth-settings-label">选项排除线</span>
              <Switch
                size="small"
                checked={Boolean(draft.needLineThrough)}
                onChange={(checked) => updateDraft("needLineThrough", checked)}
              />
            </div>

            <div className="stealth-settings-row">
              <span className="stealth-settings-label">字体大小</span>
              <InputNumber
                size="small"
                min={10}
                max={24}
                addonAfter="px"
                value={Number(draft.fontSize) || 12}
                style={{ width: 100 }}
                onChange={(value) =>
                  updateDraft("fontSize", Number(value) || 12)
                }
              />
            </div>

            <div className="stealth-settings-row">
              <span className="stealth-settings-label">画板笔宽</span>
              <InputNumber
                size="small"
                min={1}
                max={20}
                addonAfter="px"
                value={Number(draft.canvasBrushWidth) || 2}
                style={{ width: 100 }}
                onChange={(value) =>
                  updateDraft("canvasBrushWidth", Number(value) || 2)
                }
              />
            </div>
          </div>

          <div className="stealth-settings-color-grid">
            <div className="stealth-settings-color-item">
              <span className="stealth-settings-label">文字</span>
              <ColorPicker
                size="small"
                showText
                value={String(draft.color || "#bcbec4")}
                onChange={(c) => updateDraft("color", c.toHexString())}
              />
            </div>
            <div className="stealth-settings-color-item">
              <span className="stealth-settings-label">背景</span>
              <ColorPicker
                size="small"
                showText
                value={String(draft.backgroundColor || "#1e1f22")}
                onChange={(c) =>
                  updateDraft("backgroundColor", c.toHexString())
                }
              />
            </div>
            <div className="stealth-settings-color-item">
              <span className="stealth-settings-label">边框</span>
              <ColorPicker
                size="small"
                showText
                value={String(draft.buttonBorderColor || "#393b40")}
                onChange={(c) =>
                  updateDraft("buttonBorderColor", c.toHexString())
                }
              />
            </div>
            <div className="stealth-settings-color-item">
              <span className="stealth-settings-label">画笔</span>
              <ColorPicker
                size="small"
                showText
                value={String(draft.canvasBrushColor || "#d26b6b")}
                onChange={(c) =>
                  updateDraft("canvasBrushColor", c.toHexString())
                }
              />
            </div>
            <div className="stealth-settings-color-item">
              <span className="stealth-settings-label">正确</span>
              <ColorPicker
                size="small"
                showText
                value={String(draft.correctColor || "#5fad65")}
                onChange={(c) => updateDraft("correctColor", c.toHexString())}
              />
            </div>
            <div className="stealth-settings-color-item">
              <span className="stealth-settings-label">错误</span>
              <ColorPicker
                size="small"
                showText
                value={String(draft.wrongColor || "#c75450")}
                onChange={(c) => updateDraft("wrongColor", c.toHexString())}
              />
            </div>
          </div>
        </div>
      </Modal>
      {messageHolder}
    </>
  );
};
