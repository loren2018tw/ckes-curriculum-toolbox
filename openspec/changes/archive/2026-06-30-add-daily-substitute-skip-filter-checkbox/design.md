## Context

日薪派代編輯對話框中的代課教師選單目前透過 `filteredDailySubstituteTeachers` computed property 進行篩選，排除 `dailyScheduleBusyTeacherIds` 中的教師（即當日有課務者）。儲存時 `saveDailySubstitute` 也會執行多項衝突檢查（重複派代、與鐘點派代衝突等）。

鐘點派代已有「不做代課教師課務篩選」的完整實作模式，本設計直接沿用相同架構。

## Goals / Non-Goals

**Goals:**
- 在日薪派代新增/編輯對話框中提供「不做代課教師課務篩選」勾選框
- 勾選後教師選單顯示所有教師（不排除課務衝突者）
- 勾選後儲存時跳過衝突檢查
- 對話框關閉/重設時自動取消勾選

**Non-Goals:**
- 不修改鐘點派代既有行為
- 不修改後端 API 或資料庫結構
- 不影響報表匯出功能

## Decisions

| 決策 | 選擇 | 說明 |
|------|------|------|
| 狀態管理 | `skipDailySubstituteTeacherFilter` ref | 沿用鐘點派代 `skipSubstituteTeacherFilter` 模式，由前端單一 ref 控制 |
| 篩選邏輯 | 修改 `filteredDailySubstituteTeachers` | 勾選時回傳完整 `teachers.value`，否則維持現有 `dailyScheduleBusyTeacherIds` 排除邏輯 |
| 儲存檢查 | 在 `saveDailySubstitute` 開頭加入 `if (skipDailySubstituteTeacherFilter.value) return` 短路 | 跳過所有衝突檢查，直接執行新增/更新 |
| 重設機制 | `openAddDailySubstitute` / `openEditDailySubstitute` 中設為 `false` | 確保每次開啟對話框都從未勾選狀態開始 |
| watch 處理 | 在 `updateDailyScheduleBusyTeachers` 的 watch callback 中檢查旗標 | 勾選時不清除已選的代課教師 ID |

## Risks / Trade-offs

- **跳過檢查可能導致重複資料**：使用者勾選跳過篩選後若手動選到已派代的教師，儲存時不會阻擋。可接受——此為使用者刻意選擇的行為，與鐘點派代現有設計一致。
- **SQL UNIQUE 約束**：資料庫層級仍有 `UNIQUE (substitute_date, original_teacher_id, section)` 約束，但日薪派代（`DailySubstitute`）無此唯一約束，僅透過應用層檢查。跳過檢查後若產生重複資料，後續可手動編輯刪除。
