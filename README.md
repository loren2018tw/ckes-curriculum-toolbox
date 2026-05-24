# ckes教學組工具箱

供 CKES 教學組使用的桌面應用程式，涵蓋派代管理、經費管理、超鐘點設定及 ODS 報表匯出等功能。

**Bundle ID**: `boats.loren.ckes-curriculum-section`  
**技術棧**: Tauri v2 + Vue 3 + TypeScript + SQLite

---

## 功能說明

### 首頁（Home）

- 顯示目前學期學校概況：學年學期、在職教師人數、在籍學生人數、各年級班級與人數統計
- 透過 OAuth 向 `api.tc.edu.tw` 同步學期資料（教師、學生、班級、課表）
- 設定管理：OAuth Client ID / Secret、報表輸出目錄、薪資計算參數（加成比率、超鐘點時薪等）、UI 字級縮放

### 教師管理（TeacherManagement）

- 檢視所有教師清單（含在職 / 離職狀態）
- 為教師指定薪級（只有需要支領日薪代課的教師才需要設定）
- 管理超鐘點設定：設定教師特定節次為超鐘點，並指定經費來源

### 派代管理（AssignmentManagement）

- **鐘點代課**：依日期新增 / 編輯 / 刪除節次代課紀錄（原任教師、代課教師、班級、科目、經費來源）
- **日薪代課**：新增 / 編輯 / 刪除全日代課紀錄
- 新增代課時可自動帶入被代教師當日課表供參考
- 依日期瀏覽代課紀錄

### 報表匯出

- **超鐘點費明細表**：指定學期日期區間，依教師彙整超鐘點節次、計算應付金額，匯出 ODS
- **代課簽到表**：依指定日期區間，以 ODS 範本填入代課資料後匯出
- **日薪代課費明細表**：依日期區間彙整日薪代課教師費用，匯出 ODS
- **鐘點代課費明細表**：依日期區間計算鐘點代課費用，匯出 ODS
- 報表輸出目錄可在設定頁面指定，預設為使用者家目錄

### 使用指南（UserGuide）

- 程式內建使用說明頁面

---

## 建置與開發

```bash
# 安裝相依套件
pnpm install

# 啟動完整 Tauri app（Rust + Vue）
pnpm tauri dev

# 前端型別檢查 + 打包
pnpm build

# 打包完整 Tauri 應用
pnpm tauri build
```

> Vite 固定使用 port 1420（`strictPort: true`），請確保此 port 未被占用。

---

## 架構

### 前端（`src/`）

| 項目 | 說明                                                              |
| ---- | ----------------------------------------------------------------- |
| 框架 | Vue 3 `<script setup>` SFC + TypeScript                           |
| UI   | Vuetify 4，透過 `vite-plugin-vuetify` 自動匯入，**勿手動 import** |
| 圖示 | `@mdi/font`（MDI icons）                                          |
| 路由 | Vue Router 4，hash history                                        |
| 樣式 | SCSS，支援 `prefers-color-scheme` 深色模式                        |

**路由表**

| 路徑          | 元件                       | 說明                     |
| ------------- | -------------------------- | ------------------------ |
| `/`           | `Home.vue`                 | 首頁 / 概況              |
| `/teacher`    | `TeacherManagement.vue`    | 教師 / 薪級 / 超鐘點管理 |
| `/assignment` | `AssignmentManagement.vue` | 派代管理                 |
| `/guide`      | `UserGuide.vue`            | 使用指南                 |

### 後端（`src-tauri/src/`）

| 項目     | 說明                                                        |
| -------- | ----------------------------------------------------------- |
| 框架     | Tauri v2（Rust）                                            |
| 資料庫   | SQLite，使用 `rusqlite`（bundled feature）                  |
| 設定檔   | YAML（`serde_yaml`），儲存於 app local data 目錄            |
| 報表匯出 | `spreadsheet-ods`，以 `resources/` 目錄下的 ODS 檔為範本    |
| HTTP     | `reqwest`（blocking, json, form）—用於 OAuth 及學期資料同步 |
| 靜態資源 | `src-tauri/resources/`，透過 `bundle.resources` 打包        |

**資料庫版本管理**

資料庫採 `PRAGMA user_version` 追蹤 schema 版本，啟動時自動執行 migration。詳見 [DB_VERSIONING.md](DB_VERSIONING.md) 與 [doc/教學組工具箱資料庫\_DDL.sql](doc/教學組工具箱資料庫_DDL.sql)。

---

## 相關文件

- [DB_VERSIONING.md](DB_VERSIONING.md)：資料庫版本管理說明
- [doc/教學組工具箱資料庫\_DDL.sql](doc/教學組工具箱資料庫_DDL.sql)：資料庫 schema
- [openspec/](openspec/)：功能規格與變更記錄
