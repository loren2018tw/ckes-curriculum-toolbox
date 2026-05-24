## 1. 後端資料查詢

- [x] 1.1 新增 `query_hourly_substitute_fee_records` 函式：查詢指定月份的鐘點派代紀錄，透過 LEFT JOIN `OvertimeSetting` 剔除原教師該節課屬於超鐘點的紀錄，回傳包含代課教師姓名、原教師姓名、代課日期、節次、經費來源等欄位
- [x] 1.2 新增 `group_hourly_substitute_records` 函式：將查詢結果依經費來源分組，`funding_id` 為 NULL 歸為「未設定經費來源」；每組內以 `substitute_teacher_id` 聚合，統計代課節數並組合備註文字（格式：`{月}/{日}(第幾節)代{原教師姓名}`，依日期與節次排序，以全形頓號分隔）

## 2. 後端 ODS 套印

- [x] 2.1 新增 `render_hourly_substitute_fee_sheet` 函式：對工作表執行範本套印，包含 `{{year}}`、`{{month}}` 表頭置換，找到範本資料列（含 `{{teacher_name}}`）後插入額外列，每列填入 `{{teacher_name}}`、`{{teaching_hourly_rate}}`、`{{section_count}}`、`{{health_insurance_premiums}}`、`{{remark}}`
- [x] 2.2 在 `render_hourly_substitute_fee_sheet` 中實作資料列公式修正：遍歷每列的所有儲存格，將公式中範本列號替換為實際列號（ODS 列號為 1-based）
- [x] 2.3 在 `render_hourly_substitute_fee_sheet` 中實作合計列公式修正：資料列起始列 S + 教師數 M 之後為合計列，修正合計列所有 SUM 公式的結束列號為 S+M-1，並清除所有含公式儲存格的快取值

## 3. 後端 Tauri 命令

- [x] 3.1 新增 `export_hourly_substitute_fee_report` Tauri 命令：接收 `year: i32, month: i32` 參數，呼叫查詢與分組函式，讀取 `鐘點代課費明細表.ods` 範本，為每個經費來源群組複製工作表並呼叫套印函式，儲存至匯出資料夾
- [x] 3.2 在 `invoke_handler` 中註冊 `export_hourly_substitute_fee_report` 命令
- [x] 3.3 處理錯誤情境：篩選後無紀錄時回傳錯誤訊息「此月份無鐘點代課紀錄」、匯出資料夾不存在時自動建立、儲存成功後自動開啟檔案

## 4. 前端 UI

- [x] 4.1 在 `AssignmentManagement.vue` 的「代課總覽」區段新增「列印鐘點代課費明細」按鈕
- [x] 4.2 新增月份選擇對話框（可復用現有的月份選擇模式），預設當月份
- [x] 4.3 實作 `printHourlySubstituteFeeReport` 函式：確認月份後呼叫 `invoke("export_hourly_substitute_fee_report", { year, month })`，處理成功與失敗的提示訊息

## 5. 驗證

- [x] 5.1 手動測試：建立鐘點派代紀錄（含不同經費來源），其中部分原教師有超鐘點設定，確認超鐘點紀錄被正確剔除
- [x] 5.2 手動測試：確認匯出的 ODS 檔案中各工作表資料正確、公式列號與合計列公式範圍正確、補充保費計算正確（四捨五入），使用試算表軟體開啟後公式能自動重新計算
- [x] 5.3 手動測試：確認無紀錄月份顯示錯誤提示、匯出資料夾不存在時自動建立、檔案儲存後自動開啟
