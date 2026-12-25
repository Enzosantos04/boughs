import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { App } from "./App";
import "@xterm/xterm/css/xterm.css";
import "./styles/variables.css";
import "./styles/global.css";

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
