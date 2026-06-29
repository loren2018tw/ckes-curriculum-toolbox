## Why

日薪派代編輯對話框目前會自動篩選掉當日有課務衝突的教師，但在某些情況下（如急需找代課、跨班調度複雜），使用者需要看到所有教師清單並自行判斷。目前鐘點派代已有「不做代課教師課務篩選」勾選框可跳過篩選，日薪派代卻缺乏此功能，造成操作不一致。

## What Changes

- 在日薪派代編輯對話框（新增/編輯）中加入「不做代課教師課務篩選」勾選框
- 勾選後，代課教師下拉選單顯示所有在職教師，不做課務衝突篩選
- 勾選後，儲存前跳過課務衝突檢查
- 重設對話框時一併重設此勾選狀態

## Capabilities

### New Capabilities
- `daily-substitute-skip-filter`: 日薪派代跳過教師課務篩選

### Modified Capabilities
<!-- No changes to existing specs - this is a UI enhancement within the existing daily substitute workflow -->

## Impact

- `src/views/AssignmentManagement.vue`：新增 `skipDailySubstituteTeacherFilter` ref、修改 `filteredDailySubstituteTeachers` computed、修改 `saveDailySubstitute` 衝突檢查邏輯、修改 `openAddDailySubstitute`/`openEditDailySubstitute` 重設邏輯、修改 `updateDailyScheduleBusyTeachers` watch、在日薪派代對話框模板中加入 checkbox
