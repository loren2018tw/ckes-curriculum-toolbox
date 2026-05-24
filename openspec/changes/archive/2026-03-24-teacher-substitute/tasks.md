## 1. 資料庫結構

- [x] 1.1 在 `doc/教學組工具箱資料庫_dll.sql` 新增 `Substitute` 資料表定義（含 UK 約束與 FK 到 Teacher、FundingSource）
- [x] 1.2 在 `src-tauri/src/lib.rs` 的 `init_db()` 函式中加入 `Substitute` 表的 CREATE TABLE IF NOT EXISTS 陳述式

## 2. 後端 Rust 命令

- [x] 2.1 新增 `Substitute` struct（derive Serialize/Deserialize），欄位對應資料表
- [x] 2.2 新增 `SubstituteDetail` struct（含原教師姓名、代課班級名稱、科目、教師姓名、，用於前端顯示）
- [x] 2.3 實作 `add_substitute` 命令：插入新派代記錄，回傳新 ID
- [x] 2.4 實作 `get_substitutes` 命令：依日期查詢，JOIN Teacher（原/代）及 FundingSource，回傳 `Vec<SubstituteDetail>`
- [x] 2.5 實作 `update_substitute` 命令：更新指定 ID 的各欄位
- [x] 2.6 實作 `delete_substitute` 命令：刪除指定 ID 記錄
- [x] 2.7 實作 `get_schedule_for_teacher` 命令：查詢教師在指定日期（依 day_of_week）的課表節次，回傳 `Vec<ScheduleItem>`（含 section、class_id、class_name、subject）
- [x] 2.8 在 `tauri::Builder` 的 `invoke_handler` 中註冊上述五個新命令

## 3. 前端 Vue 介面

- [x] 3.1 在 `AssignmentManagement.vue` 的 `<script setup>` 區塊新增 `Substitute`、`SubstituteDetail`、`ScheduleItem` 介面定義
- [x] 3.2 新增日期選擇器 ref（預設今天）及派代列表、loading 狀態等 reactive 變數
- [x] 3.3 實作 `loadSubstitutes(date)` 函式，呼叫 `get_substitutes` 命令並更新列表
- [x] 3.4 實作 `loadScheduleForTeacher(teacherId, date)` 函式，取得課表節次供對話框使用
- [x] 3.5 實作「單筆新增派代」對話框邏輯：選擇原教師、代課日期，手動編輯星期幾、節數、科目，設定代課教師
- [x] 3.6 實作「快速新增派代」對話框邏輯：選擇原教師、代課日期後自動查詢課表、當日每節課都新增一筆派代紀錄，代課教師暫不指定，由教務人員手動輸入。節次、科目以數字、文字帶入儲存，不要關聯課表資料庫，課表資料用來快速查詢並填入節次、科目用
- [x] 3.7 實作 `saveSubstitute()`：依新增/編輯模式呼叫對應命令，完成後重新整理列表
- [x] 3.7 實作 `deleteSubstitute(id)`：呼叫 `delete_substitute`，完成後重新整理列表
- [x] 3.8 實作 `togglePaymentStatus(item)`：直接呼叫 `update_substitute` 切換 `payment_status`，並更新列表
- [x] 3.9 實作「教師派代」標籤頁 UI 模板：日期選擇器 + 新增按鈕 + data-table（含操作欄位）
- [x] 3.10 實作新增/編輯派代對話框模板（v-dialog），包含原教師搜尋、節次選擇、代課教師搜尋、科目、備註輸入
- [x] 3.11 實作刪除確認對話框模板

## 4. 整合驗證

- [x] 4.1 執行 `cargo build` 確認 Rust 程式碼無編譯錯誤
- [x] 4.2 執行 `npm run dev`（或 `tauri dev`）在前端手動測試新增、查詢、編輯、刪除派代記錄
- [x] 4.3 手動測試重複派代（相同日期、原教師、節次）是否正確顯示錯誤
- [x] 4.4 手動測試代課費狀態切換是否正確更新
