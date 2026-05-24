## 1. Backend Dependencies

- [x] 1.1 Add spreadsheet-ods and dirs dependencies to Cargo.toml

## 2. Backend Settings

- [x] 2.1 Add report_export_dir field to AppSettings struct
- [x] 2.2 Update get_settings and save_settings to handle new field

## 3. Backend Export Command

- [x] 3.1 Implement export_substitute_attendance_book Tauri command
- [x] 3.2 Add template file reading from resources directory
- [x] 3.3 Implement template scanning for {{substitute_date}} placeholder
- [x] 3.4 Implement date range placeholder replacement
- [x] 3.5 Implement data row insertion logic
- [x] 3.6 Implement filename generation with date format
- [x] 3.7 Implement export directory logic with fallback
- [x] 3.8 Register command in invoke_handler
- [x] 3.9 Finalize ODS template row copying and row height preservation
- [x] 3.10 Add Deserialize derive to SubstituteDetail struct

## 4. Frontend Settings

- [x] 4.1 Add report_export_dir to Home.vue settings interface
- [x] 4.2 Add folder selection dialog using @tauri-apps/api/dialog
- [x] 4.3 Update settings save/load logic

## 5. Frontend Export Button

- [x] 5.1 Add click handler to "列印代課簽到表" button in AssignmentManagement.vue
- [x] 5.2 Implement printAttendanceSheet function with error handling
- [x] 5.3 Add success/error message display
