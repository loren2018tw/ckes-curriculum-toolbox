<script setup lang="ts">
import { ref, onMounted, watch } from "vue";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { confirm, message, open } from "@tauri-apps/plugin-dialog";
import router from "./router";

const drawer = ref(true);
const fontScale = ref(1);
let fontScaleSaveTimer: ReturnType<typeof setTimeout> | null = null;
const showAbout = ref(false);
const appVersion = ref("");

const menuItems = [
  { title: "儀表板", icon: "mdi-home", to: "/" },
  { title: "教師管理", icon: "mdi-account-group", to: "/teacher" },
  { title: "派代管理", icon: "mdi-account-switch", to: "/assignment" },
  { title: "使用說明", icon: "mdi-book-open-page-variant", to: "/guide" },
];

function applyFontScale(scale: number) {
  document.documentElement.style.setProperty(
    "--app-font-scale",
    scale.toString(),
  );
}

async function backupDatabaseFromMenu() {
  try {
    const folder = await open({
      directory: true,
      multiple: false,
      title: "選擇資料庫備份位置",
    });

    if (!folder || Array.isArray(folder)) return;

    const outputPath = await invoke<string>("backup_database", {
      folderPath: folder,
    });

    const backupFileName =
      outputPath.split(/[\\/]/).filter(Boolean).pop() ?? outputPath;
    const backupFolder =
      outputPath.split(/[\\/]/).slice(0, -1).join("/") || folder;

    await message(
      `資料庫備份完成。\n備份位置：${backupFolder}\n備份檔名：${backupFileName}`,
      {
        title: "備份完成",
        kind: "info",
      },
    );
  } catch (error) {
    console.error("資料庫備份失敗:", error);
    await message(`資料庫備份失敗：${String(error)}`, {
      title: "備份失敗",
      kind: "error",
    });
  }
}

async function restoreDatabaseFromMenu() {
  try {
    const confirmed = await confirm(
      "還原資料庫會覆蓋目前資料庫內容，且此動作無法復原。是否繼續？",
      {
        title: "還原資料庫警告",
        kind: "warning",
      },
    );

    if (!confirmed) return;

    const backupFile = await open({
      directory: false,
      multiple: false,
      title: "選擇資料庫備份檔",
      filters: [
        {
          name: "資料庫備份封存",
          extensions: ["zip"],
        },
      ],
    });

    if (!backupFile || Array.isArray(backupFile)) return;

    await invoke("restore_database", {
      backupFilePath: backupFile,
    });

    await message(`資料庫還原完成。\n來源檔案：${backupFile}`, {
      title: "還原完成",
      kind: "info",
    });

    window.location.reload();
  } catch (error) {
    console.error("資料庫還原失敗:", error);
    await message(`資料庫還原失敗：${String(error)}`, {
      title: "還原失敗",
      kind: "error",
    });
  }
}

onMounted(async () => {
  try {
    const settings = await invoke<{ ui_font_scale?: number }>("get_settings");
    if (typeof settings.ui_font_scale === "number") {
      fontScale.value = settings.ui_font_scale;
      applyFontScale(fontScale.value);
    }
  } catch (error) {
    console.error("無法讀取字級設定:", error);
    applyFontScale(1);
  }

  // 監聽來自 Tauri 選單的開啟設定事件
  await listen("open-settings", () => {
    // 路由到首頁，並帶上 query 參數來觸發設定視窗
    router.push({ path: "/", query: { openSettings: Date.now().toString() } });
  });

  // 讀取版本號
  appVersion.value = await getVersion();

  // 監聽關於對話框事件
  await listen("open-about", () => {
    showAbout.value = true;
  });

  // 監聽原生選單的資料庫備份/還原
  await listen("open-db-backup", async () => {
    await backupDatabaseFromMenu();
  });

  await listen("open-db-restore", async () => {
    await restoreDatabaseFromMenu();
  });
});

watch(fontScale, (value) => {
  applyFontScale(value);

  if (fontScaleSaveTimer) {
    clearTimeout(fontScaleSaveTimer);
  }

  fontScaleSaveTimer = setTimeout(async () => {
    try {
      await invoke("set_ui_font_scale", { scale: value });
    } catch (error) {
      console.error("無法儲存字級設定:", error);
    }
  }, 180);
});
</script>

<template>
  <v-app>
    <v-navigation-drawer v-model="drawer" permanent border="0" elevation="1">
      <v-list class="pa-4">
        <v-list-item
          prepend-icon="mdi-toolbox"
          title="功能選單"
          class="mb-4 font-weight-black text-h6 primary--text"
        ></v-list-item>

        <v-divider class="mb-4"></v-divider>

        <v-list-item
          v-for="item in menuItems"
          :key="item.title"
          :to="item.to"
          :prepend-icon="item.icon"
          :title="item.title"
          link
          rounded="lg"
          class="mb-2"
          color="primary"
        ></v-list-item>

        <v-divider class="my-4"></v-divider>

        <div class="px-2">
          <div class="d-flex justify-space-between align-center mb-2">
            <span class="text-body-2 font-weight-medium">文字大小</span>
            <span class="text-caption">{{ Math.round(fontScale * 100) }}%</span>
          </div>
          <v-slider
            v-model="fontScale"
            min="0.9"
            max="1.5"
            step="0.05"
            color="secondary"
            hide-details
            thumb-label="always"
          ></v-slider>
        </div>
      </v-list>
    </v-navigation-drawer>

    <v-app-bar flat border>
      <v-app-bar-nav-icon @click="drawer = !drawer"></v-app-bar-nav-icon>
      <v-toolbar-title class="font-weight-bold">教學組工具箱</v-toolbar-title>
      <v-spacer></v-spacer>
    </v-app-bar>

    <v-main>
      <router-view />
    </v-main>

    <v-dialog v-model="showAbout" max-width="420">
      <v-card rounded="xl" class="pa-6 text-center">
        <v-img
          src="/icon.png"
          alt="App Icon"
          width="96"
          height="96"
          class="mx-auto mb-4"
        ></v-img>
        <v-card-title class="text-h5 font-weight-bold pb-1">
          CKES 教學組工具箱
        </v-card-title>
        <v-card-text class="text-body-1">
          <div class="mb-2">
            版本：<span class="font-weight-medium">{{ appVersion }}</span>
          </div>
          <div class="text-medium-emphasis">
            作者：Loren
            <br />
            <a href="mailto:loren.tw@gmail.com" class="text-decoration-none">
              loren.tw@gmail.com
            </a>
          </div>
        </v-card-text>
        <v-card-actions class="justify-center pt-2">
          <v-btn
            variant="tonal"
            color="primary"
            rounded
            @click="showAbout = false"
          >
            確定
          </v-btn>
        </v-card-actions>
      </v-card>
    </v-dialog>
  </v-app>
</template>

<style>
:root {
  font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
  --app-font-scale: 1;
  font-size: calc(16px * var(--app-font-scale));
}
</style>

<style scoped>
.v-list-item--active {
  background-color: rgb(var(--v-theme-primary), 0.1);
  font-weight: bold;
}
</style>
