<script setup lang="ts">
import { computed, ref, onMounted, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";

interface SalaryGrade {
  salary_grade_id?: number;
  salary_grade: string;
  salary_grade_describe?: string;
  daily_salary: number;
  remarks?: string;
}

interface OvertimeTeacher {
  teacher_id: string;
  name: string;
}

interface FundingSource {
  funding_id?: number;
  funding_source: string;
  approved_amount: number;
  remarks?: string;
}

interface OvertimeSetting {
  overtime_id?: number;
  teacher_id: string;
  day_of_week: number;
  section: number;
  funding_id?: number;
  remarks?: string;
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

interface TeacherManagementItem {
  teacher_id: string;
  name: string;
  job_title?: string | null;
  employment_status: number;
  salary_grade_id?: number | null;
}

interface TeacherSalaryGradeUpdate {
  teacher_id: string;
  salary_grade_id?: number | null;
}

const tab = ref("teacher");

const subTabs = [
  { title: "教師管理", value: "teacher", icon: "mdi-account-details" },
  { title: "超鐘點設定", value: "overtime", icon: "mdi-timer-plus-outline" },
  { title: "薪級表", value: "salary-grade", icon: "mdi-currency-usd" },
];

const teacherSearch = ref<string | null>("");
const teacherLoading = ref(false);
const teacherDialog = ref(false);
const teachers = ref<TeacherManagementItem[]>([]);
const editedTeacher = ref<TeacherManagementItem | null>(null);
const editedTeacherSalaryGrade = ref<number | null>(null);

// 薪級表相關資料
const salaryGrades = ref<SalaryGrade[]>([]);
const salaryGradeLoading = ref(false);
const salaryGradeDialog = ref(false);
const salaryGradeDeleteDialog = ref(false);
const isSalaryGradeEdit = ref(false);
const editedSalaryGrade = ref<SalaryGrade>({
  salary_grade: "",
  salary_grade_describe: "",
  daily_salary: 0,
  remarks: "",
});

// 超鐘點設定相關資料
const overtimeTeachers = ref<OvertimeTeacher[]>([]);
const fundingSources = ref<FundingSource[]>([]);
const selectedTeacherId = ref<string | null>(null);
const overtimeSettings = ref<OvertimeSettingDetail[]>([]);
const overtimeLoading = ref(false);
const overtimeDialog = ref(false);
const overtimeDeleteDialog = ref(false);
const overtimeWarningDialog = ref(false);
const isOvertimeEdit = ref(false);
const editedOvertime = ref<OvertimeSetting>({
  teacher_id: "",
  day_of_week: 1,
  section: 1,
  funding_id: undefined,
  remarks: "",
});

const daysOfWeek = [
  { title: "星期一", value: 1 },
  { title: "星期二", value: 2 },
  { title: "星期三", value: 3 },
  { title: "星期四", value: 4 },
  { title: "星期五", value: 5 },
  { title: "星期六", value: 6 },
  { title: "星期日", value: 7 },
];

// 超鐘點薪支列印相關狀態
const overtimePayDateRangeDialog = ref(false);
const overtimePayStartDate = ref("");
const overtimePayEndDate = ref("");
const overtimeReportLoading = ref(false);
const overtimePayStartMenuOpen = ref(false);
const overtimePayEndMenuOpen = ref(false);
const exportSuccessDialog = ref(false);
const exportSuccessPath = ref("");
const exportSuccessMessage = ref("");
const exportSuccessTitle = ref("匯出完成");
const exportErrorDialog = ref(false);
const exportErrorMessage = ref("");

const sections = Array.from({ length: 10 }, (_, i) => ({
  title: `第 ${i + 1} 節`,
  value: i + 1,
}));

const filteredTeachers = computed(() => {
  const keyword = (teacherSearch.value ?? "").trim().toLowerCase();
  if (!keyword) return teachers.value;

  return teachers.value.filter((teacher) => {
    const statusText = teacher.employment_status === 0 ? "在職" : "離職";
    const salaryGradeName = getSalaryGradeName(teacher.salary_grade_id);
    return [
      teacher.teacher_id,
      teacher.name,
      teacher.job_title ?? "",
      salaryGradeName,
      statusText,
    ].some((value) => value.toLowerCase().includes(keyword));
  });
});

async function loadTeachers() {
  teacherLoading.value = true;
  try {
    teachers.value = await invoke("get_teacher_management_list");
  } catch (err) {
    console.error("讀取教師清單失敗:", err);
  } finally {
    teacherLoading.value = false;
  }
}

function openEditTeacher(item: TeacherManagementItem) {
  editedTeacher.value = { ...item };
  editedTeacherSalaryGrade.value = item.salary_grade_id ?? null;
  teacherDialog.value = true;
}

async function saveTeacherSalaryGrade() {
  if (!editedTeacher.value) return;

  const payload: TeacherSalaryGradeUpdate = {
    teacher_id: editedTeacher.value.teacher_id,
    salary_grade_id: editedTeacherSalaryGrade.value,
  };

  try {
    await invoke("update_teacher_salary_grade", { teacher: payload });
    teacherDialog.value = false;
    await loadTeachers();
  } catch (err) {
    console.error("更新教師薪級失敗:", err);
  }
}

function getEmploymentStatusText(status: number) {
  return status === 0 ? "在職" : "離職";
}

function getSalaryGradeName(id?: number | null): string {
  if (id == null) return "";
  const found = salaryGrades.value.find((sg) => sg.salary_grade_id === id);
  return found ? found.salary_grade : "";
}

function formatSalaryGradeDisplay(item: SalaryGrade): string {
  const describe = item.salary_grade_describe
    ? ` - ${item.salary_grade_describe}`
    : "";
  return `${item.salary_grade}${describe}`;
}

async function loadSalaryGrades() {
  salaryGradeLoading.value = true;
  try {
    salaryGrades.value = await invoke("get_salary_grades");
  } catch (err) {
    console.error("讀取薪級表失敗:", err);
  } finally {
    salaryGradeLoading.value = false;
  }
}

function openAddSalaryGrade() {
  isSalaryGradeEdit.value = false;
  editedSalaryGrade.value = {
    salary_grade: "",
    salary_grade_describe: "",
    daily_salary: 0,
    remarks: "",
  };
  salaryGradeDialog.value = true;
}

function openEditSalaryGrade(item: SalaryGrade) {
  isSalaryGradeEdit.value = true;
  editedSalaryGrade.value = { ...item };
  salaryGradeDialog.value = true;
}

function openDeleteSalaryGrade(item: SalaryGrade) {
  editedSalaryGrade.value = { ...item };
  salaryGradeDeleteDialog.value = true;
}

async function saveSalaryGrade() {
  try {
    if (isSalaryGradeEdit.value) {
      await invoke("update_salary_grade", {
        salaryGrade: editedSalaryGrade.value,
      });
    } else {
      await invoke("add_salary_grade", {
        salaryGrade: editedSalaryGrade.value,
      });
    }
    salaryGradeDialog.value = false;
    await loadSalaryGrades();
  } catch (err) {
    console.error("儲存薪級失敗:", err);
  }
}

// 超鐘點設定相關函式
async function loadOvertimeTeachers() {
  try {
    overtimeTeachers.value = await invoke("get_teachers_list");
  } catch (err) {
    console.error("讀取教師列表失敗:", err);
  }
}

async function loadFundingSources() {
  try {
    fundingSources.value = await invoke("get_funding_sources");
  } catch (err) {
    console.error("讀取經費來源失敗:", err);
  }
}

async function loadOvertimeSettings() {
  if (!selectedTeacherId.value) {
    overtimeSettings.value = [];
    return;
  }
  overtimeLoading.value = true;
  try {
    overtimeSettings.value = await invoke("get_overtime_settings", {
      teacherId: selectedTeacherId.value,
    });
  } catch (err) {
    console.error("讀取超鐘點設定失敗:", err);
  } finally {
    overtimeLoading.value = false;
  }
}

function openAddOvertime() {
  if (!selectedTeacherId.value) return;
  isOvertimeEdit.value = false;
  editedOvertime.value = {
    teacher_id: selectedTeacherId.value,
    day_of_week: 1,
    section: 1,
    funding_id: undefined,
    remarks: "",
  };
  overtimeDialog.value = true;
}

function openEditOvertime(item: OvertimeSettingDetail) {
  isOvertimeEdit.value = true;
  editedOvertime.value = {
    overtime_id: item.overtime_id,
    teacher_id: item.teacher_id,
    day_of_week: item.day_of_week,
    section: item.section,
    funding_id: item.funding_id,
    remarks: item.remarks,
  };
  overtimeDialog.value = true;
}

function openDeleteOvertime(item: OvertimeSettingDetail) {
  editedOvertime.value = {
    overtime_id: item.overtime_id,
    teacher_id: item.teacher_id,
    day_of_week: item.day_of_week,
    section: item.section,
    funding_id: item.funding_id,
    remarks: item.remarks,
  };
  overtimeDeleteDialog.value = true;
}

async function saveOvertime() {
  // 檢查重複
  const isDuplicate = overtimeSettings.value.some(
    (s) =>
      s.day_of_week === editedOvertime.value.day_of_week &&
      s.section === editedOvertime.value.section &&
      s.overtime_id !== editedOvertime.value.overtime_id,
  );

  if (isDuplicate) {
    overtimeWarningDialog.value = true;
    return;
  }

  try {
    if (isOvertimeEdit.value) {
      await invoke("update_overtime_setting", {
        overtimeSetting: editedOvertime.value,
      });
    } else {
      await invoke("add_overtime_setting", {
        overtimeSetting: editedOvertime.value,
      });
    }
    overtimeDialog.value = false;
    await loadOvertimeSettings();
  } catch (err) {
    console.error("儲存超鐘點設定失敗:", err);
  }
}

async function confirmDeleteOvertime() {
  const id = editedOvertime.value.overtime_id;
  try {
    await invoke("delete_overtime_setting", { overtimeId: id });
    overtimeDeleteDialog.value = false;
    await loadOvertimeSettings();
  } catch (err) {
    console.error("刪除超鐘點設定失敗:", err);
  }
}

async function confirmDeleteSalaryGrade() {
  try {
    await invoke("delete_salary_grade", {
      salaryGradeId: editedSalaryGrade.value.salary_grade_id,
    });
    salaryGradeDeleteDialog.value = false;
    await loadSalaryGrades();
  } catch (err) {
    console.error("刪除薪級失敗:", err);
  }
}

function openOvertimePayDateRangeDialog() {
  const now = new Date();
  const year = now.getFullYear();
  const month = String(now.getMonth() + 1).padStart(2, "0");
  const firstDay = `${year}-${month}-01`;
  const lastDayDate = new Date(year, now.getMonth() + 1, 0);
  const lastDay = `${year}-${month}-${String(lastDayDate.getDate()).padStart(2, "0")}`;
  overtimePayStartDate.value = firstDay;
  overtimePayEndDate.value = lastDay;
  overtimePayDateRangeDialog.value = true;
}

function toIsoDateString(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

function normalizePickerDate(value: string | Date | null): string {
  if (value == null) return "";
  if (typeof value === "string") {
    if (/^\d{4}-\d{2}-\d{2}$/.test(value)) return value;
    const parsed = new Date(value);
    return Number.isNaN(parsed.getTime()) ? "" : toIsoDateString(parsed);
  }
  return toIsoDateString(value);
}

function onOvertimePayStartDateChange(value: string | Date | null) {
  const normalized = normalizePickerDate(value);
  if (normalized) overtimePayStartDate.value = normalized;
  overtimePayStartMenuOpen.value = false;
}

function onOvertimePayEndDateChange(value: string | Date | null) {
  const normalized = normalizePickerDate(value);
  if (normalized) overtimePayEndDate.value = normalized;
  overtimePayEndMenuOpen.value = false;
}

async function printOvertimePayReport() {
  if (!overtimePayStartDate.value || !overtimePayEndDate.value) {
    exportErrorMessage.value = "請設定起始日期與結束日期";
    exportErrorDialog.value = true;
    return;
  }
  if (overtimePayStartDate.value > overtimePayEndDate.value) {
    exportErrorMessage.value = "起始日期不得晚於結束日期";
    exportErrorDialog.value = true;
    return;
  }

  overtimeReportLoading.value = true;
  try {
    const outputPath = await invoke<string>("export_overtime_pay_report", {
      startDate: overtimePayStartDate.value,
      endDate: overtimePayEndDate.value,
    });

    exportSuccessTitle.value = "匯出完成";
    exportSuccessMessage.value = "超鐘點薪資清冊已成功輸出。";
    exportSuccessPath.value = outputPath;
    exportSuccessDialog.value = true;
    overtimePayDateRangeDialog.value = false;
  } catch (err) {
    console.error("列印超鐘點薪支失敗：", err);
    exportErrorMessage.value = `列印失敗：${String(err)}`;
    exportErrorDialog.value = true;
  } finally {
    overtimeReportLoading.value = false;
  }
}

watch(tab, (newTab) => {
  if (newTab === "teacher") {
    loadTeachers();
  }

  if (newTab === "overtime") {
    loadOvertimeTeachers();
    loadFundingSources();
  }

  if (newTab === "salary-grade") {
    loadSalaryGrades();
  }
});

onMounted(() => {
  loadTeachers();
  loadSalaryGrades();
  loadOvertimeTeachers();
  loadFundingSources();
});
</script>

<template>
  <v-container class="mt-4" fluid>
    <v-card variant="flat" border rounded="xl">
      <v-toolbar color="primary" flat>
        <v-toolbar-title class="font-weight-bold ml-4"
          >教師管理</v-toolbar-title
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
          <!-- 教師管理 -->
          <v-tabs-window-item value="teacher">
            <v-container class="pa-8">
              <div class="d-flex align-center mb-6">
                <h2 class="text-h4">教師管理</h2>
                <v-spacer></v-spacer>
                <v-btn
                  color="secondary"
                  prepend-icon="mdi-clock-plus-outline"
                  variant="tonal"
                  class="mr-4"
                  @click="openOvertimePayDateRangeDialog"
                  >列印超鐘點薪支</v-btn
                >
                <div style="max-width: 320px; width: 100%">
                  <v-text-field
                    v-model="teacherSearch"
                    prepend-inner-icon="mdi-magnify"
                    label="快速篩選"
                    placeholder="輸入帳號、姓名、職稱、在職狀況或薪級"
                    variant="outlined"
                    density="comfortable"
                    hide-details
                    clearable
                  ></v-text-field>
                </div>
              </div>

              <v-card border flat rounded="lg">
                <v-data-table
                  :headers="[
                    { title: '帳號', key: 'teacher_id' },
                    { title: '姓名', key: 'name' },
                    { title: '職稱', key: 'job_title' },
                    { title: '在職狀況', key: 'employment_status' },
                    { title: '薪級', key: 'salary_grade_id' },
                    {
                      title: '操作',
                      key: 'actions',
                      sortable: false,
                      align: 'end',
                    },
                  ]"
                  :items="filteredTeachers"
                  :loading="teacherLoading"
                  item-value="teacher_id"
                  hover
                >
                  <template v-slot:item.job_title="{ value }">
                    {{ value || "-" }}
                  </template>
                  <template v-slot:item.employment_status="{ value }">
                    <v-chip
                      :color="value === 0 ? 'success' : 'grey-darken-1'"
                      size="small"
                      variant="tonal"
                    >
                      {{ getEmploymentStatusText(value) }}
                    </v-chip>
                  </template>
                  <template v-slot:item.salary_grade_id="{ value }">
                    {{ getSalaryGradeName(value) || "未設定" }}
                  </template>
                  <template v-slot:item.actions="{ item }">
                    <div class="d-flex justify-end">
                      <v-btn
                        icon="mdi-pencil"
                        size="small"
                        variant="text"
                        color="info"
                        @click="openEditTeacher(item)"
                      ></v-btn>
                    </div>
                  </template>
                  <template v-slot:no-data>
                    <div class="pa-8 text-center text-grey-darken-1">
                      查無符合條件的教師資料。
                    </div>
                  </template>
                </v-data-table>
              </v-card>
            </v-container>
          </v-tabs-window-item>

          <!-- 超鐘點設定 -->
          <v-tabs-window-item value="overtime">
            <v-container class="pa-8">
              <div class="d-flex align-center mb-6">
                <h2 class="text-h4">超鐘點設定</h2>
              </div>

              <v-row class="mb-4" align="center">
                <v-col cols="12" sm="6" md="4">
                  <v-autocomplete
                    v-model="selectedTeacherId"
                    :items="overtimeTeachers"
                    :item-title="
                      (t: OvertimeTeacher) => `${t.name} (${t.teacher_id})`
                    "
                    item-value="teacher_id"
                    label="選擇教師"
                    placeholder="輸入姓名搜尋"
                    variant="outlined"
                    density="comfortable"
                    hide-details
                    clearable
                    attach
                    :menu-props="{ maxHeight: 300 }"
                    @update:model-value="loadOvertimeSettings"
                  ></v-autocomplete>
                </v-col>
                <v-col cols="auto">
                  <v-btn
                    color="primary"
                    prepend-icon="mdi-plus"
                    variant="elevated"
                    :disabled="!selectedTeacherId"
                    @click="openAddOvertime"
                    >新增</v-btn
                  >
                </v-col>
              </v-row>

              <v-card border flat rounded="lg">
                <v-data-table
                  :headers="[
                    { title: '星期', key: 'day_of_week' },
                    { title: '節次', key: 'section' },
                    { title: '經費來源', key: 'funding_source' },
                    { title: '備註', key: 'remarks' },
                    {
                      title: '操作',
                      key: 'actions',
                      sortable: false,
                      align: 'end',
                    },
                  ]"
                  :items="overtimeSettings"
                  :loading="overtimeLoading"
                  item-value="overtime_id"
                  hover
                >
                  <template v-slot:item.day_of_week="{ value }">
                    {{
                      daysOfWeek.find((d) => d.value === value)?.title || value
                    }}
                  </template>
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
                        @click="openEditOvertime(item)"
                      ></v-btn>
                      <v-btn
                        icon="mdi-delete"
                        size="small"
                        variant="text"
                        color="error"
                        @click="openDeleteOvertime(item)"
                      ></v-btn>
                    </div>
                  </template>
                  <template v-slot:no-data>
                    <div class="pa-8 text-center text-grey-darken-1">
                      {{
                        selectedTeacherId
                          ? "該教師尚無超鐘點設定。"
                          : "請先選擇教師。"
                      }}
                    </div>
                  </template>
                </v-data-table>
              </v-card>
            </v-container>
          </v-tabs-window-item>

          <!-- 薪級表 -->
          <v-tabs-window-item value="salary-grade">
            <v-container class="pa-8">
              <div class="d-flex align-center mb-6">
                <h2 class="text-h4">薪級表設定</h2>
                <v-spacer></v-spacer>
                <v-btn
                  color="primary"
                  prepend-icon="mdi-plus"
                  variant="elevated"
                  @click="openAddSalaryGrade"
                  >新增薪級</v-btn
                >
              </div>

              <v-card border flat rounded="lg">
                <v-data-table
                  :headers="[
                    { title: '薪級', key: 'salary_grade' },
                    { title: '薪級描述', key: 'salary_grade_describe' },
                    { title: '日薪', key: 'daily_salary', align: 'end' },
                    { title: '備註', key: 'remarks' },
                    {
                      title: '操作',
                      key: 'actions',
                      sortable: false,
                      align: 'end',
                    },
                  ]"
                  :items="salaryGrades"
                  :loading="salaryGradeLoading"
                  item-value="salary_grade_id"
                  hover
                >
                  <template v-slot:item.daily_salary="{ value }">
                    $ {{ value.toLocaleString() }}
                  </template>
                  <template v-slot:item.actions="{ item }">
                    <div class="d-flex justify-end gap-1">
                      <v-btn
                        icon="mdi-pencil"
                        size="small"
                        variant="text"
                        color="info"
                        @click="openEditSalaryGrade(item)"
                      ></v-btn>
                      <v-btn
                        icon="mdi-delete"
                        size="small"
                        variant="text"
                        color="error"
                        @click="openDeleteSalaryGrade(item)"
                      ></v-btn>
                    </div>
                  </template>
                  <template v-slot:no-data>
                    <div class="pa-8 text-center text-grey-darken-1">
                      目前的資料庫中尚無薪級資料。
                    </div>
                  </template>
                </v-data-table>
              </v-card>
            </v-container>
          </v-tabs-window-item>
        </v-tabs-window>
      </v-card-text>
    </v-card>

    <!-- 教師薪級編輯視窗 -->
    <v-dialog v-model="teacherDialog" max-width="560px" persistent>
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="d-flex align-center">
          <v-icon color="primary" class="mr-2">mdi-account-edit</v-icon>
          <span class="text-h5 font-weight-bold">教師薪級設定</span>
        </v-card-title>
        <v-card-text v-if="editedTeacher">
          <v-row>
            <v-col cols="12" sm="6">
              <v-text-field
                :model-value="editedTeacher.teacher_id"
                label="帳號"
                variant="outlined"
                density="comfortable"
                hide-details
                readonly
              ></v-text-field>
            </v-col>
            <v-col cols="12" sm="6">
              <v-text-field
                :model-value="editedTeacher.name"
                label="姓名"
                variant="outlined"
                density="comfortable"
                hide-details
                readonly
              ></v-text-field>
            </v-col>
            <v-col cols="12" sm="6">
              <v-text-field
                :model-value="editedTeacher.job_title || '-'"
                label="職稱"
                variant="outlined"
                density="comfortable"
                hide-details
                readonly
              ></v-text-field>
            </v-col>
            <v-col cols="12" sm="6">
              <v-text-field
                :model-value="
                  getEmploymentStatusText(editedTeacher.employment_status)
                "
                label="在職狀況"
                variant="outlined"
                density="comfortable"
                hide-details
                readonly
              ></v-text-field>
            </v-col>
            <v-col cols="12">
              <v-select
                v-model="editedTeacherSalaryGrade"
                :items="salaryGrades"
                :item-title="formatSalaryGradeDisplay"
                item-value="salary_grade_id"
                label="薪級"
                placeholder="請選擇薪級"
                variant="outlined"
                density="comfortable"
                hide-details
                clearable
              ></v-select>
            </v-col>
          </v-row>
        </v-card-text>
        <v-card-actions class="pt-4">
          <v-spacer></v-spacer>
          <v-btn
            color="grey-darken-1"
            variant="text"
            rounded="lg"
            @click="teacherDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="primary"
            variant="elevated"
            rounded="lg"
            class="px-6"
            @click="saveTeacherSalaryGrade"
            >儲存</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 薪級表編輯視窗 -->
    <v-dialog v-model="salaryGradeDialog" max-width="500px" persistent>
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="d-flex align-center">
          <v-icon color="primary" class="mr-2">{{
            isSalaryGradeEdit ? "mdi-pencil" : "mdi-plus"
          }}</v-icon>
          <span class="text-h5 font-weight-bold">{{
            isSalaryGradeEdit ? "編輯薪級" : "新增薪級"
          }}</span>
        </v-card-title>
        <v-card-text>
          <v-row>
            <v-col cols="12">
              <v-text-field
                v-model="editedSalaryGrade.salary_grade"
                label="薪級"
                placeholder="例如：190"
                variant="outlined"
                density="comfortable"
                hide-details
                class="mb-4"
              ></v-text-field>
            </v-col>
            <v-col cols="12">
              <v-text-field
                v-model="editedSalaryGrade.salary_grade_describe"
                label="薪級描述"
                placeholder="例如：專任教師"
                variant="outlined"
                density="comfortable"
                hide-details
                class="mb-4"
              ></v-text-field>
            </v-col>
            <v-col cols="12">
              <v-text-field
                v-model.number="editedSalaryGrade.daily_salary"
                label="日薪"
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
                v-model="editedSalaryGrade.remarks"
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
            @click="salaryGradeDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="primary"
            variant="elevated"
            rounded="lg"
            class="px-6"
            @click="saveSalaryGrade"
            >儲存</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 薪級表刪除確認視窗 -->
    <v-dialog v-model="salaryGradeDeleteDialog" max-width="400px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h5 font-weight-bold text-error"
          >確認刪除？</v-card-title
        >
        <v-card-text class="py-4">
          確定要刪除薪級「<span class="font-weight-bold">{{
            editedSalaryGrade.salary_grade
          }}</span
          >」嗎？此動作將無法復原。
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            color="grey-darken-1"
            variant="text"
            rounded="lg"
            @click="salaryGradeDeleteDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="error"
            variant="elevated"
            rounded="lg"
            class="px-6"
            @click="confirmDeleteSalaryGrade"
            >確定刪除</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 超鐘點編輯視窗 -->
    <v-dialog v-model="overtimeDialog" max-width="500px" persistent>
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="d-flex align-center">
          <v-icon color="primary" class="mr-2">{{
            isOvertimeEdit ? "mdi-pencil" : "mdi-plus"
          }}</v-icon>
          <span class="text-h5 font-weight-bold">{{
            isOvertimeEdit ? "編輯超鐘點" : "新增超鐘點"
          }}</span>
        </v-card-title>
        <v-card-text>
          <v-row>
            <v-col cols="12" sm="6">
              <v-select
                v-model="editedOvertime.day_of_week"
                :items="daysOfWeek"
                label="星期"
                variant="outlined"
                density="comfortable"
                hide-details
                class="mb-4"
              ></v-select>
            </v-col>
            <v-col cols="12" sm="6">
              <v-select
                v-model="editedOvertime.section"
                :items="sections"
                label="節次"
                variant="outlined"
                density="comfortable"
                hide-details
                class="mb-4"
              ></v-select>
            </v-col>
            <v-col cols="12">
              <v-select
                v-model="editedOvertime.funding_id"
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
                v-model="editedOvertime.remarks"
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
            @click="overtimeDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="primary"
            variant="elevated"
            rounded="lg"
            class="px-6"
            @click="saveOvertime"
            >儲存</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 超鐘點刪除確認視窗 -->
    <v-dialog v-model="overtimeDeleteDialog" max-width="400px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h5 font-weight-bold text-error"
          >確認刪除？</v-card-title
        >
        <v-card-text class="py-4">
          確定要刪除此筆超鐘點設定嗎？此動作將無法復原。
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            color="grey-darken-1"
            variant="text"
            rounded="lg"
            @click="overtimeDeleteDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="error"
            variant="elevated"
            rounded="lg"
            class="px-6"
            @click="confirmDeleteOvertime"
            >確定刪除</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 重複設定警告視窗 -->
    <v-dialog v-model="overtimeWarningDialog" max-width="400px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h5 font-weight-bold text-warning">
          <v-icon start>mdi-alert</v-icon>
          設定重複
        </v-card-title>
        <v-card-text class="py-4">
          該教師在相同的星期與節次已經有超鐘點設定，請確認後再試。
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            color="primary"
            variant="tonal"
            rounded="lg"
            @click="overtimeWarningDialog = false"
            >知道了</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 超鐘點薪支日期區間選擇視窗 -->
    <v-dialog v-model="overtimePayDateRangeDialog" max-width="480px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h6 font-weight-bold">
          設定超鐘點薪支清冊列印區間
        </v-card-title>
        <v-card-text class="pt-3">
          <v-menu
            v-model="overtimePayStartMenuOpen"
            :close-on-content-click="false"
            transition="scale-transition"
            offset-y
          >
            <template v-slot:activator="{ props }">
              <v-text-field
                v-model="overtimePayStartDate"
                label="起始日期"
                variant="outlined"
                density="comfortable"
                hide-details
                readonly
                v-bind="props"
                class="mb-4"
              ></v-text-field>
            </template>
            <v-date-picker
              :model-value="overtimePayStartDate"
              @update:model-value="onOvertimePayStartDateChange"
            ></v-date-picker>
          </v-menu>
          <v-menu
            v-model="overtimePayEndMenuOpen"
            :close-on-content-click="false"
            transition="scale-transition"
            offset-y
          >
            <template v-slot:activator="{ props }">
              <v-text-field
                v-model="overtimePayEndDate"
                label="結束日期"
                variant="outlined"
                density="comfortable"
                hide-details
                readonly
                v-bind="props"
              ></v-text-field>
            </template>
            <v-date-picker
              :model-value="overtimePayEndDate"
              @update:model-value="onOvertimePayEndDateChange"
            ></v-date-picker>
          </v-menu>
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            variant="text"
            :disabled="overtimeReportLoading"
            @click="overtimePayDateRangeDialog = false"
            >取消</v-btn
          >
          <v-btn
            color="primary"
            variant="tonal"
            :loading="overtimeReportLoading"
            @click="printOvertimePayReport"
            >列印</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 匯出成功視窗 -->
    <v-dialog v-model="exportSuccessDialog" max-width="560px">
      <v-card rounded="xl" class="pa-4">
        <v-card-title class="text-h5 font-weight-bold text-success">
          <v-icon start color="success">mdi-check-circle</v-icon>
          {{ exportSuccessTitle }}
        </v-card-title>
        <v-card-text class="py-4">
          {{ exportSuccessMessage }}
          <div v-if="exportSuccessPath" class="mt-2 text-caption text-grey">
            {{ exportSuccessPath }}
          </div>
        </v-card-text>
        <v-card-actions>
          <v-spacer></v-spacer>
          <v-btn
            color="primary"
            variant="tonal"
            rounded="lg"
            @click="exportSuccessDialog = false"
            >確定</v-btn
          >
        </v-card-actions>
      </v-card>
    </v-dialog>

    <!-- 匯出失敗視窗 -->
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

<style scoped></style>
