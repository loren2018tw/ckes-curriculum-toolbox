-- 建立資料庫
-- CREATE DATABASE IF NOT EXISTS school_db CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
-- USE school_db;

-- 學期表
CREATE TABLE Semester (
    semester_id INTEGER PRIMARY KEY AUTOINCREMENT,
    academic_year INT NOT NULL,  -- 學年 (e.g., 114)
    semester INT NOT NULL CHECK (semester IN (1, 2)),  -- 學期 (1 或 2)
    start_date DATE NOT NULL,  -- 學期開始日期
    end_date DATE NOT NULL,  -- 學期結束日期
    school_start DATE NOT NULL,  -- 開學日
    school_end DATE NOT NULL,  -- 結業日
    -- update_time DATETIME NOT NULL,  -- 更新時間
    CONSTRAINT uk_academic_year_semester UNIQUE (academic_year, semester)  -- 學年+學期唯一
);

-- 教師表（from 學期教職員)
CREATE TABLE Teacher (
    teacher_id VARCHAR(50) PRIMARY KEY, --帳號
    name VARCHAR(50) NOT NULL,  -- 姓名
    id_code VARCHAR(100), -- 身分證編碼
    job_title VARCHAR(50), -- 職稱
    employment_status INT NOT NULL, -- 在職狀態 0：在職 1：離職
    salary_grade_id INT, -- 薪級（FK → SalaryGrade，可為 null）
    FOREIGN KEY (salary_grade_id) REFERENCES SalaryGrade(salary_grade_id) ON DELETE SET NULL
);

-- 學生表 (from -學期編班-學期編班)
CREATE TABLE Student (
    student_id VARCHAR(20) PRIMARY KEY,  -- 學號 (唯一)
    name VARCHAR(50) NOT NULL,  -- 姓名
    english_name VARCHAR(100),  -- 英文姓名
    id_code VARCHAR(100) NOT NULL UNIQUE,  -- 身分證編碼 (假設唯一)
    schooling_status INT NOT NULL -- 學籍狀態 0：在學 1：休學 2：轉學 3：畢業 4：退學
);

-- 班級表
CREATE TABLE Class (
    class_id INTEGER PRIMARY KEY AUTOINCREMENT,
    semester_id INT NOT NULL,
    grade INT NOT NULL,  -- 年級
    class_name VARCHAR(20) NOT NULL,  -- 班級名稱
    homeroom_teacher_id VARCHAR(50),  -- 導師
    FOREIGN KEY (semester_id) REFERENCES Semester(semester_id) ON DELETE CASCADE,
    FOREIGN KEY (homeroom_teacher_id) REFERENCES Teacher(teacher_id) ON DELETE SET NULL,
    CONSTRAINT uk_semester_grade_class UNIQUE (semester_id, grade, class_name)
);

-- 學生學期狀態表 (from -學期編班-學期編班)
CREATE TABLE Student_Semester_Status (
    student_id VARCHAR(20) NOT NULL,
    semester_id INT NOT NULL,
    class_id INT,  -- 外鍵到 Class (可為 null，若未分班)
    seat_number INT,  -- 座號 (可為 null)
    PRIMARY KEY (student_id, semester_id),
    FOREIGN KEY (student_id) REFERENCES Student(student_id) ON DELETE CASCADE,
    FOREIGN KEY (semester_id) REFERENCES Semester(semester_id) ON DELETE CASCADE,
    FOREIGN KEY (class_id) REFERENCES Class(class_id) ON DELETE SET NULL
);


-- 課表（from -課表）
CREATE TABLE Schedule (
    schedule_id INTEGER PRIMARY KEY AUTOINCREMENT,
    class_id INT NOT NULL,  -- 外鍵到 Class 班級
    subject VARCHAR(50),  -- 科目名稱
    teacher_id VARCHAR(50),  -- 外鍵到 Teacher(可為 null，若未指定教師)
    day_of_week INT NOT NULL CHECK (day_of_week BETWEEN 1 AND 7),  -- 星期 (1=星期一, 7=星期日)
    section INT NOT NULL,  -- 節次
    special_room VARCHAR(50),  -- 專科教室 (可為 null)
    FOREIGN KEY (class_id) REFERENCES Class(class_id) ON DELETE CASCADE,
    FOREIGN KEY (teacher_id) REFERENCES Teacher(teacher_id) ON DELETE SET NULL,
    CONSTRAINT uk_class_day_section UNIQUE (class_id, day_of_week, section)  -- 每個班級的每節課唯一
);

-- 經費來源表
CREATE TABLE FundingSource (
    funding_id INTEGER PRIMARY KEY AUTOINCREMENT,
    funding_source VARCHAR(50) NOT NULL,  -- 經費來源
    approved_amount INTEGER NOT NULL,  -- 核定金額
    remarks TEXT -- 備註
);

-- 薪級表
CREATE TABLE SalaryGrade (
    salary_grade_id INTEGER PRIMARY KEY AUTOINCREMENT,
    salary_grade VARCHAR(10) NOT NULL,  -- 薪級
    salary_grade_describe VARCHAR(50),  -- 薪級描述
    daily_salary INT NOT NULL,  -- 日薪
    remarks TEXT -- 備註
);

-- 派代記錄表
CREATE TABLE Substitute (
    substitute_id INTEGER PRIMARY KEY AUTOINCREMENT,
    substitute_date DATE NOT NULL,  -- 派代日期 (YYYY-MM-DD)
    day_of_week INT NOT NULL CHECK (day_of_week BETWEEN 1 AND 7),  -- 星期 (1=星期一)
    section INT NOT NULL,  -- 節次
    original_teacher_id VARCHAR(50),  -- 原教師 (FK → Teacher)
    substitute_teacher_id VARCHAR(50),  -- 代課教師 (FK → Teacher，可 NULL 代表尚未指定)
    class_name VARCHAR(10),  -- 班級名稱（直接儲存，不 FK）
    subject VARCHAR(10),  -- 科目（直接儲存，不 FK）
    funding_id INT,  -- 經費來源 (FK → FundingSource，可 NULL)
    remarks TEXT,
    FOREIGN KEY (original_teacher_id) REFERENCES Teacher(teacher_id) ON DELETE SET NULL,
    FOREIGN KEY (substitute_teacher_id) REFERENCES Teacher(teacher_id) ON DELETE SET NULL,
    FOREIGN KEY (funding_id) REFERENCES FundingSource(funding_id) ON DELETE SET NULL,
    CONSTRAINT uk_substitute_date_teacher_section UNIQUE (substitute_date, original_teacher_id, section)
);

-- 日薪派代記錄表
CREATE TABLE DailySubstitute (
    daily_substitute_id INTEGER PRIMARY KEY AUTOINCREMENT,
    substitute_date DATE NOT NULL,  -- 代課日期 (YYYY-MM-DD)
    original_teacher_id VARCHAR(50),  -- 原教師 (FK → Teacher)
    substitute_teacher_id VARCHAR(50),  -- 代課教師 (FK → Teacher，可 NULL)
    funding_id INT,  -- 經費來源 (FK → FundingSource，可 NULL)
    remarks TEXT,
    FOREIGN KEY (original_teacher_id) REFERENCES Teacher(teacher_id) ON DELETE SET NULL,
    FOREIGN KEY (substitute_teacher_id) REFERENCES Teacher(teacher_id) ON DELETE SET NULL,
    FOREIGN KEY (funding_id) REFERENCES FundingSource(funding_id) ON DELETE SET NULL
);

-- 超鐘點設定表
CREATE TABLE OvertimeSetting (
    overtime_id INTEGER PRIMARY KEY AUTOINCREMENT,
    teacher_id VARCHAR(50) NOT NULL,
    day_of_week INT NOT NULL CHECK (day_of_week BETWEEN 1 AND 7),  -- 星期 (1=星期一, 7=星期日)
    section INT NOT NULL,  -- 節次
    funding_id INT,  -- 經費來源 (FK → FundingSource，可 NULL)
    remarks TEXT,
    FOREIGN KEY (teacher_id) REFERENCES Teacher(teacher_id) ON DELETE CASCADE,
    FOREIGN KEY (funding_id) REFERENCES FundingSource(funding_id) ON DELETE SET NULL,
    CONSTRAINT uk_teacher_day_section UNIQUE (teacher_id, day_of_week, section)
);