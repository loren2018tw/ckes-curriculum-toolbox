## 1. 新增狀態變數與修改篩選邏輯

- [x] 1.1 在 `AssignmentManagement.vue` 中新增 `skipDailySubstituteTeacherFilter` ref（預設 `false`），置於日薪派代相關資料區段
- [x] 1.2 修改 `filteredDailySubstituteTeachers` computed，在勾選時回傳完整 `teachers.value`，否則維持現有 `dailyScheduleBusyTeacherIds` 排除邏輯
- [x] 1.3 修改 `updateDailyScheduleBusyTeachers` 的 watch callback，在勾選檢查時不清除已選的代課教師 ID

## 2. 修改儲存邏輯

- [x] 2.1 在 `saveDailySubstitute` 開頭加入 `if (skipDailySubstituteTeacherFilter.value)` 短路條件，跳過所有衝突檢查後直接執行新增/更新

## 3. 重設邏輯

- [x] 3.1 在 `openAddDailySubstitute` 中將 `skipDailySubstituteTeacherFilter` 設為 `false`
- [x] 3.2 在 `openEditDailySubstitute` 中將 `skipDailySubstituteTeacherFilter` 設為 `false`

## 4. 加入 UI 勾選框

- [x] 4.1 在日薪派代編輯對話框模板中，於代課教師 `v-autocomplete` 下方加入 `v-checkbox`，绑定 `skipDailySubstituteTeacherFilter`，標籤文字為「不做代課教師課務篩選」
