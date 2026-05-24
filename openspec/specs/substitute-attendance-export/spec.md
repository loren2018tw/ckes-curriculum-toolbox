## ADDED Requirements

### Requirement: Export substitute attendance sheet

The system SHALL allow users to export substitute records for a selected date range to an ODS file using a predefined template.

#### Scenario: Successful export with data

- **WHEN** user clicks "Print Substitute Attendance Sheet" button on overview tab with substitute records present
- **THEN** system generates ODS file with date range in filename
- **AND** file contains substitute data populated in template rows
- **AND** file is saved to configured export directory or home directory

#### Scenario: Export with no data

- **WHEN** user clicks "Print Substitute Attendance Sheet" button with no substitute records
- **THEN** system displays error message indicating no data to export

#### Scenario: Template file missing

- **WHEN** user attempts export but template file is not found
- **THEN** system displays error message about missing template

### Requirement: Template processing

The system SHALL process ODS template by replacing date range placeholders and inserting substitute record rows.

#### Scenario: Date range replacement

- **WHEN** processing template with substitute data
- **THEN** all instances of "{{substitute_date}}" are replaced with formatted date range (e.g., "2026-03-23 ~ 2026-03-29")

#### Scenario: Data row insertion

- **WHEN** processing substitute records
- **THEN** system locates template row containing "{{data_row}}"
- **AND** inserts new rows for each substitute record after template row
- **AND** populates columns with: substitute_date, section, original_teacher_name, substitute_teacher_name, (empty), remarks

### Requirement: Export directory configuration

The system SHALL allow configuration of export directory with fallback to home directory.

#### Scenario: Custom export directory configured

- **WHEN** user has configured report export directory in settings
- **THEN** exported files are saved to configured directory

#### Scenario: No custom directory configured

- **WHEN** user has not configured report export directory
- **THEN** exported files are saved to user's home directory

### Requirement: Filename format

The system SHALL generate filenames with date range in YYYYMMDD format.

#### Scenario: Filename generation

- **WHEN** exporting substitute data for date range 2026-03-23 to 2026-03-29
- **THEN** filename is "代課簽到表\_20260323_20260329.ods"
