## Context

The substitute management system currently displays substitute records in a data table format, but teachers need physical attendance sheets for administrative purposes. The system needs to generate ODS files that can be printed and used for attendance tracking.

Current system has:

- Substitute records stored in SQLite database
- Frontend displays records by date/week
- No export functionality exists

## Goals / Non-Goals

**Goals:**

- Generate ODS attendance sheets from substitute data
- Use existing ODS template with placeholders
- Allow custom export directory configuration
- Maintain data integrity and formatting

**Non-Goals:**

- PDF generation (sticking with ODS format)
- Advanced spreadsheet features (charts, formulas)
- Batch export of multiple weeks
- Email integration

## Decisions

### Template Processing

**Decision**: Scan for `{{data_row}}` placeholder to locate data insertion point, and use `{{substitute_date}}` for date range replacement
**Rationale**: Separating row marker and date placeholder avoids collisions during replacement and keeps template structure flexible
**Alternatives Considered**:

- Fixed row insertion (less flexible)
- Reusing the date placeholder as row marker (causes replacement conflicts)

### Export Directory

**Decision**: Configurable export directory with fallback to home directory
**Rationale**: Allows users to organize exports while providing sensible default
**Alternatives Considered**:

- Always use downloads folder (less configurable)
- Always use app data directory (less accessible)

### Data Population

**Decision**: Insert new rows for each substitute record after template row
**Rationale**: Maintains template formatting while allowing variable number of records
**Alternatives Considered**:

- Overwrite fixed rows (limited scalability)
- Append to end of sheet (loses template structure)

## Risks / Trade-offs

- **Risk**: Template file corruption → **Mitigation**: Validate template exists and is readable before processing
- **Risk**: Large datasets causing memory issues → **Mitigation**: Process records in reasonable batches
- **Risk**: ODS template row formatting drift → **Mitigation**: Copy row cell data and row attributes, including row height, from the template row
- **Trade-off**: Template scanning vs fixed positions → Flexibility gained, slight performance cost
