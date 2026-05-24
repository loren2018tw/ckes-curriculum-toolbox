import { createRouter, createWebHashHistory } from "vue-router";

import Home from "../views/Home.vue";

const routes = [
  {
    path: "/",
    name: "Home",
    component: Home,
  },
  {
    path: "/teacher",
    name: "TeacherManagement",
    component: () => import("../views/TeacherManagement.vue"),
  },
  {
    path: "/assignment",
    name: "AssignmentManagement",
    // 延遲載入以提高效能
    component: () => import("../views/AssignmentManagement.vue"),
  },
  {
    path: "/guide",
    name: "UserGuide",
    component: () => import("../views/UserGuide.vue"),
  },
];

const router = createRouter({
  history: createWebHashHistory(),
  routes,
});

export default router;
