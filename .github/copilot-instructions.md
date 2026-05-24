# ckes教學組工具箱 — 專案指引

## 專案概述

**Tauri v2 + Vue 3 + TypeScript** 桌面應用程式，供 CKES 教學組使用，功能涵蓋派代管理、經費管理、超鐘點設定、Excel 匯出等。

- **產品名稱**: ckes教學組工具箱
- **Bundle ID**: `boats.loren.ckes-curriculum-section`
- **UI 語言**: 繁體中文

## 建置與開發指令

```bash
# 僅啟動前端 dev server（port 1420）
pnpm dev

# 啟動完整 Tauri app（Rust + Vue）
pnpm tauri dev

# 前端型別檢查 + 打包
pnpm build

# 打包完整 Tauri 應用
pnpm tauri build
```

> Vite 固定使用 port 1420（`strictPort: true`），請確保此 port 未被占用。

## 架構

### 前端（`src/`）

- **框架**: Vue 3 `<script setup>` SFC + TypeScript
- **UI**: Vuetify 4（元件透過 `vite-plugin-vuetify` 自動匯入，**勿手動 import**）
- **圖示**: `@mdi/font`（MDI icons）
- **路由**: Vue Router 4，hash history，兩個路由：`/`（Home）、`/assignment`（AssignmentManagement）
- **樣式**: SCSS，支援 `prefers-color-scheme` 深色模式

### 後端（`src-tauri/src/`）

- **框架**: Tauri v2（Rust）
- **資料庫**: SQLite，使用 `rusqlite`（bundled feature）
- **設定檔**: YAML（`serde_yaml`）
- **Excel 匯出**: `spreadsheet-ods`
- **HTTP**: `reqwest`（blocking, json, form）
- **靜態資源**: 放在 `src-tauri/resources/`，透過 `bundle.resources` 打包

## 慣例

- 所有 UI 文字使用**繁體中文**
- Vue 元件一律使用 `<script setup lang="ts">` 語法
- Vuetify 元件**自動匯入**，不需要顯式 import
- Rust Tauri 命令定義在 `src-tauri/src/lib.rs`，並在 `invoke_handler` 中註冊
- 資料庫 schema 與查詢直接在 Rust 命令函式中處理（無 ORM）
- TypeScript strict mode 開啟，注意 `noUnusedLocals`、`noUnusedParameters`
