import { createApp } from "vue";
import App from "./App.vue";
import router from "./router";

// Vuetify
import "vuetify/styles";
import "@mdi/font/css/materialdesignicons.css";
import { createVuetify } from "vuetify";
import * as components from "vuetify/components";
import * as directives from "vuetify/directives";
import { zhHant } from "vuetify/locale";

const vuetify = createVuetify({
  components,
  directives,
  locale: {
    locale: "zhHant",
    messages: {
      zhHant,
    },
  },
  theme: {
    defaultTheme: "ckes",
    themes: {
      ckes: {
        dark: false,
        colors: {
          // 依品牌色票固定單一主題，不隨系統深淺色切換
          background: "#FFFFFE",
          surface: "#FFFFFE",
          "surface-bright": "#FFFFFF",
          "surface-variant": "#F3EFE7",
          "on-surface-variant": "#716040",
          primary: "#020826",
          "primary-darken-1": "#01041A",
          secondary: "#8C7851",
          "secondary-darken-1": "#716040",
          tertiary: "#F25042",
          error: "#F25042",
          info: "#8C7851",
          success: "#8C7851",
          warning: "#F25042",
          "on-background": "#020826",
          "on-surface": "#020826",
          "on-primary": "#FFFFFF",
          "on-secondary": "#020826",
          "on-tertiary": "#FFFFFF",
          "on-error": "#FFFFFF",
          "on-info": "#020826",
          "on-success": "#020826",
          "on-warning": "#FFFFFF",
          headline: "#020826",
          "sub-headline": "#716040",
          "card-heading": "#020826",
          "card-paragraph": "#716040",
          main: "#FFFFFE",
          highlight: "#8C7851",
        },
      },
    },
  },
});

createApp(App).use(router).use(vuetify).mount("#app");
