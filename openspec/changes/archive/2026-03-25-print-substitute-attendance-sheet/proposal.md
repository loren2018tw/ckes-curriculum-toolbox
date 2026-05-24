## Why

The current substitute management system allows viewing substitute records by week, but lacks the ability to generate printable attendance sheets for teachers. This creates inefficiency when teachers need physical records for attendance tracking and administrative purposes.

## What Changes

- Add a "Print Substitute Attendance Sheet" button to the overview tab
- Implement backend functionality to generate ODS files using a template
- Add configuration option for custom export directory
- Generate files with date range in filename and populated with substitute data

## Capabilities

### New Capabilities

- `substitute-attendance-export`: Export substitute records to ODS format using template with date range and teacher data

### Modified Capabilities

<!-- No existing capabilities are being modified -->

## Impact

- Frontend: AssignmentManagement.vue (add button and export logic)
- Backend: lib.rs (add export command and settings)
- Dependencies: Add spreadsheet-ods and dirs crates
- Configuration: Add report export directory setting
