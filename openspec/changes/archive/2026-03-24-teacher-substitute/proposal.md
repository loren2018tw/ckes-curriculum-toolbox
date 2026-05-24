## Why

目前「教師派代」標籤頁（`AssignmentManagement.vue`）僅為佔位符，缺乏實際派代操作功能。學校教務人員需要一套完整的流程，能在指定日期的某節課中，記錄「誰（被代課教師）需要代誰（原任教師）上哪個班的哪門課」，並追蹤代課費核付進度，以整合現有的課表與教師資料。

## What Changes

- 新增 `Substitute` 資料表，儲存每筆派代記錄（日期、節次、原教師（關聯教師表 teacher_id）、代課教師（關聯教師表 teacher_id）、班級(VARCHAR(10))、科目(VARCHAR(10))、派代經費來源（關聯經費來源表 funding_id）、備註）
- 新增後端 Rust 命令：新增、查詢、更新、刪除派代記錄
- 實作「教師派代」標籤頁 UI：
  - 單筆新增派代紀錄
  - 快速新增某教師當日有課的節數派代紀錄，每一節課一筆派代紀錄，代課教師暫不指定，由教務人員手動輸入。節次、科目以數字、文字帶入儲存，不要關聯課表資料庫，課表資料用來快速查詢並填入節次、科目用
  - 單筆新增或編輯派代記錄：選擇代課教師 →選擇經費來源→ 填寫備註
  - 儲存前檢查是否有重複派代紀錄（相同日期、原教師、節次）
  - 儲存前檢查代課教師是否已有派代紀錄（相同日期、代課教師、節次）

## Capabilities

### New Capabilities

- `substitute-record`: 派代記錄的 CRUD 管理，包含新增/查詢/更新/刪除操作

### Modified Capabilities

（無既有 spec 需異動）

## Impact

- **資料庫**：新增 `Substitute` 表，外鍵關聯 `Teacher`、`FundingSource`
- **後端 Rust**（`src-tauri/src/lib.rs`）：新增命令 `add_substitute`、`get_substitutes`、`update_substitute`、`delete_substitute`
- **前端 Vue**（`src/views/AssignmentManagement.vue`）：實作「教師派代」標籤頁，使用 Vuetify 元件
- **SQL Migrations**（`doc/教學組工具箱資料庫_dll.sql`）：新增 `Substitute` 表定義
