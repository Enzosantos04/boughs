import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { focusManager, QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { App } from "./App";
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

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <App />
    </QueryClientProvider>
  </StrictMode>,
);
