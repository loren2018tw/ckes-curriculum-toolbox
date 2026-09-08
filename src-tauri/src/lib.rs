use chrono::{Datelike, NaiveDate, Weekday};
use dirs;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use spreadsheet_ods::{read_ods, write_ods, Length, Sheet, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::fs::File;
use std::path::PathBuf;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::Emitter;
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

const LEGACY_BASELINE_VERSION: i32 = 1;
const LATEST_SCHEMA_VERSION: i32 = 1;

#[derive(Deserialize, Debug)]
struct SemesterData {
    #[serde(rename = "學年")]
    academic_year: i32,
    #[serde(rename = "學期")]
    semester: i32,
    #[serde(rename = "學期開始日期")]
    start_date: String,
    #[serde(rename = "學期結束日期")]
    end_date: String,
    #[serde(rename = "開學日")]
    school_start: String,
    #[serde(rename = "結業日")]
    school_end: String,
    #[serde(rename = "學期編班", default)]
    classes: Vec<ClassData>,
    #[serde(rename = "學期教職員")]
    teachers: Vec<TeacherData>,
    #[serde(rename = "課表", default)]
    schedule: Vec<ScheduleData>,
}

#[derive(Deserialize, Debug)]
struct ClassData {
    #[serde(rename = "年級")]
    grade: i32,
    #[serde(rename = "班名")]
    class_name: String,
    // #[serde(rename = "導師", default)]
    // teachers: Option<Vec<HomeroomTeacherData>>,
    #[serde(rename = "學期編班", default)]
    students: Vec<StudentData>,
}

// #[derive(Deserialize, Debug)]
// struct HomeroomTeacherData {
//     #[serde(rename = "姓名")]
//     name: String,
//     #[serde(rename = "身分證編碼")]
//     id_code: String,
// }

#[derive(Deserialize, Debug)]
struct StudentData {
    #[serde(rename = "學號")]
    student_id: String,
    #[serde(rename = "姓名")]
    name: String,
    #[serde(rename = "英文姓名")]
    english_name: Option<String>,
    #[serde(rename = "身分證編碼")]
    id_code: String,
}

#[derive(Deserialize, Debug)]
struct TeacherData {
    #[serde(rename = "帳號")]
    account: String,
    #[serde(rename = "姓名")]
    name: String,
    #[serde(rename = "身分證編碼")]
    id_code: String,
    #[serde(rename = "職稱")]
    job_title: Option<String>,
}

#[derive(Deserialize, Debug)]
struct ScheduleData {
    #[serde(rename = "年級")]
    grade: i32,
    #[serde(rename = "班名")]
    class_name: String,
    #[serde(rename = "星期")]
    day_of_week: i32,
    #[serde(rename = "節次")]
    section: i32,
    #[serde(rename = "科目")]
    subject: String,
    #[serde(rename = "專科教室")]
    special_room: Option<String>,
    #[serde(rename = "帳號")]
    teacher_account: Option<String>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
}

fn do_update_school_data(app_handle: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let settings = get_settings(app_handle.clone()).map_err(|e| e.to_string())?;

    // 取得 OAuth Token
    let client = reqwest::blocking::Client::new();
    let resp = client
        .post("https://api.tc.edu.tw/oauth")
        .basic_auth(&settings.client_id, Some(&settings.client_secret))
        .form(&[("grant_type", "client_credentials")])
        .send()
        .map_err(|e| format!("發送 Token 請求失敗: {}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp
            .text()
            .unwrap_or_else(|_| "無法讀取回應內容".to_string());
        return Err(format!("OAuth 認證失敗 ({}): {}", status, body).into());
    }

    let token_resp: TokenResponse = resp
        .json()
        .map_err(|e| format!("解析 Token 回應失敗 (可能是帳號密碼錯誤): {}", e))?;

    // 取得學期資料
    let resp = client
        .get("https://api.tc.edu.tw/semester-data")
        .bearer_auth(token_resp.access_token)
        .send()
        .map_err(|e| format!("發送資料請求失敗: {}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp
            .text()
            .unwrap_or_else(|_| "無法讀取回應內容".to_string());
        return Err(format!("取得學期資料失敗 ({}): {}", status, body).into());
    }

    let data: SemesterData = resp
        .json()
        .map_err(|e| format!("解析學期資料內容失敗: {}", e))?;

    let state = app_handle.state::<std::sync::Mutex<rusqlite::Connection>>();
    let mut conn = state.lock().unwrap();
    let tx = conn.transaction()?;

    tx.execute(
        "INSERT INTO Semester (academic_year, semester, start_date, end_date, school_start, school_end)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(academic_year, semester) DO UPDATE SET
            start_date = excluded.start_date,
            end_date = excluded.end_date,
            school_start = excluded.school_start,
            school_end = excluded.school_end",
        rusqlite::params![
            data.academic_year,
            data.semester,
            data.start_date,
            data.end_date,
            data.school_start,
            data.school_end
        ],
    )?;

    let semester_id: i32 = tx.query_row(
        "SELECT semester_id FROM Semester WHERE academic_year = ?1 AND semester = ?2",
        rusqlite::params![data.academic_year, data.semester],
        |row| row.get(0),
    )?;

    tx.execute("UPDATE Teacher SET employment_status = 0", [])?;

    // User logic condition: "如果已有教師資料，則更新教師資料，並將 employment_status 設定為 1"
    let mut stmt = tx.prepare(
        "INSERT INTO Teacher (teacher_id, name, id_code, job_title, employment_status)
         VALUES (?1, ?2, ?3, ?4, 0)
         ON CONFLICT(teacher_id) DO UPDATE SET
            name = excluded.name,
            id_code = excluded.id_code,
            job_title = excluded.job_title,
            employment_status = 0",
    )?;

    for t in data.teachers {
        stmt.execute(rusqlite::params![t.account, t.name, t.id_code, t.job_title])?;
    }
    drop(stmt);

    tx.execute(
        "DELETE FROM Class WHERE semester_id = ?1",
        rusqlite::params![semester_id],
    )?;
    tx.execute(
        "DELETE FROM Student_Semester_Status WHERE semester_id = ?1",
        rusqlite::params![semester_id],
    )?;
    tx.execute("UPDATE Student SET schooling_status = 1", [])?;

    let mut class_stmt =
        tx.prepare("INSERT INTO Class (semester_id, grade, class_name) VALUES (?1, ?2, ?3)")?;

    let mut student_stmt = tx.prepare(
        "INSERT INTO Student (student_id, name, english_name, id_code, schooling_status)
         VALUES (?1, ?2, ?3, ?4, 0)
         ON CONFLICT(student_id) DO UPDATE SET
            name = excluded.name,
            english_name = excluded.english_name,
            id_code = excluded.id_code,
            schooling_status = 0",
    )?;

    let mut status_stmt = tx.prepare(
        "INSERT INTO Student_Semester_Status (student_id, semester_id, class_id)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(student_id, semester_id) DO UPDATE SET
            class_id = excluded.class_id",
    )?;

    for c in data.classes {
        class_stmt.execute(rusqlite::params![semester_id, c.grade, c.class_name])?;
        let class_id = tx.last_insert_rowid();

        for s in c.students {
            student_stmt.execute(rusqlite::params![
                s.student_id,
                s.name,
                s.english_name,
                s.id_code,
            ])?;

            status_stmt.execute(rusqlite::params![s.student_id, semester_id, class_id])?;
        }
    }
    drop(class_stmt);
    drop(student_stmt);
    drop(status_stmt);

    // 課表更新：課表無歷史保存用途，同步時全量取代
    replace_schedule(&tx, semester_id, data.schedule)?;

    tx.commit()?;
    Ok(())
}

/// 課表更新：課表無歷史保存用途，同步時全量取代。
/// 先清除全庫課表（避免舊學期課表殘留混入派代判斷），
/// 再依 (grade, class_name) 對照重建該學期的課表。
fn replace_schedule(
    tx: &rusqlite::Transaction,
    semester_id: i32,
    schedule_items: Vec<ScheduleData>,
) -> Result<(), Box<dyn std::error::Error>> {
    tx.execute("DELETE FROM Schedule", [])?;

    let mut class_id_map: HashMap<(i32, String), i32> = HashMap::new();
    let mut stmt =
        tx.prepare("SELECT class_id, grade, class_name FROM Class WHERE semester_id = ?1")?;
    let class_rows = stmt.query_map(rusqlite::params![semester_id], |row| {
        Ok((
            row.get::<_, i32>(0)?,
            row.get::<_, i32>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    for row in class_rows {
        let (id, grade, name) = row?;
        class_id_map.insert((grade, name), id);
    }
    drop(stmt);

    let mut schedule_stmt = tx.prepare(
        "INSERT INTO Schedule (class_id, subject, teacher_id, day_of_week, section, special_room)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;

    for s in schedule_items {
        if let Some(&class_id) = class_id_map.get(&(s.grade, s.class_name.clone())) {
            schedule_stmt.execute(rusqlite::params![
                class_id,
                s.subject,
                s.teacher_account,
                s.day_of_week,
                s.section,
                s.special_room,
            ])?;
        }
    }
    drop(schedule_stmt);

    Ok(())
}

#[derive(Serialize)]
struct GradeClassCount {
    grade: i32,
    class_count: i32,
    student_count: i32,
}

#[derive(Serialize)]
struct SchoolSummary {
    academic_year: Option<i32>,
    semester: Option<i32>,
    employed_teachers: i32,
    enrolled_students: i32,
    classes_per_grade: Vec<GradeClassCount>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct FundingSource {
    funding_id: Option<i32>,
    funding_source: String,
    approved_amount: i32,
    remarks: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct SalaryGrade {
    salary_grade_id: Option<i64>,
    salary_grade: String,
    salary_grade_describe: Option<String>,
    daily_salary: i32,
    remarks: Option<String>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
struct AppSettings {
    pub client_id: String,
    pub client_secret: String,
    pub report_export_dir: Option<String>,
    pub premium_rate: Option<f64>,
    pub homeroom_allowance: Option<i32>,
    pub teaching_hourly_rate: Option<i32>,
    pub overtime_hourly_rate: Option<i32>,
    pub ui_font_scale: Option<f64>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            client_secret: String::new(),
            report_export_dir: None,
            premium_rate: Some(0.0211),
            homeroom_allowance: Some(133),
            teaching_hourly_rate: Some(405),
            overtime_hourly_rate: Some(336),
            ui_font_scale: Some(1.0),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct OvertimeSetting {
    overtime_id: Option<i32>,
    teacher_id: String,
    day_of_week: i32,
    section: i32,
    funding_id: Option<i64>,
    remarks: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
struct OvertimeSettingDetail {
    overtime_id: i32,
    teacher_id: String,
    day_of_week: i32,
    section: i32,
    funding_id: Option<i64>,
    funding_source: Option<String>,
    remarks: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Teacher {
    teacher_id: String,
    name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct TeacherManagementItem {
    teacher_id: String,
    name: String,
    job_title: Option<String>,
    employment_status: i32,
    salary_grade_id: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct TeacherSalaryGradeUpdate {
    teacher_id: String,
    salary_grade_id: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Substitute {
    substitute_id: Option<i64>,
    substitute_date: String,
    day_of_week: i32,
    section: i32,
    original_teacher_id: Option<String>,
    substitute_teacher_id: Option<String>,
    class_name: Option<String>,
    subject: Option<String>,
    funding_id: Option<i64>,
    remarks: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct DailySubstitute {
    daily_substitute_id: Option<i64>,
    substitute_date: String,
    original_teacher_id: Option<String>,
    substitute_teacher_id: Option<String>,
    funding_id: Option<i64>,
    remarks: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct SubstituteDetail {
    substitute_id: i64,
    substitute_date: String,
    day_of_week: i32,
    section: i32,
    original_teacher_id: Option<String>,
    original_teacher_name: Option<String>,
    substitute_teacher_id: Option<String>,
    substitute_teacher_name: Option<String>,
    class_name: Option<String>,
    subject: Option<String>,
    funding_id: Option<i64>,
    funding_source: Option<String>,
    remarks: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct DailySubstituteDetail {
    daily_substitute_id: i64,
    substitute_date: String,
    original_teacher_id: Option<String>,
    original_teacher_name: Option<String>,
    substitute_teacher_id: Option<String>,
    substitute_teacher_name: Option<String>,
    funding_id: Option<i64>,
    funding_source: Option<String>,
    remarks: Option<String>,
}

#[derive(Clone, Debug)]
struct DailyReportRecord {
    substitute_date: String,
    substitute_teacher_name: String,
    funding_source: String,
    salary_grade: String,
    daily_salary: i32,
}

#[derive(Clone, Debug)]
struct DailyTeacherInfo {
    dates: Vec<String>,
    salary_grade: String,
    daily_salary: i32,
}

#[derive(Serialize, Clone, Debug)]
struct ScheduleItem {
    section: i32,
    grade: i32,
    class_name: String,
    subject: String,
}

fn get_config_path(app_handle: &tauri::AppHandle) -> PathBuf {
    app_handle
        .path()
        .app_local_data_dir()
        .expect("failed to get app_local_data_dir")
        .join("config.yaml")
}

fn get_db_path(app_handle: &tauri::AppHandle) -> PathBuf {
    app_handle
        .path()
        .app_local_data_dir()
        .expect("failed to get app_local_data_dir")
        .join("ckes_curriculum.db")
}

#[tauri::command]
fn backup_database(app_handle: tauri::AppHandle, folder_path: String) -> Result<String, String> {
    let folder = PathBuf::from(folder_path);
    if !folder.exists() {
        return Err("指定的備份資料夾不存在".to_string());
    }
    if !folder.is_dir() {
        return Err("備份位置必須為資料夾".to_string());
    }

    let app_data_dir = app_handle
        .path()
        .app_local_data_dir()
        .expect("failed to get app_local_data_dir");
    let db_path = app_data_dir.join("ckes_curriculum.db");
    let config_path = app_data_dir.join("config.yaml");

    if !db_path.exists() {
        return Err("目前沒有可備份的資料庫檔案".to_string());
    }

    let timestamp = chrono::Local::now().format("%Y%m%d%H%M%S").to_string();
    let backup_path = folder.join(format!("ckes_curriculum_backup_{}.zip", timestamp));

    let file = File::create(&backup_path).map_err(|e| format!("建立備份封存檔失敗: {}", e))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(9));

    zip.start_file("ckes_curriculum.db", options)
        .map_err(|e| format!("寫入資料庫檔到封存失敗: {}", e))?;
    let mut db_file = File::open(&db_path).map_err(|e| format!("開啟資料庫檔失敗: {}", e))?;
    std::io::copy(&mut db_file, &mut zip).map_err(|e| format!("複製資料庫檔到封存失敗: {}", e))?;

    if config_path.exists() {
        zip.start_file("config.yaml", options)
            .map_err(|e| format!("寫入設定檔到封存失敗: {}", e))?;
        let mut config_file =
            File::open(&config_path).map_err(|e| format!("開啟設定檔失敗: {}", e))?;
        std::io::copy(&mut config_file, &mut zip)
            .map_err(|e| format!("複製設定檔到封存失敗: {}", e))?;
    }

    zip.finish().map_err(|e| format!("完成封存失敗: {}", e))?;

    Ok(backup_path.to_string_lossy().to_string())
}

#[tauri::command]
fn restore_database(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    backup_file_path: String,
) -> Result<(), String> {
    let backup_path = PathBuf::from(&backup_file_path);
    if !backup_path.exists() {
        return Err("找不到指定的備份檔案".to_string());
    }
    if !backup_path.is_file() {
        return Err("還原來源必須是檔案".to_string());
    }

    let app_data_dir = app_handle
        .path()
        .app_local_data_dir()
        .expect("failed to get app_local_data_dir");
    let db_path = get_db_path(&app_handle);
    let config_path = app_data_dir.join("config.yaml");
    let restore_dir = app_data_dir.join(format!(
        "restore_temp_{}",
        chrono::Local::now().format("%Y%m%d%H%M%S")
    ));

    if restore_dir.exists() {
        fs::remove_dir_all(&restore_dir).map_err(|e| format!("清理暫存目錄失敗: {}", e))?;
    }
    fs::create_dir_all(&restore_dir).map_err(|e| format!("建立暫存目錄失敗: {}", e))?;

    let file = File::open(&backup_path).map_err(|e| format!("開啟備份封存失敗: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("解析備份封存失敗: {}", e))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("讀取封存項目失敗: {}", e))?;
        let entry_path = restore_dir.join(entry.name());
        if let Some(parent) = entry_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("建立解壓目錄失敗: {}", e))?;
        }
        if entry.name().ends_with('/') {
            continue;
        }
        let mut out = File::create(&entry_path).map_err(|e| format!("建立解壓檔案失敗: {}", e))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| format!("解壓檔案失敗: {}", e))?;
    }

    let restored_db = restore_dir.join("ckes_curriculum.db");
    let restored_config = restore_dir.join("config.yaml");
    if !restored_db.exists() {
        return Err("備份封存中缺少資料庫檔案".to_string());
    }

    let mut current_conn = state.lock().map_err(|e| e.to_string())?;
    let old_conn = std::mem::replace(
        &mut *current_conn,
        Connection::open_in_memory().map_err(|e| format!("建立暫時性資料庫連線失敗: {}", e))?,
    );
    drop(current_conn);
    drop(old_conn);

    if db_path.exists() {
        fs::remove_file(&db_path).map_err(|e| format!("移除目前資料庫失敗: {}", e))?;
    }
    fs::copy(&restored_db, &db_path).map_err(|e| format!("覆蓋資料庫失敗: {}", e))?;

    if restored_config.exists() {
        if config_path.exists() {
            fs::remove_file(&config_path).map_err(|e| format!("移除目前設定檔失敗: {}", e))?;
        }
        fs::copy(&restored_config, &config_path).map_err(|e| format!("覆蓋設定檔失敗: {}", e))?;
    }

    let restored_conn =
        Connection::open(&db_path).map_err(|e| format!("重新開啟還原後資料庫失敗: {}", e))?;
    migrate_db(&restored_conn)?;

    let mut current_conn = state.lock().map_err(|e| e.to_string())?;
    *current_conn = restored_conn;

    fs::remove_dir_all(&restore_dir).map_err(|e| format!("清理暫存檔失敗: {}", e))?;

    Ok(())
}

fn get_schema_version(conn: &Connection) -> Result<i32, String> {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| format!("讀取 schema 版本失敗: {}", e))
}

fn set_schema_version(conn: &Connection, version: i32) -> Result<(), String> {
    conn.execute(&format!("PRAGMA user_version = {}", version), [])
        .map_err(|e| format!("寫入 schema 版本失敗: {}", e))?;
    Ok(())
}

fn table_exists(conn: &Connection, table_name: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1 LIMIT 1")
        .map_err(|e| format!("檢查資料表失敗: {}", e))?;
    let mut rows = stmt
        .query(rusqlite::params![table_name])
        .map_err(|e| format!("檢查資料表失敗: {}", e))?;
    Ok(rows
        .next()
        .map_err(|e| format!("檢查資料表失敗: {}", e))?
        .is_some())
}

fn is_v1_legacy_schema(conn: &Connection) -> Result<bool, String> {
    // 用核心資料表判斷是否為已安裝但未版控的 v1 結構。
    let required_tables = [
        "Semester",
        "Teacher",
        "Student",
        "Substitute",
        "DailySubstitute",
        "OvertimeSetting",
    ];

    for table in required_tables {
        if !table_exists(conn, table)? {
            return Ok(false);
        }
    }

    Ok(true)
}

fn run_migration_step(_conn: &Connection, from_version: i32) -> Result<(), String> {
    // 目前最新為 v1，先保留升級骨架，未來新增 v2/v3 時在此補齊。
    match from_version {
        1 => Err("目前沒有可套用的 v2 migration，請先新增 migration step".to_string()),
        _ => Err(format!("不支援的 migration 起始版本: {}", from_version)),
    }
}

fn migrate_db(conn: &Connection) -> Result<(), String> {
    let mut version = get_schema_version(conn)?;

    if version == 0 {
        if is_v1_legacy_schema(conn)? {
            set_schema_version(conn, LEGACY_BASELINE_VERSION)?;
            version = LEGACY_BASELINE_VERSION;
        }
    }

    while version < LATEST_SCHEMA_VERSION {
        let tx = conn
            .unchecked_transaction()
            .map_err(|e| format!("建立 migration 交易失敗: {}", e))?;

        run_migration_step(&tx, version)?;

        let next_version = version + 1;
        tx.execute(&format!("PRAGMA user_version = {}", next_version), [])
            .map_err(|e| format!("更新 schema 版本失敗: {}", e))?;
        tx.commit()
            .map_err(|e| format!("提交 migration 交易失敗: {}", e))?;

        version = next_version;
    }

    if version == 0 {
        return Err("偵測到未版本化且非 v1 結構的資料庫，請先備份後人工檢查".to_string());
    }

    Ok(())
}

#[tauri::command]
fn get_settings(app_handle: tauri::AppHandle) -> Result<AppSettings, String> {
    let path = get_config_path(&app_handle);
    if !path.exists() {
        let settings = AppSettings::default();
        let content = serde_yaml::to_string(&settings).map_err(|e| e.to_string())?;
        fs::write(path, content).map_err(|e| e.to_string())?;
        return Ok(settings);
    }
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut settings: AppSettings = serde_yaml::from_str(&content).map_err(|e| e.to_string())?;
    if settings.premium_rate.is_none() {
        settings.premium_rate = Some(0.0211);
    }
    if settings.homeroom_allowance.is_none() {
        settings.homeroom_allowance = Some(133);
    }
    if settings.teaching_hourly_rate.is_none() {
        settings.teaching_hourly_rate = Some(405);
    }
    if settings.overtime_hourly_rate.is_none() {
        settings.overtime_hourly_rate = Some(336);
    }
    if settings.ui_font_scale.is_none() {
        settings.ui_font_scale = Some(1.0);
    }
    Ok(settings)
}

#[tauri::command]
fn save_settings(app_handle: tauri::AppHandle, settings: AppSettings) -> Result<(), String> {
    let path = get_config_path(&app_handle);
    let content = serde_yaml::to_string(&settings).map_err(|e| e.to_string())?;
    fs::write(path, content).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn set_ui_font_scale(app_handle: tauri::AppHandle, scale: f64) -> Result<(), String> {
    let mut settings = get_settings(app_handle.clone())?;
    // 限制字級範圍避免過小或過大影響版面可讀性
    let clamped = scale.clamp(0.9, 1.5);
    let rounded = (clamped * 100.0).round() / 100.0;
    settings.ui_font_scale = Some(rounded);
    save_settings(app_handle, settings)
}

#[tauri::command]
fn get_school_summary(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
) -> Result<SchoolSummary, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;

    let mut summary = SchoolSummary {
        academic_year: None,
        semester: None,
        employed_teachers: 0,
        enrolled_students: 0,
        classes_per_grade: Vec::new(),
    };

    let mut stmt = conn.prepare("SELECT semester_id, academic_year, semester FROM Semester ORDER BY academic_year DESC, semester DESC LIMIT 1").map_err(|e| e.to_string())?;
    let semester_row = stmt.query_row([], |row| {
        Ok((
            row.get::<_, i32>(0)?,
            row.get::<_, i32>(1)?,
            row.get::<_, i32>(2)?,
        ))
    });

    let mut latest_semester_id = None;
    if let Ok((id, year, sem)) = semester_row {
        latest_semester_id = Some(id);
        summary.academic_year = Some(year);
        summary.semester = Some(sem);
    }

    let mut stmt = conn
        .prepare("SELECT COUNT(*) FROM Teacher WHERE employment_status = 0")
        .map_err(|e| e.to_string())?;
    summary.employed_teachers = stmt.query_row([], |row| row.get(0)).unwrap_or(0);

    let mut stmt = conn
        .prepare("SELECT COUNT(*) FROM Student WHERE schooling_status = 0")
        .map_err(|e| e.to_string())?;
    summary.enrolled_students = stmt.query_row([], |row| row.get(0)).unwrap_or(0);

    if let Some(id) = latest_semester_id {
        let mut stmt = conn
            .prepare(
                "
                SELECT c.grade, COUNT(DISTINCT c.class_id), COUNT(sss.student_id)
                FROM Class c
                LEFT JOIN Student_Semester_Status sss ON c.class_id = sss.class_id
                WHERE c.semester_id = ?1
                GROUP BY c.grade
                ORDER BY c.grade
            ",
            )
            .map_err(|e| e.to_string())?;
        let class_iter = stmt
            .query_map([id], |row| {
                Ok(GradeClassCount {
                    grade: row.get(0)?,
                    class_count: row.get(1)?,
                    student_count: row.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?;

        for c in class_iter {
            if let Ok(count) = c {
                summary.classes_per_grade.push(count);
            }
        }
    }

    Ok(summary)
}

#[tauri::command]
fn get_funding_sources(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
) -> Result<Vec<FundingSource>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT funding_id, funding_source, approved_amount, remarks FROM FundingSource ORDER BY funding_source DESC")
        .map_err(|e| e.to_string())?;
    let funding_iter = stmt
        .query_map([], |row| {
            Ok(FundingSource {
                funding_id: Some(row.get(0)?),
                funding_source: row.get(1)?,
                approved_amount: row.get(2)?,
                remarks: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut funding_sources = Vec::new();
    for f in funding_iter {
        funding_sources.push(f.map_err(|e| e.to_string())?);
    }
    Ok(funding_sources)
}

#[tauri::command]
fn add_funding_source(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    funding_source: FundingSource,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO FundingSource (funding_source, approved_amount, remarks) VALUES (?1, ?2, ?3)",
        rusqlite::params![
            funding_source.funding_source,
            funding_source.approved_amount,
            funding_source.remarks
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn update_funding_source(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    funding_source: FundingSource,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE FundingSource SET funding_source = ?1, approved_amount = ?2, remarks = ?3 WHERE funding_id = ?4",
        rusqlite::params![
            funding_source.funding_source,
            funding_source.approved_amount,
            funding_source.remarks,
            funding_source.funding_id
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn delete_funding_source(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    funding_id: i32,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM FundingSource WHERE funding_id = ?1",
        rusqlite::params![funding_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_salary_grades(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
) -> Result<Vec<SalaryGrade>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT salary_grade_id, salary_grade, salary_grade_describe, daily_salary, remarks FROM SalaryGrade ORDER BY salary_grade ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(SalaryGrade {
                salary_grade_id: row.get(0)?,
                salary_grade: row.get(1)?,
                salary_grade_describe: row.get(2)?,
                daily_salary: row.get(3)?,
                remarks: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut result = Vec::new();
    for r in rows {
        result.push(r.map_err(|e| e.to_string())?);
    }
    Ok(result)
}

#[tauri::command]
fn add_salary_grade(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    salary_grade: SalaryGrade,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO SalaryGrade (salary_grade, salary_grade_describe, daily_salary, remarks) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![
            salary_grade.salary_grade,
            salary_grade.salary_grade_describe,
            salary_grade.daily_salary,
            salary_grade.remarks
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn update_salary_grade(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    salary_grade: SalaryGrade,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE SalaryGrade SET salary_grade = ?1, salary_grade_describe = ?2, daily_salary = ?3, remarks = ?4 WHERE salary_grade_id = ?5",
        rusqlite::params![
            salary_grade.salary_grade,
            salary_grade.salary_grade_describe,
            salary_grade.daily_salary,
            salary_grade.remarks,
            salary_grade.salary_grade_id
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn delete_salary_grade(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    salary_grade_id: i64,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM SalaryGrade WHERE salary_grade_id = ?1",
        rusqlite::params![salary_grade_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_teachers_list(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
) -> Result<Vec<Teacher>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT teacher_id, name FROM Teacher WHERE employment_status = 0 ORDER BY name ASC",
        )
        .map_err(|e| e.to_string())?;
    let teacher_iter = stmt
        .query_map([], |row| {
            Ok(Teacher {
                teacher_id: row.get(0)?,
                name: row.get(1)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut teachers = Vec::new();
    for t in teacher_iter {
        teachers.push(t.map_err(|e| e.to_string())?);
    }
    Ok(teachers)
}

#[tauri::command]
fn get_teacher_management_list(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
) -> Result<Vec<TeacherManagementItem>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT teacher_id, name, job_title, employment_status, salary_grade_id
             FROM Teacher
             ORDER BY employment_status ASC, name ASC",
        )
        .map_err(|e| e.to_string())?;

    let teacher_iter = stmt
        .query_map([], |row| {
            Ok(TeacherManagementItem {
                teacher_id: row.get(0)?,
                name: row.get(1)?,
                job_title: row.get(2)?,
                employment_status: row.get(3)?,
                salary_grade_id: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut teachers = Vec::new();
    for teacher in teacher_iter {
        teachers.push(teacher.map_err(|e| e.to_string())?);
    }
    Ok(teachers)
}

#[tauri::command]
fn update_teacher_salary_grade(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    teacher: TeacherSalaryGradeUpdate,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE Teacher SET salary_grade_id = ?1 WHERE teacher_id = ?2",
        rusqlite::params![teacher.salary_grade_id, teacher.teacher_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_overtime_settings(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    teacher_id: String,
) -> Result<Vec<OvertimeSettingDetail>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("
            SELECT o.overtime_id, o.teacher_id, o.day_of_week, o.section, o.funding_id, fs.funding_source, o.remarks 
            FROM OvertimeSetting o
            LEFT JOIN FundingSource fs ON o.funding_id = fs.funding_id
            WHERE o.teacher_id = ?1 
            ORDER BY o.day_of_week ASC, o.section ASC
        ")
        .map_err(|e| e.to_string())?;
    let overtime_iter = stmt
        .query_map([teacher_id], |row| {
            Ok(OvertimeSettingDetail {
                overtime_id: row.get(0)?,
                teacher_id: row.get(1)?,
                day_of_week: row.get(2)?,
                section: row.get(3)?,
                funding_id: row.get(4)?,
                funding_source: row.get(5)?,
                remarks: row.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut overtime_settings = Vec::new();
    for o in overtime_iter {
        overtime_settings.push(o.map_err(|e| e.to_string())?);
    }
    Ok(overtime_settings)
}

#[tauri::command]
fn add_overtime_setting(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    overtime_setting: OvertimeSetting,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO OvertimeSetting (teacher_id, day_of_week, section, funding_id, remarks) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            overtime_setting.teacher_id,
            overtime_setting.day_of_week,
            overtime_setting.section,
            overtime_setting.funding_id,
            overtime_setting.remarks
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn update_overtime_setting(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    overtime_setting: OvertimeSetting,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE OvertimeSetting SET day_of_week = ?1, section = ?2, funding_id = ?3, remarks = ?4 WHERE overtime_id = ?5",
        rusqlite::params![
            overtime_setting.day_of_week,
            overtime_setting.section,
            overtime_setting.funding_id,
            overtime_setting.remarks,
            overtime_setting.overtime_id
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn delete_overtime_setting(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    overtime_id: i32,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM OvertimeSetting WHERE overtime_id = ?1",
        rusqlite::params![overtime_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn add_substitute(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    substitute: Substitute,
) -> Result<i64, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO Substitute (substitute_date, day_of_week, section, original_teacher_id, substitute_teacher_id, class_name, subject, funding_id, remarks)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            substitute.substitute_date,
            substitute.day_of_week,
            substitute.section,
            substitute.original_teacher_id,
            substitute.substitute_teacher_id,
            substitute.class_name,
            substitute.subject,
            substitute.funding_id,
            substitute.remarks,
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

#[tauri::command]
fn get_substitutes(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    date: String,
) -> Result<Vec<SubstituteDetail>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT s.substitute_id, s.substitute_date, s.day_of_week, s.section,
                s.original_teacher_id, ot.name,
                s.substitute_teacher_id, st.name,
                s.class_name, s.subject,
                s.funding_id, fs.funding_source,
                s.remarks
         FROM Substitute s
         LEFT JOIN Teacher ot ON s.original_teacher_id = ot.teacher_id
         LEFT JOIN Teacher st ON s.substitute_teacher_id = st.teacher_id
         LEFT JOIN FundingSource fs ON s.funding_id = fs.funding_id
         WHERE s.substitute_date = ?1
         ORDER BY s.section ASC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([date], |row| {
            Ok(SubstituteDetail {
                substitute_id: row.get(0)?,
                substitute_date: row.get(1)?,
                day_of_week: row.get(2)?,
                section: row.get(3)?,
                original_teacher_id: row.get(4)?,
                original_teacher_name: row.get(5)?,
                substitute_teacher_id: row.get(6)?,
                substitute_teacher_name: row.get(7)?,
                class_name: row.get(8)?,
                subject: row.get(9)?,
                funding_id: row.get(10)?,
                funding_source: row.get(11)?,
                remarks: row.get(12)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut result = Vec::new();
    for r in rows {
        result.push(r.map_err(|e| e.to_string())?);
    }
    Ok(result)
}

#[tauri::command]
fn get_substitutes_range(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    start_date: String,
    end_date: String,
) -> Result<Vec<SubstituteDetail>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT s.substitute_id, s.substitute_date, s.day_of_week, s.section,
                s.original_teacher_id, ot.name,
                s.substitute_teacher_id, st.name,
                s.class_name, s.subject,
                s.funding_id, fs.funding_source,
                s.remarks
         FROM Substitute s
         LEFT JOIN Teacher ot ON s.original_teacher_id = ot.teacher_id
         LEFT JOIN Teacher st ON s.substitute_teacher_id = st.teacher_id
         LEFT JOIN FundingSource fs ON s.funding_id = fs.funding_id
         WHERE s.substitute_date >= ?1 AND s.substitute_date <= ?2
         ORDER BY s.substitute_date ASC, s.section ASC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([start_date, end_date], |row| {
            Ok(SubstituteDetail {
                substitute_id: row.get(0)?,
                substitute_date: row.get(1)?,
                day_of_week: row.get(2)?,
                section: row.get(3)?,
                original_teacher_id: row.get(4)?,
                original_teacher_name: row.get(5)?,
                substitute_teacher_id: row.get(6)?,
                substitute_teacher_name: row.get(7)?,
                class_name: row.get(8)?,
                subject: row.get(9)?,
                funding_id: row.get(10)?,
                funding_source: row.get(11)?,
                remarks: row.get(12)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut result = Vec::new();
    for r in rows {
        result.push(r.map_err(|e| e.to_string())?);
    }
    Ok(result)
}

#[tauri::command]
fn update_substitute(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    substitute: Substitute,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE Substitute SET substitute_date=?1, day_of_week=?2, section=?3,
                original_teacher_id=?4, substitute_teacher_id=?5,
                class_name=?6, subject=?7, funding_id=?8,
                remarks=?9
         WHERE substitute_id=?10",
        rusqlite::params![
            substitute.substitute_date,
            substitute.day_of_week,
            substitute.section,
            substitute.original_teacher_id,
            substitute.substitute_teacher_id,
            substitute.class_name,
            substitute.subject,
            substitute.funding_id,
            substitute.remarks,
            substitute.substitute_id,
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn delete_substitute(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    substitute_id: i64,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM Substitute WHERE substitute_id = ?1",
        rusqlite::params![substitute_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn add_daily_substitute(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    daily_substitute: DailySubstitute,
) -> Result<i64, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO DailySubstitute (substitute_date, original_teacher_id, substitute_teacher_id, funding_id, remarks)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            daily_substitute.substitute_date,
            daily_substitute.original_teacher_id,
            daily_substitute.substitute_teacher_id,
            daily_substitute.funding_id,
            daily_substitute.remarks,
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

#[tauri::command]
fn get_daily_substitutes_range(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    start_date: String,
    end_date: String,
) -> Result<Vec<DailySubstituteDetail>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT d.daily_substitute_id, d.substitute_date,
                d.original_teacher_id, ot.name,
                d.substitute_teacher_id, st.name,
                d.funding_id, fs.funding_source,
                d.remarks
         FROM DailySubstitute d
         LEFT JOIN Teacher ot ON d.original_teacher_id = ot.teacher_id
         LEFT JOIN Teacher st ON d.substitute_teacher_id = st.teacher_id
         LEFT JOIN FundingSource fs ON d.funding_id = fs.funding_id
         WHERE d.substitute_date >= ?1 AND d.substitute_date <= ?2
         ORDER BY d.substitute_date ASC, d.daily_substitute_id ASC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([start_date, end_date], |row| {
            Ok(DailySubstituteDetail {
                daily_substitute_id: row.get(0)?,
                substitute_date: row.get(1)?,
                original_teacher_id: row.get(2)?,
                original_teacher_name: row.get(3)?,
                substitute_teacher_id: row.get(4)?,
                substitute_teacher_name: row.get(5)?,
                funding_id: row.get(6)?,
                funding_source: row.get(7)?,
                remarks: row.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut result = Vec::new();
    for r in rows {
        result.push(r.map_err(|e| e.to_string())?);
    }
    Ok(result)
}

#[tauri::command]
fn update_daily_substitute(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    daily_substitute: DailySubstitute,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE DailySubstitute
         SET substitute_date = ?1,
             original_teacher_id = ?2,
             substitute_teacher_id = ?3,
             funding_id = ?4,
             remarks = ?5
         WHERE daily_substitute_id = ?6",
        rusqlite::params![
            daily_substitute.substitute_date,
            daily_substitute.original_teacher_id,
            daily_substitute.substitute_teacher_id,
            daily_substitute.funding_id,
            daily_substitute.remarks,
            daily_substitute.daily_substitute_id,
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn delete_daily_substitute(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    daily_substitute_id: i64,
) -> Result<(), String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM DailySubstitute WHERE daily_substitute_id = ?1",
        rusqlite::params![daily_substitute_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_schedule_for_teacher(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    teacher_id: String,
    day_of_week: i32,
) -> Result<Vec<ScheduleItem>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT sc.section, c.grade, c.class_name, sc.subject
         FROM Schedule sc
         JOIN Class c ON sc.class_id = c.class_id
         WHERE sc.teacher_id = ?1 AND sc.day_of_week = ?2
         ORDER BY sc.section ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params![teacher_id, day_of_week], |row| {
            Ok(ScheduleItem {
                section: row.get(0)?,
                grade: row.get(1)?,
                class_name: row.get(2)?,
                subject: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut result = Vec::new();
    for r in rows {
        result.push(r.map_err(|e| e.to_string())?);
    }
    Ok(result)
}

#[tauri::command]
fn get_teachers_with_fixed_schedule(
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    day_of_week: i32,
    section: i32,
) -> Result<Vec<String>, String> {
    let conn = state.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT DISTINCT teacher_id FROM Schedule WHERE day_of_week = ?1 AND section = ?2 AND teacher_id IS NOT NULL")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params![day_of_week, section], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    let mut result = Vec::new();
    for r in rows {
        if let Ok(id) = r {
            result.push(id);
        }
    }
    Ok(result)
}

fn get_report_output_dir(settings: &AppSettings) -> PathBuf {
    let output_dir = settings
        .report_export_dir
        .as_ref()
        .and_then(|v| {
            if v.trim().is_empty() {
                None
            } else {
                Some(v.clone())
            }
        })
        .unwrap_or_else(|| {
            dirs::home_dir()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "/tmp".to_string())
        });

    PathBuf::from(output_dir)
}

fn get_attendance_ods_template_path(_app_handle: &tauri::AppHandle) -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    let template_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("代課簽到表.ods");

    #[cfg(not(debug_assertions))]
    let template_path = _app_handle
        .path()
        .resource_dir()
        .map_err(|_| "無法取得 resource_dir".to_string())?
        .join("resources")
        .join("代課簽到表.ods");

    Ok(template_path)
}

fn get_daily_substitute_detail_ods_template_path(
    _app_handle: &tauri::AppHandle,
) -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    let template_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("日薪代課費明細表.ods");

    #[cfg(not(debug_assertions))]
    let template_path = _app_handle
        .path()
        .resource_dir()
        .map_err(|_| "無法取得 resource_dir".to_string())?
        .join("resources")
        .join("日薪代課費明細表.ods");

    Ok(template_path)
}

fn replace_all_cell_text(sheet: &mut Sheet, from: &str, to: &str) {
    let (rows, cols) = sheet.used_grid_size();
    for row in 0..rows {
        for col in 0..cols {
            let current = sheet.value(row, col).as_cow_str_or("").into_owned();
            if current.contains(from) {
                sheet.set_value(row, col, current.replace(from, to));
            }
        }
    }
}

fn apply_row_placeholders(
    sheet: &mut Sheet,
    row: u32,
    max_cols: u32,
    teacher_name: &str,
    daily_count: usize,
    remark: &str,
    salary_grade: &str,
    daily_salary: i32,
    homeroom_allowance: i32,
    premium_rate: f64,
) {
    let daily_subtotal = daily_salary as i64 * daily_count as i64;
    let homeroom_allowance_subtotal = homeroom_allowance as i64 * daily_count as i64;
    let daily_homeroom_subtotal = daily_subtotal + homeroom_allowance_subtotal;
    let health_insurance_premiums = (daily_homeroom_subtotal as f64 * premium_rate).round() as i64;
    let total = daily_homeroom_subtotal + health_insurance_premiums;

    // 純數字標籤對照表：當儲存格內容完全等於該標籤時，寫入數值而非文字
    let numeric_tags: &[(&str, i64)] = &[
        ("{{daily_count}}", daily_count as i64),
        ("{{daily_subtotal}}", daily_subtotal),
        (
            "{{homeroom_allowance_subtotal}}",
            homeroom_allowance_subtotal,
        ),
        ("{{daily_homeroom_subtotal}}", daily_homeroom_subtotal),
        ("{{health_Insurance_premiums}}", health_insurance_premiums),
        ("{{total}}", total),
    ];

    for col in 0..max_cols {
        let current = sheet.value(row, col).as_cow_str_or("").into_owned();
        if !current.contains("{{") {
            continue;
        }

        // 檢查是否整個儲存格只有一個數字標籤（可能出現兩次）
        let mut matched_numeric: Option<i64> = None;
        for &(tag, val) in numeric_tags {
            let after = current.replace(tag, "");
            if after.trim().is_empty() {
                matched_numeric = Some(val);
                break;
            }
        }

        if let Some(num) = matched_numeric {
            sheet.set_value(row, col, num);
        } else {
            let replaced = current
                .replace("{{teacher_name}}", teacher_name)
                .replace("{{daily_count}}", &daily_count.to_string())
                .replace("{{remark}}", remark)
                .replace("{{remarkj}}", remark)
                .replace("{{salary_grade}}", salary_grade)
                .replace("{{daily_subtotal}}", &daily_subtotal.to_string())
                .replace(
                    "{{homeroom_allowance_subtotal}}",
                    &homeroom_allowance_subtotal.to_string(),
                )
                .replace(
                    "{{daily_homeroom_subtotal}}",
                    &daily_homeroom_subtotal.to_string(),
                )
                .replace(
                    "{{health_Insurance_premiums}}",
                    &health_insurance_premiums.to_string(),
                )
                .replace("{{total}}", &total.to_string());
            sheet.set_value(row, col, replaced);
        }
    }
}

fn sanitize_sheet_name(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return "工作表".to_string();
    }
    let mut out = String::new();
    for ch in trimmed.chars() {
        match ch {
            ':' | '\\' | '/' | '?' | '*' | '[' | ']' => out.push('_'),
            _ => out.push(ch),
        }
    }
    if out.chars().count() > 31 {
        out.chars().take(31).collect()
    } else {
        out
    }
}

fn unique_sheet_name(base_name: &str, used: &mut HashSet<String>) -> String {
    let base = sanitize_sheet_name(base_name);
    if !used.contains(&base) {
        used.insert(base.clone());
        return base;
    }

    let mut idx = 2;
    loop {
        let suffix = format!("_{}", idx);
        let max_base = 31usize.saturating_sub(suffix.chars().count());
        let truncated: String = base.chars().take(max_base).collect();
        let candidate = format!("{}{}", truncated, suffix);
        if !used.contains(&candidate) {
            used.insert(candidate.clone());
            return candidate;
        }
        idx += 1;
    }
}

fn ensure_no_placeholder_left(sheet: &Sheet) -> Result<(), String> {
    let (rows, cols) = sheet.used_grid_size();
    for row in 0..rows {
        for col in 0..cols {
            let current = sheet.value(row, col).as_cow_str_or("").into_owned();
            if current.contains("{{") && current.contains("}}") {
                return Err(format!(
                    "報表仍有未替換標籤（row={}, col={}）：{}",
                    row + 1,
                    col + 1,
                    current
                ));
            }
        }
    }
    Ok(())
}

fn group_daily_records(
    records: Vec<DailyReportRecord>,
) -> BTreeMap<String, BTreeMap<String, DailyTeacherInfo>> {
    let mut grouped: BTreeMap<String, BTreeMap<String, DailyTeacherInfo>> = BTreeMap::new();

    for record in records {
        if record.substitute_teacher_name.trim().is_empty() {
            continue;
        }

        let funding_key = record.funding_source.trim().to_string();
        let teacher_name = record.substitute_teacher_name.trim().to_string();
        let teacher_map = grouped.entry(funding_key).or_default();
        let info = teacher_map
            .entry(teacher_name)
            .or_insert_with(|| DailyTeacherInfo {
                dates: Vec::new(),
                salary_grade: record.salary_grade.clone(),
                daily_salary: record.daily_salary,
            });
        info.dates.push(record.substitute_date);
    }

    for teacher_map in grouped.values_mut() {
        for info in teacher_map.values_mut() {
            info.dates.sort();
            info.dates.dedup();
        }
    }

    grouped
}

fn query_daily_report_records(
    conn: &Connection,
    start_date: &str,
    end_date: &str,
) -> Result<Vec<DailyReportRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT d.substitute_date,
                    COALESCE(st.name, ''),
                    COALESCE(fs.funding_source, ''),
                    COALESCE(sg.salary_grade, ''),
                    COALESCE(sg.daily_salary, 0)
             FROM DailySubstitute d
             LEFT JOIN Teacher st ON d.substitute_teacher_id = st.teacher_id
             LEFT JOIN FundingSource fs ON d.funding_id = fs.funding_id
             LEFT JOIN SalaryGrade sg ON st.salary_grade_id = sg.salary_grade_id
             WHERE d.substitute_date >= ?1
               AND d.substitute_date < ?2
               AND d.substitute_teacher_id IS NOT NULL
             ORDER BY d.substitute_date ASC, d.daily_substitute_id ASC",
        )
        .map_err(|e| format!("資料庫查詢準備失敗: {}", e))?;

    let rows = stmt
        .query_map(rusqlite::params![start_date, end_date], |row| {
            Ok(DailyReportRecord {
                substitute_date: row.get(0)?,
                substitute_teacher_name: row.get(1)?,
                funding_source: row.get(2)?,
                salary_grade: row.get(3)?,
                daily_salary: row.get(4)?,
            })
        })
        .map_err(|e| format!("資料庫查詢執行失敗: {}", e))?;

    let mut records = Vec::new();
    for row in rows {
        records.push(row.map_err(|e| format!("資料庫資料解析失敗: {}", e))?);
    }

    Ok(records)
}

fn copy_ods_row_attributes(sheet: &mut Sheet, source_row: u32, target_row: u32) {
    if let Some(style) = sheet.rowstyle(source_row).cloned() {
        sheet.set_rowstyle(target_row, &style);
    } else {
        sheet.clear_rowstyle(target_row);
    }

    if let Some(style) = sheet.row_cellstyle(source_row).cloned() {
        sheet.set_row_cellstyle(target_row, &style);
    } else {
        sheet.clear_row_cellstyle(target_row);
    }

    sheet.set_row_visible(target_row, sheet.row_visible(source_row));
    let row_repeat = sheet.row_repeat(source_row).max(1);
    sheet.set_row_repeat(target_row, row_repeat);

    // 只有在 source 有明確高度設定時才複製，避免誤將目標高度設為預設值(0/Default)而覆蓋了 Style 的設定
    let h = sheet.row_height(source_row);
    if h.is_positive() {
        sheet.set_row_height(target_row, h);
    }
}

/// 更新 ODS 公式中的範圍結尾列號。
/// 例如 `of:=SUM([.C4:.C4])` 在 old_end=4, new_end=6 時變為 `of:=SUM([.C4:.C6])`。
/// 更新公式中所有儲存格參照的列號（用於複製列時調整公式）
/// ODS 格式的儲存格參照如 [.F4]，此函式將其中符合 old_row 的列號替換為 new_row
fn update_formula_row_refs(formula: &str, old_row: u32, new_row: u32) -> String {
    let old_row_str = old_row.to_string();
    let new_row_str = new_row.to_string();
    let chars: Vec<char> = formula.chars().collect();
    let mut result = String::new();
    let mut i = 0;

    while i < chars.len() {
        // 尋找 "[." 開頭的儲存格參照（ODS 格式）
        if i + 1 < chars.len() && chars[i] == '[' && chars[i + 1] == '.' {
            result.push('[');
            result.push('.');
            i += 2;

            // 讀取欄位字母（大寫英文字母，可能含 $ 絕對參照符號）
            let col_start = i;
            while i < chars.len() && (chars[i].is_ascii_uppercase() || chars[i] == '$') {
                result.push(chars[i]);
                i += 1;
            }

            // 若有讀到欄位字母，嘗試比對列號
            if i > col_start {
                let remaining: String = chars[i..].iter().collect();
                if remaining.starts_with(&*old_row_str) {
                    // 確保列號之後不是數字（避免部分比對）
                    let after_num = remaining.chars().nth(old_row_str.len());
                    if after_num.map_or(true, |c| !c.is_ascii_digit()) {
                        result.push_str(&new_row_str);
                        i += old_row_str.len();
                        continue;
                    }
                }
            }
        } else {
            result.push(chars[i]);
            i += 1;
        }
    }

    result
}

fn update_sum_range_end(formula: &str, old_end_row: u32, new_end_row: u32) -> String {
    let old_suffix = format!("{}]", old_end_row);
    let new_suffix = format!("{}]", new_end_row);
    let chars: Vec<char> = formula.chars().collect();
    let mut result = String::new();
    let mut i = 0;

    while i < chars.len() {
        // Look for ":." pattern (start of range-end cell reference in ODS)
        if i + 1 < chars.len() && chars[i] == ':' && chars[i + 1] == '.' {
            result.push(':');
            result.push('.');
            i += 2;

            // Consume column letters
            let col_start = i;
            while i < chars.len() && chars[i].is_ascii_uppercase() {
                result.push(chars[i]);
                i += 1;
            }

            // If we consumed at least one column letter, check for old_suffix
            if i > col_start {
                let remaining: String = chars[i..].iter().collect();
                if remaining.starts_with(&old_suffix) {
                    result.push_str(&new_suffix);
                    i += old_suffix.len();
                    continue;
                }
            }
        } else {
            result.push(chars[i]);
            i += 1;
        }
    }

    result
}

fn render_daily_detail_sheet(
    sheet: &mut Sheet,
    teachers: &BTreeMap<String, DailyTeacherInfo>,
    year: i32,
    month: i32,
    settings: &AppSettings,
) -> Result<(), String> {
    if teachers.is_empty() {
        return Ok(());
    }

    let homeroom_allowance = settings.homeroom_allowance.unwrap_or(133);
    let premium_rate = settings.premium_rate.unwrap_or(0.0211);

    replace_all_cell_text(sheet, "{{year}}", &year.to_string());
    replace_all_cell_text(sheet, "{{month}}", &month.to_string());

    let (used_rows, mut used_cols) = sheet.used_grid_size();
    used_cols = used_cols.max(18);

    let mut template_row_idx: Option<u32> = None;

    for row in 0..used_rows {
        for col in 0..used_cols {
            let text = sheet.value(row, col).as_cow_str_or("").into_owned();
            if template_row_idx.is_none() && text.contains("{{teacher_name}}") {
                template_row_idx = Some(row);
            }
        }
    }

    let template_row_idx =
        template_row_idx.ok_or_else(|| "範本缺少 {{teacher_name}} 標籤".to_string())?;

    let mut teacher_rows: Vec<(String, DailyTeacherInfo)> = teachers
        .iter()
        .map(|(name, info)| {
            let mut sorted_info = info.clone();
            sorted_info.dates.sort();
            sorted_info.dates.dedup();
            (name.clone(), sorted_info)
        })
        .collect();
    teacher_rows.sort_by(|a, b| a.0.cmp(&b.0));

    let teacher_count = teacher_rows.len() as u32;
    let extra_rows = teacher_count.saturating_sub(1);

    if extra_rows > 0 {
        for row in ((template_row_idx + 1)..used_rows).rev() {
            copy_ods_row_attributes(sheet, row, row + extra_rows);
            for col in 0..used_cols {
                if let Some(cell) = sheet.remove_cell(row, col) {
                    sheet.add_cell(row + extra_rows, col, cell);
                }
            }
        }

        for offset in 1..=extra_rows {
            let target_row = template_row_idx + offset;
            copy_ods_row_attributes(sheet, template_row_idx, target_row);
            for col in 0..used_cols {
                if let Some(cell) = sheet.cell(template_row_idx, col) {
                    sheet.add_cell(target_row, col, cell);
                }
            }
            // 更新複製列中公式的列號參照
            let old_row_1based = template_row_idx + 1;
            let new_row_1based = target_row + 1;
            let formulas: Vec<(u32, Option<String>)> = (0..used_cols)
                .map(|col| (col, sheet.formula(target_row, col).map(|f| f.to_string())))
                .collect();
            for (col, formula_opt) in formulas {
                if let Some(formula) = formula_opt {
                    let updated = update_formula_row_refs(&formula, old_row_1based, new_row_1based);
                    if updated != formula {
                        sheet.set_formula(target_row, col, updated);
                    }
                }
            }
        }
    }

    for (idx, (teacher_name, info)) in teacher_rows.iter().enumerate() {
        let row = template_row_idx + idx as u32;
        let remark = info.dates.join(",");
        apply_row_placeholders(
            sheet,
            row,
            used_cols,
            teacher_name,
            info.dates.len(),
            &remark,
            &info.salary_grade,
            info.daily_salary,
            homeroom_allowance,
            premium_rate,
        );
        sheet.set_row_repeat(row, 1);
    }

    // 修正小計列的 SUM 公式範圍
    if teacher_count > 1 {
        let subtotal_row = template_row_idx + teacher_count;
        let old_end_row_1based = template_row_idx + 1; // 範本中 SUM 指向的單一資料列 (1-based)
        let new_end_row_1based = template_row_idx + teacher_count; // 最後一筆資料列 (1-based)

        for col in 0..used_cols {
            if let Some(formula) = sheet.formula(subtotal_row, col) {
                let updated = update_sum_range_end(formula, old_end_row_1based, new_end_row_1based);
                if updated != *formula {
                    sheet.set_formula(subtotal_row, col, updated);
                }
            }
        }
    }

    // 清除所有公式儲存格的快取值，強制開啟時重新計算
    let (final_rows, final_cols) = sheet.used_grid_size();
    for row in 0..final_rows {
        for col in 0..final_cols.max(used_cols) {
            if sheet.formula(row, col).is_some() {
                sheet.set_value(row, col, Value::Empty);
            }
        }
    }

    ensure_no_placeholder_left(sheet)?;

    Ok(())
}

// ── 超鐘點薪資清冊匯出 ──

#[derive(Clone, Debug)]
struct OvertimeSettingRecord {
    teacher_id: String,
    teacher_name: String,
    day_of_week: i32,
    section: i32,
    #[allow(dead_code)]
    funding_id: Option<i64>,
    funding_source: Option<String>,
}

#[derive(Clone, Debug)]
struct OvertimeTeacherReport {
    teacher_name: String,
    weekly_sessions: usize,
    remark: String,
    sections_subtotal: usize,
    subtotal: i64,
}

fn day_of_week_to_chrono(dow: i32) -> Option<Weekday> {
    match dow {
        1 => Some(Weekday::Mon),
        2 => Some(Weekday::Tue),
        3 => Some(Weekday::Wed),
        4 => Some(Weekday::Thu),
        5 => Some(Weekday::Fri),
        6 => Some(Weekday::Sat),
        7 => Some(Weekday::Sun),
        _ => None,
    }
}

fn expand_overtime_dates_in_range(
    start: NaiveDate,
    end_inclusive: NaiveDate,
    day_of_week: i32,
) -> Vec<NaiveDate> {
    let weekday = match day_of_week_to_chrono(day_of_week) {
        Some(w) => w,
        None => return Vec::new(),
    };
    let mut dates = Vec::new();
    let mut d = start;
    while d <= end_inclusive {
        if d.weekday() == weekday {
            dates.push(d);
        }
        d = match d.succ_opt() {
            Some(next) => next,
            None => break,
        };
    }
    dates
}

fn query_overtime_settings(conn: &Connection) -> Result<Vec<OvertimeSettingRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT o.teacher_id, t.name, o.day_of_week, o.section, o.funding_id, fs.funding_source
             FROM OvertimeSetting o
             JOIN Teacher t ON o.teacher_id = t.teacher_id
             LEFT JOIN FundingSource fs ON o.funding_id = fs.funding_id
             WHERE t.employment_status = 0
             ORDER BY fs.funding_source, t.name, o.day_of_week, o.section",
        )
        .map_err(|e| format!("查詢超鐘點設定失敗: {}", e))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(OvertimeSettingRecord {
                teacher_id: row.get(0)?,
                teacher_name: row.get(1)?,
                day_of_week: row.get(2)?,
                section: row.get(3)?,
                funding_id: row.get(4)?,
                funding_source: row.get(5)?,
            })
        })
        .map_err(|e| format!("查詢超鐘點設定失敗: {}", e))?;

    let mut records = Vec::new();
    for row in rows {
        records.push(row.map_err(|e| format!("解析超鐘點設定失敗: {}", e))?);
    }
    Ok(records)
}

/// 查詢指定教師在指定月份的派代紀錄 (date, section) 與日薪派代日期
fn query_teacher_leave_records(
    conn: &Connection,
    teacher_id: &str,
    start_date: &str,
    end_date: &str,
) -> Result<(HashSet<(String, i32)>, HashSet<String>), String> {
    // 查詢 Substitute (節次級別)
    let mut stmt = conn
        .prepare(
            "SELECT substitute_date, section FROM Substitute
             WHERE original_teacher_id = ?1
               AND substitute_date >= ?2 AND substitute_date < ?3",
        )
        .map_err(|e| format!("查詢派代紀錄失敗: {}", e))?;

    let sub_rows = stmt
        .query_map(rusqlite::params![teacher_id, start_date, end_date], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i32>(1)?))
        })
        .map_err(|e| format!("查詢派代紀錄失敗: {}", e))?;

    let mut section_leaves: HashSet<(String, i32)> = HashSet::new();
    for row in sub_rows {
        let (date, section) = row.map_err(|e| format!("解析派代紀錄失敗: {}", e))?;
        section_leaves.insert((date, section));
    }

    // 查詢 DailySubstitute (整日級別)
    let mut stmt = conn
        .prepare(
            "SELECT substitute_date FROM DailySubstitute
             WHERE original_teacher_id = ?1
               AND substitute_date >= ?2 AND substitute_date < ?3",
        )
        .map_err(|e| format!("查詢日薪派代紀錄失敗: {}", e))?;

    let daily_rows = stmt
        .query_map(rusqlite::params![teacher_id, start_date, end_date], |row| {
            row.get::<_, String>(0)
        })
        .map_err(|e| format!("查詢日薪派代紀錄失敗: {}", e))?;

    let mut daily_leaves: HashSet<String> = HashSet::new();
    for row in daily_rows {
        daily_leaves.insert(row.map_err(|e| format!("解析日薪派代紀錄失敗: {}", e))?);
    }

    Ok((section_leaves, daily_leaves))
}

fn build_overtime_report_data(
    conn: &Connection,
    start_date: &str,
    end_date: &str,
    overtime_hourly_rate: i32,
) -> Result<BTreeMap<String, Vec<OvertimeTeacherReport>>, String> {
    let settings_records = query_overtime_settings(conn)?;

    if settings_records.is_empty() {
        return Ok(BTreeMap::new());
    }

    let start_naive = NaiveDate::parse_from_str(start_date, "%Y-%m-%d")
        .map_err(|_| format!("無效的起始日期格式: {}", start_date))?;
    let end_naive = NaiveDate::parse_from_str(end_date, "%Y-%m-%d")
        .map_err(|_| format!("無效的結束日期格式: {}", end_date))?;
    let end_exclusive = end_naive
        .succ_opt()
        .ok_or_else(|| "結束日期超出範圍".to_string())?;
    let end_exclusive_str = end_exclusive.format("%Y-%m-%d").to_string();

    // 按 (funding_key, teacher_id) 分組
    // funding_key = funding_source 或 "未設定經費來源"
    struct TeacherGroup {
        teacher_name: String,
        teacher_id: String,
        entries: Vec<(i32, i32)>, // (day_of_week, section)
    }

    let mut groups: BTreeMap<String, BTreeMap<String, TeacherGroup>> = BTreeMap::new();

    for rec in &settings_records {
        let funding_key = rec
            .funding_source
            .as_deref()
            .unwrap_or("未設定經費來源")
            .to_string();
        let teacher_map = groups.entry(funding_key).or_default();
        let group = teacher_map
            .entry(rec.teacher_id.clone())
            .or_insert_with(|| TeacherGroup {
                teacher_name: rec.teacher_name.clone(),
                teacher_id: rec.teacher_id.clone(),
                entries: Vec::new(),
            });
        group.entries.push((rec.day_of_week, rec.section));
    }

    // 收集所有需要查詢的 teacher_id，避免重複查詢
    let mut teacher_leaves: HashMap<String, (HashSet<(String, i32)>, HashSet<String>)> =
        HashMap::new();

    for teacher_map in groups.values() {
        for (teacher_id, _) in teacher_map {
            if !teacher_leaves.contains_key(teacher_id) {
                let leaves =
                    query_teacher_leave_records(conn, teacher_id, start_date, &end_exclusive_str)?;
                teacher_leaves.insert(teacher_id.clone(), leaves);
            }
        }
    }

    let mut result: BTreeMap<String, Vec<OvertimeTeacherReport>> = BTreeMap::new();

    for (funding_key, teacher_map) in &groups {
        let mut teacher_reports: Vec<OvertimeTeacherReport> = Vec::new();

        for (_teacher_id, group) in teacher_map {
            let weekly_sessions = group.entries.len();
            let (section_leaves, daily_leaves) = teacher_leaves
                .get(&group.teacher_id)
                .cloned()
                .unwrap_or_default();

            // 展開每個 (day_of_week, section) 為實際日期
            let mut date_sections: Vec<(NaiveDate, i32)> = Vec::new();
            for &(dow, sec) in &group.entries {
                let dates = expand_overtime_dates_in_range(start_naive, end_naive, dow);
                for d in dates {
                    let date_str = d.format("%Y-%m-%d").to_string();
                    // 扣除: 日薪派代整日
                    if daily_leaves.contains(&date_str) {
                        continue;
                    }
                    // 扣除: 派代紀錄特定節次
                    if section_leaves.contains(&(date_str.clone(), sec)) {
                        continue;
                    }
                    date_sections.push((d, sec));
                }
            }

            // 排序: 先日期再節次
            date_sections.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

            let sections_subtotal = date_sections.len();
            if sections_subtotal == 0 {
                continue; // 全被扣除，不列入報表
            }

            // 產生 remark 格式: "3/2(2)、3/2(3)、3/9(2)..."
            let remark = date_sections
                .iter()
                .map(|(d, sec)| format!("{}/{}({})", d.month(), d.day(), sec))
                .collect::<Vec<_>>()
                .join("、");

            let subtotal = sections_subtotal as i64 * overtime_hourly_rate as i64;

            teacher_reports.push(OvertimeTeacherReport {
                teacher_name: group.teacher_name.clone(),
                weekly_sessions,
                remark,
                sections_subtotal,
                subtotal,
            });
        }

        // 依教師姓名排序
        teacher_reports.sort_by(|a, b| a.teacher_name.cmp(&b.teacher_name));

        if !teacher_reports.is_empty() {
            result.insert(funding_key.clone(), teacher_reports);
        }
    }

    // 將「未設定經費來源」移至最後（BTreeMap 自然排序已讓中文排後面，但顯式處理更安全）
    // BTreeMap 依 key 排序，中文排序順序不可控，故不做特殊處理

    Ok(result)
}

/// 從派代紀錄中查詢：如果原教師請假的該節課是超鐘點，則列在代課教師上
fn build_substitute_fee_report_data(
    conn: &Connection,
    start_date: &str,
    end_date: &str,
    overtime_hourly_rate: i32,
) -> Result<Vec<OvertimeTeacherReport>, String> {
    let end_naive = NaiveDate::parse_from_str(end_date, "%Y-%m-%d")
        .map_err(|_| format!("無效的結束日期格式: {}", end_date))?;
    let end_exclusive = end_naive
        .succ_opt()
        .ok_or_else(|| "結束日期超出範圍".to_string())?;
    let end_exclusive_str = end_exclusive.format("%Y-%m-%d").to_string();

    // 查詢派代紀錄中，原教師有超鐘點設定的節次，歸屬代課教師
    let mut stmt = conn
        .prepare(
            "SELECT s.substitute_date, s.day_of_week, s.section,
                    s.substitute_teacher_id, t.name AS substitute_teacher_name,
                    ot.name AS original_teacher_name
             FROM Substitute s
             JOIN OvertimeSetting os
               ON s.original_teacher_id = os.teacher_id
              AND s.day_of_week = os.day_of_week
              AND s.section = os.section
             JOIN Teacher t ON s.substitute_teacher_id = t.teacher_id
             JOIN Teacher ot ON s.original_teacher_id = ot.teacher_id
             WHERE s.substitute_date >= ?1 AND s.substitute_date < ?2
               AND s.substitute_teacher_id IS NOT NULL
             ORDER BY t.name, s.substitute_date, s.section",
        )
        .map_err(|e| format!("查詢代課費資料失敗: {}", e))?;

    struct SubFeeRecord {
        substitute_date: String,
        section: i32,
        substitute_teacher_id: String,
        substitute_teacher_name: String,
        original_teacher_name: String,
    }

    let rows = stmt
        .query_map(rusqlite::params![start_date, end_exclusive_str], |row| {
            Ok(SubFeeRecord {
                substitute_date: row.get(0)?,
                section: row.get(2)?,
                substitute_teacher_id: row.get(3)?,
                substitute_teacher_name: row.get(4)?,
                original_teacher_name: row.get(5)?,
            })
        })
        .map_err(|e| format!("查詢代課費資料失敗: {}", e))?;

    // 按代課教師分組，每筆紀錄保留 (日期, 節次, 原教師名稱)
    let mut groups: BTreeMap<String, (String, Vec<(NaiveDate, i32, String)>)> = BTreeMap::new();
    for row in rows {
        let rec = row.map_err(|e| format!("解析代課費資料失敗: {}", e))?;
        let date = NaiveDate::parse_from_str(&rec.substitute_date, "%Y-%m-%d")
            .map_err(|e| format!("解析日期失敗: {}", e))?;
        let entry = groups
            .entry(rec.substitute_teacher_id.clone())
            .or_insert_with(|| (rec.substitute_teacher_name.clone(), Vec::new()));
        entry.1.push((date, rec.section, rec.original_teacher_name));
    }

    let mut teacher_reports: Vec<OvertimeTeacherReport> = Vec::new();

    for (_teacher_id, (teacher_name, mut date_sections)) in groups {
        date_sections.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

        let sections_subtotal = date_sections.len();
        if sections_subtotal == 0 {
            continue;
        }

        let remark = date_sections
            .iter()
            .map(|(d, sec, orig_name)| format!("{}/{}({})代{}", d.month(), d.day(), sec, orig_name))
            .collect::<Vec<_>>()
            .join("、");

        let subtotal = sections_subtotal as i64 * overtime_hourly_rate as i64;

        teacher_reports.push(OvertimeTeacherReport {
            teacher_name,
            weekly_sessions: 0, // 代課費不顯示每週節數
            remark,
            sections_subtotal,
            subtotal,
        });
    }

    teacher_reports.sort_by(|a, b| a.teacher_name.cmp(&b.teacher_name));

    Ok(teacher_reports)
}

fn get_overtime_pay_ods_template_path(_app_handle: &tauri::AppHandle) -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    let template_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("超鐘點薪資清冊.ods");

    #[cfg(not(debug_assertions))]
    let template_path = _app_handle
        .path()
        .resource_dir()
        .map_err(|_| "無法取得 resource_dir".to_string())?
        .join("resources")
        .join("超鐘點薪資清冊.ods");

    Ok(template_path)
}

fn render_overtime_pay_sheet(
    sheet: &mut Sheet,
    funding_source: &str,
    teachers: &[OvertimeTeacherReport],
    during: &str,
    overtime_hourly_rate: i32,
    blank_weekly_sessions: bool,
) -> Result<(), String> {
    if teachers.is_empty() {
        return Ok(());
    }

    replace_all_cell_text(sheet, "{{during}}", during);
    replace_all_cell_text(sheet, "{{funding_id}}", funding_source);
    replace_all_cell_text(sheet, "{{hourly_rate}}", &overtime_hourly_rate.to_string());

    let (used_rows, mut used_cols) = sheet.used_grid_size();
    used_cols = used_cols.max(10);

    // 找到含 {{teacher_name}} 的範本列
    let mut template_row_idx: Option<u32> = None;
    for row in 0..used_rows {
        for col in 0..used_cols {
            let text = sheet.value(row, col).as_cow_str_or("").into_owned();
            if text.contains("{{teacher_name}}") {
                template_row_idx = Some(row);
                break;
            }
        }
        if template_row_idx.is_some() {
            break;
        }
    }

    let template_row_idx =
        template_row_idx.ok_or_else(|| "範本缺少 {{teacher_name}} 標籤".to_string())?;

    let teacher_count = teachers.len() as u32;
    let extra_rows = teacher_count.saturating_sub(1);

    // 往下移動範本列後面的列
    if extra_rows > 0 {
        for row in ((template_row_idx + 1)..used_rows).rev() {
            copy_ods_row_attributes(sheet, row, row + extra_rows);
            for col in 0..used_cols {
                if let Some(cell) = sheet.remove_cell(row, col) {
                    sheet.add_cell(row + extra_rows, col, cell);
                }
            }
        }

        for offset in 1..=extra_rows {
            let target_row = template_row_idx + offset;
            copy_ods_row_attributes(sheet, template_row_idx, target_row);
            for col in 0..used_cols {
                if let Some(cell) = sheet.cell(template_row_idx, col) {
                    sheet.add_cell(target_row, col, cell);
                }
            }
        }
    }

    // 純數字標籤
    let _overtime_hourly_rate_i64 = overtime_hourly_rate as i64;

    // 逐列填入教師資料
    for (idx, teacher) in teachers.iter().enumerate() {
        let row = template_row_idx + idx as u32;
        let number = idx + 1;

        let mut numeric_tags_vec: Vec<(&str, i64)> = vec![
            ("{{number}}", number as i64),
            ("{{sections_subtotal}}", teacher.sections_subtotal as i64),
            ("{{subtotal}}", teacher.subtotal),
        ];
        if !blank_weekly_sessions {
            numeric_tags_vec.push(("{{weekly_sessions}}", teacher.weekly_sessions as i64));
        }
        let numeric_tags = &numeric_tags_vec[..];

        for col in 0..used_cols {
            let current = sheet.value(row, col).as_cow_str_or("").into_owned();
            if !current.contains("{{") {
                continue;
            }

            // 檢查是否整個儲存格只有一個數字標籤
            let mut matched_numeric: Option<i64> = None;
            for &(tag, val) in numeric_tags {
                let after = current.replace(tag, "");
                if after.trim().is_empty() {
                    matched_numeric = Some(val);
                    break;
                }
            }

            if let Some(num) = matched_numeric {
                sheet.set_value(row, col, num);
            } else {
                let weekly_sessions_str = if blank_weekly_sessions {
                    String::new()
                } else {
                    teacher.weekly_sessions.to_string()
                };
                let replaced = current
                    .replace("{{number}}", &number.to_string())
                    .replace("{{teacher_name}}", &teacher.teacher_name)
                    .replace("{{weekly_sessions}}", &weekly_sessions_str)
                    .replace("{{remark}}", &teacher.remark)
                    .replace(
                        "{{sections_subtotal}}",
                        &teacher.sections_subtotal.to_string(),
                    )
                    .replace("{{subtotal}}", &teacher.subtotal.to_string());
                sheet.set_value(row, col, replaced);
            }
        }

        sheet.set_row_repeat(row, 1);
    }

    // 修正合計列的 SUM 公式範圍
    if teacher_count > 0 {
        let subtotal_row = template_row_idx + teacher_count;
        let old_end_row_1based = template_row_idx + 1;
        let new_end_row_1based = template_row_idx + teacher_count;

        if new_end_row_1based > old_end_row_1based {
            for col in 0..used_cols {
                if let Some(formula) = sheet.formula(subtotal_row, col) {
                    let updated =
                        update_sum_range_end(formula, old_end_row_1based, new_end_row_1based);
                    if updated != *formula {
                        sheet.set_formula(subtotal_row, col, updated);
                    }
                }
            }
        }
    }

    // 清除所有公式儲存格的快取值
    let (final_rows, final_cols) = sheet.used_grid_size();
    for row in 0..final_rows {
        for col in 0..final_cols.max(used_cols) {
            if sheet.formula(row, col).is_some() {
                sheet.set_value(row, col, Value::Empty);
            }
        }
    }

    ensure_no_placeholder_left(sheet)?;

    Ok(())
}

#[tauri::command]
fn export_overtime_pay_report(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    start_date: String,
    end_date: String,
) -> Result<String, String> {
    let start_naive = NaiveDate::parse_from_str(&start_date, "%Y-%m-%d")
        .map_err(|_| format!("無效的起始日期格式: {}", start_date))?;
    let end_naive = NaiveDate::parse_from_str(&end_date, "%Y-%m-%d")
        .map_err(|_| format!("無效的結束日期格式: {}", end_date))?;
    if start_naive > end_naive {
        return Err("起始日期不得晚於結束日期".to_string());
    }

    let during = format!("{} ~ {}", start_date, end_date);

    let settings = get_settings(app_handle.clone())?;
    let overtime_hourly_rate = settings.overtime_hourly_rate.unwrap_or(336);
    let output_path_dir = get_report_output_dir(&settings);

    if !output_path_dir.exists() {
        fs::create_dir_all(&output_path_dir).map_err(|e| format!("無法建立輸出目錄: {}", e))?;
    }

    let template_path = get_overtime_pay_ods_template_path(&app_handle)?;
    if !template_path.exists() {
        return Err(format!(
            "超鐘點薪資清冊.ods 範本不存在，請確認程式使用的路徑：{}",
            template_path.display()
        ));
    }

    let conn = state.lock().map_err(|e| format!("資料庫連線失敗: {}", e))?;
    let grouped = build_overtime_report_data(&conn, &start_date, &end_date, overtime_hourly_rate)?;

    if grouped.is_empty() {
        return Err("此區間無超鐘點資料".to_string());
    }

    let mut workbook = read_ods(&template_path).map_err(|e| format!("讀取 ODS 範本失敗: {}", e))?;
    if workbook.num_sheets() == 0 {
        return Err("ODS 範本沒有工作表".to_string());
    }

    let template_sheet = workbook.sheet(0).clone();

    let mut funding_order: Vec<String> = grouped.keys().cloned().collect();
    funding_order.sort();
    // 將「未設定經費來源」移至最後
    if let Some(pos) = funding_order.iter().position(|k| k == "未設定經費來源") {
        let item = funding_order.remove(pos);
        funding_order.push(item);
    }

    let mut used_names: HashSet<String> = workbook
        .iter_sheets()
        .map(|sheet| sheet.name().to_string())
        .collect();

    let mut group_to_sheet_idx: HashMap<String, usize> = HashMap::new();
    for (idx, funding_key) in funding_order.iter().enumerate() {
        if idx == 0 {
            let new_name = unique_sheet_name(funding_key, &mut used_names);
            workbook.sheet_mut(0).set_name(new_name);
            group_to_sheet_idx.insert(funding_key.clone(), 0);
        } else {
            let mut cloned = template_sheet.clone();
            let sheet_name = unique_sheet_name(funding_key, &mut used_names);
            cloned.set_name(sheet_name);
            workbook.push_sheet(cloned);
            let new_idx = workbook.num_sheets() - 1;
            group_to_sheet_idx.insert(funding_key.clone(), new_idx);
        }
    }

    for funding_key in &funding_order {
        let teachers = grouped
            .get(funding_key)
            .ok_or_else(|| "分組資料讀取失敗".to_string())?;
        if teachers.is_empty() {
            continue;
        }

        let sheet_idx = group_to_sheet_idx
            .get(funding_key)
            .copied()
            .ok_or_else(|| "工作表分配失敗".to_string())?;
        let sheet = workbook.sheet_mut(sheet_idx);
        render_overtime_pay_sheet(
            sheet,
            funding_key,
            teachers,
            &during,
            overtime_hourly_rate,
            false,
        )?;
    }

    // 代課費工作表：從派代紀錄中查詢原教師超鐘點的節次，列在代課教師上
    let substitute_fee_teachers =
        build_substitute_fee_report_data(&conn, &start_date, &end_date, overtime_hourly_rate)?;
    if !substitute_fee_teachers.is_empty() {
        let mut sub_sheet = template_sheet.clone();
        let sheet_name = unique_sheet_name("代課費", &mut used_names);
        sub_sheet.set_name(sheet_name);
        workbook.push_sheet(sub_sheet);
        let sub_idx = workbook.num_sheets() - 1;
        render_overtime_pay_sheet(
            workbook.sheet_mut(sub_idx),
            "代課費",
            &substitute_fee_teachers,
            &during,
            overtime_hourly_rate,
            true,
        )?;
    }

    let output_file_name = format!("超鐘點薪資清冊_{} ~ {}.ods", start_date, end_date);
    let output_path = output_path_dir.join(output_file_name);

    write_ods(&mut workbook, output_path.as_path()).map_err(|e| format!("寫入 ODS 失敗: {}", e))?;

    let metadata = fs::metadata(&output_path).map_err(|e| format!("輸出檔案驗證失敗: {}", e))?;
    if metadata.len() == 0 {
        return Err("輸出檔案大小為 0，可能寫入失敗".to_string());
    }

    if let Err(e) = app_handle
        .opener()
        .open_path(output_path.to_string_lossy().to_string(), None::<&str>)
    {
        eprintln!("已輸出報表，但無法自動開啟檔案: {}", e);
    }

    Ok(output_path.to_string_lossy().to_string())
}

#[tauri::command]
fn export_substitute_attendance_book(
    app_handle: tauri::AppHandle,
    start_date: String,
    end_date: String,
    substitutes: Vec<SubstituteDetail>,
) -> Result<String, String> {
    const DATA_ROW_HEIGHT_CM: f64 = 1.3;

    let settings = get_settings(app_handle.clone())?;
    let output_path_dir = get_report_output_dir(&settings);

    if !output_path_dir.exists() {
        fs::create_dir_all(&output_path_dir).map_err(|e| format!("無法建立輸出目錄: {}", e))?;
    }

    let template_path = get_attendance_ods_template_path(&app_handle)?;

    if !template_path.exists() {
        return Err(format!(
            "代課簽到表.ods 範本不存在，請確認程式使用的路徑：{}",
            template_path.display()
        ));
    }

    let mut workbook = read_ods(&template_path).map_err(|e| format!("讀取 ODS 範本失敗: {}", e))?;
    if workbook.num_sheets() == 0 {
        return Err("ODS 範本沒有工作表".to_string());
    }

    let sheet = workbook.sheet_mut(0);
    let (used_rows, mut used_cols) = sheet.used_grid_size();
    used_cols = used_cols.max(6);

    let range_text = format!("{} ~ {}", start_date, end_date);
    let mut template_row_idx: Option<u32> = None;

    for row in 0..used_rows {
        for col in 0..used_cols {
            let current = sheet.value(row, col).as_cow_str_or("").into_owned();

            if current.contains("{{data_row}}") {
                template_row_idx = Some(row);
            }

            if current.contains("{{substitute_date}}") {
                sheet.set_value(
                    row,
                    col,
                    current.replace("{{substitute_date}}", &range_text),
                );
            }
        }
    }

    let template_row_idx = template_row_idx.ok_or_else(|| {
        "範本行未找到 {{data_row}}，請在資料範本行的第一欄輸入 {{data_row}}".to_string()
    })?;

    let extra_rows = substitutes.len().saturating_sub(1) as u32;
    if extra_rows > 0 {
        for row in ((template_row_idx + 1)..used_rows).rev() {
            // 先搬移列屬性，確保在儲存格內容被 remove_cell 之前，該列的屬性資訊仍正確讀取
            copy_ods_row_attributes(sheet, row, row + extra_rows);
            for col in 0..used_cols {
                if let Some(cell) = sheet.remove_cell(row, col) {
                    sheet.add_cell(row + extra_rows, col, cell);
                }
            }
        }

        for offset in 1..=extra_rows {
            let target_row = template_row_idx + offset;
            // 先複製屬性，建立結構完全一致的列副本（包含高度、樣式）
            copy_ods_row_attributes(sheet, template_row_idx, target_row);
            for col in 0..used_cols {
                if let Some(cell) = sheet.cell(template_row_idx, col) {
                    sheet.add_cell(target_row, col, cell);
                }
            }
        }
    }

    for (i, sub) in substitutes.iter().enumerate() {
        let row = template_row_idx + i as u32;

        for col in 0..used_cols {
            let current = sheet.value(row, col).as_cow_str_or("").into_owned();
            if current.contains("{{data_row}}") {
                sheet.set_value(row, col, current.replace("{{data_row}}", ""));
            }
        }

        sheet.set_value(row, 0, &sub.substitute_date);
        sheet.set_value(row, 1, sub.section.to_string());
        sheet.set_value(row, 2, sub.original_teacher_name.as_deref().unwrap_or(""));
        sheet.set_value(row, 3, sub.substitute_teacher_name.as_deref().unwrap_or(""));
        sheet.set_value(row, 4, "");
        sheet.set_value(row, 5, sub.remarks.as_deref().unwrap_or(""));

        // 派代資料每列寫入後，先取消重複列，再強制覆寫列高為 1.3cm。
        // 否則在 ODS 的 table:number-rows-repeated 情境下，可能出現隔列才生效。
        sheet.set_row_repeat(row, 1);
        sheet.set_row_height(row, Length::Cm(DATA_ROW_HEIGHT_CM));
    }

    let output_file_name = format!(
        "代課簽到表_{}_{}.ods",
        start_date.replace('-', ""),
        end_date.replace('-', "")
    );
    let output_path = output_path_dir.join(output_file_name);

    write_ods(&mut workbook, output_path.as_path()).map_err(|e| format!("寫入 ODS 失敗: {}", e))?;

    if let Err(e) = app_handle
        .opener()
        .open_path(output_path.to_string_lossy().to_string(), None::<&str>)
    {
        eprintln!("已輸出報表，但無法自動開啟檔案: {}", e);
    }

    Ok(output_path.to_string_lossy().to_string())
}

#[tauri::command]
fn export_daily_substitute_detail_report(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    year: i32,
    month: i32,
) -> Result<String, String> {
    if !(1..=12).contains(&month) {
        return Err("月份必須介於 1 到 12 之間".to_string());
    }

    let start_date = format!("{:04}-{:02}-01", year, month);
    let end_date = if month == 12 {
        format!("{:04}-01-01", year + 1)
    } else {
        format!("{:04}-{:02}-01", year, month + 1)
    };

    let settings = get_settings(app_handle.clone())?;
    let output_path_dir = get_report_output_dir(&settings);
    if !output_path_dir.exists() {
        fs::create_dir_all(&output_path_dir).map_err(|e| format!("無法建立輸出目錄: {}", e))?;
    }

    let template_path = get_daily_substitute_detail_ods_template_path(&app_handle)?;
    if !template_path.exists() {
        return Err(format!(
            "日薪代課費明細表.ods 範本不存在，請確認程式使用的路徑：{}",
            template_path.display()
        ));
    }

    let conn = state.lock().map_err(|e| format!("資料庫連線失敗: {}", e))?;
    let records = query_daily_report_records(&conn, &start_date, &end_date)?;

    if records.is_empty() {
        return Err("此月份無派代紀錄".to_string());
    }

    // 檢查代課教師是否都有設定薪級
    let mut missing_grade_names: Vec<String> = records
        .iter()
        .filter(|r| r.salary_grade.trim().is_empty())
        .map(|r| r.substitute_teacher_name.trim().to_string())
        .collect();
    missing_grade_names.sort();
    missing_grade_names.dedup();
    if !missing_grade_names.is_empty() {
        return Err(format!(
            "以下代課教師尚未設定薪級，請先至「教師管理」設定後再列印：\n{}",
            missing_grade_names.join("、")
        ));
    }

    let grouped = group_daily_records(records);

    if grouped.is_empty() {
        return Err("此月份無有效的代課教師資料".to_string());
    }

    let mut workbook = read_ods(&template_path).map_err(|e| format!("讀取 ODS 範本失敗: {}", e))?;
    if workbook.num_sheets() == 0 {
        return Err("ODS 範本沒有工作表".to_string());
    }

    let template_sheet = workbook.sheet(0).clone();

    let mut funding_order: Vec<String> = grouped.keys().cloned().collect();
    funding_order.sort();
    if let Some(pos) = funding_order.iter().position(|k| k.is_empty()) {
        let blank = funding_order.remove(pos);
        funding_order.insert(0, blank);
    }

    let mut used_names: HashSet<String> = workbook
        .iter_sheets()
        .map(|sheet| sheet.name().to_string())
        .collect();

    let mut group_to_sheet_idx: HashMap<String, usize> = HashMap::new();
    for (idx, funding_key) in funding_order.iter().enumerate() {
        if idx == 0 {
            if !funding_key.is_empty() {
                let new_name = unique_sheet_name(funding_key, &mut used_names);
                workbook.sheet_mut(0).set_name(new_name);
            }
            group_to_sheet_idx.insert(funding_key.clone(), 0);
        } else {
            let mut cloned = template_sheet.clone();
            let display_name = if funding_key.is_empty() {
                "工作表"
            } else {
                funding_key.as_str()
            };
            let sheet_name = unique_sheet_name(display_name, &mut used_names);
            cloned.set_name(sheet_name);
            workbook.push_sheet(cloned);
            let new_idx = workbook.num_sheets() - 1;
            group_to_sheet_idx.insert(funding_key.clone(), new_idx);
        }
    }

    for funding_key in funding_order {
        let teachers = grouped
            .get(&funding_key)
            .ok_or_else(|| "分組資料讀取失敗".to_string())?;
        if teachers.is_empty() {
            continue;
        }

        let sheet_idx = group_to_sheet_idx
            .get(&funding_key)
            .copied()
            .ok_or_else(|| "工作表分配失敗".to_string())?;
        let sheet = workbook.sheet_mut(sheet_idx);
        render_daily_detail_sheet(sheet, teachers, year, month, &settings)?;
    }

    let output_file_name = format!("日薪代課費明細表_{}年{}月.ods", year, month);
    let output_path = output_path_dir.join(output_file_name);

    write_ods(&mut workbook, output_path.as_path()).map_err(|e| format!("寫入 ODS 失敗: {}", e))?;

    let metadata = fs::metadata(&output_path).map_err(|e| format!("輸出檔案驗證失敗: {}", e))?;
    if metadata.len() == 0 {
        return Err("輸出檔案大小為 0，可能寫入失敗".to_string());
    }

    if let Err(e) = app_handle
        .opener()
        .open_path(output_path.to_string_lossy().to_string(), None::<&str>)
    {
        eprintln!("已輸出報表，但無法自動開啟檔案: {}", e);
    }

    Ok(output_path.to_string_lossy().to_string())
}

// ── 鐘點代課費明細表匯出 ──

#[derive(Clone, Debug)]
struct HourlySubstituteRecord {
    substitute_date: String,
    section: i32,
    substitute_teacher_name: String,
    original_teacher_name: String,
    funding_source: String,
}

#[derive(Clone, Debug)]
struct HourlyTeacherReport {
    teacher_name: String,
    section_count: usize,
    remark: String,
}

fn query_hourly_substitute_fee_records(
    conn: &Connection,
    start_date: &str,
    end_date: &str,
) -> Result<Vec<HourlySubstituteRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT s.substitute_date, s.section,
                    COALESCE(st.name, ''),
                    COALESCE(ot.name, ''),
                    COALESCE(fs.funding_source, '')
             FROM Substitute s
             LEFT JOIN OvertimeSetting os
               ON s.original_teacher_id = os.teacher_id
              AND s.day_of_week = os.day_of_week
              AND s.section = os.section
             LEFT JOIN Teacher st ON s.substitute_teacher_id = st.teacher_id
             LEFT JOIN Teacher ot ON s.original_teacher_id = ot.teacher_id
             LEFT JOIN FundingSource fs ON s.funding_id = fs.funding_id
             WHERE s.substitute_date >= ?1
               AND s.substitute_date < ?2
               AND s.substitute_teacher_id IS NOT NULL
               AND os.overtime_id IS NULL
             ORDER BY s.substitute_date ASC, s.section ASC",
        )
        .map_err(|e| format!("查詢鐘點代課費資料失敗: {}", e))?;

    let rows = stmt
        .query_map(rusqlite::params![start_date, end_date], |row| {
            Ok(HourlySubstituteRecord {
                substitute_date: row.get(0)?,
                section: row.get(1)?,
                substitute_teacher_name: row.get(2)?,
                original_teacher_name: row.get(3)?,
                funding_source: row.get(4)?,
            })
        })
        .map_err(|e| format!("查詢鐘點代課費資料失敗: {}", e))?;

    let mut records = Vec::new();
    for row in rows {
        records.push(row.map_err(|e| format!("解析鐘點代課費資料失敗: {}", e))?);
    }
    Ok(records)
}

fn group_hourly_substitute_records(
    records: Vec<HourlySubstituteRecord>,
) -> BTreeMap<String, Vec<HourlyTeacherReport>> {
    // 先依經費來源分組，再依代課教師聚合
    let mut grouped: BTreeMap<String, BTreeMap<String, Vec<(NaiveDate, i32, String)>>> =
        BTreeMap::new();

    for rec in records {
        if rec.substitute_teacher_name.trim().is_empty() {
            continue;
        }
        let funding_key = if rec.funding_source.trim().is_empty() {
            "未設定經費來源".to_string()
        } else {
            rec.funding_source.trim().to_string()
        };
        let teacher_name = rec.substitute_teacher_name.trim().to_string();
        let date = match NaiveDate::parse_from_str(&rec.substitute_date, "%Y-%m-%d") {
            Ok(d) => d,
            Err(_) => continue,
        };
        let original_name = rec.original_teacher_name.trim().to_string();

        grouped
            .entry(funding_key)
            .or_default()
            .entry(teacher_name)
            .or_default()
            .push((date, rec.section, original_name));
    }

    let mut result: BTreeMap<String, Vec<HourlyTeacherReport>> = BTreeMap::new();

    for (funding_key, teacher_map) in grouped {
        let mut teacher_reports: Vec<HourlyTeacherReport> = Vec::new();

        for (teacher_name, mut entries) in teacher_map {
            entries.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

            let section_count = entries.len();
            let remark = entries
                .iter()
                .map(|(d, sec, orig)| format!("{}/{}({})代{}", d.month(), d.day(), sec, orig))
                .collect::<Vec<_>>()
                .join("、");

            teacher_reports.push(HourlyTeacherReport {
                teacher_name,
                section_count,
                remark,
            });
        }

        teacher_reports.sort_by(|a, b| a.teacher_name.cmp(&b.teacher_name));
        if !teacher_reports.is_empty() {
            result.insert(funding_key, teacher_reports);
        }
    }

    result
}

fn get_hourly_substitute_fee_ods_template_path(
    _app_handle: &tauri::AppHandle,
) -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    let template_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("鐘點代課費明細表.ods");

    #[cfg(not(debug_assertions))]
    let template_path = _app_handle
        .path()
        .resource_dir()
        .map_err(|_| "無法取得 resource_dir".to_string())?
        .join("resources")
        .join("鐘點代課費明細表.ods");

    Ok(template_path)
}

/// 更新 ODS 公式中所有出現的特定列號為新列號。
/// 例如 `of:=[.B4]*[.C4]` 在 old_row=4, new_row=6 時變為 `of:=[.B6]*[.C6]`。
fn update_formula_row_number(formula: &str, old_row: u32, new_row: u32) -> String {
    if old_row == new_row {
        return formula.to_string();
    }
    let old_str = old_row.to_string();
    let new_str = new_row.to_string();
    let chars: Vec<char> = formula.chars().collect();
    let mut result = String::new();
    let mut i = 0;

    while i < chars.len() {
        // Look for "." followed by column letters followed by old_row digits
        if chars[i] == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_uppercase() {
            result.push('.');
            i += 1;
            // Consume column letters
            while i < chars.len() && chars[i].is_ascii_uppercase() {
                result.push(chars[i]);
                i += 1;
            }
            // Check if followed by old_row number
            let remaining: String = chars[i..].iter().collect();
            if remaining.starts_with(&old_str) {
                // Make sure it's not a longer number (e.g., old_row=4 shouldn't match 40)
                let after_num = i + old_str.len();
                if after_num >= chars.len() || !chars[after_num].is_ascii_digit() {
                    result.push_str(&new_str);
                    i += old_str.len();
                    continue;
                }
            }
        } else {
            result.push(chars[i]);
            i += 1;
        }
    }
    result
}

fn render_hourly_substitute_fee_sheet(
    sheet: &mut Sheet,
    teachers: &[HourlyTeacherReport],
    year: i32,
    month: i32,
    teaching_hourly_rate: i32,
    premium_rate: f64,
) -> Result<(), String> {
    if teachers.is_empty() {
        return Ok(());
    }

    replace_all_cell_text(sheet, "{{year}}", &year.to_string());
    replace_all_cell_text(sheet, "{{month}}", &month.to_string());

    let (used_rows, mut used_cols) = sheet.used_grid_size();
    used_cols = used_cols.max(18);

    // 找到含 {{teacher_name}} 的範本列
    let mut template_row_idx: Option<u32> = None;
    for row in 0..used_rows {
        for col in 0..used_cols {
            let text = sheet.value(row, col).as_cow_str_or("").into_owned();
            if text.contains("{{teacher_name}}") {
                template_row_idx = Some(row);
                break;
            }
        }
        if template_row_idx.is_some() {
            break;
        }
    }

    let template_row_idx =
        template_row_idx.ok_or_else(|| "範本缺少 {{teacher_name}} 標籤".to_string())?;

    // 範本列的 1-based 列號（用於公式修正）
    let template_row_1based = template_row_idx + 1;

    let teacher_count = teachers.len() as u32;
    let extra_rows = teacher_count.saturating_sub(1);

    // 收集範本列的公式，用於後續修正列號
    let mut template_formulas: Vec<(u32, String)> = Vec::new(); // (col, formula)
    for col in 0..used_cols {
        if let Some(formula) = sheet.formula(template_row_idx, col) {
            template_formulas.push((col, formula.to_string()));
        }
    }

    // 往下移動範本列後面的列
    if extra_rows > 0 {
        for row in ((template_row_idx + 1)..used_rows).rev() {
            copy_ods_row_attributes(sheet, row, row + extra_rows);
            for col in 0..used_cols {
                if let Some(cell) = sheet.remove_cell(row, col) {
                    sheet.add_cell(row + extra_rows, col, cell);
                }
            }
        }

        for offset in 1..=extra_rows {
            let target_row = template_row_idx + offset;
            copy_ods_row_attributes(sheet, template_row_idx, target_row);
            for col in 0..used_cols {
                if let Some(cell) = sheet.cell(template_row_idx, col) {
                    sheet.add_cell(target_row, col, cell);
                }
            }
        }
    }

    // 純數字標籤
    let teaching_hourly_rate_i64 = teaching_hourly_rate as i64;

    // 逐列填入教師資料
    for (idx, teacher) in teachers.iter().enumerate() {
        let row = template_row_idx + idx as u32;
        let row_1based = row + 1;

        let health_insurance_premiums =
            (teaching_hourly_rate as f64 * teacher.section_count as f64 * premium_rate).round()
                as i64;

        let numeric_tags: &[(&str, i64)] = &[
            ("{{teaching_hourly_rate}}", teaching_hourly_rate_i64),
            ("{{section_count}}", teacher.section_count as i64),
            ("{{health_insurance_premiums}}", health_insurance_premiums),
        ];

        for col in 0..used_cols {
            let current = sheet.value(row, col).as_cow_str_or("").into_owned();
            if current.contains("{{") {
                // 檢查是否整個儲存格只有一個數字標籤
                let mut matched_numeric: Option<i64> = None;
                for &(tag, val) in numeric_tags {
                    let after = current.replace(tag, "");
                    if after.trim().is_empty() {
                        matched_numeric = Some(val);
                        break;
                    }
                }

                if let Some(num) = matched_numeric {
                    sheet.set_value(row, col, num);
                } else {
                    let replaced = current
                        .replace("{{teacher_name}}", &teacher.teacher_name)
                        .replace(
                            "{{teaching_hourly_rate}}",
                            &teaching_hourly_rate.to_string(),
                        )
                        .replace("{{section_count}}", &teacher.section_count.to_string())
                        .replace(
                            "{{health_insurance_premiums}}",
                            &health_insurance_premiums.to_string(),
                        )
                        .replace("{{remark}}", &teacher.remark);
                    sheet.set_value(row, col, replaced);
                }
            }

            // 修正資料列的行內公式列號
            if let Some(formula) = sheet.formula(row, col) {
                let updated = update_formula_row_number(formula, template_row_1based, row_1based);
                if updated != *formula {
                    sheet.set_formula(row, col, updated);
                }
            }
        }

        sheet.set_row_repeat(row, 1);
        // 交由 ODS 讀取端(如 LibreOffice)自動最佳化列高，避免範本重複列造成高矮交錯。
        sheet.set_row_height(row, Length::Default);
    }

    // 修正合計列的 SUM 公式範圍
    // 合計列在資料列之後一列，因此 SUM 的結尾必須是「合計列前一列」。
    let subtotal_row = template_row_idx + teacher_count;
    if teacher_count > 0 {
        let old_end_row_1based = template_row_1based;
        let subtotal_row_1based = subtotal_row + 1;
        let new_end_row_1based = subtotal_row_1based.saturating_sub(1); // 最後一筆資料的 1-based 列號

        if new_end_row_1based > old_end_row_1based {
            for col in 0..used_cols {
                if let Some(formula) = sheet.formula(subtotal_row, col) {
                    let updated =
                        update_sum_range_end(formula, old_end_row_1based, new_end_row_1based);
                    if updated != *formula {
                        sheet.set_formula(subtotal_row, col, updated);
                    }
                }
            }
        }

        // 合計列的行內公式也需要修正列號
        let original_subtotal_row_1based = template_row_1based + 1; // 範本中合計列的原始 1-based 位置
        if subtotal_row_1based != original_subtotal_row_1based {
            for col in 0..used_cols {
                if let Some(formula) = sheet.formula(subtotal_row, col) {
                    let updated = update_formula_row_number(
                        formula,
                        original_subtotal_row_1based,
                        subtotal_row_1based,
                    );
                    if updated != *formula {
                        sheet.set_formula(subtotal_row, col, updated);
                    }
                }
            }
        }
    }

    // 清除所有公式儲存格的快取值，強制開啟時重新計算
    let (final_rows, final_cols) = sheet.used_grid_size();
    for row in 0..final_rows {
        for col in 0..final_cols.max(used_cols) {
            if sheet.formula(row, col).is_some() {
                sheet.set_value(row, col, Value::Empty);
            }
        }
    }

    ensure_no_placeholder_left(sheet)?;

    Ok(())
}

#[tauri::command]
fn export_hourly_substitute_fee_report(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, std::sync::Mutex<rusqlite::Connection>>,
    year: i32,
    month: i32,
) -> Result<String, String> {
    if !(1..=12).contains(&month) {
        return Err("月份必須介於 1 到 12 之間".to_string());
    }

    let start_date = format!("{:04}-{:02}-01", year, month);
    let end_date = if month == 12 {
        format!("{:04}-01-01", year + 1)
    } else {
        format!("{:04}-{:02}-01", year, month + 1)
    };

    let settings = get_settings(app_handle.clone())?;
    let teaching_hourly_rate = settings.teaching_hourly_rate.unwrap_or(405);
    let premium_rate = settings.premium_rate.unwrap_or(0.0211);
    let output_path_dir = get_report_output_dir(&settings);

    if !output_path_dir.exists() {
        fs::create_dir_all(&output_path_dir).map_err(|e| format!("無法建立輸出目錄: {}", e))?;
    }

    let template_path = get_hourly_substitute_fee_ods_template_path(&app_handle)?;
    if !template_path.exists() {
        return Err(format!(
            "鐘點代課費明細表.ods 範本不存在，請確認程式使用的路徑：{}",
            template_path.display()
        ));
    }

    let conn = state.lock().map_err(|e| format!("資料庫連線失敗: {}", e))?;

    // 檢查是否有未指定代課教師的派代紀錄（排除超鐘點紀錄）
    {
        let mut stmt = conn
            .prepare(
                "SELECT s.substitute_date, s.section, COALESCE(ot.name, '')
                 FROM Substitute s
                 LEFT JOIN OvertimeSetting os
                   ON s.original_teacher_id = os.teacher_id
                  AND s.day_of_week = os.day_of_week
                  AND s.section = os.section
                 LEFT JOIN Teacher ot ON s.original_teacher_id = ot.teacher_id
                 WHERE s.substitute_date >= ?1
                   AND s.substitute_date < ?2
                   AND s.substitute_teacher_id IS NULL
                   AND os.overtime_id IS NULL
                 ORDER BY s.substitute_date ASC, s.section ASC",
            )
            .map_err(|e| format!("查詢未排代課教師資料失敗: {}", e))?;

        let missing_rows: Vec<(String, i32, String)> = stmt
            .query_map(rusqlite::params![start_date, end_date], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(|e| format!("查詢未排代課教師資料失敗: {}", e))?
            .filter_map(|r| r.ok())
            .collect();

        if !missing_rows.is_empty() {
            let details: Vec<String> = missing_rows
                .iter()
                .filter_map(|(date_str, section, orig_name)| {
                    let date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d").ok()?;
                    Some(format!(
                        "{}/{}({}) {}",
                        date.month(),
                        date.day(),
                        section,
                        orig_name
                    ))
                })
                .collect();
            return Err(format!(
                "以下派代紀錄尚未指定代課教師，請先排定後再列印：\n{}",
                details.join("、")
            ));
        }
    }

    let records = query_hourly_substitute_fee_records(&conn, &start_date, &end_date)?;

    if records.is_empty() {
        return Err("此月份無鐘點代課紀錄".to_string());
    }

    let grouped = group_hourly_substitute_records(records);

    if grouped.is_empty() {
        return Err("此月份無鐘點代課紀錄".to_string());
    }

    let mut workbook = read_ods(&template_path).map_err(|e| format!("讀取 ODS 範本失敗: {}", e))?;
    if workbook.num_sheets() == 0 {
        return Err("ODS 範本沒有工作表".to_string());
    }

    let template_sheet = workbook.sheet(0).clone();

    let mut funding_order: Vec<String> = grouped.keys().cloned().collect();
    funding_order.sort();
    // 將「未設定經費來源」移至最後
    if let Some(pos) = funding_order.iter().position(|k| k == "未設定經費來源") {
        let item = funding_order.remove(pos);
        funding_order.push(item);
    }

    let mut used_names: HashSet<String> = workbook
        .iter_sheets()
        .map(|sheet| sheet.name().to_string())
        .collect();

    let mut group_to_sheet_idx: HashMap<String, usize> = HashMap::new();
    for (idx, funding_key) in funding_order.iter().enumerate() {
        if idx == 0 {
            let new_name = unique_sheet_name(funding_key, &mut used_names);
            workbook.sheet_mut(0).set_name(new_name);
            group_to_sheet_idx.insert(funding_key.clone(), 0);
        } else {
            let mut cloned = template_sheet.clone();
            let sheet_name = unique_sheet_name(funding_key, &mut used_names);
            cloned.set_name(sheet_name);
            workbook.push_sheet(cloned);
            let new_idx = workbook.num_sheets() - 1;
            group_to_sheet_idx.insert(funding_key.clone(), new_idx);
        }
    }

    for funding_key in &funding_order {
        let teachers = grouped
            .get(funding_key)
            .ok_or_else(|| "分組資料讀取失敗".to_string())?;
        if teachers.is_empty() {
            continue;
        }

        let sheet_idx = group_to_sheet_idx
            .get(funding_key)
            .copied()
            .ok_or_else(|| "工作表分配失敗".to_string())?;
        let sheet = workbook.sheet_mut(sheet_idx);
        render_hourly_substitute_fee_sheet(
            sheet,
            teachers,
            year,
            month,
            teaching_hourly_rate,
            premium_rate,
        )?;
    }

    let output_file_name = format!("鐘點代課費明細表_{}年{}月.ods", year, month);
    let output_path = output_path_dir.join(output_file_name);

    write_ods(&mut workbook, output_path.as_path()).map_err(|e| format!("寫入 ODS 失敗: {}", e))?;

    let metadata = fs::metadata(&output_path).map_err(|e| format!("輸出檔案驗證失敗: {}", e))?;
    if metadata.len() == 0 {
        return Err("輸出檔案大小為 0，可能寫入失敗".to_string());
    }

    if let Err(e) = app_handle
        .opener()
        .open_path(output_path.to_string_lossy().to_string(), None::<&str>)
    {
        eprintln!("已輸出報表，但無法自動開啟檔案: {}", e);
    }

    Ok(output_path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;

    #[test]
    fn test_group_daily_records() {
        let records = vec![
            DailyReportRecord {
                substitute_date: "2026-03-12".to_string(),
                substitute_teacher_name: "王小明".to_string(),
                funding_source: "教育部".to_string(),
                salary_grade: "245".to_string(),
                daily_salary: 1600,
            },
            DailyReportRecord {
                substitute_date: "2026-03-05".to_string(),
                substitute_teacher_name: "王小明".to_string(),
                funding_source: "教育部".to_string(),
                salary_grade: "245".to_string(),
                daily_salary: 1600,
            },
            DailyReportRecord {
                substitute_date: "2026-03-12".to_string(),
                substitute_teacher_name: "王小明".to_string(),
                funding_source: "教育部".to_string(),
                salary_grade: "245".to_string(),
                daily_salary: 1600,
            },
            DailyReportRecord {
                substitute_date: "2026-03-08".to_string(),
                substitute_teacher_name: "陳老師".to_string(),
                funding_source: "".to_string(),
                salary_grade: "190".to_string(),
                daily_salary: 1200,
            },
        ];

        let grouped = group_daily_records(records);
        assert!(grouped.contains_key("教育部"));
        assert!(grouped.contains_key(""));

        let info = grouped
            .get("教育部")
            .and_then(|m| m.get("王小明"))
            .expect("教育部分組應有王小明");
        assert_eq!(
            info.dates,
            vec!["2026-03-05".to_string(), "2026-03-12".to_string()]
        );
        assert_eq!(info.salary_grade, "245");
        assert_eq!(info.daily_salary, 1600);
    }

    #[test]
    fn test_apply_row_placeholders() {
        use spreadsheet_ods::Value;

        let mut sheet = Sheet::new("test");
        sheet.set_value(3, 0, "{{teacher_name}}");
        sheet.set_value(3, 1, "{{daily_count}}");
        sheet.set_value(3, 2, "{{remark}} / {{remarkj}}");
        sheet.set_value(3, 3, "{{daily_subtotal}}");
        sheet.set_value(3, 4, "{{total}}");

        apply_row_placeholders(
            &mut sheet,
            3,
            6,
            "林老師",
            2,
            "2026-03-01,2026-03-02",
            "245",
            1600,
            133,
            0.0211,
        );

        // 文字欄位
        assert_eq!(sheet.value(3, 0).as_cow_str_or(""), "林老師");
        assert_eq!(
            sheet.value(3, 2).as_cow_str_or(""),
            "2026-03-01,2026-03-02 / 2026-03-01,2026-03-02"
        );

        // 數字欄位應為 Value::Number
        assert_eq!(*sheet.value(3, 1), Value::Number(2.0)); // daily_count
        assert_eq!(*sheet.value(3, 3), Value::Number(3200.0)); // daily_subtotal = 1600*2
                                                               // total = (3200+266) + round((3200+266)*0.0211) = 3466 + 73 = 3539
        assert_eq!(*sheet.value(3, 4), Value::Number(3539.0));
    }

    #[test]
    fn test_query_daily_report_records_filters_month_range() {
        let conn = Connection::open_in_memory().expect("應可建立記憶體資料庫");
        conn.execute_batch(
            "CREATE TABLE SalaryGrade (salary_grade_id INTEGER PRIMARY KEY AUTOINCREMENT, salary_grade TEXT NOT NULL, salary_grade_describe TEXT, daily_salary INT NOT NULL, remarks TEXT);
             CREATE TABLE Teacher (teacher_id TEXT PRIMARY KEY, name TEXT NOT NULL, salary_grade_id INT, FOREIGN KEY (salary_grade_id) REFERENCES SalaryGrade(salary_grade_id));
             CREATE TABLE FundingSource (funding_id INTEGER PRIMARY KEY, funding_source TEXT NOT NULL);
             CREATE TABLE DailySubstitute (
               daily_substitute_id INTEGER PRIMARY KEY AUTOINCREMENT,
               substitute_date TEXT NOT NULL,
               original_teacher_id TEXT,
               substitute_teacher_id TEXT,
               funding_id INTEGER,
               remarks TEXT
             );",
        )
        .expect("應可建立測試資料表");

        conn.execute(
            "INSERT INTO SalaryGrade (salary_grade, daily_salary) VALUES (?1, ?2)",
            params!["245", 1600],
        )
        .expect("應可新增薪級");
        conn.execute(
            "INSERT INTO Teacher (teacher_id, name, salary_grade_id) VALUES (?1, ?2, ?3)",
            params!["t01", "王小明", 1],
        )
        .expect("應可新增教師");
        conn.execute(
            "INSERT INTO FundingSource (funding_id, funding_source) VALUES (?1, ?2)",
            params![1, "教育部"],
        )
        .expect("應可新增經費來源");

        conn.execute(
            "INSERT INTO DailySubstitute (substitute_date, substitute_teacher_id, funding_id) VALUES (?1, ?2, ?3)",
            params!["2026-03-15", "t01", 1],
        )
        .expect("應可新增 3 月資料");
        conn.execute(
            "INSERT INTO DailySubstitute (substitute_date, substitute_teacher_id, funding_id) VALUES (?1, ?2, ?3)",
            params!["2026-04-01", "t01", 1],
        )
        .expect("應可新增 4 月資料");

        let result =
            query_daily_report_records(&conn, "2026-03-01", "2026-04-01").expect("查詢應成功");

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].substitute_date, "2026-03-15");
        assert_eq!(result[0].substitute_teacher_name, "王小明");
        assert_eq!(result[0].funding_source, "教育部");
    }

    #[test]
    fn test_render_daily_detail_sheet_integration() {
        use spreadsheet_ods::Value;

        let mut sheet = Sheet::new("test");
        sheet.set_value(0, 0, "{{year}}年{{month}}月");
        sheet.set_value(2, 0, "{{teacher_name}}");
        sheet.set_value(2, 2, "{{daily_count}}");
        sheet.set_value(2, 3, "{{remark}}");
        sheet.set_value(3, 0, "合計");
        sheet.set_formula(3, 2, "of:=SUM([.C3:.C3])");

        let settings = AppSettings::default();
        let mut teachers: BTreeMap<String, DailyTeacherInfo> = BTreeMap::new();
        teachers.insert(
            "王小明".to_string(),
            DailyTeacherInfo {
                dates: vec!["2026-03-03".to_string(), "2026-03-01".to_string()],
                salary_grade: "245".to_string(),
                daily_salary: 1600,
            },
        );
        teachers.insert(
            "陳老師".to_string(),
            DailyTeacherInfo {
                dates: vec!["2026-03-05".to_string()],
                salary_grade: "190".to_string(),
                daily_salary: 1200,
            },
        );

        render_daily_detail_sheet(&mut sheet, &teachers, 2026, 3, &settings).expect("渲染應成功");

        assert_eq!(sheet.value(0, 0).as_cow_str_or(""), "2026年3月");
        assert_eq!(sheet.value(2, 0).as_cow_str_or(""), "王小明");
        assert_eq!(*sheet.value(2, 2), Value::Number(2.0)); // daily_count 為數值
        assert_eq!(sheet.value(2, 3).as_cow_str_or(""), "2026-03-01,2026-03-03");
        assert_eq!(sheet.value(3, 0).as_cow_str_or(""), "陳老師");
        assert_eq!(*sheet.value(3, 2), Value::Number(1.0)); // daily_count 為數值
        assert_eq!(sheet.value(4, 0).as_cow_str_or(""), "合計");
        // SUM 公式範圍應從 C3:C3 擴展到 C3:C4（兩筆教師資料）
        assert_eq!(sheet.formula(4, 2), Some(&"of:=SUM([.C3:.C4])".to_string()));
    }

    #[test]
    fn test_update_formula_row_refs() {
        // 單一儲存格加法公式
        assert_eq!(
            update_formula_row_refs("of:=[.F4]+[.G4]+[.H4]+[.I4]", 4, 5),
            "of:=[.F5]+[.G5]+[.H5]+[.I5]"
        );
        // 複雜公式，只替換舊列號
        assert_eq!(
            update_formula_row_refs("of:=[.A10]*[.B10]+[.C10]", 10, 11),
            "of:=[.A11]*[.B11]+[.C11]"
        );
        // 不符合列號不替換
        assert_eq!(
            update_formula_row_refs("of:=[.F4]+[.G4]", 99, 100),
            "of:=[.F4]+[.G4]"
        );
        // 避免部分匹配（如列號 1 不能匹配 10）
        assert_eq!(
            update_formula_row_refs("of:=[.A10]+[.B1]", 1, 2),
            "of:=[.A10]+[.B2]"
        );
    }

    #[test]
    fn test_update_sum_range_end() {
        // 基本測試：將結束列從 3 擴展到 5
        assert_eq!(
            update_sum_range_end("of:=SUM([.C3:.C3])", 3, 5),
            "of:=SUM([.C3:.C5])"
        );
        // 多欄 SUM
        assert_eq!(
            update_sum_range_end("of:=SUM([.D4:.D4])", 4, 7),
            "of:=SUM([.D4:.D7])"
        );
        // 無符合樣式時不變
        assert_eq!(
            update_sum_range_end("of:=SUM([.C3:.C3])", 99, 100),
            "of:=SUM([.C3:.C3])"
        );
    }

    #[test]
    fn test_render_hourly_substitute_fee_sheet_sum_range_end_excludes_subtotal_row() {
        let mut sheet = Sheet::new("test");
        sheet.set_value(0, 0, "{{year}}年{{month}}月");
        // 第 4 列（1-based）為資料範本列
        sheet.set_value(3, 0, "{{teacher_name}}");
        sheet.set_value(3, 1, "{{teaching_hourly_rate}}");
        sheet.set_value(3, 2, "{{section_count}}");
        sheet.set_value(3, 3, "{{health_insurance_premiums}}");
        sheet.set_value(3, 4, "{{remark}}");

        // 第 5 列（1-based）為合計列，範本 SUM 先指向單列 D4:D4
        sheet.set_value(4, 0, "合計");
        sheet.set_formula(4, 3, "of:=SUM([.D4:.D4])");

        let teachers = vec![
            HourlyTeacherReport {
                teacher_name: "王小明".to_string(),
                section_count: 2,
                remark: "3/1(2)代甲".to_string(),
            },
            HourlyTeacherReport {
                teacher_name: "陳老師".to_string(),
                section_count: 1,
                remark: "3/2(3)代乙".to_string(),
            },
            HourlyTeacherReport {
                teacher_name: "林老師".to_string(),
                section_count: 1,
                remark: "3/3(4)代丙".to_string(),
            },
            HourlyTeacherReport {
                teacher_name: "張老師".to_string(),
                section_count: 2,
                remark: "3/4(5)代丁".to_string(),
            },
            HourlyTeacherReport {
                teacher_name: "李老師".to_string(),
                section_count: 1,
                remark: "3/5(6)代戊".to_string(),
            },
        ];

        render_hourly_substitute_fee_sheet(&mut sheet, &teachers, 2026, 3, 405, 0.0211)
            .expect("渲染應成功");

        // 5 筆資料列自第 4 列開始，資料範圍應為 D4:D8，不能包含第 9 列合計列
        assert_eq!(sheet.formula(8, 3), Some(&"of:=SUM([.D4:.D8])".to_string()));
    }

    #[test]
    fn test_replace_schedule_wipes_old_semester() {
        let mut conn = Connection::open_in_memory().expect("應可建立記憶體資料庫");
        conn.execute_batch(
            "CREATE TABLE Semester (semester_id INTEGER PRIMARY KEY AUTOINCREMENT, academic_year INTEGER NOT NULL, semester INTEGER NOT NULL, UNIQUE (academic_year, semester));
             CREATE TABLE Class (
               class_id INTEGER PRIMARY KEY AUTOINCREMENT,
               semester_id INTEGER NOT NULL,
               grade INTEGER NOT NULL,
               class_name TEXT NOT NULL
             );
             CREATE TABLE Schedule (
               schedule_id INTEGER PRIMARY KEY AUTOINCREMENT,
               class_id INT NOT NULL,
               subject VARCHAR(50),
               teacher_id VARCHAR(50),
               day_of_week INT NOT NULL,
               section INT NOT NULL,
               special_room VARCHAR(50),
               CONSTRAINT uk_class_day_section UNIQUE (class_id, day_of_week, section)
             );",
        )
        .expect("應可建立測試資料表");

        conn.execute(
            "INSERT INTO Semester (academic_year, semester) VALUES (?1, ?2)",
            params![114, 2],
        )
        .expect("應可新增舊學期");
        conn.execute(
            "INSERT INTO Semester (academic_year, semester) VALUES (?1, ?2)",
            params![115, 1],
        )
        .expect("應可新增新學期");

        let old_semester_id: i32 = conn
            .query_row(
                "SELECT semester_id FROM Semester WHERE academic_year = 114 AND semester = 2",
                [],
                |row| row.get(0),
            )
            .expect("讀取舊學期");
        let new_semester_id: i32 = conn
            .query_row(
                "SELECT semester_id FROM Semester WHERE academic_year = 115 AND semester = 1",
                [],
                |row| row.get(0),
            )
            .expect("讀取新學期");

        // 舊學期與新學期各有班級與課表
        conn.execute(
            "INSERT INTO Class (semester_id, grade, class_name) VALUES (?1, ?2, ?3)",
            params![old_semester_id, 3, "甲"],
        )
        .expect("應可新增舊學期班級");
        let old_class_id: i32 = conn
            .query_row(
                "SELECT class_id FROM Class WHERE semester_id = ?1",
                params![old_semester_id],
                |row| row.get(0),
            )
            .expect("讀取舊學期班級");
        conn.execute(
            "INSERT INTO Schedule (class_id, subject, teacher_id, day_of_week, section) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![old_class_id, "國文", "t01", 1, 1],
        )
        .expect("應可新增舊學期課表");

        let tx = conn.transaction().expect("開啟同步交易");
        tx.execute(
            "INSERT INTO Class (semester_id, grade, class_name) VALUES (?1, ?2, ?3)",
            rusqlite::params![new_semester_id, 4, "乙"],
        )
        .expect("應可新增新學期班級");

        // 同步新學期課表
        replace_schedule(&tx, new_semester_id, vec![
            ScheduleData {
                grade: 4,
                class_name: "乙".to_string(),
                day_of_week: 2,
                section: 2,
                subject: "數學".to_string(),
                special_room: None::<String>,
                teacher_account: Some("t02".to_string()),
            },
        ])
        .expect("課表更新應成功");
        tx.commit().expect("同步交易提交應成功");

        // 舊學期課表應被清除，全庫僅存新學期課表
        let schedule_count: i32 = conn
            .query_row("SELECT COUNT(*) FROM Schedule", [], |row| row.get(0))
            .expect("查詢課表總數");
        assert_eq!(schedule_count, 1);

        let remaining_class_id: i32 = conn
            .query_row("SELECT class_id FROM Schedule LIMIT 1", [], |row| row.get(0))
            .expect("查詢殘留課表班級");
        let new_class_id: i32 = conn
            .query_row(
                "SELECT class_id FROM Class WHERE semester_id = ?1",
                params![new_semester_id],
                |row| row.get(0),
            )
            .expect("讀取新學期班級");
        assert_eq!(remaining_class_id, new_class_id);

        let subject: String = conn
            .query_row("SELECT subject FROM Schedule LIMIT 1", [], |row| row.get(0))
            .expect("查詢殘留課表科目");
        assert_eq!(subject, "數學");
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_local_data_dir()
                .expect("failed to get app_local_data_dir");
            if !app_data_dir.exists() {
                fs::create_dir_all(&app_data_dir).expect("failed to create app data dir");
            }

            let db_path = app_data_dir.join("ckes_curriculum.db");

            let db_exists = db_path.exists();
            let conn = Connection::open(&db_path).expect("failed to open database");

            if !db_exists {
                let sql = include_str!("../../doc/教學組工具箱資料庫_DDL.sql");
                conn.execute_batch(sql)
                    .expect("failed to execute sql script");
                set_schema_version(&conn, LATEST_SCHEMA_VERSION)
                    .expect("failed to set schema version");
            }

            migrate_db(&conn).expect("failed to migrate database schema");

            app.manage(std::sync::Mutex::new(conn));

            let update_data_item = MenuItem::with_id(
                app,
                "update_school_data",
                "更新學校資料(&U)",
                true,
                None::<&str>,
            )?;
            let settings_item =
                MenuItem::with_id(app, "app_settings", "程式設定(&S)", true, None::<&str>)?;
            let db_backup_item =
                MenuItem::with_id(app, "db_backup", "資料庫備份(&B)", true, None::<&str>)?;
            let db_restore_item =
                MenuItem::with_id(app, "db_restore", "還原資料庫(&R)", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let about_item = MenuItem::with_id(app, "about", "關於(&A)", true, None::<&str>)?;
            let help_submenu = Submenu::with_items(
                app,
                "幫助(&H)",
                true,
                &[
                    &update_data_item,
                    &settings_item,
                    &db_backup_item,
                    &db_restore_item,
                    &separator,
                    &about_item,
                ],
            )?;
            let menu = Menu::with_items(app, &[&help_submenu])?;
            app.set_menu(menu)?;

            Ok(())
        })
        .on_menu_event(|app_handle, event| {
            if event.id() == "update_school_data" {
                let app_handle = app_handle.clone();
                std::thread::spawn(move || {
                    let _ = app_handle.emit("update-school-data-start", ());

                    if let Err(e) = do_update_school_data(&app_handle) {
                        let err_msg = e.to_string();
                        eprintln!("Error updating school data: {}", err_msg);
                        let _ = app_handle.emit("update-school-data-error", err_msg);
                    } else {
                        println!("Successfully updated school data!");
                    }

                    let _ = app_handle.emit("update-school-data-end", ());
                });
            } else if event.id() == "app_settings" {
                let _ = app_handle.emit("open-settings", ());
            } else if event.id() == "db_backup" {
                let _ = app_handle.emit("open-db-backup", ());
            } else if event.id() == "db_restore" {
                let _ = app_handle.emit("open-db-restore", ());
            } else if event.id() == "about" {
                let _ = app_handle.emit("open-about", ());
            }
        })
        .invoke_handler(tauri::generate_handler![
            backup_database,
            restore_database,
            get_school_summary,
            get_settings,
            save_settings,
            set_ui_font_scale,
            get_funding_sources,
            add_funding_source,
            update_funding_source,
            delete_funding_source,
            get_salary_grades,
            add_salary_grade,
            update_salary_grade,
            delete_salary_grade,
            get_teachers_list,
            get_teacher_management_list,
            update_teacher_salary_grade,
            get_overtime_settings,
            add_overtime_setting,
            update_overtime_setting,
            delete_overtime_setting,
            add_substitute,
            get_substitutes,
            get_substitutes_range,
            update_substitute,
            delete_substitute,
            add_daily_substitute,
            get_daily_substitutes_range,
            update_daily_substitute,
            delete_daily_substitute,
            get_schedule_for_teacher,
            get_teachers_with_fixed_schedule,
            export_substitute_attendance_book,
            export_daily_substitute_detail_report,
            export_overtime_pay_report,
            export_hourly_substitute_fee_report
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
