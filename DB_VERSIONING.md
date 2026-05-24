# DB Versioning 規範

本文件定義本專案的 SQLite schema 版本管理方式，目標是：

- 已安裝舊版程式可安全升級，不破壞既有資料。
- 新安裝可快速建立最新 schema。
- 每次 schema 變更都有可追蹤、可測試的升級路徑。

## 1. 核心原則

1. 新安裝走「最新 DDL 快照」。
2. 舊安裝走「migration 逐版升級」。
3. 發版後 migration 採 forward-only，不修改歷史 migration。
4. 每次 schema 變更都必須伴隨版本號遞增與測試。

## 2. 版本欄位存放

使用 SQLite 內建版本欄位：`PRAGMA user_version`。

- `user_version = 0`：未版本化（legacy 或空資料庫）。
- `user_version >= 1`：已版本化。

目前專案設定：

- `LEGACY_BASELINE_VERSION = 1`
- `LATEST_SCHEMA_VERSION = 1`

> 註：v1 release 未寫入 `user_version`，升級時會偵測核心表，若符合 v1 legacy 結構則自動補標為 v1。

## 3. v1 -> v2 -> v3 命名規範

### 3.1 版本規則

- v1：第一個正式 release 的 schema baseline。
- v2：在 v1 之後第一個 schema 變更版本。
- v3：在 v2 之後第一個 schema 變更版本。

版本號不可跳號，必須連續遞增。

### 3.2 migration 檔名

建議放在 `src-tauri/migrations/`：

- `0001_init.sql`（僅供新環境參考，不一定由程式執行）
- `0002_add_xxx.sql`
- `0003_backfill_xxx.sql`

若暫時不拆 SQL 檔，也可先直接寫在 Rust 的 migration step 中；但建議最終仍拆檔以利審查。

## 4. 程式架構（已建立骨架）

位置：`src-tauri/src/lib.rs`

已提供以下函式：

- `get_schema_version(conn)`：讀取 `PRAGMA user_version`
- `set_schema_version(conn, version)`：寫入 `PRAGMA user_version`
- `table_exists(conn, table_name)`：檢查資料表存在
- `is_v1_legacy_schema(conn)`：判斷是否為 v1 未版本化結構
- `run_migration_step(conn, from_version)`：單步遷移（目前預留）
- `migrate_db(conn)`：升級主流程

啟動流程：

1. 開 DB。
2. 若 DB 不存在，先套用最新 DDL，寫入 `LATEST_SCHEMA_VERSION`。
3. 一律呼叫 `migrate_db`。

未來新增 v2/v3 時，只需：

1. 將 `LATEST_SCHEMA_VERSION` 由 1 改 2（或 3）。
2. 在 `run_migration_step` 增加 `from_version == 1`（或 2）的升級邏輯。
3. 補對應測試與文件。

## 5. PR 檢查清單

當 PR 涉及 DB schema：

- [ ] 已確認此 PR 是否變更 schema（欄位、索引、約束、資料表）。
- [ ] 已新增 migration step（至少一段 from_version -> from_version+1）。
- [ ] 已更新 `LATEST_SCHEMA_VERSION`。
- [ ] 已更新 DDL 快照（新安裝可直接建到最新版）。
- [ ] 已評估 backfill 邏輯（若新欄位需預設值或資料轉換）。
- [ ] 已確認 migration 在交易中執行，失敗可 rollback。
- [ ] 已補測試（新安裝、舊版升級、失敗回復）。

## 6. 測試清單

### 6.1 新安裝測試

- 空資料夾啟動程式，應可建立 DB。
- `user_version` 應等於 `LATEST_SCHEMA_VERSION`。
- 基本功能可正常讀寫。

### 6.2 升級測試

- 使用 v1 既有資料庫啟動新版程式。
- 應自動升級到最新版。
- 核心資料筆數不可異常減少。

### 6.3 失敗回復測試

- 模擬 migration 中途失敗。
- 確認 rollback 後資料仍可讀。
- 確認有可用備份（建議發版前自動備份 DB 檔）。

## 7. 開發流程建議（頻繁改 DDL 的情境）

### 7.1 未發布前（本機開發）

- 可快速調整 DDL。
- migration 可重整（squash）以降低噪音。

### 7.2 已發布後（正式版本）

- 不修改舊 migration，只新增下一版。
- 每次 schema 異動都要有升級路徑與測試。

## 8. 何時需要外部 migration 套件

目前專案規模可先維持「純 rusqlite + 自建 migration runner」。

若未來出現以下情境，可考慮導入套件（如 refinery）：

- migration 檔案數量快速成長。
- 需要更嚴謹的 migration 管理與審核流程。
- 多位開發者同時維護 DB 變更。

---

最後更新時間：2026-03-30
