## Why

目前教學組需要每月手動計算教師超鐘點節數並扣除請假代課日，再填寫超鐘點薪資清冊。此流程耗時且容易出錯。系統已有完整的超鐘點設定（`OvertimeSetting`）、派代紀錄（`Substitute`）與日薪派代（`DailySubstitute`）資料，可自動產出報表。

## What Changes

- **派代管理 → 代課總覽** 頁面新增「列印超鐘點薪支」按鈕
- 按鈕點擊後彈出月份選擇對話框，讓使用者選擇要列印的年月（如 2026 年 3 月）
- 後端新增 Tauri command `export_overtime_pay_report`，實作：
  - 從 `OvertimeSetting` 撈取在職教師的超鐘點設定，依 `funding_id`（經費來源）分組
  - 根據指定月份計算每位教師各星期幾在該月的所有日期，展開為超鐘點節次清單
  - 比對 `Substitute`（派代紀錄）與 `DailySubstitute`（日薪派代），若原教師該節課或該日有請假代課，則從超鐘點清單中剔除
  - 以 `超鐘點薪資清冊.ods` 範本產出報表，每個經費來源為獨立工作表
  - 套印教師資料列（序號、姓名、每週節數、日期節次備註、實際節數、小計金額）
  - 合計列公式範圍依實際資料列數修正
- 報表儲存於應用程式設定的匯出資料夾，檔名格式：`超鐘點薪資清冊_{}年{}月.ods`

## Capabilities

### New Capabilities

- `overtime-pay-report-export`: 超鐘點薪資清冊匯出功能，涵蓋超鐘點節數計算、請假扣除邏輯、依經費來源分組、ODS 範本套印與公式修正

### Modified Capabilities

（無）

## Impact

- **後端（Rust）**：`lib.rs` 新增 `export_overtime_pay_report` command 及相關輔助函式；使用既有的 `spreadsheet-ods` crate 操作 ODS 範本
- **前端（Vue）**：`AssignmentManagement.vue` 新增列印按鈕、月份選擇對話框、成功/失敗提示
- **範本檔案**：使用既有的 `src-tauri/resources/超鐘點薪資清冊.ods` 範本
- **資料庫**：僅讀取，無 schema 變更
- **設定值依賴**：使用 `AppSettings.teaching_hourly_rate`（教學鐘點費）計算小計金額
