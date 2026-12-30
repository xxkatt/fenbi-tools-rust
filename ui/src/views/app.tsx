import * as React from "react";
import { ConfigProvider, theme } from "antd";
import zhCN from "antd/locale/zh_CN";
import { Routes, Route, HashRouter } from "react-router-dom";
import { Home } from "./pages/Index";
import { History } from "./pages/History";
import { Detail } from "./pages/Detail";
import { SydwmsDetail } from "./pages/SydwmsDetail";
import { Answer } from "./pages/Answer";
import { Errors } from "./pages/Errors";
import { ErrorsDetail } from "./pages/ErrorsDetail";
import { Papers } from "./pages/Papers";
import { SettingProvider } from "./components/hooks";
import { DisguiseProvider, useDisguise } from "./components/disguise";
import { SettingsModal } from "./components/settings-modal";
import { useSidebarAction } from "./hooks/useSidebarAction";

import "./style/index.less";
import "./style/disguise.less";

const DisguiseToggleListener: React.FC = () => {
  const { startDisguise } = useDisguise();
  useSidebarAction("toggleDisguise", startDisguise);
  return null;
};

export const App = () => {
  return (
    <ConfigProvider
      locale={zhCN}
      theme={{
        algorithm: theme.darkAlgorithm,
        token: {
          borderRadius: 4,
          fontSize: 12,
          controlHeight: 26,
          colorPrimary: "#3574f0",
          colorBgBase: "#1e1f22",
          colorBgElevated: "#2b2d30",
          colorBgContainer: "#1e1f22",
          colorBorder: "#393b40",
          colorText: "#bcbec4",
          colorTextSecondary: "#868a91",
        },
      }}
    >
      <SettingProvider>
        <DisguiseProvider>
          <DisguiseToggleListener />
          <SettingsModal />
          <div className="app">
            <HashRouter>
              <Routes>
                <Route index path="/" element={<Home />} />
                <Route path="/detail" element={<Detail />} />
                <Route path="/sydwms-detail" element={<SydwmsDetail />} />
                <Route path="/history" element={<History />} />
                <Route path="/answer" element={<Answer />} />
                <Route path="/errors" element={<Errors />} />
                <Route path="/errors-detail" element={<ErrorsDetail />} />
                <Route path="/collections" element={<Errors collection />} />
                <Route
                  path="/collections-detail"
                  element={<ErrorsDetail collection />}
                />
                <Route path="/papers" element={<Papers />} />
              </Routes>
            </HashRouter>
          </div>
        </DisguiseProvider>
      </SettingProvider>
    </ConfigProvider>
  );
};
