<script setup lang="ts">
import { ref, onMounted, onUnmounted } from "vue";
import { useRoute } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

const route = useRoute();

const isUpdating = ref(false);

interface GradeClassCount {
  grade: number;
  class_count: number;
  student_count: number;
}

interface SchoolSummary {
  academic_year: number | null;
  semester: number | null;
  employed_teachers: number;
  enrolled_students: number;
  classes_per_grade: GradeClassCount[];
}

const summary = ref<SchoolSummary | null>(null);
const showSettings = ref(false);
const settingsForm = ref<any>(null);
const settings = ref({
  client_id: "",
  client_secret: "",
  report_export_dir: "",
  premium_rate: 0.0211,
  homeroom_allowance: 133,
  teaching_hourly_rate: 405,
  overtime_hourly_rate: 336,
  ui_font_scale: 1,
});
const showError = ref(false);
const errorMessage = ref("");

async function fetchSettings() {
  try {
    settings.value = await invoke("get_settings");
  } catch (error) {
    console.error("無法取得程式設定:", error);
  }
}

async function saveSettings() {
  if (settingsForm.value) {
    const { valid } = await settingsForm.value.validate();
    if (!valid) return;
  }
  try {
    await invoke("save_settings", { settings: settings.value });
    showSettings.value = false;
  } catch (error) {
    console.error("無法儲存程式設定:", error);
  }
}

async function chooseReportExportDir() {
  try {
    console.log("開始選擇資料夾...");
    const selected = await open({
      directory: true,
      multiple: false,
    });

    console.log("選擇結果:", selected);

    if (selected) {
      console.log("使用者選擇的路徑:", selected);
      settings.value.report_export_dir = selected;
    } else {
      console.log("使用者取消了選擇");
    }
  } catch (error) {
    console.error("選擇資料夾失敗:", error);
  }
}

async function fetchSummary() {
  try {
    summary.value = await invoke<SchoolSummary>("get_school_summary");
  } catch (error) {
    console.error("無法取得學校資料:", error);
  }
}

let unlistenStart: UnlistenFn;
let unlistenEnd: UnlistenFn;
let unlistenSettings: UnlistenFn;
let unlistenError: UnlistenFn;

onMounted(async () => {
  fetchSummary();

  // 如果 query 參數有 openSettings，則開啟設定視窗
  if (route.query.openSettings) {
    fetchSettings();
    showSettings.value = true;
  }

  unlistenStart = await listen("update-school-data-start", () => {
    isUpdating.value = true;
  });
  unlistenEnd = await listen("update-school-data-end", () => {
    isUpdating.value = false;
    fetchSummary();
  });
  unlistenSettings = await listen("open-settings", () => {
    fetchSettings();
    showSettings.value = true;
  });
  unlistenError = await listen(
    "update-school-data-error",
    (event: { payload: string }) => {
      isUpdating.value = false;
      errorMessage.value = event.payload;
      showError.value = true;
    },
  );
});

onUnmounted(() => {
  if (unlistenStart) unlistenStart();
  if (unlistenEnd) unlistenEnd();
  if (unlistenSettings) unlistenSettings();
  if (unlistenError) unlistenError();
});
</script>

<template>
  <v-container class="mt-10">
    <h1 class="text-center mb-8">學校資料概況</h1>

    <v-row justify="center">
      <!-- 目前學期 -->
      <v-col cols="12" sm="4">
        <v-card
          class="mx-auto"
          color="primary"
          variant="tonal"
          rounded="xl"
          elevation="2"
        >
          <v-card-item>
            <div>
              <div class="text-overline mb-1">目前學期</div>
              <div class="text-h4 mb-1">
                <template v-if="summary?.academic_year">
                  {{ summary.academic_year }} 學年 第
                  {{ summary.semester }} 學期
                </template>
                <template v-else> 無資料 </template>
              </div>
            </div>
          </v-card-item>
        </v-card>
      </v-col>

      <!-- 在學學生數 -->
      <v-col cols="12" sm="4">
        <v-card
          class="mx-auto"
          color="success"
          variant="tonal"
          rounded="xl"
          elevation="2"
        >
          <v-card-item>
            <div>
              <div class="text-overline mb-1">在學學生數</div>
              <div class="text-h4 mb-1">
                {{ summary?.enrolled_students ?? 0 }} 人
              </div>
            </div>
          </v-card-item>
        </v-card>
      </v-col>

      <!-- 在職教師數 -->
      <v-col cols="12" sm="4">
        <v-card
          class="mx-auto"
          color="info"
          variant="tonal"
          rounded="xl"
          elevation="2"
        >
          <v-card-item>
            <div>
              <div class="text-overline mb-1">在職教師數</div>
              <div class="text-h4 mb-1">
                {{ summary?.employed_teachers ?? 0 }} 人
              </div>
            </div>
          </v-card-item>
        </v-card>
      </v-col>
    </v-row>

    <!-- 各年級班級數表格 -->
    <v-row
      v-if="summary?.classes_per_grade && summary.classes_per_grade.length > 0"
      class="mt-8"
      justify="center"
    >
      <v-col cols="12" sm="10">
        <v-card class="mx-auto" variant="flat" border rounded="xl">
          <v-card-item>
            <div>
              <div class="text-overline mb-4">各年級班級數</div>
              <v-table hover>
                <thead>
                  <tr>
                    <th class="text-left font-weight-bold">年級</th>
                    <th class="text-left font-weight-bold">班級數</th>
                    <th class="text-left font-weight-bold">學生人數</th>
                  </tr>
                </thead>
                <tbody>
                  <tr
                    v-for="item in summary.classes_per_grade"
                    :key="item.grade"
                  >
                    <td>{{ item.grade }} 年級</td>
                    <td>{{ item.class_count }} 班</td>
                    <td>{{ item.student_count }} 人</td>
                  </tr>
                </tbody>
              </v-table>
            </div>
          </v-card-item>
        </v-card>
      </v-col>
    </v-row>
  </v-container>

  <!-- 更新進度的提示視窗 -->
  <v-dialog v-model="isUpdating" persistent width="auto">
    <v-card color="primary" class="pt-5 pb-5">
      <v-card-text class="text-center font-weight-bold">
        正在更新學校資料，請稍後...
        <v-progress-circular
          indeterminate
          color="white"
          class="mt-4"
          size="50"
        ></v-progress-circular>
      </v-card-text>
    </v-card>
  </v-dialog>

  <!-- 程式設定對話框 -->
  <v-dialog v-model="showSettings" width="500">
    <v-form ref="settingsForm">
      <v-card>
        <v-card-title class="pa-4 bg-primary text-white">
          程式設定
        </v-card-title>
        <v-card-text class="mt-4">
          <span class="text-body-large">臺中市雲端校務系統-資料同步金鑰</span>

          <v-text-field
            v-model="settings.client_id"
            label="Client Id"
            placeholder="請輸入 Client Id"
            variant="outlined"
          ></v-text-field>
          <v-text-field
            v-model="settings.client_secret"
            label="Client Secret"
            placeholder="請輸入 Client Secret"
            variant="outlined"
          ></v-text-field>

          <div class="mt-4">
            <span class="text-body-large">報表檔案匯出資料夾</span>
            <v-row class="mt-2">
              <v-col cols="9">
                <v-text-field
                  v-model="settings.report_export_dir"
                  label="報表檔案匯出資料夾"
                  readonly
                  variant="outlined"
                />
              </v-col>
              <v-col cols="3">
                <v-btn
                  color="primary"
                  variant="elevated"
                  @click="chooseReportExportDir"
                >
                  選擇資料夾
                </v-btn>
              </v-col>
            </v-row>
          </div>

          <div class="mt-4">
            <span class="text-body-large">補充保費費率</span>
            <v-text-field
              v-model.number="settings.premium_rate"
              label="補充保費費率"
              placeholder="請輸入費率（如 0.0211）"
              type="number"
              step="0.0001"
              min="0"
              max="1"
              variant="outlined"
              class="mt-2"
              :rules="[(v) => v >= 0 || '費率不能小於 0']"
            ></v-text-field>
          </div>

          <div class="mt-4">
            <span class="text-body-large">教師鐘點費</span>
            <v-text-field
              v-model.number="settings.teaching_hourly_rate"
              label="教師鐘點費"
              placeholder="請輸入金額（如 405）"
              type="number"
              step="1"
              min="0"
              variant="outlined"
              class="mt-2"
              :rules="[
                (v) => v >= 0 || '金額不能小於 0',
                (v) => Number.isInteger(v) || '請輸入整數',
              ]"
            ></v-text-field>
          </div>

          <div class="mt-4">
            <span class="text-body-large">超鐘點費</span>
            <v-text-field
              v-model.number="settings.overtime_hourly_rate"
              label="超鐘點費"
              placeholder="請輸入金額（如 336）"
              type="number"
              step="1"
              min="0"
              variant="outlined"
              class="mt-2"
              :rules="[
                (v) => v >= 0 || '金額不能小於 0',
                (v) => Number.isInteger(v) || '請輸入整數',
              ]"
            ></v-text-field>
          </div>

          <div class="mt-4">
            <span class="text-body-large">每日導師費</span>
            <v-text-field
              v-model.number="settings.homeroom_allowance"
              label="每日導師費"
              placeholder="請輸入金額（如 133）"
              type="number"
              step="1"
              min="0"
              variant="outlined"
              class="mt-2"
              :rules="[
                (v) => v >= 0 || '金額不能小於 0',
                (v) => Number.isInteger(v) || '請輸入整數',
              ]"
            ></v-text-field>
          </div>
        </v-card-text>
        <v-divider></v-divider>
        <v-card-actions class="pa-4">
          <v-spacer></v-spacer>
          <v-btn
            color="grey-darken-1"
            variant="text"
            @click="showSettings = false"
          >
            取消
          </v-btn>
          <v-btn color="primary" variant="elevated" @click="saveSettings">
            儲存
          </v-btn>
        </v-card-actions>
      </v-card>
    </v-form>
  </v-dialog>

  <!-- 錯誤提示對話框 -->
  <v-dialog v-model="showError" width="400">
    <v-card>
      <v-card-title class="bg-error text-white pa-4"> 更新失敗 </v-card-title>
      <v-card-text class="pa-6">
        {{ errorMessage }}
      </v-card-text>
      <v-card-actions class="pa-2">
        <v-spacer></v-spacer>
        <v-btn color="primary" variant="elevated" @click="showError = false">
          確定
        </v-btn>
      </v-card-actions>
    </v-card>
  </v-dialog>
</template>
