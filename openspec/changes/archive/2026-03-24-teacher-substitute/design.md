## Context

本專案為 Tauri 桌面應用程式，前端使用 Vue 3 + Vuetify，後端使用 Rust + SQLite（rusqlite）。「派代管理」頁面（`AssignmentManagement.vue`）已包含「代課總覽」、「教師派代」、「經費來源」、「超鐘點設定」四個標籤頁，其中「教師派代」目前為空白佔位符狀態。資料庫已有 `Teacher`、`Schedule`（班級課表）、`Class`、`Semester` 等相關表。

## Goals / Non-Goals

**Goals:**

- 設計 `Substitute` 資料表結構，完整記錄每筆派代所需資訊
- 定義後端 Rust 命令介面（新增、查詢、更新、刪除）
- 設計「教師派代」標籤頁 UI 流程（以日期篩選、新增派代、編輯、刪除、標記代課費）
- 說明各層技術選型與取捨

**Non-Goals:**

- 代課總覽的彙總統計（另一標籤頁）
- 代課費計算邏輯（超鐘點費率換算）
- 出勤系統或請假申請整合

## Decisions

### D1：資料表設計

**決策**：新增 `Substitute` 表，欄位包含：

| 欄位                    | 型別                 | 說明                                          |
| ----------------------- | -------------------- | --------------------------------------------- |
| `substitute_id`         | INTEGER PK           | 自增主鍵                                      |
| `substitute_date`       | DATE NOT NULL        | 派代日期                                      |
| `day_of_week`           | INT NOT NULL         | 星期（依日期自動計算，存入方便查詢）          |
| `section`               | INT NOT NULL         | 節次                                          |
| `original_teacher_id`   | VARCHAR(50)          | 原教師 ID（FK → Teacher）                     |
| `substitute_teacher_id` | VARCHAR(50) NOT NULL | 代課教師 ID（FK → Teacher）                   |
| `class_id`              | INT                  | 被代班級 ID（FK → Class，可 NULL 代表自習）   |
| `subject`               | VARCHAR(50)          | 科目（從課表帶入，可手動覆蓋）                |
| `funding_id`            | INT                  | 關聯的經費來源（FK → FundingSource，可 NULL） |
| `remarks`               | TEXT                 | 備註                                          |

**不直接 FK 到 Schedule**：由於課表可能因排課調整而變動，直接儲存班級/科目資訊更為穩定。

**唯一約束**：`(substitute_date, original_teacher_id, section)` 確保同一教師同節課不重複派代。

### D2：後端命令

**決策**：新增 4 個 Tauri 命令，使用 `rusqlite` 進行資料庫操作，遵循現有命令命名與錯誤處理慣例（回傳 `Result<T, String>`）：

- `add_substitute(substitute: Substitute) → Result<i64, String>`
- `get_substitutes(date: String) → Result<Vec<Substitute>, String>` — 以日期查詢，回傳含教師姓名的 join 結果
- `update_substitute(substitute: Substitute) → Result<(), String>`
- `delete_substitute(substitute_id: i64) → Result<(), String>`
- `get_schedule_for_teacher(teacher_id: String, date: String) → Result<Vec<ScheduleItem>, String>` — 輔助查詢：取得某教師在指定日期的課表節次，供新增派代時自動帶入

### D3：前端 UI 流程

**決策**：

1. 頁面頂端顯示日期選擇器（預設今天）
2. 下方顯示當天所有派代記錄列表（data-table），欄位：原教師、節次、班級、科目、代課教師、代課費狀態、操作按鈕
3. 新增派代對話框流程：選擇原教師 → 選擇代課教師 → 填寫備註 → 選擇經費來源
4. 使用 `v-autocomplete` 搜尋教師，沿用超鐘點設定中的 `get_teachers_list` 命令

## Risks / Trade-offs

- **`day_of_week` 重複儲存** → 可由前端或後端依 `substitute_date` 計算，但為簡化查詢直接存入；遷移時需確保一致性
- **課表變動** → 已決定不直接 FK Schedule，科目欄位以字串儲存，避免課表更動造成孤立記錄
- **SQLite 的日期查詢** → 日期格式統一使用 ISO 8601（`YYYY-MM-DD`），查詢時使用字串比對
