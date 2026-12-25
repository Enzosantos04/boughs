import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { focusManager, QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { getSettings } from "./api/settings";
import { App } from "./App";
import { settingsKey } from "./hooks/useSettings";
import { setLanguage } from "./i18n";
import "@xterm/xterm/css/xterm.css";
import "./styles/variables.css";
import "./styles/global.css";

// The default only notices a hidden window, not switching to another app and back.
focusManager.setEventListener((setFocused) => {
  const onFocus = () => setFocused();
  window.addEventListener("focus", onFocus);
  return () => window.removeEventListener("focus", onFocus);
});

const queryClient = new QueryClient({
  defaultOptions: {
    // The backend is local: no network needed, and Rust tells us when something changes.
    queries: { networkMode: "always", staleTime: Infinity, retry: false },
    mutations: { networkMode: "always" },
  },
});

/** The settings come first: they tell the language of the first screen. */
async function start() {
  const settings = await queryClient.fetchQuery({ queryKey: settingsKey, queryFn: getSettings });
  setLanguage(settings.language);
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <QueryClientProvider client={queryClient}>
        <App />
      </QueryClientProvider>
    </StrictMode>,
  );
}

void start();
