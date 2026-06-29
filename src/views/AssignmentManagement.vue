<script setup lang="ts">
import { ref, onMounted, watch, computed } from "vue";
import { invoke } from "@tauri-apps/api/core";

interface FundingSource {
  funding_id?: number;
  funding_source: string;
  approved_amount: number;
  remarks?: string;
}

interface Teacher {
  teacher_id: string;
  name: string;
}

interface OvertimeSettingDetail {
  overtime_id: number;
  teacher_id: string;
  day_of_week: number;
  section: number;
  funding_id?: number;
  funding_source?: string;
  remarks?: string;
}

interface Substitute {
  substitute_id?: number;
  substitute_date: string;
  day_of_week: number;
  section: number;
  original_teacher_id?: string;
  substitute_teacher_id?: string;
  class_name?: string;
  subject?: string;
  funding_id?: number;
  remarks?: string;
}

interface SubstituteDetail {
  substitute_id: number;
  substitute_date: string;
  day_of_week: number;
  section: number;
  original_teacher_id?: string;
  original_teacher_name?: string;
  substitute_teacher_id?: string;
  substitute_teacher_name?: string;
  class_name?: string;
  subject?: string;
  funding_id?: number;
  funding_source?: string;
  remarks?: string;
}

interface DailySubstitute {
  daily_substitute_id?: number;
  substitute_date: string;
  original_teacher_id?: string;
  substitute_teacher_id?: string;
  funding_id?: number;
  remarks?: string;
}

interface DailySubstituteDetail {
  daily_substitute_id: number;
  substitute_date: string;
  original_teacher_id?: string;
  original_teacher_name?: string;
  substitute_teacher_id?: string;
  substitute_teacher_name?: string;
  funding_id?: number;
  funding_source?: string;
  remarks?: string;
}

interface ScheduleItem {
  section: number;
  class_id: number;
  grade: number;
  class_name: string;
  subject: string;
}

const teachers = ref<Teacher[]>([]);

const tab = ref("overview"); // 預設開啟代課總覽

const subTabs = [
  { title: "代課總覽", value: "overview", icon: "mdi-view-dashboard-outline" },
  { title: "日薪派代", icon: "mdi-calendar-account-outline", value: "daily" },
  { title: "鐘點派代", icon: "mdi-account-clock-outline", value: "assignment" },
  { title: "經費來源", icon: "mdi-cash-multiple", value: "funding" },
];

// 經費來源相關資料
const fundingSources = ref<FundingSource[]>([]);
const loading = ref(false);
const selectedFunding = ref<FundingSource[]>([]);

const fundingDialog = ref(false);
const fundingDeleteDialog = ref(false);
const isFundingEdit = ref(false);
const editedFunding = ref<FundingSource>({
  funding_source: "",
  approved_amount: 0,
  remarks: "",
});

// 教師派代相關資料
const today = new Date();
const formattedToday = `${today.getFullYear()}-${String(today.getMonth() + 1).padStart(2, "0")}-${String(today.getDate()).padStart(2, "0")}`;
const selectedDate = ref(formattedToday); // 預設今天 YYYY-MM-DD
const dateMenuOpen = ref(false);
const substitutes = ref<SubstituteDetail[]>([]);
const assignmentLoading = ref(false);
const selectedSubstitute = ref<SubstituteDetail[]>([]);

const assignmentDialog = ref(false);
const assignmentDeleteDialog = ref(false);
const isAssignmentEdit = ref(false);
const editedSubstitute = ref<Substitute>({
  substitute_date: selectedDate.value,
  day_of_week: new Date().getDay() || 7, // 星期日為7
  section: 1,
  original_teacher_id: undefined,
  substitute_teacher_id: undefined,
  class_name: "",
  subject: "",
  funding_id: undefined,
  remarks: "",
});

// 日薪派代相關資料
const dailySubstitutes = ref<DailySubstituteDetail[]>([]);
const dailyLoading = ref(false);
const overviewDailySubstitutes = ref<DailySubstituteDetail[]>([]);
const overviewDailyLoading = ref(false);
const dailyStartDate = ref("");
const dailyEndDate = ref("");
const dailyDialog = ref(false);
const dailyDeleteDialog = ref(false);
const dailyWarningDialog = ref(false);
const dailyWarningMessage = ref("");
const isDailyEdit = ref(false);
const editedDailySubstitute = ref<DailySubstitute>({
  substitute_date: formattedToday,
  original_teacher_id: undefined,
  substitute_teacher_id: undefined,
  funding_id: undefined,
  remarks: "",
});
const dailyDialogDateMenuOpen = ref(false);
const skipDailySubstituteTeacherFilter = ref(false);

// 代課總覽相關資料
const overviewSubstitutes = ref<SubstituteDetail[]>([]);
const overviewLoading = ref(false);
const overviewStartDate = ref("");
const overviewEndDate = ref("");
const exportSuccessDialog = ref(false);
const exportSuccessPath = ref("");
const exportSuccessMessage = ref("");
const exportSuccessTitle = ref("匯出完成");
const exportErrorDialog = ref(false);
const exportErrorMessage = ref("");
const dailyReportMonthDialog = ref(false);
const dailyReportMonth = ref("");
const dailyReportLoading = ref(false);
const hourlyFeeMonthDialog = ref(false);
const hourlyFeeMonth = ref("");
const hourlyFeeLoading = ref(false);

function getWeekRange(dateInput: string | Date) {
  const date = new Date(dateInput);
  const day = date.getDay() || 7; // 周一為1, ..., 周日為7
  const monday = new Date(date);
  monday.setDate(date.getDate() - (day - 1));

  const sunday = new Date(monday);
  sunday.setDate(monday.getDate() + 6);

  return {
    start: normalizeDate(monday),
    end: normalizeDate(sunday),
  };
}

function initWeeklyRange() {
  const { start, end } = getWeekRange(new Date());
  overviewStartDate.value = start;
  overviewEndDate.value = end;
}

async function loadOverviewSubstitutes() {
  if (!overviewStartDate.value || !overviewEndDate.value) return;
  overviewLoading.value = true;
  try {
    overviewSubstitutes.value = await invoke("get_substitutes_range", {
      startDate: overviewStartDate.value,
      endDate: overviewEndDate.value,
    });
  } catch (err) {
    console.error("讀取範圍代課記錄失敗:", err);
  } finally {
    overviewLoading.value = false;
  }
}

async function loadOverviewDailySubstitutes() {
  if (!overviewStartDate.value || !overviewEndDate.value) return;
  overviewDailyLoading.value = true;
  try {
    overviewDailySubstitutes.value = await invoke(
      "get_daily_substitutes_range",
      {
        startDate: overviewStartDate.value,
        endDate: overviewEndDate.value,
      },
    );
  } catch (err) {
    console.error("讀取範圍日薪派代記錄失敗:", err);
  } finally {
    overviewDailyLoading.value = false;
  }
}

function prevWeek() {
  const current = new Date(overviewStartDate.value);
  current.setDate(current.getDate() - 7);
  const { start, end } = getWeekRange(current);
  overviewStartDate.value = start;
  overviewEndDate.value = end;
  loadOverviewSubstitutes();
  loadOverviewDailySubstitutes();
}

function nextWeek() {
  const current = new Date(overviewStartDate.value);
  current.setDate(current.getDate() + 7);
  const { start, end } = getWeekRange(current);
  overviewStartDate.value = start;
  overviewEndDate.value = end;
  loadOverviewSubstitutes();
  loadOverviewDailySubstitutes();
}

function initDailyWeeklyRange() {
  const { start, end } = getWeekRange(new Date());
  dailyStartDate.value = start;
  dailyEndDate.value = end;
}

async function loadDailySubstitutes() {
  if (!dailyStartDate.value || !dailyEndDate.value) return;
  dailyLoading.value = true;
  try {
    dailySubstitutes.value = await invoke("get_daily_substitutes_range", {
      startDate: dailyStartDate.value,
      endDate: dailyEndDate.value,
    });
  } catch (err) {
    console.error("讀取日薪派代記錄失敗:", err);
  } finally {
    dailyLoading.value = false;
  }
}

function prevDailyWeek() {
  const current = new Date(dailyStartDate.value);
  current.setDate(current.getDate() - 7);
  const { start, end } = getWeekRange(current);
  dailyStartDate.value = start;
  dailyEndDate.value = end;
  loadDailySubstitutes();
}

function nextDailyWeek() {
  const current = new Date(dailyStartDate.value);
  current.setDate(current.getDate() + 7);
  const { start, end } = getWeekRange(current);
  dailyStartDate.value = start;
  dailyEndDate.value = end;
  loadDailySubstitutes();
}

async function loadFundingSources() {
  loading.value = true;
  try {
    fundingSources.value = await invoke("get_funding_sources");
  } catch (err) {
    console.error("讀取經費來源失敗:", err);
  } finally {
    loading.value = false;
  }
}

async function loadSubstitutes(dateInput: any) {
  const date = normalizeDate(dateInput);
  if (!date || typeof date !== "string") return;

  assignmentLoading.value = true;
  try {
    substitutes.value = await invoke("get_substitutes", { date });
  } catch (err) {
    console.error("讀取派代記錄失敗:", err);
  } finally {
    assignmentLoading.value = false;
  }
}

async function loadScheduleForTeacher(
  teacherId: string,
  date: string,
): Promise<ScheduleItem[]> {
  const dayOfWeek = new Date(date).getDay() || 7;
  try {
    return await invoke("get_schedule_for_teacher", { teacherId, dayOfWeek });
  } catch (err) {
    console.error("讀取教師課表失敗:", err);
    return [];
  }
}

// 教師派代對話框處理
const assignmentWarningDialog = ref(false);
const quickAddMode = ref(false);
const skipSubstituteTeacherFilter = ref(false);
const scheduleForAssignment = ref<ScheduleItem[]>([]);
const assignmentWarningMessage = ref("");
const dialogDateMenuOpen = ref(false);
const editDialogDateMenuOpen = ref(false);

// 如果 date-picker 回傳 Date 或長格式字串，統一轉為 YYYY-MM-DD
const normalizeDate = (value: any) => {
  if (value instanceof Date) {
    const year = value.getFullYear();
    const month = String(value.getMonth() + 1).padStart(2, "0");
    const day = String(value.getDate()).padStart(2, "0");
    return `${year}-${month}-${day}`;
  }
  if (typeof value === "string") {
    // 如果已经是 YYYY-MM-DD 格式，直接返回
    if (/^\d{4}-\d{2}-\d{2}$/.test(value)) return value;

    const parsed = new Date(value);
    if (!isNaN(parsed.getTime())) {
      const year = parsed.getFullYear();
      const month = String(parsed.getMonth() + 1).padStart(2, "0");
      const day = String(parsed.getDate()).padStart(2, "0");
      return `${year}-${month}-${day}`;
    }
  }
  return value;
};

watch(selectedDate, (newVal) => {
  const normalized = normalizeDate(newVal);
  if (normalized !== newVal) {
    selectedDate.value = normalized;
  } else {
    loadSubstitutes(normalized);
  }
});

watch(tab, (newTab) => {
  if (newTab === "overview") {
    loadOverviewSubstitutes();
    loadOverviewDailySubstitutes();
  } else if (newTab === "daily") {
    loadDailySubstitutes();
  } else if (newTab === "funding") {
    loadFundingSources();
  }
});

watch(
  () => editedSubstitute.value.substitute_date,
  (newVal) => {
    const normalized = normalizeDate(newVal);
    if (normalized !== newVal) {
      editedSubstitute.value.substitute_date = normalized;
    }
    // 同步更新星期
    if (normalized) {
      editedSubstitute.value.day_of_week = new Date(normalized).getDay() || 7;
    }
  },
);

watch(
  () => editedDailySubstitute.value.substitute_date,
  (newVal) => {
    const normalized = normalizeDate(newVal);
    if (normalized !== newVal) {
      editedDailySubstitute.value.substitute_date = normalized;
    }
  },
);

watch(
  [
    () => editedDailySubstitute.value.substitute_date,
    () => dailyDialog.value,
    () => teachers.value,
  ],
  async () => {
    if (skipDailySubstituteTeacherFilter.value) return;
    await updateDailyScheduleBusyTeachers();

    const currentSubId = editedDailySubstitute.value.substitute_teacher_id;
    if (
      currentSubId &&
      dailyScheduleBusyTeacherIds.value.includes(currentSubId)
    ) {
      editedDailySubstitute.value.substitute_teacher_id = undefined;
    }
  },
);

const conflictingTeacherIds = ref<string[]>([]);
const assignedSubstituteTeacherIds = ref<string[]>([]);
const dailyScheduleBusyTeacherIds = ref<string[]>([]);

async function updateConflicts() {
  const { substitute_date, section, day_of_week } = editedSubstitute.value;
  if (!substitute_date || !section) {
    conflictingTeacherIds.value = [];
    assignedSubstituteTeacherIds.value = [];
    return;
  }

  try {
    // 1. 取得該時段有固定課務的教師
    conflictingTeacherIds.value = await invoke(
      "get_teachers_with_fixed_schedule",
      {
        dayOfWeek: day_of_week,
        section: section,
      },
    );

    // 2. 取得該日期所有派代紀錄，找出該時段已經在代課的人
    const dailySubstitutes: SubstituteDetail[] = await invoke(
      "get_substitutes",
      {
        date: substitute_date,
      },
    );

    assignedSubstituteTeacherIds.value = dailySubstitutes
      .filter(
        (s) =>
          s.section === section &&
          s.substitute_id !== editedSubstitute.value.substitute_id,
      )
      .map((s) => s.substitute_teacher_id)
      .filter((id): id is string => !!id);
  } catch (err) {
    console.error("更新衝突清單失敗:", err);
  }
}

async function updateDailyScheduleBusyTeachers() {
  if (!dailyDialog.value) return;

  const date = normalizeDate(editedDailySubstitute.value.substitute_date);
  if (!date || teachers.value.length === 0) {
    dailyScheduleBusyTeacherIds.value = [];
    return;
  }

  const checks = await Promise.all(
    teachers.value.map(async (teacher) => {
      const schedule = await loadScheduleForTeacher(teacher.teacher_id, date);
      return schedule.length > 0 ? teacher.teacher_id : null;
    }),
  );

  dailyScheduleBusyTeacherIds.value = checks.filter((id): id is string => !!id);
}

// 監聽日期與節次與原教師變化，更新衝突名單
watch(
  [
    () => editedSubstitute.value.substitute_date,
    () => editedSubstitute.value.section,
    () => assignmentDialog.value,
  ],
  () => {
    if (assignmentDialog.value) {
      updateConflicts();
    }
  },
);

// 當衝突名單或原教師改變時，檢查目前的代課老師是否仍有效
watch(
  [
    () => conflictingTeacherIds.value,
    () => assignedSubstituteTeacherIds.value,
    () => editedSubstitute.value.original_teacher_id,
  ],
  () => {
    if (!assignmentDialog.value) return;
    if (skipSubstituteTeacherFilter.value) return;
    const currentSubId = editedSubstitute.value.substitute_teacher_id;
    if (!currentSubId) return;

    const isConflictFixed = conflictingTeacherIds.value.includes(currentSubId);
    const isConflictSub =
      assignedSubstituteTeacherIds.value.includes(currentSubId);
    const isSameAsOriginal =
      currentSubId === editedSubstitute.value.original_teacher_id;

    if (isConflictFixed || isConflictSub || isSameAsOriginal) {
      editedSubstitute.value.substitute_teacher_id = undefined;
    }
  },
);

// 監聽原教師和節次，自動檢查超鐘點設定並更新備註
watch(
  [
    () => editedSubstitute.value.original_teacher_id,
    () => editedSubstitute.value.section,
    () => assignmentDialog.value,
  ],
  async () => {
    if (!assignmentDialog.value) return;
    const { original_teacher_id, section } = editedSubstitute.value;

    if (!original_teacher_id || !section) {
      // 移除備註中的[超鐘點]標記
      editedSubstitute.value.remarks = (editedSubstitute.value.remarks || "")
        .replace(/\[超鐘點\]/g, "")
        .trim();
      return;
    }

    // 檢查該教師是否有該節的超鐘點設定
    try {
      const overtimes = await invoke<OvertimeSettingDetail[]>(
        "get_overtime_settings",
        { teacherId: original_teacher_id },
      );

      const hasOvertime = overtimes.some(
        (o) =>
          o.day_of_week === editedSubstitute.value.day_of_week &&
          o.section === section,
      );

      // 初始化備註（移除舊的[超鐘點]標記）
      let remarks = (editedSubstitute.value.remarks || "")
        .replace(/\[超鐘點\]/g, "")
        .trim();

      // 如果有超鐘點設定，加上標記
      if (hasOvertime) {
        remarks = remarks ? `[超鐘點] ${remarks}` : "[超鐘點]";
      }

      editedSubstitute.value.remarks = remarks;
    } catch (err) {
      console.error("檢查超鐘點設定失敗:", err);
    }
  },
);

const filteredSubstituteTeachers = computed(() => {
  if (skipSubstituteTeacherFilter.value) {
    return teachers.value;
  }

  const originalTeacherId = editedSubstitute.value.original_teacher_id;
  return teachers.value.filter((t) => {
    // 排除原教師本人
    if (t.teacher_id === originalTeacherId) return false;
    // 排除該節有課務的教師
    if (conflictingTeacherIds.value.includes(t.teacher_id)) return false;
    // 排除該節已經有代理其他人的教師
    if (assignedSubstituteTeacherIds.value.includes(t.teacher_id)) return false;
    return true;
  });
});

const filteredDailySubstituteTeachers = computed(() => {
  if (skipDailySubstituteTeacherFilter.value) {
    return teachers.value;
  }
  return teachers.value.filter(
    (t) => !dailyScheduleBusyTeacherIds.value.includes(t.teacher_id),
  );
});

const quickAddScheduleSummary = computed(() => {
  if (scheduleForAssignment.value.length === 0) return "";

  const sectionDetails = scheduleForAssignment.value
    .map((item) => `(第${item.section}節${item.subject || "未填寫科目"})`)
    .join("、");

  return `該教師此日期有${sectionDetails}、，將為每節課建立派代紀錄。`;
});

function openAddAssignment(isQuick: boolean = false) {
  quickAddMode.value = isQuick;
  skipSubstituteTeacherFilter.value = false;
  isAssignmentEdit.value = false;
  const todayObj = new Date();
  const todayText = `${todayObj.getFullYear()}-${String(todayObj.getMonth() + 1).padStart(2, "0")}-${String(todayObj.getDate()).padStart(2, "0")}`;
  editedSubstitute.value = {
    substitute_date: selectedDate.value || todayText,
    day_of_week: new Date(selectedDate.value || todayText).getDay() || 7,
    section: 1,
    original_teacher_id: undefined,
    substitute_teacher_id: undefined,
    class_name: "",
    subject: "",
    funding_id: undefined,
    remarks: "",
  };
  scheduleForAssignment.value = [];
  dialogDateMenuOpen.value = false;
  editDialogDateMenuOpen.value = false;
  assignmentDialog.value = true;
}

function openEditAssignment(item: SubstituteDetail) {
  quickAddMode.value = false;
  skipSubstituteTeacherFilter.value = false;
  isAssignmentEdit.value = true;
  editedSubstitute.value = {
    substitute_id: item.substitute_id,
    substitute_date: item.substitute_date,
    day_of_week: item.day_of_week,
    section: item.section,
    original_teacher_id: item.original_teacher_id,
    substitute_teacher_id: item.substitute_teacher_id,
    class_name: item.class_name,
    subject: item.subject,
    funding_id: item.funding_id,
    remarks: item.remarks,
  };
  scheduleForAssignment.value = [];
  dialogDateMenuOpen.value = false;
  editDialogDateMenuOpen.value = false;
  assignmentDialog.value = true;
}

function openDeleteAssignment(item: SubstituteDetail) {
  editedSubstitute.value.substitute_id = item.substitute_id;
  assignmentDeleteDialog.value = true;
}

async function loadScheduleForQuickAdd(teacherId: string, dateInput: any) {
  const date = normalizeDate(dateInput);
  scheduleForAssignment.value = await loadScheduleForTeacher(teacherId, date);
}

async function quickAddSchedule(teacherId: string, date: string) {
  if (scheduleForAssignment.value.length === 0) {
    assignmentWarningMessage.value = "該教師在此日期無課程。";
    assignmentWarningDialog.value = true;
    return;
  }

  // 先檢查該教師的超鐘點設定
  let overtimeSettings: OvertimeSettingDetail[] = [];
  try {
    overtimeSettings = await invoke("get_overtime_settings", {
      teacherId: teacherId,
    });
  } catch (err) {
    console.error("讀取超鐘點設定失敗:", err);
  }

  // 為每個課程節次新增派代記錄
  const dayOfWeek = new Date(date).getDay() || 7;
  for (const item of scheduleForAssignment.value) {
    const hasOvertime = overtimeSettings.some(
      (o) => o.day_of_week === dayOfWeek && o.section === item.section,
    );

    const remarks = hasOvertime ? "[超鐘點]" : "";

    const newSubstitute: Substitute = {
      substitute_date: date,
      day_of_week: dayOfWeek,
      section: item.section,
      original_teacher_id: teacherId,
      substitute_teacher_id: undefined,
      class_name: `${item.grade}年${item.class_name}班`,
      subject: item.subject,
      funding_id: undefined,
      remarks: remarks,
    };

    try {
      await invoke("add_substitute", { substitute: newSubstitute });
    } catch (err) {
      console.error("新增派代記錄失敗:", err);
    }
  }

  assignmentDialog.value = false;
  selectedDate.value = date;
  await loadSubstitutes(date);
}

async function saveSubstitute() {
  const { substitute_date, section, original_teacher_id, substitute_id } =
    editedSubstitute.value;

  // 1. 同一日期、原教師、節次 衝突檢查
  // 需獲取目標日期的所有紀錄，以防與 UI 當前顯示日期不同
  let targetedSubstitutes: SubstituteDetail[] = [];
  try {
    targetedSubstitutes = await invoke("get_substitutes", {
      date: substitute_date,
    });
  } catch (err) {
    console.error("檢查衝突時讀取失敗:", err);
  }

  if (original_teacher_id) {
    const isDuplicate = targetedSubstitutes.some(
      (s) =>
        s.original_teacher_id === original_teacher_id &&
        s.section === section &&
        s.substitute_id !== substitute_id,
    );

    if (isDuplicate) {
      assignmentWarningMessage.value =
        "該原教師在此日期的此節課已有派代紀錄（重複派代）。";
      assignmentWarningDialog.value = true;
      return;
    }
  }

  try {
    if (isAssignmentEdit.value) {
      await invoke("update_substitute", {
        substitute: editedSubstitute.value,
      });
    } else {
      await invoke("add_substitute", { substitute: editedSubstitute.value });
    }
    assignmentDialog.value = false;
    await loadSubstitutes(selectedDate.value);
    selectedSubstitute.value = [];
  } catch (err) {
    console.error("儲存派代記錄失敗:", err);
  }
}

async function deleteSubstitute() {
  if (!editedSubstitute.value.substitute_id) return;
  try {
    await invoke("delete_substitute", {
      substituteId: editedSubstitute.value.substitute_id,
    });
    assignmentDeleteDialog.value = false;
    await loadSubstitutes(selectedDate.value);
    selectedSubstitute.value = [];
  } catch (err) {
    console.error("刪除派代記錄失敗:", err);
  }
}

function openAddDailySubstitute() {
  isDailyEdit.value = false;
  skipDailySubstituteTeacherFilter.value = false;
  editedDailySubstitute.value = {
    substitute_date: dailyStartDate.value || formattedToday,
    original_teacher_id: undefined,
    substitute_teacher_id: undefined,
    funding_id: undefined,
    remarks: "",
  };
  dailyDialogDateMenuOpen.value = false;
  dailyDialog.value = true;
}

function openEditDailySubstitute(item: DailySubstituteDetail) {
  isDailyEdit.value = true;
  skipDailySubstituteTeacherFilter.value = false;
  editedDailySubstitute.value = {
    daily_substitute_id: item.daily_substitute_id,
    substitute_date: item.substitute_date,
    original_teacher_id: item.original_teacher_id,
    substitute_teacher_id: item.substitute_teacher_id,
    funding_id: item.funding_id,
    remarks: item.remarks,
  };
  dailyDialogDateMenuOpen.value = false;
  dailyDialog.value = true;
}

function openDeleteDailySubstitute(item: DailySubstituteDetail) {
  editedDailySubstitute.value = {
    daily_substitute_id: item.daily_substitute_id,
    substitute_date: item.substitute_date,
    original_teacher_id: item.original_teacher_id,
    substitute_teacher_id: item.substitute_teacher_id,
    funding_id: item.funding_id,
    remarks: item.remarks,
  };
  dailyDeleteDialog.value = true;
}

async function saveDailySubstitute() {
  const normalizedDate = normalizeDate(
    editedDailySubstitute.value.substitute_date,
  );
  editedDailySubstitute.value.substitute_date = normalizedDate;

  if (skipDailySubstituteTeacherFilter.value) {
    await saveDailySubstituteDirect();
    return;
  }

  const originalTeacherId = editedDailySubstitute.value.original_teacher_id;
  const substituteTeacherId = editedDailySubstitute.value.substitute_teacher_id;
  const currentId = editedDailySubstitute.value.daily_substitute_id;

  if (originalTeacherId || substituteTeacherId) {
    try {
      const sameDayDailyRecords = await invoke<DailySubstituteDetail[]>(
        "get_daily_substitutes_range",
        {
          startDate: normalizedDate,
          endDate: normalizedDate,
        },
      );

      if (originalTeacherId) {
        const isDailyDuplicate = sameDayDailyRecords.some(
          (item) =>
            item.original_teacher_id === originalTeacherId &&
            item.daily_substitute_id !== currentId,
        );

        if (isDailyDuplicate) {
          dailyWarningMessage.value =
            "該原教師在同一天已存在日薪派代記錄，請勿重複新增。";
          dailyWarningDialog.value = true;
          return;
        }
      }

      if (substituteTeacherId) {
        const isSubstituteTeacherDuplicate = sameDayDailyRecords.some(
          (item) =>
            item.substitute_teacher_id === substituteTeacherId &&
            item.daily_substitute_id !== currentId,
        );

        if (isSubstituteTeacherDuplicate) {
          dailyWarningMessage.value =
            "該代課教師在同一天已存在日薪派代記錄，請勿重複新增。";
          dailyWarningDialog.value = true;
          return;
        }

        const isSubstituteTeacherAsOriginalInDaily = sameDayDailyRecords.some(
          (item) =>
            item.original_teacher_id === substituteTeacherId &&
            item.daily_substitute_id !== currentId,
        );

        if (isSubstituteTeacherAsOriginalInDaily) {
          dailyWarningMessage.value =
            "該代課教師當日已是其他日薪派代的原教師，請先確認後再新增。";
          dailyWarningDialog.value = true;
          return;
        }
      }

      const sameDayHourlyRecords = await invoke<SubstituteDetail[]>(
        "get_substitutes",
        {
          date: normalizedDate,
        },
      );

      if (originalTeacherId) {
        const hasHourlySubstitute = sameDayHourlyRecords.some(
          (item) => item.original_teacher_id === originalTeacherId,
        );

        if (hasHourlySubstitute) {
          dailyWarningMessage.value =
            "該原教師當日已有鐘點派代記錄，請先確認後再新增日薪派代。";
          dailyWarningDialog.value = true;
          return;
        }
      }

      if (substituteTeacherId) {
        const isSubstituteTeacherAsOriginalInHourly = sameDayHourlyRecords.some(
          (item) => item.original_teacher_id === substituteTeacherId,
        );

        if (isSubstituteTeacherAsOriginalInHourly) {
          dailyWarningMessage.value =
            "該代課教師當日已是其他鐘點派代的原教師，請先確認後再新增。";
          dailyWarningDialog.value = true;
          return;
        }

        const hasOtherHourlySubstitute = sameDayHourlyRecords.some(
          (item) => item.substitute_teacher_id === substituteTeacherId,
        );

        if (hasOtherHourlySubstitute) {
          dailyWarningMessage.value =
            "該代課教師當日已有其他鐘點代課記錄，請先確認後再新增日薪派代。";
          dailyWarningDialog.value = true;
          return;
        }
      }
    } catch (err) {
      console.error("日薪派代儲存前檢查失敗:", err);
    }
  }

  await saveDailySubstituteDirect();
}

async function saveDailySubstituteDirect() {
  try {
    if (isDailyEdit.value) {
      await invoke("update_daily_substitute", {
        dailySubstitute: editedDailySubstitute.value,
      });
    } else {
      await invoke("add_daily_substitute", {
        dailySubstitute: editedDailySubstitute.value,
      });
    }

    dailyDialog.value = false;
    await loadDailySubstitutes();
    await loadOverviewDailySubstitutes();
  } catch (err) {
    console.error("儲存日薪派代記錄失敗:", err);
  }
}

async function deleteDailySubstitute() {
  if (!editedDailySubstitute.value.daily_substitute_id) return;
  try {
    await invoke("delete_daily_substitute", {
      dailySubstituteId: editedDailySubstitute.value.daily_substitute_id,
    });

    dailyDeleteDialog.value = false;
    await loadDailySubstitutes();
    await loadOverviewDailySubstitutes();
  } catch (err) {
    console.error("刪除日薪派代記錄失敗:", err);
  }
}

async function printAttendanceSheet() {
  if (overviewSubstitutes.value.length === 0) {
    window.alert("無代課資料，無法列印。");
    return;
  }
  try {
    const outputPath = await invoke<string>(
      "export_substitute_attendance_book",
      {
        startDate: overviewStartDate.value,
        endDate: overviewEndDate.value,
        substitutes: overviewSubstitutes.value,
      },
    );
    exportSuccessTitle.value = "匯出完成";
    exportSuccessMessage.value = "代課簽到表已成功輸出。";
    exportSuccessPath.value = outputPath;
    exportSuccessDialog.value = true;
  } catch (err) {
    console.error("列印失敗：", err);
    exportErrorMessage.value = `列印失敗：${String(err)}`;
    exportErrorDialog.value = true;
  }
}

function openDailyDetailMonthDialog() {
  const now = new Date();
  const month = String(now.getMonth() + 1).padStart(2, "0");
  dailyReportMonth.value = `${now.getFullYear()}-${month}`;
  dailyReportMonthDialog.value = true;
}

function openHourlyFeeMonthDialog() {
  const now = new Date();
  const month = String(now.getMonth() + 1).padStart(2, "0");
  hourlyFeeMonth.value = `${now.getFullYear()}-${month}`;
  hourlyFeeMonthDialog.value = true;
}

async function printHourlySubstituteFeeReport() {
  if (!hourlyFeeMonth.value) {
    exportErrorMessage.value = "請選擇要匯出的月份";
    exportErrorDialog.value = true;
    return;
  }

  const [yearText, monthText] = hourlyFeeMonth.value.split("-");
  const year = Number(yearText);
  const month = Number(monthText);

  if (
    !Number.isInteger(year) ||
    !Number.isInteger(month) ||
    month < 1 ||
    month > 12
  ) {
    exportErrorMessage.value = "請選擇有效的年月";
    exportErrorDialog.value = true;
    return;
  }

  hourlyFeeLoading.value = true;
  try {
    const outputPath = await invoke<string>(
      "export_hourly_substitute_fee_report",
      {
        year,
        month,
      },
    );

    exportSuccessTitle.value = "匯出完成";
    exportSuccessMessage.value = "鐘點代課費明細表已成功輸出。";
    exportSuccessPath.value = outputPath;
    exportSuccessDialog.value = true;
    hourlyFeeMonthDialog.value = false;
  } catch (err) {
    console.error("列印鐘點代課費明細表失敗：", err);
    exportErrorMessage.value = `列印失敗：${String(err)}`;
    exportErrorDialog.value = true;
  } finally {
    hourlyFeeLoading.value = false;
  }
}

async function printDailyDetailReport() {
  if (!dailyReportMonth.value) {
    exportErrorMessage.value = "請選擇要導出的月份";
    exportErrorDialog.value = true;
    return;
  }

  const [yearText, monthText] = dailyReportMonth.value.split("-");
  const year = Number(yearText);
  const month = Number(monthText);

  if (
    !Number.isInteger(year) ||
    !Number.isInteger(month) ||
    month < 1 ||
    month > 12
  ) {
    exportErrorMessage.value = "請選擇有效的年月";
    exportErrorDialog.value = true;
    return;
  }

  dailyReportLoading.value = true;
  try {
    const outputPath = await invoke<string>(
      "export_daily_substitute_detail_report",
      {
        year,
        month,
      },
    );

    exportSuccessTitle.value = "匯出完成";
    exportSuccessMessage.value = "日薪代課費明細表已成功輸出。";
    exportSuccessPath.value = outputPath;
    exportSuccessDialog.value = true;
    dailyReportMonthDialog.value = false;
  } catch (err) {
    console.error("列印日薪明細表失敗：", err);
    exportErrorMessage.value = `列印失敗：${String(err)}`;
    exportErrorDialog.value = true;
  } finally {
    dailyReportLoading.value = false;
  }
}

function openAddFunding() {
  isFundingEdit.value = false;
  editedFunding.value = { funding_source: "", approved_amount: 0, remarks: "" };
  fundingDialog.value = true;
}

function openEditFunding() {
  if (selectedFunding.value.length === 0) return;
  isFundingEdit.value = true;
  editedFunding.value = { ...selectedFunding.value[0] };
  fundingDialog.value = true;
}

function openDeleteFunding() {
  if (selectedFunding.value.length === 0) return;
  fundingDeleteDialog.value = true;
}

async function saveFunding() {
  try {
    if (isFundingEdit.value) {
      await invoke("update_funding_source", {
        fundingSource: editedFunding.value,
      });
    } else {
      await invoke("add_funding_source", {
        fundingSource: editedFunding.value,
      });
    }
    fundingDialog.value = false;
    await loadFundingSources();
    selectedFunding.value = [];
  } catch (err) {
    console.error("儲存經費來源失敗:", err);
  }
}

async function confirmDeleteFunding() {
  if (selectedFunding.value.length === 0) return;
  const id = selectedFunding.value[0].funding_id;
  try {
    await invoke("delete_funding_source", { fundingId: id });
    fundingDeleteDialog.value = false;
    await loadFundingSources();
    selectedFunding.value = [];
  } catch (err) {
    console.error("刪除經費來源失敗:", err);
  }
}

const sections = Array.from({ length: 10 }, (_, i) => ({
  title: `第 ${i + 1} 節`,
  value: i + 1,
}));

async function loadTeachers() {
  try {
    teachers.value = await invoke("get_teachers_list");
  } catch (err) {
    console.error("讀取教師列表失敗:", err);
  }
}

onMounted(() => {
  loadFundingSources();
  loadTeachers();
  loadSubstitutes(selectedDate.value);
  initWeeklyRange();
  loadOverviewSubstitutes();
  loadOverviewDailySubstitutes();
  initDailyWeeklyRange();
  loadDailySubstitutes();
});
</script>

<template>
  <v-container class="mt-4" fluid>
    <v-card variant="flat" border rounded="xl">
      <v-toolbar color="primary" flat>
        <v-toolbar-title class="font-weight-bold ml-4"
          >派代管理</v-toolbar-title
        >

        <template v-slot:extension>
          <v-tabs v-model="tab" align-tabs="start" grow>
            <v-tab
              v-for="item in subTabs"
              :key="item.value"
              :value="item.value"
              class="text-body-1 font-weight-medium"
            >
              <v-icon start :icon="item.icon"></v-icon>
              {{ item.title }}
            </v-tab>
          </v-tabs>
        </template>
      </v-toolbar>

      <v-card-text class="pa-0">
        <v-tabs-window v-model="tab">
          <!-- 代課總覽 -->
          <v-tabs-window-item value="overview">
            <v-container class="pa-8">
              <div class="d-flex align-center justify-center mb-6">
                <v-btn
                  prepend-icon="mdi-chevron-left"
                  variant="tonal"
                  @click="prevWeek"
                  >上一週</v-btn
                >
                <div class="text-h5 font-weight-bold mx-4">
                  {{ overviewStartDate.replace(/-/g, "/") }} ~
                  {{ overviewEndDate.replace(/-/g, "/") }}
                </div>
                <v-btn
                  append-icon="mdi-chevron-right"
                  variant="tonal"
                  @click="nextWeek"
                  >下一週</v-btn
                >
              </div>

              <div class="d-flex gap-2 mb-6">
                <v-btn
                  color="secondary"
                  prepend-icon="mdi-printer"
                  variant="tonal"
                  @click="printAttendanceSheet"
                  >列印鐘點代課簽到表</v-btn
                >
                <v-btn
                  color="secondary"
                  prepend-icon="mdi-printer-pos"
                  variant="tonal"
                  @click="openDailyDetailMonthDialog"
                  >列印日薪明細表</v-btn
                >
                <v-btn
                  color="secondary"
                  prepend-icon="mdi-printer-pos"
                  variant="tonal"
                  @click="openHourlyFeeMonthDialog"
                  >列印鐘點代課費明細</v-btn
                >
              </div>

              <h3 class="text-h6 mb-3">日薪派代清單</h3>
              <v-card border flat rounded="lg" class="mb-6">
                <v-data-table
                  :headers="[
                    { title: '日期', key: 'substitute_date' },
                    { title: '原教師', key: 'original_teacher_name' },
                    { title: '代課教師', key: 'substitute_teacher_name' },
                    { title: '經費來源', key: 'funding_source' },
                    { title: '備註', key: 'remarks' },
                  ]"
                  :items="overviewDailySubstitutes"
                  :loading="overviewDailyLoading"
                  item-value="daily_substitute_id"
                  :items-per-page="10"
                  hover
                >
                  <template v-slot:no-data>
                    <div class="pa-8 text-center text-grey-darken-1">
                      此期間無日薪派代記錄。
                    </div>
                  </template>
                </v-data-table>
              </v-card>

              <h3 class="text-h6 mb-3">鐘點派代清單</h3>

              <v-card border flat rounded="lg">
                <v-data-table
                  :headers="[
                    { title: '日期', key: 'substitute_date' },
                    { title: '節次', key: 'section' },
                    { title: '原教師', key: 'original_teacher_name' },
                    { title: '班級', key: 'class_name' },
                    { title: '科目', key: 'subject' },
                    { title: '代課教師', key: 'substitute_teacher_name' },
                    { title: '經費來源', key: 'funding_source' },
                    { title: '備註', key: 'remarks' },
                  ]"
                  :items="overviewSubstitutes"
                  :loading="overviewLoading"
                  :items-per-page="10"
                  hover
                >
                  <template v-slot:item.section="{ value }">
                    第 {{ value }} 節
                  </template>
                  <template v-slot:no-data>
                    <div class="pa-8 text-center text-grey-darken-1">
                      此期間無派代記錄。
                    </div>
                  </template>
                </v-data-table>
              </v-card>
            </v-container>
          </v-tabs-window-item>

          <!-- 鐘點派代 -->
          <v-tabs-window-item value="assignment">
            <v-container class="pa-8">
              <div class="d-flex align-center mb-6">
                <h2 class="text-h4">鐘點派代</h2>
                <v-spacer></v-spacer>
                <div class="d-flex gap-2">
                  <v-btn
                    color="primary"
                    prepend-icon="mdi-plus"
                    variant="elevated"
                    @click="openAddAssignment(false)"
                    >單筆新增</v-btn
                  >
                  <v-btn
                    color="info"
                    prepend-icon="mdi-lightning-bolt"
                    variant="tonal"
                    @click="openAddAssignment(true)"
                    >快速新增</v-btn
                  >
                </div>
              </div>

              <v-row class="mb-6" align="center">
                <v-col cols="12" sm="6" md="4">
                  <v-menu
                    v-model="dateMenuOpen"
                    :close-on-content-click="false"
                    transition="scale-transition"
                    offset-y
                  >
                    <template v-slot:activator="{ props }">
                      <v-text-field
                        v-model="selectedDate"
                        label="派代日期"
                        variant="outlined"
                        density="comfortable"
                        hide-details
                        clearable
                        readonly
                        v-bind="props"
                        @click:clear="
                          () => {
                            selectedDate = new Date()
                              .toISOString()
                              .split('T')[0];
                            dateMenuOpen = false;
                          }
                        "
                      ></v-text-field>
                    </template>
                    <v-date-picker
                      v-model="selectedDate"
                      @update:model-value="dateMenuOpen = false"
                    ></v-date-picker>
                  </v-menu>
                </v-col>
              </v-row>

              <v-card border flat rounded="lg">
                <v-data-table
                  v-model="selectedSubstitute"
                  :headers="[
                    { title: '日期', key: 'substitute_date' },
                    { title: '節次', key: 'section' },
                    { title: '原教師', key: 'original_teacher_name' },
                    { title: '班級', key: 'class_name' },
                    { title: '科目', key: 'subject' },
                    { title: '代課教師', key: 'substitute_teacher_name' },
                    { title: '經費來源', key: 'funding_source' },
                    { title: '備註', key: 'remarks' },
                    {
                      title: '操作',
                      key: 'actions',
                      sortable: false,
                      align: 'end',
                    },
                  ]"
                  :items="substitutes"
                  :loading="assignmentLoading"
                  item-value="substitute_id"
                  return-object
                  :items-per-page="10"
                  hover
                >
                  <template v-slot:item.section="{ value }">
                    第 {{ value }} 節
                  </template>
                  <template v-slot:item.actions="{ item }">
                    <div class="d-flex justify-end gap-1">
                      <v-btn
                        icon="mdi-pencil"
                        size="small"
                        variant="text"
                        color="info"
                        @click="openEditAssignment(item)"
                      ></v-btn>
                      <v-btn
                        icon="mdi-delete"
                        size="small"
                        variant="text"
                        color="error"
                        @click="openDeleteAssignment(item)"
                      ></v-btn>
                    </div>
                  </template>
                  <template v-slot:no-data>
                    <div class="pa-8 text-center text-grey-darken-1">
                      此日期無鐘點派代記錄。
                    </div>
                  </template>
                </v-data-table>
              </v-card>
            </v-container>
          </v-tabs-window-item>

          <!-- 日薪派代 -->
          <v-tabs-window-item value="daily">
            <v-container class="pa-8">
              <div class="d-flex align-center mb-6 flex-wrap gap-2">
                <v-btn
                  color="secondary"
                  prepend-icon="mdi-chevron-left"
                  variant="tonal"
                  @click="prevDailyWeek"
                  >上一週</v-btn
                >
                <div class="text-h5 font-weight-bold px-3">
                  {{ dailyStartDate.replace(/-/g, "/") }} ~
                  {{ dailyEndDate.replace(/-/g, "/") }}
                </div>
                <v-btn
                  color="secondary"
                  append-icon="mdi-chevron-right"
                  variant="tonal"
                  @click="nextDailyWeek"
                  >下一週</v-btn
                >
                <v-spacer></v-spacer>
                <v-btn
                  color="primary"
                  prepend-icon="mdi-plus"
                  variant="elevated"
                  @click="openAddDailySubstitute"
                  >新增日薪派代清單</v-btn
                >
              </div>

              <v-card border flat rounded="lg">
                <v-data-table
                  :headers="[
                    { title: '代課日期', key: 'substitute_date' },
                    { title: '原教師', key: 'original_teacher_name' },
                    { title: '代課教師', key: 'substitute_teacher_name' },
                    { title: '經費來源', key: 'funding_source' },
                    { title: '備註', key: 'remarks' },
                    {
                      title: '操作',
                      key: 'actions',
                      sortable: false,
                      align: 'end',
                    },
                  ]"
                  :items="dailySubstitutes"
                  :loading="dailyLoading"
                  item-value="daily_substitute_id"
                  hover
                >
                  <template v-slot:item.actions="{ item }">
                    <div class="d-flex justify-end gap-1">
                      <v-btn
                        icon="mdi-pencil"
                        size="small"
                        variant="text"
                        color="info"
                        @click="openEditDailySubstitute(item)"
                      ></v-btn>
                      <v-btn
                        icon="mdi-delete"
                        size="small"
                        variant="text"
                        color="error"
                        @click="openDeleteDailySubstitute(item)"
                      ></v-btn>
                    </div>
                  </template>
                  <template v-slot:no-data>
                    <div class="pa-8 text-center text-grey-darken-1">
                      此週期無日薪派代記錄。
                    </div>
                  </template>
                </v-data-table>
              </v-card>
            </v-container>
          </v-tabs-window-item>

          <!-- 經費來源 -->
          <v-tabs-window-item value="funding">
            <v-container class="pa-8">
              <div class="d-flex align-center mb-6">
                <h2 class="text-h4">經費來源設定</h2>
                <v-spacer></v-spacer>
                <div class="d-flex gap-2">
                  <v-btn
                    color="primary"
                    prepend-icon="mdi-plus"
                    variant="elevated"
                    @click="openAddFunding"
                    >新增</v-btn
                  >
                  <v-btn
                    color="info"
                    prepend-icon="mdi-pencil"
                    variant="tonal"
                    :disabled="selectedFunding.length === 0"
                    @click="openEditFunding"
                    >編輯</v-btn
                  >
                  <v-btn
                    color="error"
                    prepend-icon="mdi-delete"
                    variant="tonal"
                    :disabled="selectedFunding.length === 0"
                    @click="openDeleteFunding"
                    >刪除</v-btn
                  >
                </div>
              </div>

              <v-card border flat rounded="lg">
                <v-data-table
                  v-model="selectedFunding"
                  :headers="[
                    { title: '經費來源', key: 'funding_source' },
                    { title: '核定金額', key: 'approved_amount', align: 'end' },
                    { title: '備註', key: 'remarks' },
                  ]"
                  :items="fundingSources"
                  :loading="loading"
                  select-strategy="single"
                  show-select
                  item-value="funding_id"
                  return-object
                  hover
                >
                  <template v-slot:item.approved_amount="{ value }">
                    $ {{ value.toLocaleString() }}
                  </template>
                  <template v-slot:no-data>
                    <div class="pa-8 text-center text-grey-darken-1">
                      目前的資料庫中尚無經費來源。
                    </div>
                  </template>
                </v-data-table>
              </v-card>
            </v-container>
          </v-tabs-window-item>
        </v-tabs-window>
      </v-card-text>
    </v-card>

    <!-- 經費來源編輯視窗 -->
    <v-dialog v-model="fundingDialog" max-width="500px" persistent>
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="d-flex align-center">
          <v-icon color="primary" class="mr-2">{{
            isFundingEdit ? "mdi-pencil" : "mdi-plus"
          }}</v-icon>
          <span class="text-h5 font-weight-bold">{{
            isFundingEdit ? "編輯經費來源" : "新增經費來源"
          }}</span>
        </v-card-title>
        <v-card-text>
          <v-row>
            <v-col cols="12">
              <v-text-field
                v-model="editedFunding.funding_source"
                label="經費來源名稱"
                placeholder="例如：114-數位學習"
                variant="outlined"
                density="comfortable"
                hide-details
                class="mb-4"
              ></v-text-field>
            </v-col>
            <v-col cols="12">
              <v-text-field
                v-model.number="editedFunding.approved_amount"
                label="核定金額"
                type="number"
                prefix="$"
                variant="outlined"
                density="comfortable"
                hide-details
                class="mb-4"
              ></v-text-field>
            </v-col>
            <v-col cols="12">
              <v-textarea
                v-model="editedFunding.remarks"
                label="備註"
                variant="outlined"
                rows="3"
                hide-details
              ></v-textarea>
            </v-col>
          </v-row>
        </v-card-text>
        <v-card-actions class="pt-4">
          <v-spacer></v-spacer>
          <v-btn
            color="grey-darken-1"
            variant="text"
            rounded="lg"
            @click="fundingDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="primary"
            variant="elevated"
            rounded="lg"
            class="px-6"
            @click="saveFunding"
            >儲存</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 刪除確認視窗 -->
    <v-dialog v-model="fundingDeleteDialog" max-width="400px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h5 font-weight-bold text-error"
          >確認刪除？</v-card-title
        >
        <v-card-text class="py-4">
          確定要刪除「<span class="font-weight-bold">{{
            selectedFunding[0]?.funding_source
          }}</span
          >」嗎？此動作將無法復原。
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            color="grey-darken-1"
            variant="text"
            rounded="lg"
            @click="fundingDeleteDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="error"
            variant="elevated"
            rounded="lg"
            class="px-6"
            @click="confirmDeleteFunding"
            >確定刪除</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 鐘點派代編輯視窗 -->
    <v-dialog
      v-model="assignmentDialog"
      persistent
      scrollable
      max-width="700px"
    >
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="d-flex align-center">
          <v-icon color="primary" class="mr-2">{{
            isAssignmentEdit ? "mdi-pencil" : "mdi-plus"
          }}</v-icon>
          <span class="text-h5 font-weight-bold">{{
            isAssignmentEdit
              ? "編輯派代記錄"
              : quickAddMode
                ? "快速新增派代"
                : "新增派代記錄"
          }}</span>
        </v-card-title>
        <v-card-text>
          <v-row>
            <!-- 快速新增模式：原教師和日期 -->
            <template v-if="quickAddMode">
              <v-col cols="12" sm="6">
                <v-autocomplete
                  v-model="editedSubstitute.original_teacher_id"
                  :items="teachers"
                  :item-title="(t: Teacher) => `${t.name} (${t.teacher_id})`"
                  item-value="teacher_id"
                  label="原教師"
                  placeholder="輸入教師姓名搜尋"
                  variant="outlined"
                  density="comfortable"
                  hide-details
                  clearable
                  attach
                  :menu-props="{ maxHeight: 300 }"
                  @update:model-value="
                    (val) => {
                      if (val && editedSubstitute.substitute_date) {
                        loadScheduleForQuickAdd(
                          val,
                          editedSubstitute.substitute_date,
                        );
                      }
                    }
                  "
                  class="mb-4"
                ></v-autocomplete>
              </v-col>
              <v-col cols="12" sm="6">
                <v-menu
                  v-model="dialogDateMenuOpen"
                  :close-on-content-click="false"
                  transition="scale-transition"
                  offset-y
                >
                  <template v-slot:activator="{ props }">
                    <v-text-field
                      v-model="editedSubstitute.substitute_date"
                      label="派代日期"
                      variant="outlined"
                      density="comfortable"
                      hide-details
                      clearable
                      readonly
                      v-bind="props"
                      class="mb-4"
                    ></v-text-field>
                  </template>
                  <v-date-picker
                    v-model="editedSubstitute.substitute_date"
                    @update:model-value="
                      () => {
                        dialogDateMenuOpen = false;
                        // selectedDate 的 watch 會處理 loadSchedule 的邏輯如果是在主頁面
                        // 這裡如果是快速新增模式，watch 也會觸發 loadSubstitutes，
                        // 但我們還需要重新載入快速新增的課表
                        if (editedSubstitute.original_teacher_id) {
                          loadScheduleForQuickAdd(
                            editedSubstitute.original_teacher_id,
                            editedSubstitute.substitute_date,
                          );
                        }
                      }
                    "
                  ></v-date-picker>
                </v-menu>
              </v-col>
              <v-col cols="12" v-if="scheduleForAssignment.length > 0">
                <v-alert
                  type="info"
                  variant="tonal"
                  rounded="lg"
                  :text="quickAddScheduleSummary"
                ></v-alert>
              </v-col>
            </template>

            <!-- 單筆編輯或新增模式 -->
            <template v-else>
              <v-col cols="12" sm="6">
                <v-menu
                  v-model="editDialogDateMenuOpen"
                  :close-on-content-click="false"
                  transition="scale-transition"
                  offset-y
                >
                  <template v-slot:activator="{ props }">
                    <v-text-field
                      v-model="editedSubstitute.substitute_date"
                      label="派代日期"
                      variant="outlined"
                      density="comfortable"
                      hide-details
                      clearable
                      readonly
                      v-bind="props"
                      class="mb-4"
                    ></v-text-field>
                  </template>
                  <v-date-picker
                    v-model="editedSubstitute.substitute_date"
                    @update:model-value="
                      () => {
                        editDialogDateMenuOpen = false;
                      }
                    "
                  ></v-date-picker>
                </v-menu>
              </v-col>
              <v-col cols="12" sm="6">
                <v-select
                  v-model="editedSubstitute.section"
                  :items="sections"
                  label="節次"
                  variant="outlined"
                  density="comfortable"
                  hide-details
                  class="mb-4"
                ></v-select>
              </v-col>
              <v-col cols="12" sm="6">
                <v-autocomplete
                  v-model="editedSubstitute.original_teacher_id"
                  :items="teachers"
                  :item-title="(t: Teacher) => `${t.name} (${t.teacher_id})`"
                  item-value="teacher_id"
                  label="原教師"
                  placeholder="輸入教師姓名搜尋"
                  variant="outlined"
                  density="comfortable"
                  hide-details
                  clearable
                  attach
                  :menu-props="{ maxHeight: 300 }"
                  class="mb-4"
                ></v-autocomplete>
              </v-col>
              <v-col cols="12" sm="6">
                <v-autocomplete
                  v-model="editedSubstitute.substitute_teacher_id"
                  :items="filteredSubstituteTeachers"
                  :item-title="(t: Teacher) => `${t.name} (${t.teacher_id})`"
                  item-value="teacher_id"
                  label="代課教師"
                  placeholder="輸入教師姓名搜尋"
                  variant="outlined"
                  density="comfortable"
                  hide-details
                  clearable
                  attach
                  :menu-props="{ maxHeight: 300 }"
                  class="mb-4"
                ></v-autocomplete>
                <v-checkbox
                  v-model="skipSubstituteTeacherFilter"
                  label="不做代課教師課務篩選"
                  density="comfortable"
                  hide-details
                ></v-checkbox>
              </v-col>
              <v-col cols="12" sm="6">
                <v-text-field
                  v-model="editedSubstitute.class_name"
                  label="班級"
                  placeholder="例如：6年3班"
                  variant="outlined"
                  density="comfortable"
                  hide-details
                  class="mb-4"
                ></v-text-field>
              </v-col>
              <v-col cols="12" sm="6">
                <v-text-field
                  v-model="editedSubstitute.subject"
                  label="科目"
                  placeholder="例如：數學"
                  variant="outlined"
                  density="comfortable"
                  hide-details
                  class="mb-4"
                ></v-text-field>
              </v-col>
              <v-col cols="12" sm="6">
                <v-select
                  v-model="editedSubstitute.funding_id"
                  :items="fundingSources"
                  item-title="funding_source"
                  item-value="funding_id"
                  label="經費來源"
                  variant="outlined"
                  density="comfortable"
                  hide-details
                  class="mb-4"
                  clearable
                ></v-select>
              </v-col>
              <v-col cols="12">
                <v-textarea
                  v-model="editedSubstitute.remarks"
                  label="備註"
                  variant="outlined"
                  rows="3"
                  hide-details
                ></v-textarea>
              </v-col>
            </template>
          </v-row>
        </v-card-text>
        <v-card-actions class="pt-4">
          <v-spacer></v-spacer>
          <v-btn
            color="grey-darken-1"
            variant="text"
            rounded="lg"
            @click="assignmentDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="primary"
            variant="elevated"
            rounded="lg"
            class="px-6"
            @click="
              quickAddMode && editedSubstitute.original_teacher_id
                ? quickAddSchedule(
                    editedSubstitute.original_teacher_id,
                    editedSubstitute.substitute_date,
                  )
                : saveSubstitute()
            "
            >{{ quickAddMode ? "快速新增" : "儲存" }}</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 鐘點派代刪除確認視窗 -->
    <v-dialog v-model="assignmentDeleteDialog" max-width="400px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h5 font-weight-bold text-error"
          >確認刪除？</v-card-title
        >
        <v-card-text class="py-4">
          確定要刪除此筆派代記錄嗎？此動作將無法復原。
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            color="grey-darken-1"
            variant="text"
            rounded="lg"
            @click="assignmentDeleteDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="error"
            variant="elevated"
            rounded="lg"
            class="px-6"
            @click="deleteSubstitute"
            >確定刪除</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 日薪派代編輯視窗 -->
    <v-dialog v-model="dailyDialog" max-width="600px" persistent>
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="d-flex align-center">
          <v-icon color="primary" class="mr-2">{{
            isDailyEdit ? "mdi-pencil" : "mdi-plus"
          }}</v-icon>
          <span class="text-h5 font-weight-bold">{{
            isDailyEdit ? "編輯日薪派代" : "新增日薪派代"
          }}</span>
        </v-card-title>
        <v-card-text>
          <v-row>
            <v-col cols="12" sm="6">
              <v-menu
                v-model="dailyDialogDateMenuOpen"
                :close-on-content-click="false"
                transition="scale-transition"
                offset-y
              >
                <template v-slot:activator="{ props }">
                  <v-text-field
                    v-model="editedDailySubstitute.substitute_date"
                    label="代課日期"
                    variant="outlined"
                    density="comfortable"
                    hide-details
                    readonly
                    v-bind="props"
                    class="mb-4"
                  ></v-text-field>
                </template>
                <v-date-picker
                  v-model="editedDailySubstitute.substitute_date"
                  @update:model-value="dailyDialogDateMenuOpen = false"
                ></v-date-picker>
              </v-menu>
            </v-col>
            <v-col cols="12" sm="6">
              <v-select
                v-model="editedDailySubstitute.funding_id"
                :items="fundingSources"
                item-title="funding_source"
                item-value="funding_id"
                label="經費來源"
                variant="outlined"
                density="comfortable"
                hide-details
                clearable
                class="mb-4"
              ></v-select>
            </v-col>
            <v-col cols="12" sm="6">
              <v-autocomplete
                v-model="editedDailySubstitute.original_teacher_id"
                :items="teachers"
                :item-title="(t: Teacher) => `${t.name} (${t.teacher_id})`"
                item-value="teacher_id"
                label="原教師"
                placeholder="輸入教師姓名搜尋"
                variant="outlined"
                density="comfortable"
                hide-details
                clearable
                attach
                :menu-props="{ maxHeight: 300 }"
                class="mb-4"
              ></v-autocomplete>
            </v-col>
            <v-col cols="12" sm="6">
              <v-autocomplete
                v-model="editedDailySubstitute.substitute_teacher_id"
                :items="filteredDailySubstituteTeachers"
                :item-title="(t: Teacher) => `${t.name} (${t.teacher_id})`"
                item-value="teacher_id"
                label="代課教師"
                placeholder="輸入教師姓名搜尋"
                variant="outlined"
                density="comfortable"
                hide-details
                clearable
                attach
                :menu-props="{ maxHeight: 300 }"
                class="mb-4"
              ></v-autocomplete>
              <v-checkbox
                v-model="skipDailySubstituteTeacherFilter"
                label="不做代課教師課務篩選"
                density="comfortable"
                hide-details
                class="mt-2"
              ></v-checkbox>
            </v-col>
            <v-col cols="12">
              <v-textarea
                v-model="editedDailySubstitute.remarks"
                label="備註"
                variant="outlined"
                rows="3"
                hide-details
              ></v-textarea>
            </v-col>
          </v-row>
        </v-card-text>
        <v-card-actions class="pt-4">
          <v-spacer></v-spacer>
          <v-btn
            color="grey-darken-1"
            variant="text"
            rounded="lg"
            @click="dailyDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="primary"
            variant="elevated"
            rounded="lg"
            class="px-6"
            @click="saveDailySubstitute"
            >儲存</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 日薪派代刪除確認視窗 -->
    <v-dialog v-model="dailyDeleteDialog" max-width="400px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h5 font-weight-bold text-error"
          >確認刪除？</v-card-title
        >
        <v-card-text class="py-4">
          確定要刪除此筆日薪派代記錄嗎？此動作將無法復原。
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            color="grey-darken-1"
            variant="text"
            rounded="lg"
            @click="dailyDeleteDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="error"
            variant="elevated"
            rounded="lg"
            class="px-6"
            @click="deleteDailySubstitute"
            >確定刪除</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 日薪派代警告視窗 -->
    <v-dialog v-model="dailyWarningDialog" max-width="420px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h5 font-weight-bold text-warning">
          <v-icon start>mdi-alert</v-icon>
          無法儲存日薪派代
        </v-card-title>
        <v-card-text class="py-4">
          {{ dailyWarningMessage }}
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            color="primary"
            variant="tonal"
            rounded="lg"
            @click="dailyWarningDialog = false"
            >知道了</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 派代警告視窗 -->
    <v-dialog v-model="assignmentWarningDialog" max-width="400px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h5 font-weight-bold text-warning">
          <v-icon start>mdi-alert</v-icon>
          無法新增派代
        </v-card-title>
        <v-card-text class="py-4">
          {{ assignmentWarningMessage }}
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            color="primary"
            variant="tonal"
            rounded="lg"
            @click="assignmentWarningDialog = false"
            >知道了</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 匯出完成通知視窗 -->
    <v-dialog v-model="exportSuccessDialog" max-width="560px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h5 font-weight-bold text-success">
          <v-icon start color="success">mdi-check-circle</v-icon>
          {{ exportSuccessTitle }}
        </v-card-title>
        <v-card-text class="py-4">
          {{ exportSuccessMessage }}<br />
          輸出路徑：{{ exportSuccessPath }}
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            color="primary"
            variant="tonal"
            rounded="lg"
            @click="exportSuccessDialog = false"
            >知道了</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <v-dialog v-model="dailyReportMonthDialog" max-width="460px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h6 font-weight-bold">
          選擇要列印的月份
        </v-card-title>
        <v-card-text class="pt-3">
          <v-text-field
            v-model="dailyReportMonth"
            type="month"
            label="報表月份"
            variant="outlined"
            density="comfortable"
            hide-details
          />
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            variant="text"
            :disabled="dailyReportLoading"
            @click="dailyReportMonthDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="primary"
            variant="tonal"
            :loading="dailyReportLoading"
            @click="printDailyDetailReport"
            >列印</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <v-dialog v-model="hourlyFeeMonthDialog" max-width="460px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h6 font-weight-bold">
          選擇要列印鐘點代課費明細的月份
        </v-card-title>
        <v-card-text class="pt-3">
          <v-text-field
            v-model="hourlyFeeMonth"
            type="month"
            label="報表月份"
            variant="outlined"
            density="comfortable"
            hide-details
          />
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            variant="text"
            :disabled="hourlyFeeLoading"
            @click="hourlyFeeMonthDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="primary"
            variant="tonal"
            :loading="hourlyFeeLoading"
            @click="printHourlySubstituteFeeReport"
            >列印</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <v-dialog v-model="exportErrorDialog" max-width="560px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h5 font-weight-bold text-error">
          <v-icon start color="error">mdi-alert-circle</v-icon>
          匯出失敗
        </v-card-title>
        <v-card-text class="py-4">
          {{ exportErrorMessage }}
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            color="primary"
            variant="tonal"
            rounded="lg"
            @click="exportErrorDialog = false"
            >知道了</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>
  </v-container>
</template>

<style scoped>
.gap-2 {
  gap: 8px;
}
</style>
