import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { focusManager, QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getSettings } from "./api/settings";
import { listThemes } from "./api/themes";
import { App } from "./App";
import { settingsKey } from "./hooks/useSettings";
import { systemIsDark, themesKey } from "./hooks/useThemes";
import { setLanguage } from "./i18n";
import { applyLook } from "./theme/look";
import { currentTheme } from "./theme/themes";
import "@xterm/xterm/css/xterm.css";
import "./styles/variables.css";
import "./styles/global.css";

// The page is not always told when the user comes back to the app, but the window is.
focusManager.setEventListener((setFocused) => {
  const listening = getCurrentWindow().onFocusChanged(({ payload: isFocused }) => {
    if (isFocused) setFocused();
  });
  return () => void listening.then((stop) => stop());
});

const queryClient = new QueryClient({
  defaultOptions: {
    // The backend is local: no network needed, and Rust tells us when something changes.
    queries: { networkMode: "always", staleTime: Infinity, retry: false },
    mutations: { networkMode: "always" },
  },
});

/** The settings come first: they tell the language and the theme of the first screen. */
async function start() {
  const [settings, themes] = await Promise.all([
    queryClient.fetchQuery({ queryKey: settingsKey, queryFn: getSettings }),
    // Without the themes of the user, the app still opens, in one of its own.
    listThemes().catch(() => []),
  ]);
  queryClient.setQueryData(themesKey, themes);
  setLanguage(settings.language);
  // The window is still hidden: it shows with the first screen, already in these colors.
  const { appearance } = settings;
  await applyLook(currentTheme(appearance, systemIsDark(), themes), appearance);
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <QueryClientProvider client={queryClient}>
        <App />
      </QueryClientProvider>
    </StrictMode>,
  );
}

void start();
