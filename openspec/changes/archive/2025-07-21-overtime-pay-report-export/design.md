## Context

系統已有 `export_daily_substitute_detail_report` 日薪代課費明細表匯出功能，其架構為：查詢 → 分組 → 逐組套印工作表 → 儲存 ODS 檔案。超鐘點薪資清冊匯出功能可沿用相同架構模式，但核心邏輯不同——需要從「超鐘點設定（固定排程）」展開為指定月份的實際日期，並扣除請假代課日。

相關資料表：

- `OvertimeSetting`：教師的超鐘點設定（teacher_id, day_of_week, section, funding_id）
- `Substitute`：派代紀錄（可根據 original_teacher_id + substitute_date + section 比對）
- `DailySubstitute`：日薪派代（可根據 original_teacher_id + substitute_date 比對整日）
- `Teacher`：教師基本資料（name, employment_status）
- `FundingSource`：經費來源名稱
- `AppSettings.teaching_hourly_rate`：教學鐘點費（預設 405）

現有範本檔 `src-tauri/resources/超鐘點薪資清冊.ods` 已備妥。

## Goals / Non-Goals

**Goals:**

- 根據指定月份自動計算每位教師的超鐘點節數，含請假扣除邏輯
- 依經費來源分組，每組產出獨立工作表
- 套印教師資料列，包含序號、姓名、每週節數、備註（日期節次清單）、實際節數、小計金額
- 合計列公式範圍依資料列數自動修正
- 沿用現有 UI 模式（按鈕 → 月份對話框 → invoke → 成功/失敗提示）

**Non-Goals:**

- 不處理跨學期的超鐘點計算（各學期重新設定超鐘點）
- 不處理教師鐘點費依個別教師不同的情況（統一使用 `teaching_hourly_rate`）
- 不提供報表預覽功能，僅匯出檔案

## Decisions

### 1. 日期展開演算法

**選擇**：在 Rust 後端使用 `chrono` 計算指定月份中每個星期幾的所有日期。

**做法**：遍歷該月第 1 天至最後一天，篩選 `day_of_week` 匹配的日期，產出 `Vec<NaiveDate>`。

**理由**：`chrono` 已是 Tauri 的間接依賴，無需額外引入套件；邏輯單純且可測試。

### 2. 請假扣除查詢策略

**選擇**：先展開所有超鐘點日期節次，再一次性查詢該月所有派代紀錄與日薪派代紀錄做比對扣除。

**替代方案**：逐筆超鐘點查詢是否有對應派代 → 效能差，多次 DB 查詢。

**做法**：

1. 查詢 `Substitute` — `WHERE original_teacher_id = ? AND substitute_date BETWEEN ? AND ?`，取得該教師當月所有被代課的 `(date, section)` 組合
2. 查詢 `DailySubstitute` — `WHERE original_teacher_id = ? AND substitute_date BETWEEN ? AND ?`，取得該教師當月所有日薪派代日期
3. 從展開的超鐘點清單中移除：命中 `Substitute` 的 `(date, section)` 配對，或命中 `DailySubstitute` 日期的所有節次

### 3. 分組與排序

**選擇**：以 `funding_id` 分組。`funding_id` 為 NULL 的超鐘點設定歸為同一組，工作表名稱使用「未設定經費來源」。

**排序**：每個工作表內教師依姓名排序；工作表順序依 `funding_source` 名稱排序（NULL 組排最後）。

### 4. 每週節數（`weekly_sessions`）計算

**選擇**：同一經費來源分組下，計算該教師在 `OvertimeSetting` 中屬於同一 `funding_id` 的筆數。此值為固定值，不受請假影響。

### 5. ODS 範本套印

**選擇**：沿用 `export_daily_substitute_detail_report` 的模式——使用 `spreadsheet-ods` crate 讀取範本、複製工作表、替換標籤、插入資料列、修正合計列公式。

**範本標籤**：`{{year}}`、`{{month}}`、`{{funding_id}}`、`{{number}}`、`{{teacher_name}}`、`{{weekly_sessions}}`、`{{remark}}`、`{{sections_subtotal}}`、`{{subtotal}}`

**合計列公式修正**：掃描合計列（資料起始列 + 教師數量的下一列）中的 SUM 公式，將結束列號更新為實際最後一筆教師資料列。同時清除該儲存格的快取值，確保試算表軟體重新計算。

### 6. 檔案命名

**選擇**：`超鐘點薪資清冊_{民國年}年{月}月.ods`，與日薪明細表命名風格一致。

## Risks / Trade-offs

**[國定假日與停課日未扣除]** → 目前僅依派代紀錄與日薪派代扣除，若遇國定假日但未建立派代紀錄，超鐘點可能多算。緩解方式：使用者在產出報表後可手動調整，或未來新增假日行事曆功能。

**[範本結構變更風險]** → 若範本檔 `超鐘點薪資清冊.ods` 的列號或標籤位置改變，套印邏輯需同步修改。緩解方式：標籤以全文搜尋方式定位，不硬編列號。

**[spreadsheet-ods 公式快取清除]** → `spreadsheet-ods` 對 ODS 公式快取的處理可能有限制。緩解方式：清除 `set_cell_content_or_formula` 後的有效值快取，並在實際測試時驗證。
