## 1. 後端核心邏輯

- [x] 1.1 新增輔助函式 `expand_overtime_dates`：接收 `year`、`month`、`day_of_week`，回傳該月所有符合星期幾的 `NaiveDate` 清單
- [x] 1.2 新增輔助函式 `query_overtime_settings`：查詢 `OvertimeSetting` JOIN `Teacher`（`employment_status = 0`）JOIN `FundingSource`，回傳在職教師的超鐘點設定清單
- [x] 1.3 新增輔助函式 `query_substitute_records`：查詢指定教師在指定月份的 `Substitute`（date + section）與 `DailySubstitute`（date）紀錄，用於扣除判斷
- [x] 1.4 新增輔助函式 `build_overtime_report_data`：整合展開日期、分組、扣除邏輯，回傳 `HashMap<經費來源, Vec<教師超鐘點資料>>`，結構含 teacher_name、weekly_sessions、remark（日期節次字串）、sections_subtotal、subtotal

## 2. ODS 範本套印

- [x] 2.1 新增輔助函式 `get_overtime_pay_ods_template_path`：取得 `超鐘點薪資清冊.ods` 範本檔路徑（沿用現有模式區分 debug/release）
- [x] 2.2 新增輔助函式 `render_overtime_pay_sheet`：接收工作表、經費來源名稱、教師資料清單，執行標籤替換（`{{year}}`、`{{month}}`、`{{funding_id}}`）、逐列套印教師資料（`{{number}}`、`{{teacher_name}}`、`{{weekly_sessions}}`、`{{remark}}`、`{{sections_subtotal}}`、`{{subtotal}}`）、插入資料列並保留列高與樣式
- [x] 2.3 實作合計列公式修正：掃描合計列（資料起始列 + 教師數量的下一列）中的 SUM 公式，更新結束列號為最後一筆教師資料列，並清除快取值

## 3. Tauri Command

- [x] 3.1 新增 `export_overtime_pay_report` Tauri command：接收 `year: i32`、`month: u32` 參數，呼叫 `build_overtime_report_data` 取得分組資料，讀取範本、為每個經費來源複製工作表並套印、儲存檔案至匯出資料夾
- [x] 3.2 在 `invoke_handler` 中註冊 `export_overtime_pay_report` command
- [x] 3.3 處理邊界情況：無超鐘點資料時回傳錯誤訊息「此月份無超鐘點資料」

## 4. 前端 UI

- [x] 4.1 在 `AssignmentManagement.vue` 的「代課總覽」區段新增「列印超鐘點薪支」按鈕
- [x] 4.2 新增月份選擇對話框（沿用 `dailyReportMonthDialog` 模式），綁定 `overtimeReportMonth` ref
- [x] 4.3 實作 `printOvertimePayReport` 函式：解析選擇的月份、呼叫 `invoke("export_overtime_pay_report", { year, month })`、顯示成功或失敗對話框

## 5. 驗證與測試

- [x] 5.1 手動驗證：建立測試用超鐘點設定資料，執行匯出並檢查 ODS 檔案內容（標籤替換、分組工作表、公式範圍）
- [x] 5.2 驗證請假扣除邏輯：建立派代紀錄與日薪派代紀錄，確認對應節次已從報表中剔除
- [x] 5.3 驗證邊界情況：空資料、單一教師、多經費來源情境
