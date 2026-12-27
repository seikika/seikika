import { ref } from "vue";

/** `system` follows the reader's device. */
export type Theme = "system" | "light" | "dark";
const KEY = "seikika.theme";

function saved(): Theme {
  try {
    const value = localStorage.getItem(KEY);
    return value === "light" || value === "dark" ? value : "system";
  } catch { return "system"; }
}

/** The reader's theme, kept in this browser. */
export const theme = ref<Theme>(saved());

function apply() {
  if (theme.value === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme.value;
}
apply();

export function chooseTheme(value: Theme) {
  theme.value = value;
  apply();
  try { localStorage.setItem(KEY, value); } catch { /* The choice lasts for this page. */ }
}
