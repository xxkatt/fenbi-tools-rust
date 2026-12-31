# Fenbi Tools · OpenIDEA

非官方粉笔学习插件的 OpenIDEA（Rust + WebAssembly）实现，参考 `fenbi-tools` 与 `fenbi-tools-java`。

Rust (WASM) 负责 OpenIDEA 平台集成、系统钥匙串 Cookie 注入、沙箱网络代理（含图片与 HLS 媒体代理）、题库路由、本地判分与持久化状态；右侧工具窗口内嵌 React 刷题工作台。安装后无需本地 HTTP 服务或 Node.js 运行时。

## 界面预览

原生融入 OpenIDEA 侧边工具窗口，与代码编辑器同屏并行——写代码间隙即可直接刷题，按 `Ctrl/Cmd+K` 一键切换伪装模式并自动暂停计时，无需本地服务、开箱即用。

| 题库首页与专项目录 | 沉浸式刷题工作台 |
| :---: | :---: |
| <img src="docs/images/home.png" alt="题库首页与专项目录" width="340" /> | <img src="docs/images/practice.png" alt="沉浸式刷题工作台" width="340" /> |
| 科目与考区一目了然，集成历年试卷、错题本、收藏、快速练习与智能组卷，支持一键续刷最近记录及展开完整专项目录进度树 | 支持逐题 / 整页答题模式切换、实时计时与暂停、单题收藏与快捷切题，紧凑排版贴合 IDE 侧边栏，随时 `Ctrl/Cmd+K` 一键伪装 |

## 首次使用

1. **安装或链接插件**：
   - 本地开发加载：在项目根目录运行 `openidea-plugin link .`，在 OpenIDEA「设置 › 插件」中允许该插件运行。
   - 或打包安装：使用 `openidea-plugin pack` 生成 `.oiplugin` 后，在 OpenIDEA「设置 › 插件 › 齿轮 › 从磁盘安装插件…」选择安装。
2. **登录粉笔官网**：在浏览器登录粉笔官网，进入目标题库并选好考试地区（事业单位题库也需先在官网选好地区）。
3. **填写 Cookie**：打开右侧工具窗口 **Fenbi**，点击顶部工具栏「账号」（或运行命令 `Fenbi Tools: 设置粉笔 Cookie`，或在「设置 › 插件 › Fenbi Tools」密钥区）填写自己的粉笔 Cookie。
4. **开始刷题**：Cookie 保存后页面会自动刷新；如登录过期，重新登录粉笔官网并更新 Cookie 即可。

## 支持功能

| 模块 | 说明 |
| --- | --- |
| 科目与考区 | 行测、申论、公安专业、事业编职测/公基、综合应用能力、公务员及事业单位面试；科目入口随账号所选考试显示，考区沿用粉笔官网。 |
| 练习模式 | 知识点练习、快速练习、按年份智能组卷、历年真题、每组题量调整、继续未完成练习。 |
| 作答与解析 | 整页/逐题答题、单选/多选、选项排除线、暂停计时、题目配图自动代理显示、申论文字作答、交卷报告、答案解析及历史记录回看。 |
| 错题与收藏 | 错题知识点树、分页重练（答对自动移出错题本）、我的收藏与收藏重练（不会移出错题）、题目统计信息。 |
| 申论与面试 | 申论历年真题预览（材料、参考答案、补充解析）；面试逐题查看题干、笔记、示范作答及内置 HLS 音视频播放。 |
| 辅助工具 | 伪装模式（`Ctrl/Cmd+K`，自动暂停计时）、外观配色与字体大小自定义。 |

## 权限说明（Capabilities）

| 权限 | 类型 | 用途说明 |
| --- | --- | --- |
| `storage` | 必需 | 保存外观主题、答题模式及进行中的本地错题/收藏练习会话状态。 |
| `secrets` | 必需 | 将用户主动填写的粉笔 Cookie 加密存入系统钥匙串，仅由宿主在请求粉笔官方接口时注入请求头，插件代码与前端页面均无法读回明文。 |
| `net:*.fenbi.com` | 必需 | 访问粉笔官方题库、课程、解析及面试直播接口（`tiku.fenbi.com`、`ke.fenbi.com`、`live.fenbi.com`）。 |
| `net:*.fbstatic.cn` | 必需 | 加载粉笔官方静态题干、解析数据、题目配图与面试音视频分片（不携带 Cookie）。 |
| `net:*.fbcontent.cn` | 可选 | 加载部分托管在粉笔内容 CDN 上的题目配图（不携带 Cookie）。 |

## 架构与安全边界

- **无排行榜与编辑器注释侵入**：不接入任何第三方排行榜服务，不向非粉笔域名上报任何用户数据；仅使用右侧工具窗口，不修改源码文件。
- **Cookie 零明文回读**：Cookie 通过 OpenIDEA `secrets` 保存在系统钥匙串中，仅在请求 `tiku.fenbi.com`、`ke.fenbi.com`、`live.fenbi.com` 时由宿主以 `{{secret:cookie}}` 占位符注入请求头，WASM 代码与前端页面均无法读取明文 Cookie，CDN 图片与公开分片请求不携带 Cookie。
- **沙箱 WebView 适配**：针对 OpenIDEA 严格的沙箱 CSP，前端图片与面试 HLS/音视频分片统一经由 Rust 后端白名单域名校验后通过视图消息桥接加载。
- **可复现前端构建**：`web/main.js` 与 `web/main.css` 直接由本仓库 `ui/src/` 经 `npm --prefix ui run build` 构建；`web/hls.min.js` 为未修改的上游 `hls.js`（Apache-2.0，许可见 `licenses/`）。
- **状态持久化**：外观设置、伪装界面状态及进行中的错题/收藏练习会话保存在 `host::storage`，在 WASM 实例空闲回收后仍可正常恢复判分。

## 开发与构建

```bash
# 1. 运行 Rust 离线契约测试与 MockHost 集成测试
cargo test

# 2. 修改前端界面时重新构建 web/main.js
cd ui && npm install && npm run build && cd ..

# 3. 编译 WASM 组件并按 OpenIDEA 安装规则校验插件包
openidea-plugin build
openidea-plugin check
```

## 许可与来源

本插件参考 `fenbi-tools`（原作者 Mrxiiaobai）与 `fenbi-tools-java`，沿用 PolyForm Noncommercial 1.0.0 许可协议（详见 [LICENSE.md](LICENSE.md)），前端第三方依赖及 `hls.js` 许可随附于 `licenses/` 目录。

## 免责声明

本插件为个人开发的非官方学习辅助工具，与粉笔及其关联公司不存在任何官方关系、授权关系或合作关系。本插件不用于绕过登录、会员权限、验证码、风控、限流或其他技术措施，仅用于用户主动触发的本地学习请求，不以任何形式收费。用户应确保使用行为符合相关法律法规及粉笔平台用户协议。
