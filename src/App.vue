<script setup lang="ts">
import { ref, onMounted, watch } from "vue";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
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
